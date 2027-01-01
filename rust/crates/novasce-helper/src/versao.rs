//! Voltar à versão de antes, e dela para a nova. Quem decide é este ajudante: a tela só pede, sem dizer
//! para qual versão. Ler `docs/voltar-versao.md`.
//!
//! O `bootc rollback` troca a ordem das versões, e pedido de novo desfaz a troca. Por isso todo pedido lê a
//! ordem antes, e só chama o bootc quando falta.
use crate::acoes::{
    Ambiente, ErroHelper, CAMINHO_CONTA_NASCENDO, CAMINHO_PREPARADO, DESTINO_SONO,
    DESTINO_SYSUSERS, DESTINO_TMPFILES, SYSTEMCTL,
};
use crate::troca::{CONFIG_DO_LOGIN, DESTINO_SEM_TRANCA, PASTA_DO_LOGIN};
use novasce_core::conta_da_maquina::CAMINHO_DA_CONTA;
use novasce_core::gravar::{ao_lado, por_no_lugar};
use novasce_core::sistema::{CAMINHO_PAPEL, SEM_COLETOR};
use novasce_core::versao::{self, Guardada, Lado, Segura, Versoes, SEGURA, SERVICO};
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
    /// Ao ligar: mantém a busca segurada só na versão para onde se voltou.
    Conferir,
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
        Acao::Deixar => deixar(amb),
        Acao::Soltar => soltar(amb).map(|()| Feito::default()),
        Acao::Conferir => conferir(amb).map(|()| Feito::default()),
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
    levar(amb, &raiz).map_err(|e| ErroVersao::de_arquivo(&e))?;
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

fn deixar(amb: &Ambiente) -> R<Feito> {
    let v = ler(amb)?;
    let ja_estava = !v.pedida;
    pedir(amb, false)?;
    // Na versão de antes, desistir de ir para a nova mantém a busca segurada.
    if v.lado() != Some(Lado::Nova) {
        soltar(amb)?;
    }
    Ok(Feito {
        ja_estava,
        mesa_aberta: false,
    })
}

fn conferir(amb: &Ambiente) -> R<()> {
    let v = ler(amb)?;
    let Some(s) = Segura::ler(&amb.caminho(SEGURA)) else {
        return soltar(amb);
    };
    // Pedida e ainda não atendida (alguém escolheu esta versão no menu de ligar): o pedido continua de pé.
    let espera = v.pedida && v.outra.as_ref().is_some_and(|o| o.nome() == s.antes);
    if s.vale_em(&v) {
        segurar_busca(&amb.raiz).map_err(|e| ErroVersao::de_arquivo(&e))
    } else if espera {
        Ok(())
    } else {
        soltar(amb)
    }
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
        /// O `/etc` de cada versão troca de lugar; o resto do disco é um só.
        fn reiniciar(&self) {
            let (sai, entra) = (self.ligada.get(), self.lista.borrow()[0]);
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
            let amb = Ambiente {
                raiz: self.pasta.path().to_path_buf(),
                executor: self,
            };
            fazer(&amb, acao, Some(1000), AGORA)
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
