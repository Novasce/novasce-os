//! O que o ajudante faz como root. Todo caminho passa pela `raiz` e todo comando
//! pelo `Executor`. Os comandos recebem caminhos do sistema; os arquivos são
//! gravados em `raiz` (em produção, `/`).
use crate::troca;
use novasce_core::contrato::Papel;
use novasce_core::gravar;
use novasce_core::sistema::{ler_papel, CAMINHO_PAPEL};
use novasce_core::token::CAMINHO_DA_MAQUINA;
use std::fs;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const USERADD: &str = "/usr/sbin/useradd";
pub const USERMOD: &str = "/usr/sbin/usermod";
pub const USERDEL: &str = "/usr/sbin/userdel";
pub const PASSWD: &str = "/usr/bin/passwd";
pub const CHPASSWD: &str = "/usr/sbin/chpasswd";
pub const GETENT: &str = "/usr/bin/getent";
pub const CHOWN: &str = "/usr/bin/chown";
pub const RSVG: &str = "/usr/bin/rsvg-convert";
pub const SYSUSERS: &str = "/usr/bin/systemd-sysusers";
pub const TMPFILES: &str = "/usr/bin/systemd-tmpfiles";
pub const SYSTEMCTL: &str = "/usr/bin/systemctl";
pub const HOSTNAMECTL: &str = "/usr/bin/hostnamectl";
pub const KWRITECONFIG: &str = "/usr/bin/kwriteconfig6";

pub const LOGIN_SEDE: &str = "sede";
/// A tela de login do Plasma não tem lista de contas escondidas (como o HideUsers do SDDM): ela
/// só deixa de fora quem tem o shell nologin ou false, ou o UID fora do login.defs
/// (UserModel::populate no plasma-login-manager). A entrada automática não olha o shell no
/// Fedora (sem pam_shells no plasmalogin-autologin), e o Plasma sobe pelo /bin/sh.
pub const SHELL_DA_SEDE: &str = "/usr/sbin/nologin";
pub const SENHA_MINIMA: usize = 8;
pub const CAMINHO_PREPARADO: &str = "/etc/novasce/preparado";
/// O login da conta que está nascendo. Se faltar luz antes do fim, é por aqui que se sabe que ela é
/// nossa e que ninguém a usou. Fica em /etc/novasce para o Preparar também ler (/var/lib/novasce é só
/// do root).
pub const CAMINHO_CONTA_NASCENDO: &str = "/etc/novasce/conta-nascendo";
const SHADOW: &str = "/etc/shadow";
pub const CAMINHO_MACHINE_ID: &str = "/etc/machine-id";
pub const NOME_DA_SEDE: &str = "novasce-sede";

pub const FONTE_SYSUSERS: &str = "/usr/share/novasce/sede/novasce-agentes.sysusers";
pub const DESTINO_SYSUSERS: &str = "/etc/sysusers.d/novasce-agentes.conf";
pub const FONTE_TMPFILES: &str = "/usr/share/novasce/sede/novasce-agentes.tmpfiles";
pub const DESTINO_TMPFILES: &str = "/etc/tmpfiles.d/novasce-agentes.conf";
pub const FONTE_SONO: &str = "/usr/share/novasce/sede/50-novasce-sede-sem-suspender.conf";
pub const DESTINO_SONO: &str = "/etc/systemd/sleep.conf.d/50-novasce-sede.conf";
pub const FONTE_AUTOLOGIN: &str = "/usr/share/novasce/sede/50-novasce-sede-autologin.conf";
pub const DESTINO_AUTOLOGIN: &str = "/etc/plasmalogin.conf.d/50-novasce-sede.conf";
pub const FONTE_TRAVA_DA_TELA: &str = "/usr/share/novasce/sede/kscreenlockerrc";
pub const FONTE_ENERGIA: &str = "/usr/share/novasce/sede/powerdevilrc";
pub const FONTE_CARTEIRA: &str = "/usr/share/novasce/sede/kwalletrc";
pub const FONTE_SESSAO_VAZIA: &str = "/usr/share/novasce/sede/ksmserverrc";
pub const FONTE_FLAGS_DO_CHROME: &str = "/usr/share/novasce/sede/chrome-flags.conf";
pub const FONTE_SEM_TERMINAL: &str = "/usr/share/novasce/sede/org.kde.konsole.desktop";
pub const FONTE_VOLTAR: &str = "/usr/share/novasce/sede/novasce-voltar-a-sede.desktop";
/// /usr/local/share/applications entra no menu de toda conta (XDG_DATA_DIRS) e é gravável
/// numa máquina bootc (/usr/local aponta para /var/usrlocal). Só a sede ganha o arquivo.
pub const DESTINO_VOLTAR: &str = "/usr/local/share/applications/novasce-voltar-a-sede.desktop";
pub const FONTE_VOLTAR_NA_SEDE: &str =
    "/usr/share/novasce/sede/novasce-voltar-a-sede-na-sede.desktop";

const LOGINS_RESERVADOS: [&str; 4] = ["root", "sede", "agentes", "admin"];

