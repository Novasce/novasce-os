//! A conta da máquina que trabalha sozinha: grava o nome e o e-mail, põe os dois como autor do git da
//! conta dos agentes, diz que acessos ela tem e tira o que dá para tirar daqui.
//!
//! Tudo o que é da conta dos agentes roda como ela, nunca como root: os programas moram na pasta dela.
//! Nenhum arquivo de acesso se abre aqui. A ferramenta oficial de cada um diz o que dá para dizer, e é
//! ela que encerra.
use crate::acoes::{Ambiente, ErroHelper};
use novasce_core::conta_da_maquina::{email_valido, ContaDaMaquina, Fato, Qual, CAMINHO_DA_CONTA};
use novasce_core::contrato::Papel;
use novasce_core::sistema::{ler_papel, CAMINHO_PAPEL};
use novasce_core::token::CAMINHO_DA_MAQUINA;
use serde::Serialize;
use std::os::unix::fs::MetadataExt;

pub const CASA_DOS_AGENTES: &str = "/var/lib/novasce-agentes";
/// O endereço da caixa que os agentes leem (`novasce-primeiro-uso`).
pub const CAMINHO_DA_CAIXA: &str = "/etc/novasce/agentes-email";
pub const RUNUSER: &str = "/usr/sbin/runuser";
pub const ENV: &str = "/usr/bin/env";
pub const TIMEOUT: &str = "/usr/bin/timeout";
pub const GIT: &str = "/usr/bin/git";
pub const PGREP: &str = "/usr/bin/pgrep";
pub const RM: &str = "/usr/bin/rm";
pub const RCLONE: &str = "/usr/bin/rclone";
pub const TAILSCALE: &str = "/usr/bin/tailscale";
/// Sempre o da conta dos agentes: o `/usr/bin/claude` e o `/usr/bin/codex` da imagem instalam o programa
/// no primeiro uso, e conferir um acesso não pode instalar nada.
const CLAUDE: &str = "/var/lib/novasce-agentes/.local/bin/claude";
const CODEX: &str = "/var/lib/novasce-agentes/.local/bin/codex";
const SEGUNDOS: &str = "20";
/// O git a põe enquanto grava o `.gitconfig`, e a tira no fim. Com ela lá, ninguém mais grava.
const TRAVA_DO_GIT: &str = "/var/lib/novasce-agentes/.gitconfig.lock";

/// O que aconteceu com o autor do git ao gravar a conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AutorDoGit {
    Mudou,
    /// Sem e-mail, o autor fica como estava.
    SemEmail,
    /// O nome ficou guardado e o git não respondeu: gravar de novo resolve.
    NaoMudou,
    /// O nome ficou guardado, e o git está no meio de outra gravação, ou parou nela.
    Preso,
}

fn so_na_que_trabalha_sozinha(amb: &Ambiente) -> Result<(), ErroHelper> {
    match ler_papel(&amb.caminho(CAMINHO_PAPEL)) {
        Some(Papel::Autonoma) => Ok(()),
        _ => Err(ErroHelper::NaoTrabalhaSozinha),
    }
}

/// Roda como a conta dos agentes, na pasta dela e sem nada do ambiente de quem pediu.
fn como_agentes(amb: &Ambiente, argv: &[&str]) -> Result<String, ErroHelper> {
    let casa = format!("HOME={CASA_DOS_AGENTES}");
    let caminho = format!("PATH={CASA_DOS_AGENTES}/.local/bin:/usr/bin:/bin");
    let mut args = vec!["-u", "agentes", "--", ENV, "-i", "-C", CASA_DOS_AGENTES];
    args.extend([&casa, &caminho, "LC_ALL=C.UTF-8", TIMEOUT, SEGUNDOS]);
    args.extend(argv);
    amb.rodar(RUNUSER, &args)
}

/// Grava a conta e, quando há e-mail, põe a máquina como autora do git. Nada mais muda: nem o hostname,
/// nem a rede, nem o registro, nem uma sessão aberta. Repetir dá no mesmo.
pub fn gravar(amb: &Ambiente, conta: &ContaDaMaquina) -> Result<AutorDoGit, ErroHelper> {
    so_na_que_trabalha_sozinha(amb)?;
    let mut json = serde_json::to_vec(conta).expect("a conta sempre vira JSON");
    json.push(b'\n');
    amb.gravar(CAMINHO_DA_CONTA, &json, 0o644)?;
    let Some(email) = conta.email.as_deref() else {
        return Ok(AutorDoGit::SemEmail);
    };
    tirar_trava_morta(amb);
    let por = |chave, valor| {
        como_agentes(
            amb,
            &[GIT, "config", "--global", "--replace-all", chave, valor],
        )
    };
    let posto = por("user.name", &conta.nome).and_then(|_| por("user.email", email));
    Ok(match posto {
        Ok(_) => AutorDoGit::Mudou,
        Err(e) => {
            eprintln!("novasce-helper: o autor do git não mudou: {e}");
            if existe(amb, TRAVA_DO_GIT) {
                AutorDoGit::Preso
            } else {
                AutorDoGit::NaoMudou
            }
        }
    })
}

