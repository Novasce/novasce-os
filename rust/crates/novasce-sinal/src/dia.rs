//! O dia dela: o que a máquina que roda os agentes fez, para a página do Tenancy. Ler `docs/o-dia-dela.md`.
//!
//! Quem roda uma sessão anota aqui (`novasce-sinal dia`), um arquivo por sessão, e o sinal de minuto em minuto
//! lê e manda. O título e o resultado são escritos por uma IA: valem como texto de fora, na entrada e na saída.
use novasce_core::contrato::{EstadoNoDia, SessaoDoDia};
use novasce_core::gravar;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// Um arquivo por sessão. Cada conta escreve os dela e não lê os das outras (`tmpfiles.d/novasce-dia.conf`).
pub const CADERNO: &str = "/var/lib/novasce-dia";
/// Muda a cada vez que a máquina liga.
pub const ESTE_BOOT: &str = "/proc/sys/kernel/random/boot_id";

/// O Tenancy recusa a lista inteira se passar disto.
pub const MAIS_SESSOES: usize = 60;
/// Até quando a que acabou segue na lista. Dá para a máquina passar um fim de semana curto sem rede.
const JANELA: i64 = 48 * 60 * 60;
pub const LETRAS_DO_TITULO: usize = 120;
pub const LETRAS_DE_QUEM: usize = 60;
pub const LETRAS_DO_RESULTADO: usize = 200;
const MAIOR_ID: usize = 48;
const MAIOR_ARQUIVO: u64 = 8 * 1024;
/// Uma conta que enchesse a pasta não prenderia o sinal.
const MAIS_ARQUIVOS: usize = 2000;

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
    let onde = caderno.join(format!("{conta}-{}.json", aviso.id));
    let antes = ler_uma(&onde, conta);
    let veio = |novo: Option<String>, teto, velho: fn(&Anotacao) -> &Option<String>| {
        novo.map(|t| uma_linha(&t, teto))
            .unwrap_or_else(|| antes.as_ref().and_then(|a| velho(a).clone()))
    };
    // Quem não diz se é pessoal é tratado como pessoal: o esquecimento não mostra o título de ninguém.
    let pessoal = aviso
        .pessoal
        .or(antes.as_ref().map(|a| a.pessoal))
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
        processo: aviso.processo.or(antes.as_ref().and_then(|a| a.processo)),
        boot: boot.trim().into(),
    };
    let texto = serde_json::to_vec(&nova).map_err(|e| e.to_string())?;
    // O grupo da pasta é o root, e é por ele que o sinal lê. As outras contas ficam de fora.
    gravar::de_uma_vez(&onde, &texto, 0o640)
        .map_err(|e| format!("Não anotei em {}: {e}", caderno.display()))
}

/// O dia, como ele vai ao Tenancy: as abertas primeiro, depois as que acabaram, da mais nova para a mais antiga.
pub fn ler(caderno: &Path, agora: i64, boot: &str) -> Vec<SessaoDoDia> {
    let Ok(pasta) = fs::read_dir(caderno) else {
        return Vec::new();
    };
    let mut lidas: Vec<SessaoDoDia> = pasta
        .flatten()
        .take(MAIS_ARQUIVOS)
        .filter_map(|e| {
            let nome = e.file_name().into_string().ok()?;
            let id = nome.strip_suffix(".json")?;
            let (conta, resto) = id.split_once('-')?;
            let conta = conta.parse().ok().filter(|_| id_serve(resto))?;
            let a = ler_uma(&e.path(), conta)?;
            contar(
                format!("{conta}-{:016x}", impressao(resto)),
                a,
                agora,
                boot.trim(),
            )
        })
        .collect();
    lidas.sort_by_key(|s| {
        let quando = s.mudou_em.unwrap_or(s.comecou_em);
        (!s.estado.aberta(), std::cmp::Reverse(quando), s.id.clone())
    });
    lidas.truncate(MAIS_SESSOES);
    lidas
}

/// O arquivo pode ter sido escrito à mão por qualquer conta da máquina: tudo se confere de novo na saída.
fn contar(id: String, a: Anotacao, agora: i64, boot: &str) -> Option<SessaoDoDia> {
    let (comecou, mudou) = (a.comecou.min(agora), a.mudou.min(agora));
    // Só cai quem rodava. A que espera um sim continua esperando, mesmo com o programa fechado ou a máquina religada.
    let caiu =
        a.estado == EstadoDito::Rodando && (a.boot != boot || a.processo.is_some_and(|p| !vivo(p)));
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
    })
}

/// `None` para o que não é uma anotação desta conta: atalho, cano, arquivo grande, de outra pessoa ou estragado.
fn ler_uma(onde: &Path, conta: u32) -> Option<Anotacao> {
    // Sem seguir atalho, e sem esperar por um cano: quem lê é o root, e a pasta é de todos.
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(onde)
        .ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAIOR_ARQUIVO || meta.uid() != conta {
        return None;
    }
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
    const COMECOS: [&str; 12] = [
        "nvos_",
        "nvat_",
        "nvas_",
        "nvpub_",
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
