//! O dia dela: o que a máquina que roda os agentes fez, para a página do Tenancy. Ler `docs/o-dia-dela.md`.
//!
//! Quem roda uma sessão anota aqui (`novasce-sinal dia`), um arquivo por sessão, e o sinal de minuto em minuto
//! lê e manda. O título e o resultado são escritos por uma IA: valem como texto de fora, na entrada e na saída.
use novasce_core::contrato::{EstadoNoDia, SessaoDoDia};
use novasce_core::gravar;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Um arquivo por sessão. Cada conta escreve os dela e não lê os das outras (`tmpfiles.d/novasce-dia.conf`).
pub const CADERNO: &str = "/var/lib/novasce-dia";
/// Muda a cada vez que a máquina liga.
pub const ESTE_BOOT: &str = "/proc/sys/kernel/random/boot_id";

/// O Tenancy recusa a lista inteira se passar disto.
pub const MAIS_SESSOES: usize = 60;
/// Até quando a que acabou segue na lista. Dá para a máquina passar um feriado sem rede e ainda contar o fim.
const JANELA: i64 = 7 * 24 * 60 * 60;
pub const LETRAS_DO_TITULO: usize = 120;
pub const LETRAS_DE_QUEM: usize = 60;
pub const LETRAS_DO_RESULTADO: usize = 200;
const MAIOR_ID: usize = 48;
const MAIOR_ARQUIVO: u64 = 8 * 1024;
/// Por conta, para uma que encha a pasta não esconder as sessões das outras. Cabe um mês de trabalho.
pub const MAIS_ARQUIVOS: usize = 3000;
/// Ao todo, para a pasta cheia não prender o sinal. Abrir e conferir o dono de tudo isto leva segundos.
const MAIS_NOMES: usize = 1_000_000;
/// Quantos nomes uma sessão pode ter. Quase sempre é o primeiro; os outros são para quando outra conta já pôs um
/// arquivo no lugar dele, que a pasta não deixa tirar.
pub const MAIS_LUGARES: usize = 256;

/// O que quem roda a sessão diz, em JSON, pela entrada padrão. Campo desconhecido é recusado: é o que impede
/// alguém de mandar o texto do pedido por engano.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aviso {
    pub id: String,
    pub estado: EstadoDito,
    pub titulo: Option<String>,
    pub quem: Option<String>,
    pub pessoal: Option<bool>,
    /// O processo que roda a sessão. Com ele, a que morre sem avisar aparece como caída.
    pub processo: Option<i32>,
    pub resultado: Option<String>,
    /// O id do pedido da fila que esta sessão faz. Só o id: o texto do pedido não entra aqui.
    pub pedido: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoDito {
    Rodando,
    Espera,
    Terminou,
    Caiu,
}

impl EstadoDito {
    fn aberta(self) -> bool {
        matches!(self, EstadoDito::Rodando | EstadoDito::Espera)
    }
}

/// O que fica no disco, já limpo.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Anotacao {
    titulo: Option<String>,
    quem: Option<String>,
    pessoal: bool,
    estado: EstadoDito,
    comecou: i64,
    mudou: i64,
    resultado: Option<String>,
    processo: Option<i32>,
    boot: String,
    /// Falta na anotação feita por uma versão anterior.
    #[serde(default)]
    pedido: Option<String>,
}

