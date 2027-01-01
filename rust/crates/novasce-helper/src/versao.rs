//! Voltar à versão de antes, e dela para a nova. Quem decide é este ajudante: a tela só pede, sem dizer
//! para qual versão. Ler `docs/voltar-versao.md`.
//!
//! O `bootc rollback` troca a ordem das versões, e pedido de novo desfaz a troca. Por isso todo pedido lê a
//! ordem antes, e só chama o bootc quando falta.
//!
//! As contas só vão de uma versão para a outra a partir da que está em dia (`Contas`). A que ligou por fora
//! dos Ajustes está com as da última vez, e por cima das novas apagaria conta e traria senha velha.
use crate::acoes::{
    Ambiente, ErroHelper, CAMINHO_CONTA_NASCENDO, CAMINHO_PREPARADO, DESTINO_SONO,
    DESTINO_SYSUSERS, DESTINO_TMPFILES, SYSTEMCTL,
};
use crate::troca::{CONFIG_DO_LOGIN, DESTINO_SEM_TRANCA, PASTA_DO_LOGIN};
use novasce_core::conta_da_maquina::CAMINHO_DA_CONTA;
use novasce_core::gravar::{ao_lado, por_no_lugar};
use novasce_core::sistema::{ler_papel, CAMINHO_PAPEL, SEM_COLETOR};
use novasce_core::versao::{
    self, Contas, Guardada, Lado, Levou, Segura, Versoes, CONTAS, SEGURA, SERVICO,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{chown, symlink, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

pub const BOOTC: &str = "/usr/bin/bootc";
pub const RPM_OSTREE: &str = "/usr/bin/rpm-ostree";
pub const RUNUSER: &str = "/usr/bin/runuser";
pub const CARA: &str = "/usr/bin/novasce-cara";

/// A configuração do uupd. A do `/etc` vale no lugar da do `/usr/lib`, inteira.
const UUPD: &str = "etc/uupd/config.json";
const UUPD_DE_FABRICA: &str = "usr/lib/uupd/config.json";
/// Diz que a configuração do uupd é nossa, e guarda a que havia no `/etc` (vazio: não havia).
const UUPD_ANTES: &str = "etc/uupd/novasce-segura.json";
/// Para a versão que não tem esta tela: lá ninguém lembra ninguém, então a busca se solta sozinha.
const PRAZO: &str = "etc/systemd/system/uupd.service.d/50-novasce-segura.conf";
const PRAZO_TEXTO: &str =
    "# Novasce OS: esta versão não tem a tela que solta a busca por versão nova.
# Depois de 14 dias ela volta sozinha (docs/voltar-versao.md).
[Service]
ExecStartPre=-/usr/bin/find /etc/uupd -maxdepth 1 -name config.json -mtime +13 -delete
";

/// Muda a cada vez que a máquina liga.
const PARTIDA: &str = "/proc/sys/kernel/random/boot_id";

const ENTRADA_LIGADA: &str = "/etc/novasce/entrada-cara-nova";
const ENTRADA_PECA: &str = "usr/share/plasma/wallpapers/com.novasce.entrada";
/// A cara nova está ligada na conta quando existe isto na casa dela (`novasce-cara`).
const CARA_LIGADA: &str = ".local/state/novasce/cara/antes/guardado.json";
/// A cópia instalada só numa conta mora na casa dela e não depende da versão.
const CARA_DA_CONTA: &str = ".local/bin/novasce-cara";

/// O que é das pessoas e da máquina, e não da versão: vai junto na volta e na ida. O `/etc` é de cada versão,
/// e o da outra ficou como estava quando ela foi usada pela última vez. Config da casa não vai: uma chave que
/// só a nova conhece faz a de antes recusar o arquivo.
const ARQUIVOS: [&str; 17] = [
    "/etc/passwd",
    "/etc/shadow",
    "/etc/group",
    "/etc/gshadow",
    "/etc/subuid",
    "/etc/subgid",
    "/etc/hostname",
    CAMINHO_PAPEL,
    CAMINHO_PREPARADO,
    CAMINHO_CONTA_NASCENDO,
    "/etc/novasce/agentes-email",
    CAMINHO_DA_CONTA,
    SEM_COLETOR,
    DESTINO_SYSUSERS,
    DESTINO_TMPFILES,
    DESTINO_SONO,
    DESTINO_SEM_TRANCA,
];
const AGENTES_LIGADOS: &str = "/etc/systemd/system/timers.target.wants/novasce-assistente.timer";
const PASTAS: [&str; 2] = ["/etc/NetworkManager/system-connections", PASTA_DO_LOGIN];

#[derive(Debug, thiserror::Error)]
pub enum ErroVersao {
    #[error("A versão de antes não está mais guardada nesta máquina. Nada mudou.")]
    SemAntes,
    #[error("A versão nova não está mais guardada nesta máquina. Ela volta pela busca automática. Nada mudou.")]
    SemNova,
    #[error("A máquina está buscando uma versão nova agora. Tente de novo daqui a alguns minutos. Nada mudou.")]
    Buscando,
    #[error("O sistema não disse que versões estão guardadas. Nada mudou. Tente de novo.")]
    SemResposta,
    #[error("Faltou espaço no disco. Apague o que não usa e tente de novo. A máquina continua como estava.")]
    SemEspaco,
    #[error("O sistema não aceitou o pedido. A máquina continua como estava.")]
    Recusado,
    #[error("O sistema não confirmou o pedido. Antes de reiniciar, olhe em Ajustes, Atualização, em que versão a máquina entra.")]
    SemConfirmar,
    #[error("A cara nova da mesa não desligou na conta {0}, e a versão de antes não a tem. A máquina continua na versão de agora.")]
    Cara(String),
}

impl ErroVersao {
    fn de_arquivo(e: &io::Error) -> ErroVersao {
        match e.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => ErroVersao::SemEspaco,
            _ => ErroVersao::Recusado,
        }
    }

    fn do_comando(e: &ErroHelper) -> ErroVersao {
        let texto = e.to_string();
        if texto.contains("No space left") {
            ErroVersao::SemEspaco
        } else if texto.contains("No rollback available") {
            ErroVersao::SemAntes
        } else {
            ErroVersao::Recusado
        }
    }
}

type R<T> = Result<T, ErroVersao>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::Subcommand)]
pub enum Acao {
    /// Pede a versão de antes para o próximo reinício, e segura a busca automática.
    Voltar,
    /// Pede a versão nova para o próximo reinício.
    Ir,
    /// Desfaz o pedido que ainda não entrou.
    Deixar,
    /// Solta a busca automática sem trocar de versão.
    Soltar,
    /// Ao ligar e antes de cada busca: diz que versão está com as contas em dia, e mantém a busca segurada só
    /// onde ela deve ficar.
    Conferir,
    /// Ao desligar com a troca pedida: leva de novo as contas, com o que mudou desde o pedido.
    Desligar,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Feito {
    /// Já estava assim: nada foi pedido de novo.
    pub ja_estava: bool,
    /// Quem pediu está com a cara nova na mesa aberta, e só a própria sessão a desliga.
    pub mesa_aberta: bool,
}

impl Feito {
    pub fn evento(&self) -> Value {
        json!({"evento": "versao", "jaEstava": self.ja_estava, "mesaAberta": self.mesa_aberta})
    }
}

/// `quem` é a conta que pediu, pelo pkexec. Ela não escolhe nada aqui.
pub fn fazer(amb: &Ambiente, acao: Acao, quem: Option<u32>, agora: i64) -> R<Feito> {
    let _vez = pegar_vez(amb).map_err(|e| ErroVersao::de_arquivo(&e))?;
    match acao {
        Acao::Voltar => trocar(amb, Lado::Antes, quem, agora),
        Acao::Ir => trocar(amb, Lado::Nova, quem, agora),
        Acao::Deixar => deixar(amb, agora),
        Acao::Soltar => soltar_a_pedido(amb).map(|()| Feito::default()),
        Acao::Conferir => conferir(amb, agora).map(|()| Feito::default()),
        Acao::Desligar => ao_desligar(amb).map(|()| Feito::default()),
    }
}

/// Um pedido por vez: dois ao mesmo tempo leriam a mesma ordem, e o segundo desfaria o primeiro.
fn pegar_vez(amb: &Ambiente) -> io::Result<File> {
    let trava = amb.caminho(SEGURA).with_file_name("trava");
    let pasta = trava.parent().unwrap_or(Path::new("/"));
    if !pasta.exists() {
        fs::create_dir_all(pasta)?;
        fs::set_permissions(pasta, fs::Permissions::from_mode(0o755))?;
    }
    let f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(trava)?;
    // SAFETY: o fd é de um File que vive até o fim do pedido.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(f)
}

fn ler(amb: &Ambiente) -> R<Versoes> {
    amb.rodar(RPM_OSTREE, &["status", "--json"])
        .ok()
        .and_then(|json| versao::ler(&json).ok())
        .ok_or(ErroVersao::SemResposta)
}

fn trocar(amb: &Ambiente, para: Lado, quem: Option<u32>, agora: i64) -> R<Feito> {
    let sem = || match para {
        Lado::Nova => ErroVersao::SemNova,
        _ => ErroVersao::SemAntes,
    };
    let v = ler(amb)?;
    if v.lado() != Some(para) {
        return Err(sem());
    }
    let outra = v.outra.as_ref().ok_or_else(sem)?;
    let raiz = amb.caminho(&outra.pasta.to_string_lossy());
    if !raiz.join("etc").is_dir() {
        return Err(sem());
    }
    // No meio da busca a lista ainda vai mudar, e a versão preparada passaria na frente do pedido.
    let busca = amb.rodar(
        SYSTEMCTL,
        &[
            "show",
            "uupd.service",
            "uupd-manual.service",
            "-p",
            "ActiveState",
            "--value",
        ],
    );
    let rodando = |l: &str| matches!(l.trim(), "active" | "activating" | "reloading");
    if busca.is_ok_and(|s| s.lines().any(rodando)) {
        return Err(ErroVersao::Buscando);
    }
    let arquivo = |e: io::Error| ErroVersao::de_arquivo(&e);
    let mut contas = acertar(amb, &v).map_err(arquivo)?;
    if contas.em_dia == v.atual.id() {
        levar(amb, &raiz).map_err(arquivo)?;
        anotar_que_levou(amb, &mut contas, outra.id()).map_err(arquivo)?;
    }
    if para == Lado::Antes {
        segurar(amb, &v, outra, &raiz, agora).map_err(|e| {
            let _ = soltar(amb);
            ErroVersao::de_arquivo(&e)
        })?;
    }
    let desfazer = |erro: ErroVersao| {
        // Sem saber se o pedido vale, a busca segue segurada: ao ligar, a conferência acerta.
        if para == Lado::Antes && !matches!(erro, ErroVersao::SemConfirmar) {
            let _ = soltar(amb);
        }
        erro
    };
    pedir(amb, true).map_err(desfazer)?;
    match tirar_a_cara(amb, &raiz, quem) {
        Ok(mesa_aberta) => Ok(Feito {
            ja_estava: v.pedida,
            mesa_aberta,
        }),
        Err(erro) => {
            pedir(amb, false).map_err(|_| ErroVersao::SemConfirmar)?;
            Err(desfazer(erro))
        }
    }
}

/// Chama o bootc uma vez, só se a ordem ainda não é a que se quer, e confere que ela mudou.
fn pedir(amb: &Ambiente, quero: bool) -> R<()> {
    if ler(amb)?.pedida == quero {
        return Ok(());
    }
    let pediu = amb.rodar(BOOTC, &["rollback"]);
    // Quem diz se valeu é a ordem, e não o comando: ele ainda pode falhar depois de trocá-la.
    match ler(amb) {
        Ok(v) if v.pedida == quero => Ok(()),
        Ok(_) => Err(pediu.map_or_else(|e| ErroVersao::do_comando(&e), |_| ErroVersao::Recusado)),
        Err(_) => Err(ErroVersao::SemConfirmar),
    }
}

fn deixar(amb: &Ambiente, agora: i64) -> R<Feito> {
    let v = ler(amb)?;
    let ja_estava = !v.pedida;
    pedir(amb, false)?;
    let arquivo = |e: io::Error| ErroVersao::de_arquivo(&e);
    let mut contas = acertar(amb, &v).map_err(arquivo)?;
    contas.levou = None;
    gravar_contas(amb, &contas).map_err(arquivo)?;
    let soltou = contas.soltou_em == Some(v.atual.id());
    if (v.lado() == Some(Lado::Nova) || contas.falta) && !soltou {
        // Ficar na versão de antes é não querer a nova: sem segurar, a busca de domingo a traria de volta.
        segurar_aqui(amb, &v, agora).map_err(arquivo)?;
    } else {
        soltar(amb)?;
    }
    Ok(Feito {
        ja_estava,
        mesa_aberta: false,
    })
}

fn conferir(amb: &Ambiente, agora: i64) -> R<()> {
    let v = ler(amb)?;
    let arquivo = |e: io::Error| ErroVersao::de_arquivo(&e);
    let contas = acertar(amb, &v).map_err(arquivo)?;
    let segura = Segura::ler(&amb.caminho(SEGURA));
    // Pedida e ainda não atendida (alguém escolheu esta versão no menu de ligar): o pedido continua de pé.
    let espera = |s: &Segura| v.pedida && v.outra.as_ref().is_some_and(|o| o.nome() == s.antes);
    match &segura {
        Some(s) if s.vale_em(&v) => {
            let prazo = versao::tem_prazo(ler_papel(&amb.caminho(CAMINHO_PAPEL)));
            // A versão que a busca traria tomaria o lugar da outra, com a conta que só existe nela.
            if prazo && s.hora_de_lembrar(agora) && !contas.falta {
                return soltar(amb);
            }
            return segurar_busca(&amb.raiz).map_err(arquivo);
        }
        Some(s) if espera(s) => return Ok(()),
        _ => soltar(amb)?,
    }
    if contas.falta && contas.soltou_em != Some(v.atual.id()) {
        segurar_aqui(amb, &v, agora).map_err(arquivo)?;
    }
    Ok(())
}

// --- que versão está com as contas em dia ------------------------------------------------------------

fn partida(amb: &Ambiente) -> String {
    let texto = fs::read_to_string(amb.caminho(PARTIDA)).unwrap_or_default();
    texto.trim().to_string()
}

fn gravar_contas(amb: &Ambiente, contas: &Contas) -> io::Result<()> {
    let caminho = amb.caminho(CONTAS);
    if Contas::ler(&caminho).as_ref() == Some(contas) {
        return Ok(());
    }
    gravar(&caminho, &serde_json::to_vec(contas)?)
}

/// Põe a marca em dia com a versão que ligou. Na dúvida, a ligada não está em dia: aí nada se copia.
fn acertar(amb: &Ambiente, v: &Versoes) -> io::Result<Contas> {
    let aqui = v.atual.id();
    let antes = Contas::ler(&amb.caminho(CONTAS));
    let sem_marca = antes.is_none();
    let mut c = antes.unwrap_or_default();
    let (daqui, gente_daqui) = (resumo_das_contas(&amb.raiz), gente_e_senhas(&amb.raiz));
    c.resumos.retain(|id, _| v.guardadas.contains(id));
    if sem_marca {
        c.ligadas.clone_from(&v.guardadas);
    }
    c.soltou_em = c.soltou_em.filter(|s| *s == aqui);

    let outra = v.outra.as_ref().map(|o| {
        let raiz = amb.caminho(&o.pasta.to_string_lossy());
        (
            o,
            resumo_das_contas(&raiz),
            gente_e_senhas(&raiz),
            ha_conta_so_la(&amb.raiz, &raiz),
        )
    });
    let Some((o, de_la, gente_de_la, falta_la)) = outra else {
        // Não há outra: a daqui é a única que sobrou.
        c = ficar_em_dia(c, &v.atual);
        (c.levou, c.falta, c.mudou_la) = (None, false, false);
        return terminar(amb, v, c, daqui);
    };

    let passa_para_ca = if sem_marca {
        // O primeiro uso: a mais nova nasceu da outra. Se na outra há conta que aqui falta, não.
        v.lado() != Some(Lado::Nova) && !falta_la
    } else if c.em_dia == aqui {
        false
    } else if c.em_dia != o.id() {
        // A que estava em dia não existe mais. Uma terceira só existe se alguém a prendeu à mão: continua valendo.
        !v.guardadas.contains(&c.em_dia)
    } else {
        // Nasceu dela numa atualização, com as mesmas contas e senhas. Os grupos não contam: o Aurora pode pôr
        // a pessoa num grupo novo antes desta conferência. Ou recebeu as contas dela num pedido, e desde
        // então nada mudou lá: se a luz caiu antes de irem de novo, o resumo de lá é outro.
        let nasceu = !c.ligadas.contains(&aqui) && gente_daqui == gente_de_la;
        let recebeu = c
            .levou
            .as_ref()
            .is_some_and(|l| l.para == aqui && l.resumo == de_la);
        nasceu || recebeu
    };

    if passa_para_ca {
        c = ficar_em_dia(c, &v.atual);
        c.resumos.insert(o.id(), de_la);
        (c.levou, c.falta, c.mudou_la) = (None, false, false);
    } else if c.em_dia == aqui {
        // Sem resumo, ela nasceu desta e nunca ligou com a conferência.
        let conhecido = c.resumos.get(&o.id()).unwrap_or(&daqui);
        if *conhecido == de_la {
            c.levou = c
                .levou
                .filter(|l| v.pedida && l.para == o.id())
                .map(|l| Levou {
                    partida: partida(amb),
                    ..l
                });
            (c.falta, c.mudou_la) = (false, false);
        } else if c
            .levou
            .as_ref()
            .is_some_and(|l| l.para == o.id() && l.resumo == daqui)
        {
            // As daqui foram, nada mudou aqui, e lá mudou: quem está em dia é ela. Ligou por lá uma versão que
            // não tem este ajudante, ou em que a conferência falhou.
            c = ficar_em_dia(c, o);
            c.resumos.insert(aqui.clone(), daqui.clone());
            (c.levou, c.falta, c.mudou_la) = (None, falta_la, false);
        } else {
            // Mudou dos dois lados, ou lá por fora dos Ajustes. Valem as daqui, e a tela diz o que se perde.
            c.resumos.entry(o.id()).or_insert(daqui.clone());
            (c.levou, c.mudou_la) = (None, true);
            c.falta =
                !logins_so_de_la(&amb.raiz, &amb.caminho(&o.pasta.to_string_lossy())).is_empty();
        }
    } else {
        if sem_marca {
            c = ficar_em_dia(c, o);
        }
        (c.levou, c.mudou_la) = (None, false);
        c.falta = c.em_dia == o.id() && falta_la;
        c.resumos.entry(o.id()).or_insert(de_la);
    }
    terminar(amb, v, c, daqui)
}

fn ficar_em_dia(c: Contas, dona: &Guardada) -> Contas {
    Contas {
        em_dia: dona.id(),
        versao: dona.nome(),
        ..c
    }
}

fn terminar(amb: &Ambiente, v: &Versoes, mut c: Contas, daqui: String) -> io::Result<Contas> {
    let aqui = v.atual.id();
    c.ligadas.retain(|id| v.guardadas.contains(id));
    if !c.ligadas.contains(&aqui) {
        c.ligadas.push(aqui.clone());
    }
    // O primeiro que se soube dela. O que mudar depois aparece para a outra versão.
    c.resumos.entry(aqui).or_insert(daqui);
    gravar_contas(amb, &c)?;
    Ok(c)
}

/// Quem entra na máquina, com a senha de cada um. Só se compara na memória: nada daqui se grava nem se escreve.
fn gente_e_senhas(raiz: &Path) -> Vec<String> {
    let ler = |arquivo: &str| fs::read_to_string(raiz.join(arquivo)).unwrap_or_default();
    let (passwd, shadow) = (ler("etc/passwd"), ler("etc/shadow"));
    let mut linhas = Vec::new();
    for login in versao::contas_de_gente(&passwd) {
        for texto in [&passwd, &shadow] {
            linhas.extend(linha_de(texto, &login));
        }
    }
    linhas.sort();
    linhas
}

/// Quem entra na máquina, com a senha e os grupos de cada um, num número só (FNV-1a, 64 bits).
fn resumo_das_contas(raiz: &Path) -> String {
    let ler = |arquivo: &str| fs::read_to_string(raiz.join(arquivo)).unwrap_or_default();
    let (passwd, grupos) = (ler("etc/passwd"), ler("etc/group"));
    let mut linhas = gente_e_senhas(raiz);
    for login in versao::contas_de_gente(&passwd) {
        linhas.extend(grupos.lines().filter_map(|l| {
            let (grupo, gente) = (l.split(':').next()?, l.rsplit(':').next()?);
            gente
                .split(',')
                .any(|g| g == login)
                .then(|| format!("{login} {grupo}"))
        }));
    }
    linhas.sort();
    let n = linhas
        .join("\n")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{n:016x}")
}

fn linha_de(texto: &str, login: &str) -> Option<String> {
    let comeco = format!("{login}:");
    texto
        .lines()
        .find(|l| l.starts_with(&comeco))
        .map(str::to_string)
}

fn logins_so_de_la(aqui: &Path, la: &Path) -> Vec<String> {
    let gente = |raiz: &Path| {
        versao::contas_de_gente(&fs::read_to_string(raiz.join("etc/passwd")).unwrap_or_default())
    };
    let daqui = gente(aqui);
    gente(la)
        .into_iter()
        .filter(|l| !daqui.contains(l))
        .collect()
}

/// Existe do outro lado conta de gente que aqui não há, ou com outra senha?
fn ha_conta_so_la(aqui: &Path, la: &Path) -> bool {
    let ler =
        |raiz: &Path, arquivo: &str| fs::read_to_string(raiz.join(arquivo)).unwrap_or_default();
    let (senhas, de_la) = (ler(aqui, "etc/shadow"), ler(la, "etc/shadow"));
    !logins_so_de_la(aqui, la).is_empty()
        || versao::contas_de_gente(&ler(la, "etc/passwd"))
            .iter()
            .any(|login| linha_de(&senhas, login) != linha_de(&de_la, login))
}

/// A conta criada ou a senha trocada entre o pedido e o reinício ficaria para trás. Aqui não se pergunta nada
/// ao rpm-ostree, que com a máquina desligando já não responde: vale o que o pedido anotou.
fn ao_desligar(amb: &Ambiente) -> R<()> {
    let mut contas = Contas::ler(&amb.caminho(CONTAS)).unwrap_or_default();
    let Some(l) = contas.levou.clone().filter(|l| l.partida == partida(amb)) else {
        return Ok(());
    };
    let raiz = amb.caminho(&l.para);
    if !raiz.join("etc").is_dir() {
        return Ok(());
    }
    levar(amb, &raiz)
        .and_then(|()| anotar_que_levou(amb, &mut contas, l.para))
        .map_err(|e| ErroVersao::de_arquivo(&e))
}

/// As duas versões estão iguais: o que mudar em uma daqui em diante se vê pelo resumo.
fn anotar_que_levou(amb: &Ambiente, contas: &mut Contas, para: String) -> io::Result<()> {
    let resumo = resumo_das_contas(&amb.raiz);
    contas.resumos.insert(para.clone(), resumo.clone());
    contas.levou = Some(Levou {
        para,
        partida: partida(amb),
        resumo,
    });
    (contas.falta, contas.mudou_la) = (false, false);
    gravar_contas(amb, contas)
}

// --- a busca por versão nova ------------------------------------------------------------------------

fn gravar(caminho: &Path, conteudo: &[u8]) -> io::Result<()> {
    if let Some(pasta) = caminho.parent() {
        fs::create_dir_all(pasta)?;
    }
    novasce_core::gravar::de_uma_vez(caminho, conteudo, 0o644)
}

fn apagar(caminho: &Path) -> io::Result<()> {
    match fs::remove_file(caminho) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn tem(raiz: &Path, caminho: &str) -> bool {
    raiz.join(caminho.trim_start_matches('/')).exists()
}

/// Segura só a parte do sistema: os aplicativos seguem se atualizando. Vale nas duas versões, porque a busca
/// de domingo pode cair entre o pedido e o reinício.
fn segurar(
    amb: &Ambiente,
    v: &Versoes,
    antes: &Guardada,
    raiz: &Path,
    agora: i64,
) -> io::Result<()> {
    let registro = Segura {
        antes: antes.nome(),
        nova: v.atual.nome(),
        desde: agora,
    };
    gravar(&amb.caminho(SEGURA), &serde_json::to_vec(&registro)?)?;
    segurar_busca(&amb.raiz)?;
    segurar_busca(raiz)?;
    if !tem(raiz, SERVICO) {
        gravar(&raiz.join(PRAZO), PRAZO_TEXTO.as_bytes())?;
    }
    Ok(())
}

/// Segura a busca na versão ligada. Já segurada aqui, a conta dos dias continua.
fn segurar_aqui(amb: &Ambiente, v: &Versoes, agora: i64) -> io::Result<()> {
    let registro = Segura::ler(&amb.caminho(SEGURA))
        .filter(|s| s.vale_em(v))
        .unwrap_or_else(|| Segura {
            antes: v.atual.nome(),
            nova: v.outra.as_ref().map(Guardada::nome).unwrap_or_default(),
            desde: agora,
        });
    gravar(&amb.caminho(SEGURA), &serde_json::to_vec(&registro)?)?;
    segurar_busca(&amb.raiz)
}

/// Alguém mandou voltar a buscar. A marca das contas não muda: o que ligou por fora continua sem levar nada.
fn soltar_a_pedido(amb: &Ambiente) -> R<()> {
    let v = ler(amb)?;
    let arquivo = |e: io::Error| ErroVersao::de_arquivo(&e);
    let mut contas = acertar(amb, &v).map_err(arquivo)?;
    contas.soltou_em = Some(v.atual.id());
    gravar_contas(amb, &contas).map_err(arquivo)?;
    soltar(amb)
}

fn dentro<'a>(v: &'a mut Value, chave: &str) -> &'a mut Value {
    if !v.is_object() {
        *v = json!({});
    }
    &mut v[chave]
}