#[derive(Debug, thiserror::Error)]
pub enum ErroHelper {
    #[error("O nome precisa ter de 1 a 80 letras, sem dois-pontos nem vírgula.")]
    NomeInvalido,
    #[error("A senha precisa ter pelo menos 8 caracteres, numa linha só.")]
    SenhaInvalida,
    #[error("O sistema não aceitou a senha da conta {0}. A conta não foi criada; tente de novo.")]
    SenhaRecusada(String),
    #[error("Não deu para montar o nome de usuário a partir do e-mail {0}.")]
    EmailInvalido(String),
    #[error("Já existe a conta {0} nesta máquina.")]
    ContaExiste(String),
    #[error("Esta máquina não está no papel sede.")]
    NaoESede,
    #[error("Esta máquina ainda não tem papel. Abra o Preparar esta máquina e escolha um.")]
    SemPapel,
    #[error("{0}")]
    PapelDesconhecido(String),
    #[error("Por aqui a máquina só vira autonoma ou volta ao papel de antes, com --voltar. Para escolher sede ou notebook, abra o Preparar esta máquina.")]
    TrocaSoParaAutonoma,
    #[error("Esta máquina não veio de outro papel, então não há para onde voltar. Para mudar, abra o Preparar esta máquina.")]
    SemVolta,
    #[error("Só a máquina que trabalha sozinha tem conta própria. O papel desta é outro.")]
    NaoTrabalhaSozinha,
    #[error("Este acesso não sai por aqui.")]
    NaoSaiPorAqui,
    #[error("O programa do {0} não está nesta máquina, e é ele que encerra o acesso. Nada mudou. Instale de novo e tente outra vez.")]
    FaltaPrograma(&'static str),
    #[error("O {0} não confirmou a saída. O acesso pode continuar aqui. Tente de novo.")]
    NaoSaiu(&'static str),
    #[error("O comando {programa} falhou: {detalhe}")]
    Comando { programa: String, detalhe: String },
    #[error("Não deu para gravar {caminho}: {fonte}")]
    Arquivo {
        caminho: String,
        fonte: std::io::Error,
    },
}

pub trait Executor {
    fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper>;
    /// Como `rodar`, com `entrada` na entrada padrão. É por onde a senha passa: nunca na linha
    /// de comando (qualquer conta lê /proc/<pid>/cmdline) nem em log.
    fn rodar_com_entrada(
        &self,
        programa: &str,
        args: &[&str],
        entrada: &str,
    ) -> Result<String, ErroHelper>;
}

/// Executa de verdade, sem shell no meio.
pub struct ExecutorReal;

impl Executor for ExecutorReal {
    fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper> {
        let saida =
            Command::new(programa)
                .args(args)
                .output()
                .map_err(|e| ErroHelper::Comando {
                    programa: programa.to_string(),
                    detalhe: e.to_string(),
                })?;
        resultado(programa, saida)
    }

    fn rodar_com_entrada(
        &self,
        programa: &str,
        args: &[&str],
        entrada: &str,
    ) -> Result<String, ErroHelper> {
        let erro = |e: std::io::Error| ErroHelper::Comando {
            programa: programa.to_string(),
            detalhe: e.to_string(),
        };
        let mut filho = Command::new(programa)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(erro)?;
        if let Some(mut stdin) = filho.stdin.take() {
            stdin.write_all(entrada.as_bytes()).map_err(erro)?;
        }
        resultado(programa, filho.wait_with_output().map_err(erro)?)
    }
}

pub(crate) fn resultado(programa: &str, saida: std::process::Output) -> Result<String, ErroHelper> {
    if saida.status.success() {
        Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
    } else {
        // Há quem diga o motivo na saída comum (o `claude auth status`).
        let partes = [&saida.stderr, &saida.stdout];
        let textos = partes.map(|p| String::from_utf8_lossy(p).trim().to_string());
        Err(ErroHelper::Comando {
            programa: programa.to_string(),
            detalhe: textos
                .into_iter()
                .find(|t| !t.is_empty())
                .unwrap_or_default(),
        })
    }
}

pub struct Ambiente<'a> {
    pub raiz: PathBuf,
    pub executor: &'a dyn Executor,
}

impl Ambiente<'_> {
    pub fn caminho(&self, absoluto: &str) -> PathBuf {
        self.raiz.join(absoluto.trim_start_matches('/'))
    }

    pub(crate) fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper> {
        self.executor.rodar(programa, args)
    }

    fn existe_usuario(&self, login: &str) -> bool {
        self.rodar(GETENT, &["passwd", login]).is_ok()
    }

    fn casa_de(&self, login: &str) -> Result<String, ErroHelper> {
        let linha = self.rodar(GETENT, &["passwd", login])?;
        linha
            .trim()
            .split(':')
            .nth(5)
            .filter(|casa| casa.starts_with('/'))
            .map(str::to_string)
            .ok_or_else(|| ErroHelper::Comando {
                programa: GETENT.to_string(),
                detalhe: format!("sem pasta pessoal para {login}"),
            })
    }

    pub(crate) fn gravar(
        &self,
        destino: &str,
        conteudo: &[u8],
        modo: u32,
    ) -> Result<(), ErroHelper> {
        let caminho = self.caminho(destino);
        let erro = |fonte| ErroHelper::Arquivo {
            caminho: destino.to_string(),
            fonte,
        };
        if let Some(pasta) = caminho.parent() {
            fs::create_dir_all(pasta).map_err(erro)?;
        }
        gravar::de_uma_vez(&caminho, conteudo, modo).map_err(erro)
    }

    pub fn copiar(&self, origem: &str, destino: &str, modo: u32) -> Result<(), ErroHelper> {
        let conteudo = fs::read(self.caminho(origem)).map_err(|fonte| ErroHelper::Arquivo {
            caminho: origem.to_string(),
            fonte,
        })?;
        self.gravar(destino, &conteudo, modo)
    }

    pub(crate) fn remover(&self, destino: &str) -> Result<(), ErroHelper> {
        match fs::remove_file(self.caminho(destino)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(fonte) => Err(ErroHelper::Arquivo {
                caminho: destino.to_string(),
                fonte,
            }),
        }
    }
}