/// Anota uma sessão que começou, parou, terminou ou caiu. O que não veio agora fica como estava.
pub fn anotar(
    caderno: &Path,
    conta: u32,
    aviso: Aviso,
    agora: i64,
    boot: &str,
) -> Result<(), String> {
    if !id_serve(&aviso.id) {
        return Err(format!(
            "O id vai com letras sem acento, números, ponto, hífen e sublinhado, até {MAIOR_ID}."
        ));
    }
    if aviso.processo.is_some_and(|p| p <= 1) {
        return Err("O processo é o número de quem roda a sessão.".into());
    }
    if aviso.pedido.as_deref().is_some_and(|p| !id_de_pedido(p)) {
        return Err("O pedido é o id que veio na fila, e não o texto dele.".into());
    }
    let onde = lugar(caderno, conta, &aviso.id)
        .ok_or("Outras contas desta máquina ocuparam todos os nomes desta sessão. Use outro id.")?;
    // A que abre depois de ter acabado ou caído é outra sessão com o mesmo id: nada da de antes vale para ela.
    let antes = ler_uma(&onde, conta)
        .filter(|a| !aviso.estado.aberta() || (a.estado.aberta() && !caida(a, boot.trim())));
    let veio = |novo: Option<String>, teto, velho: fn(&Anotacao) -> &Option<String>| {
        novo.map(|t| uma_linha(&t, teto))
            .unwrap_or_else(|| antes.as_ref().and_then(|a| velho(a).clone()))
    };
    // Quem não diz se é pessoal é tratado como pessoal: o esquecimento não mostra o título de ninguém. O que se
    // disse antes vale para o título de antes, e não para um novo.
    let pessoal = aviso
        .pessoal
        .or(antes.as_ref().map(|a| a.pessoal || aviso.titulo.is_some()))
        .unwrap_or(true);
    let titulo = veio(aviso.titulo, LETRAS_DO_TITULO, |a| &a.titulo);
    let resultado = veio(aviso.resultado, LETRAS_DO_RESULTADO, |a| &a.resultado);
    let nova = Anotacao {
        // O da sessão pessoal nem chega ao disco.
        titulo: titulo.filter(|_| !pessoal),
        // Resultado é de quem acabou. A que voltou a rodar não mostra o de antes.
        resultado: resultado.filter(|_| !pessoal && !aviso.estado.aberta()),
        quem: veio(aviso.quem, LETRAS_DE_QUEM, |a| &a.quem),
        pessoal,
        estado: aviso.estado,
        comecou: antes.as_ref().map_or(agora, |a| a.comecou),
        mudou: antes
            .as_ref()
            .filter(|a| a.estado == aviso.estado)
            .map_or(agora, |a| a.mudou),
        // O de antes só vale se ainda existe: a que esperou um sim pode voltar noutro processo sem dizer qual.
        processo: aviso
            .processo
            .or(antes.as_ref().and_then(|a| a.processo).filter(|p| vivo(*p))),
        boot: boot.trim().into(),
        // Ligar a pessoal a um pedido diria do que ela trata.
        pedido: aviso
            .pedido
            .or(antes.as_ref().and_then(|a| a.pedido.clone()))
            .filter(|_| !pessoal),
    };
    let texto = serde_json::to_vec(&nova).map_err(|e| e.to_string())?;
    trocar(&onde, &texto).map_err(|e| format!("Não anotei em {}: {e}", caderno.display()))
}

/// Onde fica a anotação: a que já é desta conta ou, sem nenhuma, o primeiro nome livre. O nome que outra conta ocupou
/// não serve (a pasta só deixa cada uma trocar o que é dela), e não pode prender a dona do número.
fn lugar(caderno: &Path, conta: u32, id: &str) -> Option<PathBuf> {
    let mut livre = None;
    for n in 0..MAIS_LUGARES {
        let fim = if n == 0 {
            String::new()
        } else {
            format!("~{n}")
        };
        let onde = caderno.join(format!("{conta}-{id}{fim}.json"));
        // Sem seguir atalho: o dono que vale é o do que está na pasta.
        match fs::symlink_metadata(&onde) {
            Ok(m) if m.uid() == conta => return Some(onde),
            Ok(_) => {}
            Err(_) => livre = livre.or(Some(onde)),
        }
    }
    livre
}

/// Como o `gravar::de_uma_vez`, sem seguir atalho: a pasta é de todas as contas, e uma delas poderia pôr ali um
/// atalho com o nome da anotação de outra, apontando para um arquivo dela.
fn trocar(onde: &Path, texto: &[u8]) -> io::Result<()> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let nome = onde.file_name().unwrap_or_default().to_string_lossy();
    let novo = onde.with_file_name(format!(".{nome}.{}.{nanos}.novo", std::process::id()));
    // `create_new` não abre o que já existe, nem por um atalho.
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&novo)?;
    let escrito = (|| {
        // O grupo da pasta é o root, e é por ele que o sinal lê. As outras contas ficam de fora.
        f.set_permissions(fs::Permissions::from_mode(0o640))?;
        f.write_all(texto)?;
        // Trocar o nome troca o atalho, e não o que ele aponta. O arquivo de outra conta não se troca.
        gravar::por_no_lugar(&novo, onde)
    })();
    if escrito.is_err() {
        let _ = fs::remove_file(&novo);
    }
    escrito
}