/// Tira a trava que uma queda de luz deixou. Só a que é de antes de a máquina ligar e sem nenhum git dos
/// agentes de pé: as duas coisas, porque o relógio pode ter sido acertado no meio. Na dúvida, ela fica.
fn tirar_trava_morta(amb: &Ambiente) {
    let Ok(trava) = std::fs::symlink_metadata(amb.caminho(TRAVA_DO_GIT)) else {
        return;
    };
    let stat = std::fs::read_to_string(amb.caminho("/proc/stat")).unwrap_or_default();
    let ligou: Option<i64> = stat
        .lines()
        .find_map(|l| l.strip_prefix("btime "))
        .and_then(|s| s.trim().parse().ok());
    if ligou.is_none_or(|ligou| trava.mtime() >= ligou) {
        return;
    }
    // Sem achar ninguém, o pgrep sai com 1 e não diz nada.
    let ninguem = matches!(
        como_agentes(amb, &[PGREP, "-u", "agentes", "-x", "git"]),
        Err(ErroHelper::Comando { detalhe, .. }) if detalhe.is_empty()
    );
    if ninguem {
        let _ = como_agentes(amb, &[RM, "-f", "--", TRAVA_DO_GIT]);
    }
}

pub fn acessos(amb: &Ambiente) -> Result<Vec<Fato>, ErroHelper> {
    so_na_que_trabalha_sozinha(amb)?;
    Ok(Qual::TODOS.into_iter().map(|q| fato(amb, q)).collect())
}

fn fato(amb: &Ambiente, qual: Qual) -> Fato {
    let da_casa = |resto: &str| existe(amb, &format!("{CASA_DOS_AGENTES}/{resto}"));
    let simples = |tem| Fato {
        qual,
        tem,
        conta: None,
        da_maquina: false,
        repositorio: None,
    };
    match qual {
        Qual::Registro => Fato {
            da_maquina: true,
            ..simples(Some(existe(amb, CAMINHO_DA_MAQUINA)))
        },
        Qual::Git => match autor_do_git(amb) {
            Ok((tem, conta)) => Fato {
                conta,
                ..simples(Some(tem))
            },
            Err(_) => simples(None),
        },
        Qual::GithubBrain => do_github(amb, simples(None), "brain"),
        Qual::GithubAgentes => do_github(amb, simples(None), "assistentes"),
        Qual::Claude if !da_casa(".claude/.credentials.json") => simples(Some(false)),
        Qual::Claude => do_claude(amb, simples(Some(true))),
        // O Codex diz que entrou, mas não diz com que conta.
        Qual::Codex => simples(Some(da_casa(".codex/auth.json"))),
        Qual::Email => da_caixa(amb, simples(None)),
        Qual::Drive if !da_casa(".config/rclone/rclone.conf") => simples(Some(false)),
        Qual::Drive => simples(
            como_agentes(amb, &[RCLONE, "listremotes"])
                .ok()
                .map(|lista| lista.lines().any(|l| l.trim() == "gdrive:")),
        ),
        Qual::Bitwarden => simples(Some(
            da_casa(".var/app/com.bitwarden.desktop") || da_casa(".config/Bitwarden CLI"),
        )),
        Qual::Tailscale if !existe(amb, TAILSCALE) => simples(Some(false)),
        Qual::Tailscale => amb
            .rodar(TIMEOUT, &[SEGUNDOS, TAILSCALE, "status", "--json"])
            .ok()
            .and_then(|json| do_tailscale(&json, simples(None)))
            .unwrap_or_else(|| simples(None)),
    }
}

/// Só olha se está lá. Não abre, nem segue atalho.
fn existe(amb: &Ambiente, caminho: &str) -> bool {
    std::fs::symlink_metadata(amb.caminho(caminho)).is_ok()
}

/// Se o git da conta dos agentes tem autor, e o e-mail dele.
fn autor_do_git(amb: &Ambiente) -> Result<(bool, Option<String>), ErroHelper> {
    let pedido = [
        GIT,
        "config",
        "--global",
        "--get-regexp",
        r"^user\.(name|email)$",
    ];
    let saida = match como_agentes(amb, &pedido) {
        // Sem autor, o git sai com 1 e não diz nada.
        Err(ErroHelper::Comando { detalhe, .. }) if detalhe.is_empty() => String::new(),
        outro => outro?,
    };
    let email = saida
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("user.email "));
    Ok((!saida.trim().is_empty(), email.map(str::to_string)))
}