/// O nome da máquina sai do papel, não do assistente do Aurora (que gravou "eduardo" na
/// sede em 26/10). O registro no Tenancy lê esse nome. Fora da sede, que é uma só, ele leva o
/// começo do machine-id, para duas máquinas nunca terem o mesmo nome.
pub fn nome_para(papel: Papel, machine_id: &str) -> String {
    if papel == Papel::Sede {
        return NOME_DA_SEDE.to_string();
    }
    let sufixo: String = machine_id
        .trim()
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(4)
        .collect::<String>()
        .to_ascii_lowercase();
    if sufixo.len() == 4 {
        format!("novasce-{}-{sufixo}", papel.como_texto())
    } else {
        format!("novasce-{}", papel.como_texto())
    }
}

/// Grava o papel e o nome da máquina. Na sede, cria o usuário `agentes` e tira a suspensão.
/// No notebook, tira o que era só da sede (reinstalar um notebook que voltou). Na máquina que
/// trabalha sozinha, liga os agentes, tira o sono e a tranca e nenhuma conta entra sozinha.
/// É o caminho do Preparar; a máquina já em uso troca pelo `trocar-papel`, que sabe voltar.
///
/// Quem voltou e escolheu outro papel perde o registro do papel errado, que sai antes de o papel mudar:
/// uma queda no meio não deixa os dois desencontrados. A máquina já pronta fica com o dela até o novo
/// ser aprovado.
pub fn definir_papel(amb: &Ambiente, papel: Papel) -> Result<(), ErroHelper> {
    let trocou = ler_papel(&amb.caminho(CAMINHO_PAPEL)).is_some_and(|antes| antes != papel);
    if trocou && !amb.caminho(CAMINHO_PREPARADO).exists() {
        amb.remover(CAMINHO_DA_MAQUINA)?;
    }
    amb.gravar(
        CAMINHO_PAPEL,
        format!("{}\n", papel.como_texto()).as_bytes(),
        0o644,
    )?;
    let machine_id = fs::read_to_string(amb.caminho(CAMINHO_MACHINE_ID)).unwrap_or_default();
    amb.rodar(HOSTNAMECTL, &["hostname", &nome_para(papel, &machine_id)])?;
    match papel {
        Papel::Sede => {
            amb.copiar(FONTE_SYSUSERS, DESTINO_SYSUSERS, 0o644)?;
            amb.copiar(FONTE_TMPFILES, DESTINO_TMPFILES, 0o644)?;
            amb.copiar(FONTE_SONO, DESTINO_SONO, 0o644)?;
            criar_usuario_dos_agentes(amb)?;
        }
        Papel::Autonoma => {
            troca::aplicar_autonoma(amb)?;
            criar_usuario_dos_agentes(amb)?;
        }
        Papel::Notebook => {
            for destino in [
                DESTINO_SYSUSERS,
                DESTINO_TMPFILES,
                DESTINO_SONO,
                DESTINO_AUTOLOGIN,
                DESTINO_VOLTAR,
            ] {
                amb.remover(destino)?;
            }
        }
    }
    if papel != Papel::Autonoma {
        troca::devolver_a_tranca(amb)?;
    }
    // Papel escolhido no Preparar é um começo novo: não há mais para onde voltar.
    amb.remover(troca::GUARDADO)
}

pub(crate) fn criar_usuario_dos_agentes(amb: &Ambiente) -> Result<(), ErroHelper> {
    amb.rodar(SYSUSERS, &[DESTINO_SYSUSERS])?;
    amb.rodar(TMPFILES, &["--create", DESTINO_TMPFILES])?;
    Ok(())
}

pub fn validar_nome(nome: &str) -> Result<(), ErroHelper> {
    let nome = nome.trim();
    let invalido = nome.is_empty()
        || nome.chars().count() > 80
        || nome.chars().any(|c| c == ':' || c == ',' || c.is_control());
    if invalido {
        Err(ErroHelper::NomeInvalido)
    } else {
        Ok(())
    }
}

/// "luan.silva@novasce.com" vira "luan-silva".
pub fn login_para(email: &str) -> Result<String, ErroHelper> {
    let invalido = || ErroHelper::EmailInvalido(email.to_string());
    let (local, _) = email.trim().split_once('@').ok_or_else(invalido)?;
    let mut login = String::new();
    for letra in local.chars().flat_map(char::to_lowercase).map(sem_acento) {
        if letra.is_ascii_lowercase() || letra.is_ascii_digit() {
            login.push(letra);
        } else if matches!(letra, '.' | '_' | '-') && !login.is_empty() && !login.ends_with('-') {
            login.push('-');
        }
    }
    login.truncate(32);
    while login.ends_with('-') {
        login.pop();
    }
    let comeca_com_letra = login.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    if comeca_com_letra && !LOGINS_RESERVADOS.contains(&login.as_str()) {
        Ok(login)
    } else {
        Err(invalido())
    }
}

fn sem_acento(letra: char) -> char {
    match letra {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        outra => outra,
    }
}

/// A senha da pessoa: pelo menos 8 caracteres, numa linha só (o chpasswd lê uma conta por linha).
pub fn validar_senha(senha: &str) -> Result<(), ErroHelper> {
    let invalida = senha.chars().count() < SENHA_MINIMA
        || senha.chars().count() > 256
        || senha.chars().any(char::is_control);
    if invalida {
        Err(ErroHelper::SenhaInvalida)
    } else {
        Ok(())
    }
}