/// O dia, como ele vai ao Tenancy: as abertas primeiro, depois as que acabaram, da mais nova para a mais antiga.
pub fn ler(caderno: &Path, agora: i64, boot: &str) -> Vec<SessaoDoDia> {
    let Ok(pasta) = fs::read_dir(caderno) else {
        return Vec::new();
    };
    let mut por_conta: BTreeMap<u32, (usize, Vec<SessaoDoDia>)> = BTreeMap::new();
    for e in pasta.flatten().take(MAIS_NOMES) {
        let Some((conta, resto)) = de_quem(&e.file_name()) else {
            continue;
        };
        // O dono antes de tudo: o arquivo que outra conta pôs com este número não conta para ela nem gasta o lugar dela.
        let Some(aberto) = abrir(&e.path(), conta) else {
            continue;
        };
        let (arquivos, sessoes) = por_conta.entry(conta).or_default();
        *arquivos += 1;
        if *arquivos > MAIS_ARQUIVOS {
            continue;
        }
        sessoes.extend(anotacao(aberto).and_then(|a| {
            // O começo entra na conta: o mesmo id, noutro dia, é outra sessão.
            let marca = impressao(&format!("{resto}@{}", a.comecou));
            contar(format!("{conta}-{marca:016x}"), a, agora, boot.trim())
        }));
    }
    dividir(por_conta.into_values().map(|(_, s)| s).collect())
}

/// As abertas primeiro, depois as que acabaram, da mais nova para a mais antiga. Passando do teto, as contas dividem o
/// lugar, uma de cada vez: a que está cheia de sessões esquecidas não tira as das outras.
pub fn dividir(contas: Vec<Vec<SessaoDoDia>>) -> Vec<SessaoDoDia> {
    let ordem = |s: &SessaoDoDia| {
        let quando = s.mudou_em.unwrap_or(s.comecou_em);
        (!s.estado.aberta(), Reverse(quando), s.id.clone())
    };
    let mut vez: Vec<(usize, SessaoDoDia)> = Vec::new();
    for mut sessoes in contas {
        sessoes.sort_by_key(ordem);
        vez.extend(sessoes.into_iter().enumerate());
    }
    vez.sort_by_key(|(lugar, _)| *lugar);
    vez.truncate(MAIS_SESSOES);
    let mut lista: Vec<SessaoDoDia> = vez.into_iter().map(|(_, s)| s).collect();
    lista.sort_by_key(ordem);
    lista
}

/// "1001-noite-3.json" ou "1001-noite-3~2.json" (`lugar`): a conta e o id. O til não cabe num id.
fn de_quem(arquivo: &OsStr) -> Option<(u32, String)> {
    let (conta, id) = arquivo.to_str()?.strip_suffix(".json")?.split_once('-')?;
    let conta = conta.parse().ok()?;
    let id = match id.split_once('~') {
        Some((id, n)) => n.parse::<usize>().ok().map(|_| id)?,
        None => id,
    };
    id_serve(id).then(|| (conta, id.to_string()))
}

/// Rodava, e a máquina religou ou o programa morreu. A que espera um sim não cai: continua esperando.
fn caida(a: &Anotacao, boot: &str) -> bool {
    a.estado == EstadoDito::Rodando && (a.boot != boot || a.processo.is_some_and(|p| !vivo(p)))
}

/// O arquivo pode ter sido escrito à mão por qualquer conta da máquina: tudo se confere de novo na saída.
fn contar(id: String, a: Anotacao, agora: i64, boot: &str) -> Option<SessaoDoDia> {
    let (comecou, mudou) = (a.comecou.min(agora), a.mudou.min(agora));
    let caiu = caida(&a, boot);
    let estado = match a.estado {
        _ if caiu => EstadoNoDia::Caiu,
        EstadoDito::Rodando => EstadoNoDia::Rodando,
        EstadoDito::Espera => EstadoNoDia::Espera,
        EstadoDito::Terminou => EstadoNoDia::Terminou,
        EstadoDito::Caiu => EstadoNoDia::Caiu,
    };
    if !estado.aberta() && agora - mudou > JANELA {
        return None;
    }
    let linha = |t: Option<String>, teto| t.and_then(|t| uma_linha(&t, teto));
    Some(SessaoDoDia {
        id,
        titulo: linha(a.titulo, LETRAS_DO_TITULO).filter(|_| !a.pessoal),
        quem: linha(a.quem, LETRAS_DE_QUEM),
        pessoal: a.pessoal,
        estado,
        comecou_em: comecou,
        mudou_em: (!caiu).then_some(mudou),
        resultado: linha(a.resultado, LETRAS_DO_RESULTADO)
            .filter(|_| !a.pessoal && !estado.aberta()),
        pedido: a.pedido.filter(|p| !a.pessoal && id_de_pedido(p)),
    })
}

fn ler_uma(onde: &Path, conta: u32) -> Option<Anotacao> {
    anotacao(abrir(onde, conta)?)
}