/// A chave de leitura nasceu nesta máquina e só vale para um repositório: é dela.
fn do_github(amb: &Ambiente, fato: Fato, pasta: &str) -> Fato {
    let chave = format!("{CASA_DOS_AGENTES}/.ssh/github-{pasta}");
    if !existe(amb, &chave) {
        return Fato {
            tem: Some(false),
            ..fato
        };
    }
    let clone = format!("{CASA_DOS_AGENTES}/{pasta}");
    let origem = como_agentes(
        amb,
        &[GIT, "-C", &clone, "config", "--get", "remote.origin.url"],
    );
    Fato {
        tem: Some(true),
        da_maquina: true,
        repositorio: origem.ok().and_then(|url| repositorio(url.trim())),
        ..fato
    }
}

/// `git@github.com:dono/nome.git` vira `dono/nome`. Vai para um endereço: só letra, número, `.`, `_` e `-`.
fn repositorio(origem: &str) -> Option<String> {
    let resto = origem
        .strip_prefix("git@github.com:")
        .or_else(|| origem.strip_prefix("https://github.com/"))?;
    let (dono, nome) = resto
        .strip_suffix(".git")
        .unwrap_or(resto)
        .split_once('/')?;
    let serve = |parte: &str| {
        !parte.is_empty()
            && !parte.starts_with('.')
            && parte
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    (serve(dono) && serve(nome)).then(|| format!("{dono}/{nome}"))
}

/// O `status` só traz o e-mail quando entrou com uma conta; com uma chave, não. Sem resposta dele, vale o
/// que está no disco: a credencial continua lá.
fn do_claude(amb: &Ambiente, fato: Fato) -> Fato {
    if !existe(amb, CLAUDE) {
        return fato;
    }
    let saida = match como_agentes(amb, &[CLAUDE, "auth", "status"]) {
        Ok(saida) => saida,
        // Fora da conta, ele responde do mesmo jeito e sai com 1.
        Err(ErroHelper::Comando { detalhe, .. }) => detalhe,
        Err(_) => return fato,
    };
    let v: serde_json::Value = serde_json::from_str(&saida).unwrap_or_default();
    Fato {
        tem: Some(v["loggedIn"] != false),
        conta: v["email"].as_str().and_then(so_email),
        ..fato
    }
}

/// A senha de aplicativo mora no cofre do programa dos agentes, que não se abre aqui: só o endereço,
/// anotado à parte, diz que caixa é.
fn da_caixa(amb: &Ambiente, fato: Fato) -> Fato {
    let texto = std::fs::read_to_string(amb.caminho(CAMINHO_DA_CAIXA)).unwrap_or_default();
    let conta = texto.lines().next().and_then(|l| so_email(l.trim()));
    let instalado = existe(amb, &format!("{CASA_DOS_AGENTES}/assistentes/.git"));
    Fato {
        // Sem endereço anotado, a caixa pode ter sido ligada à mão.
        tem: match (&conta, instalado) {
            (Some(_), true) => Some(true),
            (None, true) => None,
            (_, false) => Some(false),
        },
        conta,
        ..fato
    }
}

fn do_tailscale(json: &str, fato: Fato) -> Option<Fato> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["BackendState"].as_str()? == "NeedsLogin" {
        return Some(Fato {
            tem: Some(false),
            ..fato
        });
    }
    let eu = &v["Self"];
    let etiquetas = eu["Tags"].as_array().is_some_and(|t| !t.is_empty());
    let quem = &v["User"][eu["UserID"].to_string()]["LoginName"];
    Some(Fato {
        tem: Some(true),
        // Com etiqueta, a máquina é da rede da casa, e não de quem a ligou.
        da_maquina: etiquetas,
        conta: quem.as_str().filter(|_| !etiquetas).and_then(so_email),
        ..fato
    })
}

fn so_email(texto: &str) -> Option<String> {
    email_valido(texto).then(|| texto.to_string())
}