/// A senha chega ao ajudante pela entrada padrão, numa linha, e nunca é ecoada.
pub fn ler_senha(entrada: &mut impl BufRead) -> Result<String, ErroHelper> {
    let mut linha = String::new();
    entrada
        .read_line(&mut linha)
        .map_err(|_| ErroHelper::SenhaInvalida)?;
    let senha = linha.strip_suffix('\n').unwrap_or(&linha);
    let senha = senha.strip_suffix('\r').unwrap_or(senha);
    validar_senha(senha)?;
    Ok(senha.to_string())
}

/// Confere tudo antes de qualquer efeito: nome, senha, login e se a conta já existe.
pub fn conferir_conta_nova(
    amb: &Ambiente,
    nome: &str,
    email: &str,
    senha: &str,
) -> Result<String, ErroHelper> {
    validar_nome(nome)?;
    validar_senha(senha)?;
    let login = login_para(email)?;
    if amb.existe_usuario(&login) && !parou_no_meio(amb, &login) {
        return Err(ErroHelper::ContaExiste(login));
    }
    Ok(login)
}

fn conta_nascendo(amb: &Ambiente) -> Option<String> {
    let texto = fs::read_to_string(amb.caminho(CAMINHO_CONTA_NASCENDO)).ok()?;
    Some(texto.trim().to_string()).filter(|login| !login.is_empty())
}

fn parou_no_meio(amb: &Ambiente, login: &str) -> bool {
    conta_nascendo(amb).as_deref() == Some(login)
}

/// Tira a conta que uma queda deixou sem senha. Só a que o ajudante começou e ninguém pôde usar.
fn desfazer_conta_pela_metade(amb: &Ambiente) -> Result<(), ErroHelper> {
    match conta_nascendo(amb) {
        Some(login) if amb.existe_usuario(&login) && nunca_teve_senha(amb, &login) => {
            amb.rodar(USERDEL, &["-r", &login]).map(|_| ())
        }
        _ => Ok(()),
    }
}

/// A conta nunca teve senha (o campo que o `useradd` deixa)? Então ninguém entrou nela, e a pasta dela
/// não tem nada de ninguém.
fn nunca_teve_senha(amb: &Ambiente, login: &str) -> bool {
    fs::read_to_string(amb.caminho(SHADOW)).is_ok_and(|texto| {
        texto.lines().any(|linha| {
            let mut campos = linha.split(':');
            campos.next() == Some(login) && matches!(campos.next(), Some("!" | "!!"))
        })
    })
}

/// Conta pessoal: sem `wheel` (sem sudo) e já com a senha que a pessoa digitou no Preparar
/// (decisão de 27/10). A senha vazia vencida (passwd -d e chage -d 0) não entrava: o
/// plasmalogin-helper falhava no chauthtok sem mostrar a troca.
/// Repetir depois de uma queda no meio termina a mesma conta. A que ficou sem senha pode ter a pasta pela
/// metade e nasce de novo; a que já tem senha só recebe a que foi digitada agora, e nada dela se apaga.
pub fn criar_conta_pessoal(
    amb: &Ambiente,
    nome: &str,
    email: &str,
    senha: &str,
) -> Result<String, ErroHelper> {
    let login = conferir_conta_nova(amb, nome, email, senha)?;
    let nome = nome.trim();
    desfazer_conta_pela_metade(amb)?;
    let existe = amb.existe_usuario(&login);
    if !existe {
        amb.gravar(CAMINHO_CONTA_NASCENDO, login.as_bytes(), 0o644)?;
        amb.rodar(USERADD, &["-m", "-c", nome, "-s", "/bin/bash", &login])?;
    }
    // O erro do chpasswd não volta para a tela: só o aviso, e a conta sai para tentar de novo.
    if amb
        .executor
        .rodar_com_entrada(CHPASSWD, &[], &format!("{login}:{senha}\n"))
        .is_err()
    {
        if !existe {
            let _ = amb.rodar(USERDEL, &["-r", &login]);
        }
        return Err(ErroHelper::SenhaRecusada(login));
    }
    gravar_avatar(amb, &login, nome)?;
    amb.remover(CAMINHO_CONTA_NASCENDO)?;
    Ok(login)
}

/// Avatar com a inicial no círculo teal claro, como o login do canvas (prancha 2).
pub fn svg_do_avatar(nome: &str) -> String {
    let inicial: String = nome
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_string());
    let inicial = inicial
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 96 96\">\
<circle cx=\"48\" cy=\"48\" r=\"48\" fill=\"#E8F2F2\"/>\
<text x=\"48\" y=\"60\" text-anchor=\"middle\" font-family=\"Inter, sans-serif\" font-weight=\"600\" font-size=\"34\" fill=\"#00666C\">{inicial}</text></svg>"
    )
}

fn gravar_avatar(amb: &Ambiente, login: &str, nome: &str) -> Result<(), ErroHelper> {
    let svg = format!("/var/lib/AccountsService/icons/{login}.svg");
    let png = format!("/var/lib/AccountsService/icons/{login}");
    amb.gravar(&svg, svg_do_avatar(nome).as_bytes(), 0o644)?;
    amb.rodar(RSVG, &["-w", "256", "-h", "256", "-o", &png, &svg])?;
    amb.remover(&svg)?;
    let usuario = format!("[User]\nIcon={png}\n");
    amb.gravar(
        &format!("/var/lib/AccountsService/users/{login}"),
        usuario.as_bytes(),
        0o600,
    )?;
    // Se o accounts-daemon não estiver rodando, o avatar aparece no próximo boot.
    let _ = amb.rodar(SYSTEMCTL, &["try-restart", "accounts-daemon.service"]);
    Ok(())
}