/// `None` para o que não é um arquivo desta conta: atalho, cano, pasta, arquivo grande ou de outro dono. Quem responde é
/// o arquivo já aberto, e não o nome: entre olhar e abrir, outra conta poderia trocar um pelo outro.
fn abrir(onde: &Path, conta: u32) -> Option<File> {
    // Sem seguir atalho, e sem esperar por um cano: quem lê é o root, e a pasta é de todos.
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(onde)
        .ok()?;
    let meta = f.metadata().ok()?;
    (meta.is_file() && meta.len() <= MAIOR_ARQUIVO && meta.uid() == conta).then_some(f)
}

/// `None` para o que está estragado.
fn anotacao(f: File) -> Option<Anotacao> {
    let mut texto = Vec::new();
    f.take(MAIOR_ARQUIVO).read_to_end(&mut texto).ok()?;
    serde_json::from_slice(&texto).ok()
}

/// O processo ainda existe? O sinal não enxerga os processos dos outros, mas o sistema responde a esta pergunta.
fn vivo(processo: i32) -> bool {
    if processo <= 1 {
        return false;
    }
    // SAFETY: o sinal 0 não manda nada; só confere se o processo existe.
    let ha = unsafe { libc::kill(processo, 0) } == 0;
    // "Não pode" quer dizer que ele existe e é de outra conta.
    ha || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// O id pode dizer do que se trata ("terapia-segunda"): sai só uma impressão dele, igual a cada minuto (FNV-1a).
fn impressao(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn id_serve(id: &str) -> bool {
    (1..=MAIOR_ID).contains(&id.len())
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// O id de um cartão, como o Tenancy o escreve: 8-4-4-4-12, em minúsculas. Serve de nome de arquivo sem susto.
pub fn id_de_pedido(id: &str) -> bool {
    let partes: Vec<&str> = id.split('-').collect();
    partes.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && id
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f' | b'-'))
}

/// Uma linha só, sem letra invisível, sem caminho, endereço nem segredo à vista, e dentro do teto.
pub fn uma_linha(texto: &str, teto: usize) -> Option<String> {
    let limpo: String = texto
        .chars()
        .filter(|c| !invisivel(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let linha = limpo
        .split_whitespace()
        .map(palavra)
        .collect::<Vec<_>>()
        .join(" ");
    if linha.chars().count() <= teto {
        return Some(linha).filter(|l| !l.is_empty());
    }
    let cortada: String = linha.chars().take(teto - 1).collect();
    Some(format!("{}…", cortada.trim_end()))
}

/// As que escondem texto ou viram a ordem dele na tela.
fn invisivel(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// Uma rede de segurança, e não a garantia: quem escreve o título é que não deve pôr isto nele.
fn palavra(p: &str) -> &str {
    let miolo = p.trim_matches(|c: char| !c.is_alphanumeric() && !"/~.\\".contains(c));
    let barras = miolo.matches(['/', '\\']).count();
    let data = miolo.chars().all(|c| c.is_ascii_digit() || c == '/');
    let b = miolo.as_bytes();
    if miolo.contains("://") || miolo.starts_with("www.") {
        "(endereço)"
    } else if miolo.contains('@') && miolo.rsplit('@').next().is_some_and(|d| d.contains('.')) {
        "(e-mail)"
    } else if parece_segredo(miolo) {
        "(oculto)"
    } else if (miolo.len() > 1 && miolo.starts_with(['/', '\\']))
        || ["~/", "./", "../"].iter().any(|i| miolo.starts_with(i))
        || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\')
        || (barras >= 2 && !data)
    {
        "(caminho)"
    } else {
        p
    }
}

fn parece_segredo(p: &str) -> bool {
    const COMECOS: [&str; 9] = [
        "nvos_",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "sk-",
        "xoxb-",
        "AKIA",
        "eyJ",
    ];
    let corpo = p.rsplit(['=', ':']).next().unwrap_or(p);
    let tem = |f: fn(&u8) -> bool| corpo.as_bytes().iter().any(f);
    (corpo.len() >= 12 && COMECOS.iter().any(|c| corpo.starts_with(c)))
        || (corpo.len() >= 32
            && tem(u8::is_ascii_digit)
            && tem(u8::is_ascii_alphabetic)
            && corpo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-+/=.".contains(&b)))
}

/// O caderno debaixo de uma raiz, que só não é `/` no teste.
pub fn caderno_em(raiz: &Path) -> PathBuf {
    raiz.join(CADERNO.trim_start_matches('/'))
}

pub fn este_boot() -> String {
    fs::read_to_string(ESTE_BOOT).unwrap_or_default()
}