fn segurar_busca(raiz: &Path) -> io::Result<()> {
    let (config, guardada) = (raiz.join(UUPD), raiz.join(UUPD_ANTES));
    let havia = match fs::read(&config) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let base = if havia.is_empty() {
        fs::read(raiz.join(UUPD_DE_FABRICA)).unwrap_or_default()
    } else {
        havia.clone()
    };
    let mut nova: Value = serde_json::from_slice(&base).unwrap_or_default();
    let parada = dentro(dentro(dentro(&mut nova, "modules"), "system"), "disable");
    let ja_segurada = guardada.exists() && *parada == json!(true);
    *parada = json!(true);
    if !ja_segurada {
        gravar(&guardada, &havia)?;
    }
    // Mesmo já segurada: o prazo da versão que não tem esta tela conta da data deste arquivo.
    gravar(&config, &serde_json::to_vec_pretty(&nova)?)
}

fn soltar(amb: &Ambiente) -> R<()> {
    let (config, guardada) = (amb.caminho(UUPD), amb.caminho(UUPD_ANTES));
    (|| {
        if let Ok(havia) = fs::read(&guardada) {
            if havia.is_empty() {
                apagar(&config)?;
            } else {
                gravar(&config, &havia)?;
            }
            apagar(&guardada)?;
        }
        apagar(&amb.caminho(PRAZO))?;
        apagar(&amb.caminho(SEGURA))
    })()
    .map_err(|e| ErroVersao::de_arquivo(&e))
}