/// Conta Sede: entra sozinha ao ligar, sem senha, sem sudo, tela que não tranca,
/// sem suspender, sem a carteira do KDE, sem terminal, fora da lista da tela de login e
/// sempre com a sessão vazia. As contas pessoais ganham o "Voltar à Sede" no menu.
/// Rodar de novo não recria a conta, e leva a Sede que já existe ao estado de agora.
pub fn preparar_sede(amb: &Ambiente) -> Result<(), ErroHelper> {
    if ler_papel(&amb.caminho(CAMINHO_PAPEL)) != Some(Papel::Sede) {
        return Err(ErroHelper::NaoESede);
    }
    if amb.existe_usuario(LOGIN_SEDE) {
        amb.rodar(USERMOD, &["-s", SHELL_DA_SEDE, LOGIN_SEDE])?;
    } else {
        amb.rodar(
            USERADD,
            &["-m", "-c", "Sede", "-s", SHELL_DA_SEDE, LOGIN_SEDE],
        )?;
    }
    amb.rodar(PASSWD, &["-d", LOGIN_SEDE])?;
    amb.copiar(FONTE_AUTOLOGIN, DESTINO_AUTOLOGIN, 0o644)?;
    amb.copiar(FONTE_VOLTAR, DESTINO_VOLTAR, 0o644)?;
    let casa = amb.casa_de(LOGIN_SEDE)?;
    let config = format!("{casa}/.config");
    let local = format!("{casa}/.local");
    let var = format!("{casa}/.var");
    amb.copiar(
        FONTE_TRAVA_DA_TELA,
        &format!("{config}/kscreenlockerrc"),
        0o644,
    )?;
    amb.copiar(FONTE_ENERGIA, &format!("{config}/powerdevilrc"), 0o644)?;
    amb.copiar(FONTE_CARTEIRA, &format!("{config}/kwalletrc"), 0o644)?;
    amb.copiar(FONTE_SESSAO_VAZIA, &format!("{config}/ksmserverrc"), 0o644)?;
    // Vale para todo Chrome da conta Sede, não só para o da Sala.
    amb.copiar(
        FONTE_FLAGS_DO_CHROME,
        &format!("{var}/app/com.google.Chrome/config/chrome-flags.conf"),
        0o644,
    )?;
    // Sem terminal na conta da TV: o Konsole some, e o KDE recusa o Executar comando
    // e o terminal do Dolphin. O kdeglobals é da conta, então só esta chave muda.
    amb.copiar(
        FONTE_SEM_TERMINAL,
        &format!("{local}/share/applications/org.kde.konsole.desktop"),
        0o644,
    )?;
    // Na própria Sede, o "Voltar à Sede" some do menu (mesmo nome, Hidden=true).
    amb.copiar(
        FONTE_VOLTAR_NA_SEDE,
        &format!("{local}/share/applications/novasce-voltar-a-sede.desktop"),
        0o644,
    )?;
    amb.rodar(
        KWRITECONFIG,
        &[
            "--file",
            &format!("{config}/kdeglobals"),
            "--group",
            "KDE Action Restrictions",
            "--key",
            "shell_access",
            "false",
        ],
    )?;
    for pasta in [&config, &local, &var] {
        amb.rodar(CHOWN, &["-R", "sede:sede", pasta])?;
    }
    Ok(())
}