/// Tira o acesso só desta máquina, com a ferramenta oficial, e confere que saiu.
pub fn tirar(amb: &Ambiente, qual: Qual) -> Result<(), ErroHelper> {
    so_na_que_trabalha_sozinha(amb)?;
    let (nome, programa, pedidos): (_, _, &[&[&str]]) = match qual {
        Qual::Git => (
            "git",
            GIT,
            &[
                &["config", "--global", "--unset-all", "user.name"],
                &["config", "--global", "--unset-all", "user.email"],
            ],
        ),
        Qual::Claude => ("Claude", CLAUDE, &[&["auth", "logout"]]),
        Qual::Codex => ("Codex", CODEX, &[&["logout"]]),
        Qual::Drive => ("rclone", RCLONE, &[&["config", "delete", "gdrive"]]),
        _ => return Err(ErroHelper::NaoSaiPorAqui),
    };
    if fato(amb, qual).tem == Some(false) {
        return Ok(());
    }
    if !existe(amb, programa) {
        return Err(ErroHelper::FaltaPrograma(nome));
    }
    for pedido in pedidos {
        // Uma das partes pode já não estar lá: quem diz se saiu é a conferência logo abaixo.
        if let Err(e) = como_agentes(amb, &[&[programa], *pedido].concat()) {
            eprintln!("novasce-helper: {nome}: {e}");
        }
    }
    match fato(amb, qual).tem {
        Some(false) => Ok(()),
        _ => Err(ErroHelper::NaoSaiu(nome)),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::acoes::testes::Falso;
    use crate::acoes::{definir_papel, Executor, ExecutorReal};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Uma máquina numa pasta: o git é o de verdade, e o Claude, o Codex, o rclone e o Tailscale são
    /// scripts que mexem no arquivo que os de verdade mexem. Nada sai da pasta nem vai à rede.
    struct Maquina {
        raiz: tempfile::TempDir,
        chamadas: RefCell<Vec<String>>,
    }

    impl Executor for Maquina {
        fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper> {
            self.chamadas
                .borrow_mut()
                .push(format!("{programa} {}", args.join(" ")));
            let fim = args.iter().position(|a| *a == SEGUNDOS);
            let argv = &args[fim.expect("todo comando daqui tem prazo") + 1..];
            if programa == RUNUSER {
                assert_eq!(args[..4], ["-u", "agentes", "--", ENV]);
                assert_eq!(args[4..7], ["-i", "-C", CASA_DOS_AGENTES]);
            } else {
                assert_eq!((programa, argv[0]), (TIMEOUT, TAILSCALE));
            }
            let real = |c: &str| {
                if c == GIT {
                    return PathBuf::from("git");
                }
                if c == RM {
                    return PathBuf::from("rm");
                }
                self.em(c)
            };
            let argv: Vec<PathBuf> = argv
                .iter()
                .map(|a| {
                    if a.starts_with('/') {
                        real(a)
                    } else {
                        a.into()
                    }
                })
                .collect();
            let mut comando = Command::new(&argv[0]);
            comando
                .args(&argv[1..])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap())
                .env("HOME", self.em(CASA_DOS_AGENTES))
                .current_dir(self.em(CASA_DOS_AGENTES));
            // Outro teste que abre um programa no instante em que este script é escrito leva junto o arquivo
            // aberto, e o Linux recusa rodá-lo até lá ("Text file busy"). Passa em milissegundos.
            let mut tentativas = 0;
            let saida = loop {
                match comando.output() {
                    Err(e) if e.kind() == ErrorKind::ExecutableFileBusy && tentativas < 100 => {
                        tentativas += 1;
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    saida => break saida.unwrap(),
                }
            };
            crate::acoes::resultado(programa, saida)
        }

        fn rodar_com_entrada(&self, _: &str, _: &[&str], _: &str) -> Result<String, ErroHelper> {
            panic!("a conta da máquina não manda nada pela entrada");
        }
    }

    impl Maquina {
        fn nova(papel: &str) -> Maquina {
            let m = Maquina {
                raiz: tempfile::tempdir().unwrap(),
                chamadas: RefCell::default(),
            };
            m.por(CAMINHO_PAPEL, &format!("{papel}\n"));
            std::fs::create_dir_all(m.em(CASA_DOS_AGENTES)).unwrap();
            m
        }
        fn amb(&self) -> Ambiente<'_> {
            Ambiente {
                raiz: self.raiz.path().into(),
                executor: self,
            }
        }
        fn em(&self, absoluto: &str) -> PathBuf {
            self.raiz.path().join(absoluto.trim_start_matches('/'))
        }
        fn por(&self, absoluto: &str, conteudo: &str) {
            let c = self.em(absoluto);
            std::fs::create_dir_all(c.parent().unwrap()).unwrap();
            std::fs::write(c, conteudo).unwrap();
        }
        fn nos_agentes(&self, resto: &str, conteudo: &str) {
            self.por(&format!("{CASA_DOS_AGENTES}/{resto}"), conteudo);
        }
        fn programa(&self, absoluto: &str, script: &str) {
            self.por(absoluto, &format!("#!/bin/sh\n{script}\n"));
            let modo = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(self.em(absoluto), modo).unwrap();
        }
        fn git(&self, chave: &str) -> String {
            como_agentes(&self.amb(), &[GIT, "config", "--global", "--get", chave])
                .unwrap_or_default()
                .trim()
                .to_string()
        }
        fn fato(&self, qual: Qual) -> Fato {
            fato(&self.amb(), qual)
        }
        fn retrato(&self) -> BTreeMap<PathBuf, Vec<u8>> {
            fn entrar(pasta: &Path, tudo: &mut BTreeMap<PathBuf, Vec<u8>>) {
                for item in std::fs::read_dir(pasta).unwrap() {
                    let c = item.unwrap().path();
                    if c.is_dir() {
                        entrar(&c, tudo);
                    } else {
                        tudo.insert(c.clone(), std::fs::read(&c).unwrap());
                    }
                }
            }
            let mut tudo = BTreeMap::new();
            entrar(self.raiz.path(), &mut tudo);
            tudo
        }
        /// Claude e Codex de mentira: sair apaga a credencial, como nos de verdade.
        fn com_as_ias(&self, email: &str) {
            self.nos_agentes(".claude/.credentials.json", "valor-que-ninguem-le");
            self.nos_agentes(".codex/auth.json", "valor-que-ninguem-le");
            self.programa(
                CLAUDE,
                &format!(
                    "case \"$*\" in 'auth status') if [ -f .claude/.credentials.json ]; then echo '{{\"loggedIn\":true,\"email\":\"{email}\"}}'; else echo '{{\"loggedIn\":false}}'; exit 1; fi;; 'auth logout') rm .claude/.credentials.json;; *) exit 9;; esac"
                ),
            );
            self.programa(CODEX, "[ \"$*\" = logout ] && rm .codex/auth.json");
        }
    }

    fn conta(nome: &str, email: &str) -> ContaDaMaquina {
        ContaDaMaquina::nova(nome, email).unwrap()
    }

    #[test]
    fn a_maquina_vira_autora_do_git_e_o_resto_da_configuracao_fica() {
        let m = Maquina::nova("autonoma");
        // Duas linhas de autor, como deixa quem configurou à mão mais de uma vez.
        m.nos_agentes(
            ".gitconfig",
            "[user]\n\tname = Ana Exemplo\n\temail = ana@exemplo.com\n\temail = ana2@exemplo.com\n[pull]\n\trebase = true\n",
        );
        let dela = conta("Oficina 2", "maquina@exemplo.com");
        assert_eq!(gravar(&m.amb(), &dela).unwrap(), AutorDoGit::Mudou);
        assert_eq!(m.git("user.name"), "Oficina 2");
        assert_eq!(m.git("user.email"), "maquina@exemplo.com");
        assert_eq!(m.git("pull.rebase"), "true");
        let gravada = novasce_core::conta_da_maquina::ler(&m.em(CAMINHO_DA_CONTA));
        assert_eq!(gravada, Some(dela));
        // O commit de verdade sai no nome dela.
        let casa = m.em(CASA_DOS_AGENTES);
        for args in [
            &["init", "-q", "t"][..],
            &["-C", "t", "commit", "-q", "--allow-empty", "-m", "x"],
        ] {
            como_agentes(&m.amb(), &[&[GIT], args].concat()).unwrap();
        }
        let autor = como_agentes(&m.amb(), &[GIT, "-C", "t", "log", "--format=%an <%ae>"]);
        assert_eq!(autor.unwrap().trim(), "Oficina 2 <maquina@exemplo.com>");
        assert!(casa.join("t/.git").exists());
    }

    #[test]
    fn sem_email_a_casa_nao_inventa_e_o_autor_fica_como_estava() {
        let m = Maquina::nova("autonoma");
        let antes = "[user]\n\tname = Ana Exemplo\n\temail = ana@exemplo.com\n";
        m.nos_agentes(".gitconfig", antes);
        let dela = conta("Oficina", "");
        assert_eq!(gravar(&m.amb(), &dela).unwrap(), AutorDoGit::SemEmail);
        assert!(m.chamadas.borrow().is_empty());
        assert_eq!(m.git("user.email"), "ana@exemplo.com");
    }

    #[test]
    fn so_a_que_trabalha_sozinha_tem_conta_propria() {
        for papel in ["notebook", "sede", "outro"] {
            let m = Maquina::nova(papel);
            m.com_as_ias("ana@exemplo.com");
            let antes = m.retrato();
            let dela = conta("Oficina", "maquina@exemplo.com");
            assert!(gravar(&m.amb(), &dela).is_err());
            assert!(acessos(&m.amb()).is_err());
            assert!(tirar(&m.amb(), Qual::Claude).is_err());
            assert_eq!(m.retrato(), antes, "{papel}");
            assert!(m.chamadas.borrow().is_empty());
        }
    }

    /// Registro, rede, arquivos e sessões: trocar o nome só mexe no nome e no autor do git.
    #[test]
    fn trocar_o_nome_nao_perde_registro_rede_arquivo_nem_sessao_aberta() {
        let m = Maquina::nova("autonoma");
        m.com_as_ias("maquina@exemplo.com");
        gravar(&m.amb(), &conta("Oficina", "maquina@exemplo.com")).unwrap();
        let ficam = [
            CAMINHO_DA_MAQUINA,
            "/etc/hostname",
            "/etc/machine-id",
            "/etc/passwd",
            "/etc/NetworkManager/system-connections/Rede Exemplo.nmconnection",
            "/var/lib/novasce-agentes/brain/nota.md",
            "/home/ana/Documentos/carta.txt",
            "/run/systemd/sessions/2",
            "/var/lib/novasce-agentes/assistentes/state/sessao.json",
        ];
        for c in ficam {
            m.por(c, &format!("conteúdo de {c}"));
        }
        let antes = m.retrato();
        m.chamadas.borrow_mut().clear();
        gravar(&m.amb(), &conta("Bancada", "maquina@exemplo.com")).unwrap();

        let depois = m.retrato();
        assert!(antes.keys().eq(depois.keys()));
        let mudou: Vec<_> = antes.iter().filter(|(c, v)| depois[*c] != **v).collect();
        let mudou: Vec<_> = mudou.into_iter().map(|(c, _)| c.clone()).collect();
        assert_eq!(
            mudou,
            [
                m.em(CAMINHO_DA_CONTA),
                m.em("/var/lib/novasce-agentes/.gitconfig")
            ]
        );
        for c in ficam {
            assert!(!mudou.contains(&m.em(c)), "{c}");
        }
        // Nenhum comando que mexa em nome de rede, serviço, conta ou sessão: só o git.
        let chamadas = m.chamadas.borrow();
        assert_eq!(chamadas.len(), 2);
        assert!(chamadas
            .iter()
            .all(|c| c.contains(&format!("{GIT} config"))));
    }

    #[test]
    fn a_falta_de_luz_entre_guardar_e_o_git_se_resolve_gravando_de_novo() {
        let m = Maquina::nova("autonoma");
        // Um `.gitconfig` que o git não consegue ler: o nome fica, e a pessoa sabe que o autor não mudou.
        m.nos_agentes(".gitconfig", "[user\n");
        let dela = conta("Oficina", "maquina@exemplo.com");
        assert_eq!(gravar(&m.amb(), &dela).unwrap(), AutorDoGit::NaoMudou);
        assert!(m.em(CAMINHO_DA_CONTA).exists());
        assert_eq!(m.fato(Qual::Git).tem, None);
        m.nos_agentes(".gitconfig", "");
        assert_eq!(gravar(&m.amb(), &dela).unwrap(), AutorDoGit::Mudou);
        assert_eq!(gravar(&m.amb(), &dela).unwrap(), AutorDoGit::Mudou);
        assert_eq!(m.git("user.email"), "maquina@exemplo.com");
    }

    /// A luz cai no meio de uma gravação do git, e a trava dele fica. Sem tirá-la, o git nunca mais grava.
    #[test]
    fn a_trava_largada_do_git_nao_impede_e_a_de_quem_esta_vivo_fica() {
        let dela = conta("Oficina", "maquina@exemplo.com");
        let agora = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
        let trava = format!("{CASA_DOS_AGENTES}/.gitconfig.lock");
        let com_trava = |ligou: u64, git_vivo: bool| {
            let m = Maquina::nova("autonoma");
            m.por(&trava, "");
            m.por("/proc/stat", &format!("cpu 1 2\nbtime {ligou}\n"));
            m.programa(PGREP, if git_vivo { "echo 812" } else { "exit 1" });
            let git = gravar(&m.amb(), &dela).unwrap();
            // O nome fica guardado em qualquer caso.
            let gravada = novasce_core::conta_da_maquina::ler(&m.em(CAMINHO_DA_CONTA));
            assert_eq!(gravada.as_ref(), Some(&dela));
            (git, m.em(&trava).exists(), m.git("user.name"))
        };
        // De antes de a máquina ligar: quem a pôs não existe mais.
        let solta = (AutorDoGit::Mudou, false, "Oficina".to_string());
        assert_eq!(com_trava(agora + 60, false), solta);
        // De agora, ou com um git dos agentes de pé: pode ser de alguém vivo, e não se toca.
        let fica = (AutorDoGit::Preso, true, String::new());
        assert_eq!(com_trava(agora - 60, false), fica);
        assert_eq!(com_trava(agora + 60, true), fica);
    }

    #[test]
    fn maquina_nova_nao_tem_acesso_nenhum_e_conferir_nao_instala_nada() {
        let m = Maquina::nova("autonoma");
        let todos = acessos(&m.amb()).unwrap();
        assert_eq!(todos.len(), Qual::TODOS.len());
        for f in &todos {
            assert_eq!((f.tem, &f.conta), (Some(false), &None), "{f:?}");
        }
        // O `claude` e o `codex` de /usr/bin instalam no primeiro uso: nunca são chamados.
        for c in m.chamadas.borrow().iter() {
            assert!(
                !c.contains("/usr/bin/claude") && !c.contains("/usr/bin/codex"),
                "{c}"
            );
        }
    }

    #[test]
    fn cada_acesso_diz_se_existe_e_em_que_conta_sem_mostrar_valor() {
        let m = Maquina::nova("autonoma");
        m.com_as_ias("ana@exemplo.com");
        m.por(CAMINHO_DA_MAQUINA, "valor-que-ninguem-le");
        m.por(CAMINHO_DA_CAIXA, "caixa@exemplo.com\n");
        m.nos_agentes(".ssh/github-brain", "valor-que-ninguem-le");
        m.nos_agentes(".ssh/github-assistentes", "valor-que-ninguem-le");
        m.nos_agentes(
            ".gitconfig",
            "[user]\n\tname = Ana\n\temail = ana@exemplo.com\n",
        );
        m.nos_agentes(
            "brain/.git/config",
            "[core]\n\trepositoryformatversion = 0\n[remote \"origin\"]\n\turl = git@github.com:exemplo/brain.git\n",
        );
        m.nos_agentes("brain/.git/HEAD", "ref: refs/heads/main\n");
        m.nos_agentes("brain/.git/objects/x", "");
        m.nos_agentes("brain/.git/refs/x", "");
        m.nos_agentes("assistentes/.git/x", "");
        m.nos_agentes(".config/rclone/rclone.conf", "valor-que-ninguem-le");
        m.programa(RCLONE, "echo gdrive:");
        m.programa(TAILSCALE, r#"echo '{"BackendState":"Running","Self":{"UserID":7,"Tags":null},"User":{"7":{"LoginName":"ana@exemplo.com"}}}'"#);

        let ana = Some("ana@exemplo.com".to_string());
        assert_eq!(m.fato(Qual::Git).conta, ana);
        assert_eq!(m.fato(Qual::Claude).conta, ana);
        assert_eq!(m.fato(Qual::Tailscale).conta, ana);
        assert_eq!(
            m.fato(Qual::Email).conta.as_deref(),
            Some("caixa@exemplo.com")
        );
        assert_eq!(m.fato(Qual::Codex).tem, Some(true));
        assert_eq!(m.fato(Qual::Codex).conta, None);
        assert_eq!(m.fato(Qual::Drive).tem, Some(true));
        assert!(m.fato(Qual::Registro).da_maquina);
        let brain = m.fato(Qual::GithubBrain);
        assert!(brain.da_maquina);
        assert_eq!(brain.repositorio.as_deref(), Some("exemplo/brain"));
        // O clone que não responde: a chave continua sendo dela, só falta o endereço.
        assert_eq!(m.fato(Qual::GithubAgentes).repositorio, None);

        let tudo = serde_json::to_string(&acessos(&m.amb()).unwrap()).unwrap();
        assert!(!tudo.contains("valor-que-ninguem-le"));
        assert!(!m.chamadas.borrow().join(" ").contains("valor-que"));
    }

    #[test]
    fn tailscale_com_etiqueta_e_da_maquina_e_desligado_ninguem_sabe() {
        let m = Maquina::nova("autonoma");
        m.programa(TAILSCALE, r#"echo '{"BackendState":"Running","Self":{"UserID":7,"Tags":["tag:casa"]},"User":{"7":{"LoginName":"tagged-devices"}}}'"#);
        let f = m.fato(Qual::Tailscale);
        assert_eq!((f.tem, f.da_maquina, f.conta), (Some(true), true, None));
        m.programa(
            TAILSCALE,
            r#"echo '{"BackendState":"NeedsLogin","Self":{"UserID":0},"User":null}'"#,
        );
        assert_eq!(m.fato(Qual::Tailscale).tem, Some(false));
        m.programa(TAILSCALE, "echo 'is tailscaled running?' >&2; exit 1");
        assert_eq!(m.fato(Qual::Tailscale).tem, None);
    }

    #[test]
    fn tirar_sai_pela_ferramenta_de_cada_um_so_nesta_maquina() {
        let m = Maquina::nova("autonoma");
        m.com_as_ias("ana@exemplo.com");
        m.por(GIT, "");
        m.nos_agentes(
            ".gitconfig",
            "[user]\n\temail = ana@exemplo.com\n[pull]\n\trebase = true\n",
        );
        m.nos_agentes(".config/rclone/rclone.conf", "");
        m.nos_agentes("drive", "");
        m.programa(
            RCLONE,
            "case \"$*\" in listremotes) [ -f drive ] && echo gdrive:; exit 0;; 'config delete gdrive') rm drive;; *) exit 9;; esac",
        );
        m.por("/home/ana/.claude/.credentials.json", "da Ana");
        for q in [Qual::Git, Qual::Claude, Qual::Codex, Qual::Drive] {
            assert!(q.sai_por_aqui());
            assert_eq!(m.fato(q).tem, Some(true), "{q:?}");
            tirar(&m.amb(), q).unwrap();
            assert_eq!(m.fato(q).tem, Some(false), "{q:?}");
            // De novo, depois de uma janela fechada no meio: já saiu, e dá no mesmo.
            tirar(&m.amb(), q).unwrap();
        }
        assert_eq!(m.git("pull.rebase"), "true");
        assert!(m.em("/home/ana/.claude/.credentials.json").exists());
    }

    #[test]
    fn sem_o_programa_ou_sem_sair_de_verdade_a_frase_diz_o_que_houve() {
        let m = Maquina::nova("autonoma");
        m.com_as_ias("ana@exemplo.com");
        std::fs::remove_file(m.em(CODEX)).unwrap();
        let erro = tirar(&m.amb(), Qual::Codex).unwrap_err().to_string();
        assert!(
            erro.starts_with("O programa do Codex não está nesta máquina"),
            "{erro}"
        );
        assert_eq!(m.fato(Qual::Codex).tem, Some(true));
        // O logout que não chega ao fim (sem rede, por exemplo) não passa por saída.
        m.programa(CODEX, "echo 'network error' >&2; exit 1");
        let erro = tirar(&m.amb(), Qual::Codex).unwrap_err().to_string();
        assert!(erro.contains("não confirmou a saída"), "{erro}");
    }

    #[test]
    fn o_que_so_se_corta_la_fora_nao_roda_nada_aqui() {
        let m = Maquina::nova("autonoma");
        for q in Qual::TODOS.into_iter().filter(|q| !q.sai_por_aqui()) {
            let erro = tirar(&m.amb(), q).unwrap_err();
            assert!(matches!(erro, ErroHelper::NaoSaiPorAqui), "{q:?}");
        }
        assert!(m.chamadas.borrow().is_empty());
    }

    #[test]
    fn o_repositorio_vai_para_um_endereco_e_so_passa_dono_e_nome() {
        assert_eq!(
            repositorio("git@github.com:exemplo/a-b.c.git").as_deref(),
            Some("exemplo/a-b.c")
        );
        for ruim in [
            "git@outro.com:a/b.git",
            "git@github.com:a/b/c.git",
            "git@github.com:a/..",
            "git@github.com:a/b?x=1",
            "git@github.com:/b",
            "",
        ] {
            assert_eq!(repositorio(ruim), None, "{ruim}");
        }
    }

    #[test]
    fn escolher_outro_papel_no_preparar_nao_apaga_a_conta() {
        let m = Maquina::nova("autonoma");
        gravar(&m.amb(), &conta("Oficina", "")).unwrap();
        let falso = Falso::com(&[]);
        let amb = Ambiente {
            raiz: m.raiz.path().into(),
            executor: &falso,
        };
        definir_papel(&amb, Papel::Notebook).unwrap();
        assert!(m.em(CAMINHO_DA_CONTA).exists());
    }

    /// O comando que a máquina de verdade recebe, com o `env` e o `timeout` dela.
    #[test]
    #[cfg(target_os = "linux")]
    fn o_ambiente_de_quem_pediu_nao_passa_para_os_agentes() {
        let d = tempfile::tempdir().unwrap();
        let pasta = d.path().to_str().unwrap();
        let args = ["-i", "-C", pasta, "HOME=/x", TIMEOUT, SEGUNDOS, ENV];
        let saida = ExecutorReal.rodar(ENV, &args).unwrap();
        assert!(saida.contains("HOME=/x"));
        assert!(!saida.contains("CARGO") && !saida.contains("USER="));
    }
}