// --- o que é da pessoa e da máquina ------------------------------------------------------------------

fn levar(amb: &Ambiente, raiz: &Path) -> io::Result<()> {
    for caminho in ARQUIVOS.into_iter().chain([AGENTES_LIGADOS]) {
        levar_arquivo(amb, raiz, Path::new(caminho))?;
    }
    // O fundo da tela de entrar mora neste arquivo: sem a peça do outro lado, ela abriria preta.
    if tem(raiz, ENTRADA_PECA) {
        for caminho in [CONFIG_DO_LOGIN, ENTRADA_LIGADA] {
            levar_arquivo(amb, raiz, Path::new(caminho))?;
        }
    }
    for pasta in PASTAS {
        let mut nomes = BTreeSet::new();
        for lado in [amb.caminho(pasta), raiz.join(pasta.trim_start_matches('/'))] {
            match fs::read_dir(lado) {
                Ok(itens) => {
                    for item in itens {
                        let item = item?;
                        if !item.file_type()?.is_dir() {
                            nomes.insert(item.file_name());
                        }
                    }
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        for nome in nomes {
            levar_arquivo(amb, raiz, &Path::new(pasta).join(nome))?;
        }
    }
    Ok(())
}

/// Deixa o arquivo do outro lado igual ao daqui: conteúdo, dono, permissão e a marca do SELinux, sem a qual
/// o `shadow` não se lê e ninguém entra. O que não existe aqui sai de lá.
fn levar_arquivo(amb: &Ambiente, raiz: &Path, caminho: &Path) -> io::Result<()> {
    let relativo = caminho.strip_prefix("/").unwrap_or(caminho);
    let (de, para) = (amb.raiz.join(relativo), raiz.join(relativo));
    let dados = match fs::symlink_metadata(&de) {
        Ok(m) if m.is_dir() => return Ok(()),
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return apagar(&para),
        Err(e) => return Err(e),
    };
    if let Some(pasta) = para.parent() {
        fs::create_dir_all(pasta)?;
    }
    let novo = ao_lado(&para);
    apagar(&novo)?;
    let escrito = (|| {
        if dados.is_symlink() {
            symlink(fs::read_link(&de)?, &novo)?;
            return fs::rename(&novo, &para);
        }
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&novo)?;
        f.write_all(&fs::read(&de)?)?;
        chown(&novo, Some(dados.uid()), Some(dados.gid()))?;
        fs::set_permissions(&novo, dados.permissions())?;
        levar_marca(&de, &novo)?;
        por_no_lugar(&novo, &para)
    })();
    if escrito.is_err() {
        let _ = fs::remove_file(&novo);
    }
    escrito
}

#[cfg(target_os = "linux")]
fn levar_marca(de: &Path, para: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (de, para, nome) = (c(de)?, c(para)?, c"security.selinux");
    let mut marca = [0u8; 512];
    // SAFETY: os três textos terminam em zero, e o tamanho é o do próprio `marca`.
    let n = unsafe {
        libc::lgetxattr(
            de.as_ptr(),
            nome.as_ptr(),
            marca.as_mut_ptr().cast(),
            marca.len(),
        )
    };
    if n < 0 {
        let e = io::Error::last_os_error();
        // Sem SELinux, não há marca para levar.
        return match e.raw_os_error() {
            Some(libc::ENODATA | libc::ENOTSUP) => Ok(()),
            _ => Err(e),
        };
    }
    // SAFETY: idem, e `n` é o que a leitura acabou de preencher.
    let r = unsafe {
        libc::lsetxattr(
            para.as_ptr(),
            nome.as_ptr(),
            marca.as_ptr().cast(),
            n as usize,
            0,
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(target_os = "linux"))]
fn levar_marca(_: &Path, _: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn abrir_o_disco() -> io::Result<()> {
    Ok(())
}

/// O `/sysroot` fica só para leitura. Abre para escrita só para este processo, como o bootc e o ostree fazem.
#[cfg(target_os = "linux")]
pub fn abrir_o_disco() -> io::Result<()> {
    let (raiz, sysroot) = (c"/", c"/sysroot");
    let nada = std::ptr::null();
    let certo = |r: i32| match r {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    };
    // SAFETY: chamadas do sistema com textos fixos terminados em zero; só mudam as montagens deste processo.
    unsafe {
        certo(libc::unshare(libc::CLONE_NEWNS))?;
        certo(libc::mount(
            nada,
            raiz.as_ptr(),
            nada,
            libc::MS_REC | libc::MS_SLAVE,
            nada.cast(),
        ))?;
        certo(libc::mount(
            sysroot.as_ptr(),
            sysroot.as_ptr(),
            nada,
            libc::MS_REMOUNT | libc::MS_RELATIME,
            nada.cast(),
        ))
    }
}

// --- a cara nova -------------------------------------------------------------------------------------

struct Conta {
    login: String,
    uid: u32,
    casa: String,
}

/// As contas de gente que estão com a cara nova da imagem ligada.
fn com_a_cara(amb: &Ambiente) -> Vec<Conta> {
    let passwd = fs::read_to_string(amb.caminho("/etc/passwd")).unwrap_or_default();
    passwd
        .lines()
        .filter_map(|linha| {
            let c: Vec<&str> = linha.split(':').collect();
            let uid = c.get(2)?.parse().ok()?;
            let casa = c.get(5)?.to_string();
            (1000..=60_000).contains(&uid).then_some(Conta {
                login: c[0].to_string(),
                uid,
                casa,
            })
        })
        .filter(|c| {
            let casa = amb.caminho(&c.casa);
            casa.join(CARA_LIGADA).exists() && !casa.join(CARA_DA_CONTA).exists()
        })
        .collect()
}

/// Sem as peças do outro lado, a mesa abriria quebrada. Na conta fechada, o `novasce-cara desligar` só devolve
/// os arquivos dela, rodando como ela. A de quem pediu está aberta: devolve `true`, e a tela a desliga.
fn tirar_a_cara(amb: &Ambiente, raiz: &Path, quem: Option<u32>) -> R<bool> {
    if !tem(raiz, ENTRADA_PECA) && amb.caminho(ENTRADA_LIGADA).exists() {
        amb.rodar(CARA, &["entrada", "desligar"])
            .map_err(|_| ErroVersao::Cara("da tela de entrar".into()))?;
    }
    if tem(raiz, CARA) {
        return Ok(false);
    }
    let mut aberta = false;
    for conta in com_a_cara(amb) {
        if Some(conta.uid) == quem {
            aberta = true;
            continue;
        }
        let casa = format!("HOME={}", conta.casa);
        amb.rodar(
            RUNUSER,
            &[
                "-u",
                &conta.login,
                "--",
                "/usr/bin/env",
                "-i",
                &casa,
                "PATH=/usr/bin",
                "LANG=C.UTF-8",
                CARA,
                "desligar",
            ],
        )
        .map_err(|_| ErroVersao::Cara(conta.login.clone()))?;
    }
    Ok(aberta)
}

/// Quem chamou, pelo pkexec ou pelo sudo.
pub fn quem_pediu() -> Option<u32> {
    ["PKEXEC_UID", "SUDO_UID"]
        .iter()
        .find_map(|v| std::env::var(v).ok()?.parse().ok())
}

pub fn agora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::acoes::Executor;
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;

    const ANTES: &str = "2026.11.21.1";
    const NOVA: &str = "2026.11.28.1";
    const PREPARADA: &str = "2026.12.5.1";
    const AGORA: i64 = 1_800_000_000;

    /// A máquina de mentira: a lista de versões muda como o bootc a muda, inclusive desfazendo a volta
    /// quando ela é pedida de novo.
    struct Maquina {
        pasta: tempfile::TempDir,
        lista: RefCell<Vec<&'static str>>,
        ligada: Cell<&'static str>,
        pedidos: RefCell<Vec<String>>,
        /// O começo do comando que falha, e com que frase.
        falha: RefCell<Option<(&'static str, &'static str)>>,
        busca: Cell<&'static str>,
        partidas: Cell<u32>,
        surdo: Cell<bool>,
        /// Troca a ordem e falha depois.
        tropeca: Cell<bool>,
    }

    impl Executor for Maquina {
        fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper> {
            let pedido = format!("{programa} {}", args.join(" "));
            self.pedidos.borrow_mut().push(pedido.clone());
            let nao = |detalhe: &str| ErroHelper::Comando {
                programa: programa.into(),
                detalhe: detalhe.into(),
            };
            if let Some((comeco, frase)) = *self.falha.borrow() {
                if pedido.starts_with(comeco) {
                    return Err(nao(frase));
                }
            }
            match programa {
                RPM_OSTREE => Ok(self.status()),
                BOOTC if !self.surdo.get() => {
                    let mut lista = self.lista.borrow_mut();
                    lista.retain(|v| *v != PREPARADA);
                    if lista.len() < 2 {
                        return Err(nao("error: Rolling back: No rollback available"));
                    }
                    lista.swap(0, 1);
                    match self.tropeca.get() {
                        true => Err(nao("error: Creating /run/reboot-required")),
                        false => Ok(String::new()),
                    }
                }
                SYSTEMCTL if args[0] == "show" => Ok(format!("inactive\n\n{}\n", self.busca.get())),
                _ => Ok(String::new()),
            }
        }

        fn rodar_com_entrada(&self, p: &str, a: &[&str], _: &str) -> Result<String, ErroHelper> {
            self.rodar(p, a)
        }
    }

    impl Maquina {
        fn com(lista: &[&'static str]) -> Maquina {
            let m = Maquina {
                pasta: tempfile::tempdir().unwrap(),
                lista: RefCell::new(lista.to_vec()),
                ligada: Cell::new(NOVA),
                pedidos: RefCell::default(),
                falha: RefCell::new(None),
                busca: Cell::new("inactive"),
                partidas: Cell::new(0),
                surdo: Cell::new(false),
                tropeca: Cell::new(false),
            };
            for v in [ANTES, NOVA] {
                let etc = m.da(v).join("etc");
                fs::create_dir_all(&etc).unwrap();
                m.por(&etc.join("passwd"), "root:x:0:0:root:/root:/bin/bash\n");
                m.por(&m.da(v).join(SERVICO), "x");
                m.por(&m.da(v).join("usr/bin/novasce-cara"), "x");
                m.por(&m.da(v).join(ENTRADA_PECA).join("main.qml"), "x");
            }
            m
        }

        /// A pasta da versão: a ligada é a raiz, as outras moram no `/sysroot`.
        fn da(&self, v: &str) -> PathBuf {
            if v == self.ligada.get() {
                self.pasta.path().to_path_buf()
            } else {
                self.guardada(v)
            }
        }
        fn guardada(&self, v: &str) -> PathBuf {
            self.pasta
                .path()
                .join(format!("sysroot/ostree/deploy/default/deploy/{v}.0"))
        }
        fn por(&self, caminho: &Path, texto: &str) {
            fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            fs::write(caminho, texto).unwrap();
        }
        fn le(&self, v: &str, caminho: &str) -> Option<String> {
            fs::read_to_string(self.da(v).join(caminho)).ok()
        }
        fn status(&self) -> String {
            let itens: Vec<Value> = self.lista.borrow().iter().map(|v| {
                json!({"osname": "default", "checksum": v, "serial": 0, "version": v,
                       "booted": *v == self.ligada.get(), "staged": *v == PREPARADA, "timestamp": 1})
            }).collect();
            json!({ "deployments": itens }).to_string()
        }
        /// Liga na primeira da lista.
        fn reiniciar(&self) {
            let primeira = self.lista.borrow()[0];
            self.ligar(primeira);
        }
        /// O `/etc` de cada versão troca de lugar; o resto do disco é um só.
        fn ligar(&self, entra: &'static str) {
            self.fazer(Acao::Desligar).unwrap();
            self.ligar_sem_desligar(entra);
        }
        /// Faltou luz: nada roda antes.
        fn ligar_sem_desligar(&self, entra: &'static str) {
            let sai = self.ligada.get();
            self.partidas.set(self.partidas.get() + 1);
            let partida = self.partidas.get().to_string();
            self.por(&self.pasta.path().join(&PARTIDA[1..]), &partida);
            if sai != entra {
                for p in ["etc", "usr"] {
                    fs::create_dir_all(self.guardada(sai)).unwrap();
                    let _ = fs::remove_dir_all(self.guardada(sai).join(p));
                    fs::rename(self.pasta.path().join(p), self.guardada(sai).join(p)).unwrap();
                    fs::rename(self.guardada(entra).join(p), self.pasta.path().join(p)).unwrap();
                }
                self.ligada.set(entra);
            }
        }
        fn fazer(&self, acao: Acao) -> R<Feito> {
            self.fazer_em(acao, AGORA)
        }
        fn fazer_em(&self, acao: Acao, agora: i64) -> R<Feito> {
            let amb = Ambiente {
                raiz: self.pasta.path().to_path_buf(),
                executor: self,
            };
            fazer(&amb, acao, Some(1000), agora)
        }
        fn voltas(&self) -> usize {
            let p = self.pedidos.borrow();
            p.iter().filter(|p| p.starts_with(BOOTC)).count()
        }
        fn segura(&self) -> Option<Segura> {
            Segura::ler(&self.pasta.path().join(SEGURA.trim_start_matches('/')))
        }
        fn parada(&self, v: &str) -> bool {
            self.le(v, UUPD).is_some_and(|t| {
                serde_json::from_str::<Value>(&t).unwrap()["modules"]["system"]["disable"] == true
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Jeito {
        Tela,
        Terminal,
        Menu,
    }
    const JEITOS: [Jeito; 3] = [Jeito::Tela, Jeito::Terminal, Jeito::Menu];

    /// Liga na outra versão e confere, como a máquina faz.
    fn passar(m: &Maquina, jeito: Jeito) {
        let para = if m.ligada.get() == NOVA { ANTES } else { NOVA };
        match jeito {
            Jeito::Tela => {
                let acao = if para == ANTES {
                    Acao::Voltar
                } else {
                    Acao::Ir
                };
                m.fazer(acao).unwrap();
                m.reiniciar();
            }
            Jeito::Terminal => {
                if m.lista.borrow()[0] != para {
                    m.rodar(BOOTC, &["rollback"]).unwrap();
                }
                m.reiniciar();
            }
            Jeito::Menu => m.ligar(para),
        }
        assert_eq!(m.ligada.get(), para);
        m.fazer(Acao::Conferir).unwrap();
    }

    fn conta(m: &Maquina, login: &str, uid: u32, senha: &str) {
        let etc = m.da(m.ligada.get()).join("etc");
        let mais = |arquivo: &str, linha: String| {
            let p = etc.join(arquivo);
            let havia = fs::read_to_string(&p).unwrap_or_default();
            let fica: String = havia
                .lines()
                .filter(|l| !l.starts_with(&format!("{login}:")))
                .map(|l| format!("{l}\n"))
                .collect();
            fs::write(p, fica + &linha).unwrap();
        };
        mais(
            "passwd",
            format!("{login}:x:{uid}:{uid}::/home/{login}:/bin/bash\n"),
        );
        mais("shadow", format!("{login}:{senha}:20000::::::\n"));
    }

    /// A conta criada e a senha trocada na nova não somem em nenhuma ida e volta, pela tela ou por fora.
    #[test]
    fn nenhuma_ida_e_volta_apaga_conta_nem_traz_senha_velha() {
        for volta in JEITOS {
            for ida in JEITOS {
                let caso = format!("volta {volta:?}, ida {ida:?}");
                let m = Maquina::com(&[NOVA, ANTES]);
                for v in [ANTES, NOVA] {
                    fs::write(m.da(v).join("etc/shadow"), "bia:velha:1::::::\n").unwrap();
                }
                m.fazer(Acao::Conferir).unwrap();
                conta(&m, "bia", 1000, "trocada");
                conta(&m, "ana", 1001, "dela");
                passar(&m, volta);
                // Na volta pela tela, a de antes está em dia: o que mudar nela também não se perde.
                if volta == Jeito::Tela {
                    assert!(
                        m.le(ANTES, "etc/shadow").unwrap().contains("ana:dela"),
                        "{caso}"
                    );
                    conta(&m, "cris", 1002, "dela");
                }
                passar(&m, ida);
                let (em_dia, outra) = match (volta, ida) {
                    (Jeito::Tela, Jeito::Terminal | Jeito::Menu) => (ANTES, NOVA),
                    _ => (NOVA, ANTES),
                };
                // Daqui em diante, mais um toque na tela: também não apaga.
                if m.ligada.get() != em_dia {
                    passar(&m, Jeito::Tela);
                }
                let (passwd, shadow) = (
                    m.le(em_dia, "etc/passwd").unwrap(),
                    m.le(em_dia, "etc/shadow").unwrap(),
                );
                assert!(
                    passwd.contains("ana:") && shadow.contains("bia:trocada"),
                    "{caso}"
                );
                assert_eq!(passwd.contains("cris:"), volta == Jeito::Tela, "{caso}");
                // E a que está em dia volta a levar tudo para a outra.
                passar(&m, Jeito::Tela);
                assert_eq!(m.le(outra, "etc/passwd").unwrap(), passwd, "{caso}");
            }
        }
    }

    fn contas(m: &Maquina) -> Contas {
        Contas::ler(&m.pasta.path().join(CONTAS.trim_start_matches('/'))).unwrap()
    }
    const DIA: i64 = 86_400;

    #[test]
    fn sem_marca_nenhuma_so_leva_se_nao_apagar_conta() {
        // Acabou de atualizar: a mais nova nasceu da outra, e leva.
        let m = Maquina::com(&[NOVA, ANTES]);
        conta(&m, "ana", 1000, "dela");
        m.fazer(Acao::Voltar).unwrap();
        assert!(m.le(ANTES, "etc/passwd").unwrap().contains("ana:"));
        // A outra tem uma conta que aqui não há: não vai nada por cima dela.
        let m = Maquina::com(&[NOVA, ANTES]);
        let la = m.da(ANTES).join("etc/passwd");
        m.por(&la, "cris:x:1000:1000::/home/cris:/bin/bash\n");
        m.fazer(Acao::Voltar).unwrap();
        assert!(m.le(ANTES, "etc/passwd").unwrap().contains("cris:"));
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(!contas(&m).falta && contas(&m).versao == ANTES);
        // Na de antes, a nova pode ter mais do que aqui.
        let m = Maquina::com(&[ANTES, NOVA]);
        m.ligar(ANTES);
        m.fazer(Acao::Conferir).unwrap();
        assert_eq!(contas(&m).versao, NOVA);
        conta(&m, "ana", 1000, "dela");
        m.fazer(Acao::Ir).unwrap();
        assert!(!m.le(NOVA, "etc/passwd").unwrap().contains("ana:"));
    }

    #[test]
    fn a_marca_segue_a_atualizacao_e_vale_depois_de_voltar_a_buscar() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        conta(&m, "ana", 1000, "dela");
        passar(&m, Jeito::Terminal);
        m.fazer(Acao::Soltar).unwrap();
        assert_eq!((contas(&m).versao.as_str(), contas(&m).falta), (NOVA, true));
        // Ligar de novo aqui não segura o que alguém soltou.
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(!m.parada(ANTES));
        m.fazer(Acao::Ir).unwrap();
        assert!(m.le(NOVA, "etc/passwd").unwrap().contains("ana:"));
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();

        // Uma versão que nasce desta traz as contas desta.
        const OUTRA: &str = "2026.12.12.1";
        for p in ["etc", "usr"] {
            let de = m.pasta.path().join(p);
            let para = m.guardada(OUTRA).join(p);
            fs::create_dir_all(para.parent().unwrap()).unwrap();
            let copiou = std::process::Command::new("cp")
                .arg("-r")
                .args([de, para])
                .status();
            assert!(copiou.unwrap().success());
        }
        *m.lista.borrow_mut() = vec![OUTRA, NOVA];
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert_eq!(
            (contas(&m).versao.as_str(), contas(&m).falta),
            (OUTRA, false)
        );
    }

    #[test]
    fn ligada_por_fora_com_conta_faltando_segura_a_busca_que_apagaria_a_outra() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        conta(&m, "ana", 1000, "dela");
        passar(&m, Jeito::Menu);
        assert!(m.parada(ANTES) && contas(&m).falta);
        // De volta à nova, nada segurado.
        passar(&m, Jeito::Menu);
        assert!(!m.parada(NOVA) && m.segura().is_none());
        // Com as contas iguais dos dois lados não há o que proteger.
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        passar(&m, Jeito::Menu);
        assert!(!m.parada(ANTES) && !contas(&m).falta);
    }

    #[test]
    fn depois_do_menu_de_ligar_deixar_como_esta_segura_a_busca() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        passar(&m, Jeito::Menu);
        m.fazer(Acao::Deixar).unwrap();
        assert_eq!(*m.lista.borrow(), [ANTES, NOVA]);
        assert!(m.parada(ANTES));
        assert_eq!(m.segura().unwrap().antes, ANTES);
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(m.parada(ANTES));
        // Quem mandou voltar a buscar e desistiu de ir não ganha a busca segurada de novo.
        m.fazer(Acao::Soltar).unwrap();
        m.fazer(Acao::Ir).unwrap();
        m.fazer(Acao::Deixar).unwrap();
        assert!(!m.parada(ANTES));
    }

    #[test]
    fn o_que_muda_entre_o_pedido_e_o_reinicio_vai_junto() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        conta(&m, "ana", 1000, "velha");
        m.fazer(Acao::Voltar).unwrap();
        conta(&m, "ana", 1000, "trocada");
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(m.le(ANTES, "etc/shadow").unwrap().contains("ana:trocada"));
        assert_eq!(contas(&m).versao, ANTES);
    }

    #[test]
    fn quem_desiste_da_troca_nao_leva_mais_nada_ao_desligar() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        m.fazer(Acao::Voltar).unwrap();
        m.fazer(Acao::Deixar).unwrap();
        conta(&m, "ana", 1000, "dela");
        m.fazer(Acao::Desligar).unwrap();
        assert!(!m.le(ANTES, "etc/passwd").unwrap().contains("ana:"));
    }

    #[test]
    fn se_a_luz_cai_antes_de_levar_de_novo_a_nova_continua_em_dia() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        m.fazer(Acao::Voltar).unwrap();
        conta(&m, "ana", 1000, "dela");
        m.ligar_sem_desligar(ANTES);
        m.fazer(Acao::Conferir).unwrap();
        assert_eq!((contas(&m).versao.as_str(), contas(&m).falta), (NOVA, true));
        passar(&m, Jeito::Tela);
        assert!(m.le(NOVA, "etc/passwd").unwrap().contains("ana:"));
    }

    #[test]
    fn onde_ninguem_ve_o_lembrete_a_busca_se_solta_em_14_dias() {
        for (papel, solta) in [("sede", true), ("autonoma", true), ("notebook", false)] {
            let m = Maquina::com(&[NOVA, ANTES]);
            m.por(&m.da(NOVA).join("etc/novasce/papel"), papel);
            passar(&m, Jeito::Tela);
            m.fazer_em(Acao::Conferir, AGORA + 14 * DIA - 1).unwrap();
            assert!(m.parada(ANTES), "{papel}");
            m.fazer_em(Acao::Conferir, AGORA + 14 * DIA).unwrap();
            assert_eq!(m.parada(ANTES), !solta, "{papel}");
            assert_eq!(m.segura().is_none(), solta, "{papel}");
        }
        // Com conta que só existe na nova, soltar a busca a apagaria.
        let m = Maquina::com(&[NOVA, ANTES]);
        for v in [NOVA, ANTES] {
            m.por(&m.da(v).join("etc/novasce/papel"), "sede");
        }
        m.fazer(Acao::Conferir).unwrap();
        conta(&m, "ana", 1000, "dela");
        passar(&m, Jeito::Terminal);
        m.fazer_em(Acao::Conferir, AGORA + 30 * DIA).unwrap();
        assert!(m.parada(ANTES));
    }

    /// A primeira volta de toda máquina: a de antes não tem este ajudante, e ninguém anota o que muda nela.
    #[test]
    fn o_que_mudou_na_versao_que_nao_confere_nao_se_perde() {
        for por_menu in [true, false] {
            let m = Maquina::com(&[NOVA, ANTES]);
            m.fazer(Acao::Conferir).unwrap();
            conta(&m, "bia", 1000, "velha");
            m.fazer(Acao::Voltar).unwrap();
            m.reiniciar();
            // Aqui a conferência não roda.
            conta(&m, "bia", 1000, "trocada");
            conta(&m, "ana", 1001, "dela");
            if !por_menu {
                m.rodar(BOOTC, &["rollback"]).unwrap();
            }
            m.ligar_sem_desligar(NOVA);
            m.fazer(Acao::Conferir).unwrap();
            assert_eq!(
                (contas(&m).versao.as_str(), contas(&m).falta),
                (ANTES, true)
            );
            assert!(
                m.parada(NOVA),
                "a busca levaria embora a única versão com a ana"
            );
            m.fazer(Acao::Desligar).unwrap();
            m.fazer(Acao::Voltar).unwrap();
            m.reiniciar();
            assert!(m.le(ANTES, "etc/shadow").unwrap().contains("bia:trocada"));
            assert!(m.le(ANTES, "etc/passwd").unwrap().contains("ana:"));
        }
    }

    #[test]
    fn senha_trocada_na_que_ligou_por_fora_so_se_perde_com_aviso() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        conta(&m, "bia", 1000, "a");
        passar(&m, Jeito::Tela);
        passar(&m, Jeito::Tela);
        assert!(!contas(&m).mudou_la);
        passar(&m, Jeito::Terminal);
        conta(&m, "bia", 1000, "b");
        // Ligar duas vezes nela não esconde a mudança.
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        passar(&m, Jeito::Terminal);
        assert!(contas(&m).mudou_la && contas(&m).versao == NOVA);
        // Só a senha: a tela avisa, e a busca não para por isso.
        assert!(!contas(&m).falta && !m.parada(NOVA));
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(contas(&m).mudou_la);
        // Quem viu o aviso e deu o segundo toque escolheu as daqui.
        passar(&m, Jeito::Tela);
        assert!(m.le(ANTES, "etc/shadow").unwrap().contains("bia:a"));
        assert!(!contas(&m).mudou_la);
    }

    #[test]
    fn conta_criada_na_que_ligou_por_fora_segura_a_busca_da_que_esta_em_dia() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        passar(&m, Jeito::Terminal);
        conta(&m, "cris", 1000, "dela");
        passar(&m, Jeito::Terminal);
        assert!(contas(&m).falta && m.parada(NOVA));
        m.fazer(Acao::Soltar).unwrap();
        m.fazer(Acao::Conferir).unwrap();
        assert!(!m.parada(NOVA));
    }

    /// A versão nova cuja conferência falhou, e a volta por fora.
    #[test]
    fn versao_nascida_que_nunca_conferiu_nao_se_perde() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.por(&m.pasta.path().join("x"), "");
        // A máquina usava a de antes, e a nova nasceu dela.
        for p in ["etc", "usr"] {
            fs::create_dir_all(m.guardada(NOVA)).unwrap();
            fs::rename(m.pasta.path().join(p), m.guardada(NOVA).join(p)).unwrap();
            fs::rename(m.guardada(ANTES).join(p), m.pasta.path().join(p)).unwrap();
        }
        m.ligada.set(ANTES);
        *m.lista.borrow_mut() = vec![ANTES];
        m.fazer(Acao::Conferir).unwrap();
        *m.lista.borrow_mut() = vec![NOVA, ANTES];
        m.reiniciar();
        conta(&m, "ana", 1000, "dela");
        m.rodar(BOOTC, &["rollback"]).unwrap();
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(contas(&m).falta && m.parada(ANTES));
    }

    /// A máquina usa a de antes, e a nova chega por uma atualização comum, com as mesmas contas.
    fn acabou_de_atualizar() -> Maquina {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.ligar(ANTES);
        for v in [ANTES, NOVA] {
            let etc = m.da(v).join("etc");
            fs::write(etc.join("passwd"), "ana:x:1000:1000::/home/ana:/bin/bash\n").unwrap();
            fs::write(etc.join("shadow"), "ana:dela:20000::::::\n").unwrap();
            fs::write(etc.join("group"), "wheel:x:10:ana\nplugdev:x:46:\n").unwrap();
        }
        *m.lista.borrow_mut() = vec![ANTES];
        m.fazer(Acao::Conferir).unwrap();
        *m.lista.borrow_mut() = vec![NOVA, ANTES];
        m
    }

    /// O sistema põe a pessoa num grupo ao ligar a versão nova, antes da conferência. Ninguém voltou de versão:
    /// a nova fica em dia, e trocar a senha nela não segura a busca.
    #[test]
    fn grupo_mudado_pela_atualizacao_nao_segura_a_busca() {
        let m = acabou_de_atualizar();
        m.reiniciar();
        fs::write(
            m.da(NOVA).join("etc/group"),
            "wheel:x:10:ana\nplugdev:x:46:ana\n",
        )
        .unwrap();
        m.fazer(Acao::Conferir).unwrap();
        assert_eq!(contas(&m).versao, NOVA);
        conta(&m, "ana", 1000, "outra");
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert!(!contas(&m).falta && !contas(&m).mudou_la);
        assert!(!m.parada(NOVA));
    }

    /// Com outra senha, a que ligou agora não toma o lugar da que estava em dia.
    #[test]
    fn versao_que_nasce_com_outra_senha_nao_fica_em_dia() {
        let m = acabou_de_atualizar();
        conta(&m, "ana", 1000, "trocada");
        m.reiniciar();
        m.fazer(Acao::Conferir).unwrap();
        assert_eq!(contas(&m).versao, ANTES);
    }

    /// As contas vieram pela tela, a conferência falhou ao ligar, e a pessoa já mudou algo: continua em dia.
    #[test]
    fn a_conferencia_que_atrasa_nao_tira_a_versao_do_dia() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Conferir).unwrap();
        conta(&m, "bia", 1000, "a");
        m.fazer(Acao::Voltar).unwrap();
        m.reiniciar();
        conta(&m, "bia", 1000, "b");
        m.fazer(Acao::Conferir).unwrap();
        assert_eq!(
            (contas(&m).versao.as_str(), contas(&m).falta),
            (ANTES, false)
        );
        passar(&m, Jeito::Tela);
        assert!(m.le(NOVA, "etc/shadow").unwrap().contains("bia:b"));
    }

    #[test]
    fn so_com_a_versao_em_uso_recusa_e_nada_muda() {
        let m = Maquina::com(&[NOVA]);
        let erro = m.fazer(Acao::Voltar).unwrap_err();
        assert!(matches!(erro, ErroVersao::SemAntes), "{erro}");
        assert_eq!((m.voltas(), m.segura()), (0, None));
        assert!(!m.parada(NOVA));
    }

    #[test]
    fn volta_uma_vez_segura_a_busca_e_pedir_de_novo_nao_desfaz() {
        let m = Maquina::com(&[NOVA, ANTES]);
        assert_eq!(m.fazer(Acao::Voltar).unwrap(), Feito::default());
        assert_eq!(*m.lista.borrow(), [ANTES, NOVA]);
        assert!(m.fazer(Acao::Voltar).unwrap().ja_estava);
        assert_eq!((m.voltas(), *m.lista.borrow() == [ANTES, NOVA]), (1, true));
        // A busca de domingo que caísse antes do reinício passaria na frente do pedido.
        assert!(m.parada(NOVA) && m.parada(ANTES));
        assert_eq!(
            m.segura().unwrap(),
            Segura {
                antes: ANTES.into(),
                nova: NOVA.into(),
                desde: AGORA
            }
        );
    }

    #[test]
    fn volta_ja_pedida_pelo_terminal_ganha_o_que_falta_sem_desfazer() {
        let m = Maquina::com(&[ANTES, NOVA]);
        assert!(m.fazer(Acao::Voltar).unwrap().ja_estava);
        assert_eq!((m.voltas(), m.parada(ANTES)), (0, true));
    }

    #[test]
    fn com_uma_nova_preparada_ela_sai_e_a_maquina_vai_para_a_de_antes() {
        let m = Maquina::com(&[PREPARADA, NOVA, ANTES]);
        m.fazer(Acao::Voltar).unwrap();
        assert_eq!(*m.lista.borrow(), [ANTES, NOVA]);
        assert_eq!(m.segura().unwrap().antes, ANTES);
    }

    #[test]
    fn deixar_como_esta_desfaz_so_o_que_foi_pedido() {
        let m = Maquina::com(&[NOVA, ANTES]);
        assert!(m.fazer(Acao::Deixar).unwrap().ja_estava);
        assert_eq!(m.voltas(), 0);
        m.fazer(Acao::Voltar).unwrap();
        assert!(!m.fazer(Acao::Deixar).unwrap().ja_estava);
        assert!(m.fazer(Acao::Deixar).unwrap().ja_estava);
        assert_eq!(*m.lista.borrow(), [NOVA, ANTES]);
        assert_eq!((m.segura(), m.parada(NOVA)), (None, false));
    }

    #[test]
    fn ir_e_voltar_duas_vezes_com_a_busca_segurada_so_na_de_antes() {
        let m = Maquina::com(&[NOVA, ANTES]);
        for _ in 0..2 {
            m.fazer(Acao::Voltar).unwrap();
            m.reiniciar();
            m.fazer(Acao::Conferir).unwrap();
            assert_eq!(m.ligada.get(), ANTES);
            assert!(m.parada(ANTES) && m.segura().is_some());
            assert!(matches!(m.fazer(Acao::Voltar), Err(ErroVersao::SemAntes)));

            m.fazer(Acao::Ir).unwrap();
            // O pedido ainda não entrou: a de antes segue sem buscar.
            assert!(m.parada(ANTES) && m.segura().is_some());
            m.reiniciar();
            m.fazer(Acao::Conferir).unwrap();
            assert_eq!(m.ligada.get(), NOVA);
            assert_eq!((m.parada(NOVA), m.segura()), (false, None));
            assert!(matches!(m.fazer(Acao::Ir), Err(ErroVersao::SemNova)));
        }
        assert_eq!(m.voltas(), 4);
    }

    #[test]
    fn desistir_de_ir_para_a_nova_mantem_a_busca_segurada() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Voltar).unwrap();
        m.reiniciar();
        m.fazer(Acao::Ir).unwrap();
        m.fazer(Acao::Deixar).unwrap();
        assert_eq!(*m.lista.borrow(), [ANTES, NOVA]);
        assert!(m.parada(ANTES) && m.segura().is_some());
    }

    #[test]
    fn outra_versao_instalada_a_mao_solta_a_busca_que_veio_no_etc() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Voltar).unwrap();
        m.reiniciar();
        // O ostree leva o /etc da de antes para a versão seguinte, com a busca parada dentro.
        *m.lista.borrow_mut() = vec!["2026.12.12.1", ANTES];
        m.ligada.set("2026.12.12.1");
        assert!(m.parada("2026.12.12.1"));
        m.fazer(Acao::Conferir).unwrap();
        assert!(!m.parada("2026.12.12.1"));
        assert_eq!(m.segura(), None);
        assert!(!m.pasta.path().join(UUPD_ANTES).exists());
    }

    #[test]
    fn a_configuracao_da_busca_volta_como_era() {
        let m = Maquina::com(&[NOVA, ANTES]);
        let minha = r#"{"checks":{"hardware":{"enable":false}}}"#;
        m.por(&m.da(NOVA).join(UUPD), minha);
        m.por(
            &m.da(ANTES).join(UUPD_DE_FABRICA),
            r#"{"modules":{"brew":{"disable":true}}}"#,
        );
        m.fazer(Acao::Voltar).unwrap();
        let daqui: Value = serde_json::from_str(&m.le(NOVA, UUPD).unwrap()).unwrap();
        assert_eq!(daqui["checks"]["hardware"]["enable"], false);
        let de_la: Value = serde_json::from_str(&m.le(ANTES, UUPD).unwrap()).unwrap();
        assert_eq!(de_la["modules"]["brew"]["disable"], true);
        m.fazer(Acao::Deixar).unwrap();
        assert_eq!(m.le(NOVA, UUPD).unwrap(), minha);
    }

    #[test]
    fn contas_rede_e_papel_vao_junto_e_a_config_de_cada_versao_fica() {
        let m = Maquina::com(&[NOVA, ANTES]);
        let (aqui, la) = (m.da(NOVA), m.da(ANTES));
        m.por(
            &aqui.join("etc/passwd"),
            "ana:x:1000:1000::/home/ana:/bin/bash\n",
        );
        m.por(&aqui.join("etc/shadow"), "ana:nova\n");
        fs::set_permissions(aqui.join("etc/shadow"), fs::Permissions::from_mode(0o400)).unwrap();
        m.por(&la.join("etc/shadow"), "ana:velha\n");
        m.por(&aqui.join("etc/novasce/papel"), "autonoma\n");
        m.por(&aqui.join("etc/novasce/conta-da-maquina.json"), "oficina");
        m.por(&la.join("etc/novasce/sem-coletor"), "");
        m.por(&aqui.join("etc/novasce/config.toml"), "chave_nova = 1\n");
        m.por(
            &aqui.join("etc/NetworkManager/system-connections/casa.nmconnection"),
            "a",
        );
        m.por(
            &la.join("etc/NetworkManager/system-connections/velha.nmconnection"),
            "b",
        );
        m.por(
            &la.join("etc/plasmalogin.conf.d/50-novasce-sede.conf"),
            "[Autologin]\nUser=sede\n",
        );
        fs::create_dir(la.join("etc/NetworkManager/system-connections/pasta")).unwrap();
        m.por(&la.join("etc/outro.conf"), "da versão de antes\n");
        m.fazer(Acao::Voltar).unwrap();

        assert!(m.le(ANTES, "etc/passwd").unwrap().starts_with("ana:"));
        assert_eq!(m.le(ANTES, "etc/shadow").unwrap(), "ana:nova\n");
        let modo = fs::metadata(la.join("etc/shadow"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(modo & 0o777, 0o400);
        assert_eq!(m.le(ANTES, "etc/novasce/papel").unwrap(), "autonoma\n");
        let nome = m.le(ANTES, "etc/novasce/conta-da-maquina.json");
        assert_eq!(nome.as_deref(), Some("oficina"));
        assert_eq!(m.le(ANTES, "etc/novasce/sem-coletor"), None);
        let rede = la.join("etc/NetworkManager/system-connections");
        assert!(rede.join("casa.nmconnection").exists());
        // Rede esquecida e entrada automática desligada não voltam sozinhas.
        assert!(!rede.join("velha.nmconnection").exists());
        assert!(!la
            .join("etc/plasmalogin.conf.d/50-novasce-sede.conf")
            .exists());
        assert!(!la.join("etc/novasce/config.toml").exists());
        assert!(la.join("etc/outro.conf").exists());
        // E nada daqui saiu.
        assert_eq!(m.le(NOVA, "etc/shadow").unwrap(), "ana:nova\n");
        let sobrou = |p: &Path| {
            let mut itens = fs::read_dir(p).unwrap().map(|i| i.unwrap().file_name());
            itens.any(|n| n.to_string_lossy().ends_with(".novo"))
        };
        assert!(!sobrou(&la.join("etc")) && !sobrou(&rede));
    }

    fn com_a_cara_ligada(m: &Maquina) {
        m.por(
            &m.da(NOVA).join("etc/passwd"),
            "root:x:0:0::/root:/bin/bash\nana:x:1000:1000::/home/ana:/bin/bash\nbia:x:1001:1001::/home/bia:/bin/bash\ncris:x:1002:1002::/home/cris:/bin/bash\n",
        );
        for casa in ["ana", "bia"] {
            m.por(
                &m.pasta.path().join("home").join(casa).join(CARA_LIGADA),
                "{}",
            );
        }
        m.por(
            &m.da(NOVA).join("etc/novasce/entrada-cara-nova"),
            "ligada\n",
        );
    }

    fn caras(m: &Maquina) -> Vec<String> {
        let p = m.pedidos.borrow();
        p.iter()
            .filter(|p| p.contains("novasce-cara"))
            .cloned()
            .collect()
    }

    #[test]
    fn sem_a_cara_nova_do_outro_lado_ela_desliga_em_cada_conta_como_a_propria_conta() {
        let m = Maquina::com(&[NOVA, ANTES]);
        com_a_cara_ligada(&m);
        fs::remove_file(m.da(ANTES).join("usr/bin/novasce-cara")).unwrap();
        fs::remove_dir_all(m.da(ANTES).join(ENTRADA_PECA)).unwrap();
        m.por(
            &m.da(NOVA).join("etc/plasmalogin.conf"),
            "com.novasce.entrada\n",
        );
        // Ana pediu, e está com a mesa aberta: quem desliga a dela é a própria sessão.
        assert!(m.fazer(Acao::Voltar).unwrap().mesa_aberta);
        assert_eq!(
            caras(&m),
            [
                "/usr/bin/novasce-cara entrada desligar",
                "/usr/bin/runuser -u bia -- /usr/bin/env -i HOME=/home/bia PATH=/usr/bin LANG=C.UTF-8 /usr/bin/novasce-cara desligar"
            ]
        );
        assert_eq!(m.le(ANTES, "etc/plasmalogin.conf"), None);
        assert_eq!(m.le(ANTES, "etc/novasce/entrada-cara-nova"), None);
    }

    #[test]
    fn com_a_cara_nova_dos_dois_lados_ela_fica() {
        let m = Maquina::com(&[NOVA, ANTES]);
        com_a_cara_ligada(&m);
        assert!(!m.fazer(Acao::Voltar).unwrap().mesa_aberta);
        assert!(caras(&m).is_empty());
        assert!(m.le(ANTES, "etc/novasce/entrada-cara-nova").is_some());
    }

    #[test]
    fn cara_nova_que_nao_desliga_desfaz_a_volta() {
        let m = Maquina::com(&[NOVA, ANTES]);
        com_a_cara_ligada(&m);
        fs::remove_file(m.da(ANTES).join("usr/bin/novasce-cara")).unwrap();
        *m.falha.borrow_mut() = Some((RUNUSER, "não"));
        let erro = m.fazer(Acao::Voltar).unwrap_err();
        assert!(erro.to_string().contains("conta bia"), "{erro}");
        assert_eq!(*m.lista.borrow(), [NOVA, ANTES]);
        assert_eq!((m.segura(), m.parada(NOVA)), (None, false));
    }

    #[test]
    fn falha_no_meio_diz_o_que_houve_e_a_maquina_continua_como_estava() {
        for (frase, espera) in [
            (
                "error: No space left on device (os error 28)",
                "Faltou espaço",
            ),
            ("error: No rollback available", "não está mais guardada"),
            ("error: outra coisa", "não aceitou o pedido"),
        ] {
            let m = Maquina::com(&[NOVA, ANTES]);
            *m.falha.borrow_mut() = Some((BOOTC, frase));
            let erro = m.fazer(Acao::Voltar).unwrap_err().to_string();
            assert!(erro.contains(espera), "{erro}");
            assert_eq!(*m.lista.borrow(), [NOVA, ANTES]);
            assert_eq!((m.segura(), m.parada(NOVA)), (None, false));
        }
        // O bootc disse que sim e a ordem não mudou: não se promete nada.
        let m = Maquina::com(&[NOVA, ANTES]);
        m.surdo.set(true);
        assert!(matches!(m.fazer(Acao::Voltar), Err(ErroVersao::Recusado)));
        assert_eq!(m.segura(), None);
        // O comando falhou depois de trocar a ordem: o pedido vale, e dizer que não seria mentira.
        let m = Maquina::com(&[NOVA, ANTES]);
        m.tropeca.set(true);
        m.fazer(Acao::Voltar).unwrap();
        assert!(m.segura().is_some());
        // A pasta da versão de antes sumiu do disco.
        let m = Maquina::com(&[NOVA, ANTES]);
        fs::remove_dir_all(m.da(ANTES)).unwrap();
        assert!(matches!(m.fazer(Acao::Voltar), Err(ErroVersao::SemAntes)));
        assert_eq!(m.voltas(), 0);
    }

    #[test]
    fn no_meio_da_busca_espera() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.busca.set("activating");
        assert!(matches!(m.fazer(Acao::Voltar), Err(ErroVersao::Buscando)));
        assert_eq!((m.voltas(), m.segura()), (0, None));
    }

    #[test]
    fn versao_sem_esta_tela_ganha_o_prazo_e_a_que_tem_nao() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Voltar).unwrap();
        assert_eq!(m.le(ANTES, PRAZO), None);
        let m = Maquina::com(&[NOVA, ANTES]);
        fs::remove_file(m.da(ANTES).join(SERVICO)).unwrap();
        m.fazer(Acao::Voltar).unwrap();
        assert!(m.le(ANTES, PRAZO).unwrap().contains("-mtime +13 -delete"));
        assert_eq!(m.le(NOVA, PRAZO), None);
    }

    #[test]
    fn soltar_devolve_a_busca_sem_trocar_de_versao() {
        let m = Maquina::com(&[NOVA, ANTES]);
        m.fazer(Acao::Voltar).unwrap();
        m.reiniciar();
        m.fazer(Acao::Soltar).unwrap();
        assert_eq!((m.parada(ANTES), m.segura()), (false, None));
        assert_eq!((m.ligada.get(), m.voltas()), (ANTES, 1));
    }

    #[test]
    fn as_frases_nao_tem_travessao_nem_ponto_do_meio() {
        for e in [
            ErroVersao::SemAntes,
            ErroVersao::SemNova,
            ErroVersao::Buscando,
            ErroVersao::SemResposta,
            ErroVersao::SemEspaco,
            ErroVersao::Recusado,
            ErroVersao::SemConfirmar,
            ErroVersao::Cara("ana".into()),
        ] {
            let t = e.to_string();
            assert!(!t.contains(['\u{2014}', '\u{00b7}']), "{t}");
        }
    }
}