/// A máquina está preparada: o Preparar não abre mais sozinho no login, e nenhuma conta fica pela metade.
pub fn concluir(amb: &Ambiente) -> Result<(), ErroHelper> {
    desfazer_conta_pela_metade(amb)?;
    amb.remover(CAMINHO_CONTA_NASCENDO)?;
    amb.gravar(CAMINHO_PREPARADO, b"ok\n", 0o644)
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use std::cell::RefCell;
    use std::path::Path;

    /// Executor falso: anota cada comando (e, à parte, o que entrou pela entrada padrão) e
    /// simula o `getent` e o `useradd`.
    pub(crate) struct Falso {
        pub(crate) chamadas: RefCell<Vec<String>>,
        entradas: RefCell<Vec<(String, String)>>,
        usuarios: RefCell<Vec<String>>,
        recusa_a_senha: bool,
    }

    impl Falso {
        pub(crate) fn com(usuarios: &[&str]) -> Self {
            Self {
                chamadas: RefCell::new(Vec::new()),
                entradas: RefCell::new(Vec::new()),
                usuarios: RefCell::new(usuarios.iter().map(|u| u.to_string()).collect()),
                recusa_a_senha: false,
            }
        }
        pub(crate) fn chamou(&self, comando: &str) -> bool {
            self.chamadas.borrow().iter().any(|c| c == comando)
        }
    }

    impl Executor for Falso {
        fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper> {
            self.chamadas
                .borrow_mut()
                .push(format!("{programa} {}", args.join(" ")));
            match programa {
                GETENT => {
                    let login = args[1];
                    if self.usuarios.borrow().iter().any(|u| u == login) {
                        Ok(format!(
                            "{login}:x:1001:1001:{login}:/home/{login}:/bin/bash\n"
                        ))
                    } else {
                        Err(ErroHelper::Comando {
                            programa: GETENT.into(),
                            detalhe: "não existe".into(),
                        })
                    }
                }
                USERADD => {
                    self.usuarios
                        .borrow_mut()
                        .push(args.last().unwrap().to_string());
                    Ok(String::new())
                }
                USERDEL => {
                    self.usuarios.borrow_mut().retain(|u| u != args[1]);
                    Ok(String::new())
                }
                _ => Ok(String::new()),
            }
        }

        fn rodar_com_entrada(
            &self,
            programa: &str,
            args: &[&str],
            entrada: &str,
        ) -> Result<String, ErroHelper> {
            self.chamadas
                .borrow_mut()
                .push(format!("{programa} {}", args.join(" ")));
            self.entradas
                .borrow_mut()
                .push((programa.to_string(), entrada.to_string()));
            if self.recusa_a_senha {
                return Err(ErroHelper::Comando {
                    programa: programa.into(),
                    detalhe: "pam_chauthtok() failed".into(),
                });
            }
            Ok(String::new())
        }
    }

    pub(crate) fn raiz_com_a_imagem() -> tempfile::TempDir {
        let raiz = tempfile::tempdir().unwrap();
        for fonte in [
            FONTE_SYSUSERS,
            FONTE_TMPFILES,
            FONTE_SONO,
            FONTE_AUTOLOGIN,
            FONTE_TRAVA_DA_TELA,
            FONTE_ENERGIA,
            FONTE_CARTEIRA,
            FONTE_SESSAO_VAZIA,
            FONTE_FLAGS_DO_CHROME,
            FONTE_SEM_TERMINAL,
            FONTE_VOLTAR,
            FONTE_VOLTAR_NA_SEDE,
            troca::FONTE_SEM_TRANCA,
        ] {
            let caminho = raiz.path().join(fonte.trim_start_matches('/'));
            fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            fs::write(&caminho, format!("conteúdo de {fonte}\n")).unwrap();
        }
        raiz
    }

    pub(crate) fn ler(raiz: &Path, absoluto: &str) -> String {
        fs::read_to_string(raiz.join(absoluto.trim_start_matches('/'))).unwrap()
    }

    #[test]
    fn papel_sede_liga_os_agentes_e_tira_o_sono() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Sede).unwrap();
        assert_eq!(ler(raiz.path(), CAMINHO_PAPEL), "sede\n");
        assert_eq!(
            ler(raiz.path(), DESTINO_SYSUSERS),
            format!("conteúdo de {FONTE_SYSUSERS}\n")
        );
        assert_eq!(
            ler(raiz.path(), DESTINO_SONO),
            format!("conteúdo de {FONTE_SONO}\n")
        );
        assert!(falso.chamou(&format!("{SYSUSERS} {DESTINO_SYSUSERS}")));
        assert!(falso.chamou(&format!("{TMPFILES} --create {DESTINO_TMPFILES}")));
        assert!(falso.chamou(&format!("{HOSTNAMECTL} hostname novasce-sede")));
    }

    #[test]
    fn o_nome_da_maquina_sai_do_papel() {
        assert_eq!(nome_para(Papel::Sede, "9f3a1c0d7e"), "novasce-sede");
        assert_eq!(
            nome_para(Papel::Notebook, "9F3A1C0D7E\n"),
            "novasce-notebook-9f3a"
        );
        assert_eq!(nome_para(Papel::Notebook, ""), "novasce-notebook");
        assert_eq!(
            nome_para(Papel::Autonoma, "9f3a1c0d7e"),
            "novasce-autonoma-9f3a"
        );
    }

    #[test]
    fn papel_notebook_le_o_machine_id() {
        let raiz = raiz_com_a_imagem();
        let id = raiz.path().join(CAMINHO_MACHINE_ID.trim_start_matches('/'));
        fs::create_dir_all(id.parent().unwrap()).unwrap();
        fs::write(&id, "c0ffee0123456789\n").unwrap();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Notebook).unwrap();
        assert!(falso.chamou(&format!("{HOSTNAMECTL} hostname novasce-notebook-c0ff")));
    }

    #[test]
    fn trocar_de_papel_no_meio_do_preparar_tira_o_registro_do_papel_errado() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        let registrada = || amb.caminho(CAMINHO_DA_MAQUINA).exists();
        definir_papel(&amb, Papel::Sede).unwrap();
        amb.gravar(CAMINHO_DA_MAQUINA, b"{}", 0o600).unwrap();
        definir_papel(&amb, Papel::Sede).unwrap();
        assert!(registrada(), "o mesmo papel: o registro continua valendo");
        definir_papel(&amb, Papel::Notebook).unwrap();
        assert!(!registrada(), "o registro era da TV");

        // A máquina já pronta só troca de registro quando o novo é aprovado.
        amb.gravar(CAMINHO_DA_MAQUINA, b"{}", 0o600).unwrap();
        amb.gravar(CAMINHO_PREPARADO, b"ok", 0o644).unwrap();
        definir_papel(&amb, Papel::Autonoma).unwrap();
        assert!(registrada());
    }

    #[test]
    fn papel_notebook_tira_o_que_era_da_sede() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Sede).unwrap();
        preparar_sede(&amb).unwrap();
        definir_papel(&amb, Papel::Notebook).unwrap();
        assert_eq!(ler(raiz.path(), CAMINHO_PAPEL), "notebook\n");
        for destino in [
            DESTINO_SYSUSERS,
            DESTINO_TMPFILES,
            DESTINO_SONO,
            DESTINO_AUTOLOGIN,
            DESTINO_VOLTAR,
        ] {
            assert!(
                !raiz.path().join(destino.trim_start_matches('/')).exists(),
                "{destino} ficou"
            );
        }
    }

    #[test]
    fn login_sai_do_email() {
        assert_eq!(login_para("luan.silva@novasce.com").unwrap(), "luan-silva");
        assert_eq!(login_para("Ana_Paula@novasce.com").unwrap(), "ana-paula");
        assert_eq!(login_para("joão@novasce.com").unwrap(), "joao");
        assert!(login_para("1abc@novasce.com").is_err());
        assert!(login_para("sem-arroba").is_err());
        assert!(login_para("sede@novasce.com").is_err());
    }

    #[test]
    fn nome_sem_separador_do_passwd() {
        assert!(validar_nome("Luan Silva").is_ok());
        assert!(validar_nome("  ").is_err());
        assert!(validar_nome("Luan:Silva").is_err());
        assert!(validar_nome("Luan, Silva").is_err());
    }

    const SENHA: &str = "cata vento 7";

    #[test]
    fn conta_pessoal_sem_sudo_e_com_a_senha_da_pessoa() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        let login =
            criar_conta_pessoal(&amb, "Luan Silva", "luan.silva@novasce.com", SENHA).unwrap();
        assert_eq!(login, "luan-silva");
        assert!(falso.chamou(&format!(
            "{USERADD} -m -c Luan Silva -s /bin/bash luan-silva"
        )));
        // A senha vai pela entrada padrão do chpasswd, nunca num argumento.
        assert_eq!(
            *falso.entradas.borrow(),
            vec![(CHPASSWD.to_string(), format!("luan-silva:{SENHA}\n"))]
        );
        assert!(!falso.chamadas.borrow().iter().any(|c| c.contains(SENHA)));
        // A senha vazia que vence no primeiro login saiu (27/10).
        assert!(!falso
            .chamadas
            .borrow()
            .iter()
            .any(|c| c.starts_with(PASSWD)));
        assert!(!falso.chamadas.borrow().iter().any(|c| c.contains("chage")));
        assert!(!falso.chamadas.borrow().iter().any(|c| c.contains("wheel")));
        assert_eq!(
            ler(raiz.path(), "/var/lib/AccountsService/users/luan-silva"),
            "[User]\nIcon=/var/lib/AccountsService/icons/luan-silva\n"
        );
    }

    #[test]
    fn senha_recusada_pelo_sistema_desfaz_a_conta() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso {
            recusa_a_senha: true,
            ..Falso::com(&[])
        };
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        let erro =
            criar_conta_pessoal(&amb, "Luan Silva", "luan.silva@novasce.com", SENHA).unwrap_err();
        assert!(matches!(erro, ErroHelper::SenhaRecusada(ref l) if l == "luan-silva"));
        assert!(!erro.to_string().contains(SENHA));
        assert!(falso.chamou(&format!("{USERDEL} -r luan-silva")));
        assert!(!raiz
            .path()
            .join("var/lib/AccountsService/users/luan-silva")
            .exists());
    }

    #[test]
    fn senha_curta_ou_com_quebra_de_linha_para_antes_de_tudo() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        for senha in ["", "1234567", "cata\nvento 7"] {
            let erro = criar_conta_pessoal(&amb, "Luan Silva", "luan.silva@novasce.com", senha)
                .unwrap_err();
            assert!(matches!(erro, ErroHelper::SenhaInvalida), "{senha:?}");
        }
        assert!(falso.chamadas.borrow().is_empty());
        assert!(validar_senha("12345678").is_ok());
    }

    #[test]
    fn a_senha_chega_numa_linha_da_entrada_padrao() {
        let mut entrada = std::io::Cursor::new(format!("{SENHA}\r\n"));
        assert_eq!(ler_senha(&mut entrada).unwrap(), SENHA);
        let mut sem_fim_de_linha = std::io::Cursor::new(SENHA);
        assert_eq!(ler_senha(&mut sem_fim_de_linha).unwrap(), SENHA);
        let mut vazia = std::io::Cursor::new("");
        assert!(matches!(
            ler_senha(&mut vazia),
            Err(ErroHelper::SenhaInvalida)
        ));
    }

    #[test]
    fn conta_que_ja_existe_nao_e_tocada() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&["luan-silva"]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        let erro =
            conferir_conta_nova(&amb, "Luan Silva", "luan.silva@novasce.com", SENHA).unwrap_err();
        assert!(matches!(erro, ErroHelper::ContaExiste(l) if l == "luan-silva"));
        assert!(!falso
            .chamadas
            .borrow()
            .iter()
            .any(|c| c.starts_with(USERADD)));
    }

    /// A máquina depois de faltar luz: a conta `ana` nas listas e o campo da senha como estava.
    fn depois_da_queda(nascendo: &str, senha: &str) -> (tempfile::TempDir, Falso) {
        let raiz = raiz_com_a_imagem();
        for (caminho, texto) in [
            (CAMINHO_CONTA_NASCENDO, nascendo.to_string()),
            (SHADOW, format!("ana:{senha}:20453:0:99999:7:::\n")),
        ] {
            let caminho = raiz.path().join(caminho.trim_start_matches('/'));
            fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            fs::write(caminho, texto).unwrap();
        }
        (raiz, Falso::com(&["ana"]))
    }

    #[test]
    fn conta_que_parou_no_meio_termina_ao_repetir() {
        // Sem senha, nasce de novo. Com senha (a queda foi depois), só recebe a de agora: nada se apaga.
        for (senha, apaga) in [("!", true), ("!!", true), ("$y$abc", false)] {
            let (raiz, falso) = depois_da_queda("ana", senha);
            let amb = Ambiente {
                raiz: raiz.path().to_path_buf(),
                executor: &falso,
            };
            let login = criar_conta_pessoal(&amb, "Ana Exemplo", "ana@exemplo.com", SENHA).unwrap();
            assert_eq!(login, "ana");
            assert_eq!(falso.chamou(&format!("{USERDEL} -r ana")), apaga, "{senha}");
            assert_eq!(
                falso.chamou(&format!("{USERADD} -m -c Ana Exemplo -s /bin/bash ana")),
                apaga
            );
            assert_eq!(
                falso.entradas.borrow().last().unwrap().1,
                format!("ana:{SENHA}\n")
            );
            assert!(!amb.caminho(CAMINHO_CONTA_NASCENDO).exists());
            // Terminada, ela volta a ser intocável.
            assert!(matches!(
                criar_conta_pessoal(&amb, "Ana Exemplo", "ana@exemplo.com", SENHA),
                Err(ErroHelper::ContaExiste(_))
            ));
        }
    }

    #[test]
    fn conta_sem_senha_que_nao_e_nossa_nao_e_tocada() {
        let (raiz, falso) = depois_da_queda("bia", "!");
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        assert!(matches!(
            criar_conta_pessoal(&amb, "Ana Exemplo", "ana@exemplo.com", SENHA),
            Err(ErroHelper::ContaExiste(_))
        ));
        concluir(&amb).unwrap();
        assert!(!falso.chamou(&format!("{USERDEL} -r ana")));
    }

    #[test]
    fn concluir_nao_deixa_conta_pela_metade() {
        let (raiz, falso) = depois_da_queda("ana", "!");
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        concluir(&amb).unwrap();
        assert!(falso.chamou(&format!("{USERDEL} -r ana")));
        assert!(!amb.caminho(CAMINHO_CONTA_NASCENDO).exists());
        assert!(amb.caminho(CAMINHO_PREPARADO).exists());
    }

    #[test]
    fn avatar_com_a_inicial_no_circulo_teal() {
        let svg = svg_do_avatar("élida souza");
        assert!(svg.contains(">É</text>"));
        assert!(svg.contains("#E8F2F2") && svg.contains("#00666C"));
        assert!(svg_do_avatar("<x>").contains("&lt;"));
    }

    #[test]
    fn sede_so_no_papel_sede() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Notebook).unwrap();
        assert!(matches!(preparar_sede(&amb), Err(ErroHelper::NaoESede)));
    }

    #[test]
    fn preparar_sede_cria_a_conta_e_liga_a_entrada_automatica() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Sede).unwrap();
        preparar_sede(&amb).unwrap();
        // Shell nologin: a Sede sai da lista da tela de login e continua entrando sozinha.
        assert!(falso.chamou(&format!("{USERADD} -m -c Sede -s /usr/sbin/nologin sede")));
        assert!(falso.chamou(&format!("{PASSWD} -d sede")));
        assert_eq!(
            ler(raiz.path(), DESTINO_AUTOLOGIN),
            format!("conteúdo de {FONTE_AUTOLOGIN}\n")
        );
        assert_eq!(
            ler(raiz.path(), "/home/sede/.config/kscreenlockerrc"),
            format!("conteúdo de {FONTE_TRAVA_DA_TELA}\n")
        );
        assert_eq!(
            ler(raiz.path(), "/home/sede/.config/powerdevilrc"),
            format!("conteúdo de {FONTE_ENERGIA}\n")
        );
        assert!(falso.chamou(&format!("{CHOWN} -R sede:sede /home/sede/.config")));
    }

    #[test]
    fn a_sede_nasce_sem_carteira_sem_terminal_e_com_a_sessao_vazia() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Sede).unwrap();
        preparar_sede(&amb).unwrap();
        for (destino, fonte) in [
            ("/home/sede/.config/kwalletrc", FONTE_CARTEIRA),
            ("/home/sede/.config/ksmserverrc", FONTE_SESSAO_VAZIA),
            (
                "/home/sede/.var/app/com.google.Chrome/config/chrome-flags.conf",
                FONTE_FLAGS_DO_CHROME,
            ),
            (
                "/home/sede/.local/share/applications/org.kde.konsole.desktop",
                FONTE_SEM_TERMINAL,
            ),
            (
                "/home/sede/.local/share/applications/novasce-voltar-a-sede.desktop",
                FONTE_VOLTAR_NA_SEDE,
            ),
            (DESTINO_VOLTAR, FONTE_VOLTAR),
        ] {
            assert_eq!(ler(raiz.path(), destino), format!("conteúdo de {fonte}\n"));
        }
        assert!(falso.chamou(&format!(
            "{KWRITECONFIG} --file /home/sede/.config/kdeglobals --group KDE Action Restrictions --key shell_access false"
        )));
        // O que foi criado como root volta a ser da Sede, senão o Flatpak não grava no .var.
        for pasta in ["/home/sede/.config", "/home/sede/.local", "/home/sede/.var"] {
            assert!(
                falso.chamou(&format!("{CHOWN} -R sede:sede {pasta}")),
                "{pasta}"
            );
        }
    }

    #[test]
    fn preparar_sede_de_novo_nao_recria_a_conta() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&["sede"]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Sede).unwrap();
        preparar_sede(&amb).unwrap();
        assert!(!falso
            .chamadas
            .borrow()
            .iter()
            .any(|c| c.starts_with(USERADD)));
        // A Sede que nasceu com /bin/bash (antes de 27/10) sai da lista da tela de login.
        assert!(falso.chamou(&format!("{USERMOD} -s /usr/sbin/nologin sede")));
    }

    #[test]
    fn concluir_marca_a_maquina() {
        let raiz = raiz_com_a_imagem();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: raiz.path().to_path_buf(),
            executor: &falso,
        };
        concluir(&amb).unwrap();
        assert_eq!(ler(raiz.path(), CAMINHO_PREPARADO), "ok\n");
    }
}
