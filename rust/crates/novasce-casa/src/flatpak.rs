//! Recomendados da casa: instalar só para a pessoa, sem senha de administrador.
use serde::Serialize;
use std::process::{Command, Stdio};

pub fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id.len() <= 255
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

pub fn args_remoto() -> Vec<&'static str> {
    vec![
        "flatpak",
        "remote-add",
        "--user",
        "--if-not-exists",
        "flathub",
        "https://dl.flathub.org/repo/flathub.flatpakrepo",
    ]
}

pub fn args_instalar(id: &str) -> Vec<&str> {
    vec![
        "flatpak",
        "install",
        "--user",
        "--noninteractive",
        "-y",
        "flathub",
        id,
    ]
}

pub fn listar() -> String {
    Command::new("flatpak")
        .args(["list", "--app", "--columns=application"])
        .output()
        .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
        .unwrap_or_default()
}

/// Só as mensagens em inglês. O `LC_ALL=C` tiraria também o idioma da pessoa, e o Flatpak baixaria o
/// aplicativo em todos.
fn com_mensagens_em_ingles(c: &mut Command) {
    if let Some(todos) = std::env::var_os("LC_ALL").filter(|v| !v.is_empty()) {
        c.env("LANG", todos);
    }
    c.env_remove("LC_ALL").env("LC_MESSAGES", "C");
}

/// O que o Flatpak disse quando não deu. Em inglês de propósito: é o texto que o `motivo` lê.
pub fn instalar(id: &str) -> Result<(), String> {
    if !id_valido(id) {
        return Err("App inválido.".into());
    }
    let mut dito = String::new();
    for args in [args_remoto(), args_instalar(id)] {
        let mut comando = Command::new(args[0]);
        com_mensagens_em_ingles(&mut comando);
        let s = comando
            .args(&args[1..])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if s.status.success() {
            dito.clear();
        } else {
            // A origem pode falhar e a instalação dar certo: quem decide é o último comando.
            dito.push_str(&String::from_utf8_lossy(&s.stderr));
            dito.push('\n');
        }
    }
    if dito.is_empty() {
        Ok(())
    } else {
        Err(dito)
    }
}

/// Por que a instalação parou, do jeito que a tela sabe explicar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Motivo {
    Rede,
    Espaco,
    Outro,
}

pub fn motivo(dito: &str) -> Motivo {
    let d = dito.to_lowercase();
    let tem = |lista: &[&str]| lista.iter().any(|t| d.contains(t));
    if tem(&[
        "not enough disk space",
        "no space left on device",
        "min-free-space",
    ]) {
        Motivo::Espaco
    } else if (d.contains("while fetching") && d.contains(": ["))
        || tem(&[
            "resolve host",
            "connect to server",
            "timeout was reached",
            "network is unreachable",
        ])
    {
        // "While fetching https://...: [6] ..." é o número do curl: a conexão caiu, e não o servidor que recusou.
        Motivo::Rede
    } else {
        Motivo::Outro
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn instala_so_para_a_pessoa() {
        assert_eq!(
            args_remoto(),
            vec![
                "flatpak",
                "remote-add",
                "--user",
                "--if-not-exists",
                "flathub",
                "https://dl.flathub.org/repo/flathub.flatpakrepo"
            ]
        );
        assert_eq!(
            args_instalar("us.zoom.Zoom"),
            vec![
                "flatpak",
                "install",
                "--user",
                "--noninteractive",
                "-y",
                "flathub",
                "us.zoom.Zoom"
            ]
        );
    }

    #[test]
    fn o_motivo_sai_do_que_o_flatpak_diz() {
        // A primeira e a terceira são cópia do Flatpak 1.14.6, sem rede e com o disco cheio.
        for (dito, m) in [
            ("error: Can't load uri https://dl.flathub.org/repo/flathub.flatpakrepo: While fetching https://dl.flathub.org/repo/flathub.flatpakrepo: [56] Failure when receiving data from the peer\nerror: No remote refs found for 'flathub'", Motivo::Rede),
            ("error: Unable to load summary from remote flathub: While fetching https://dl.flathub.org/repo/summary.idx: [6] Couldn't resolve host name", Motivo::Rede),
            ("error: Not enough disk space to complete this operation", Motivo::Espaco),
            ("error: Failed to install x: While pulling x from remote flathub: Writing content object: min-free-space-size 500MB would be exceeded, at least 115,2 MB requested", Motivo::Espaco),
            ("error: Error writing to file descriptor: No space left on device", Motivo::Espaco),
            ("error: While fetching https://dl.flathub.org/repo/x: Server returned status 404: Not Found", Motivo::Outro),
            ("error: Nothing matches us.zoom.Zoom in remote flathub", Motivo::Outro),
        ] {
            assert_eq!(motivo(dito), m, "{dito}");
        }
    }

    #[test]
    fn id_estranho_e_recusado() {
        assert!(id_valido("org.gimp.GIMP"));
        assert!(!id_valido("org.gimp.GIMP; rm -rf ~"));
        assert!(!id_valido("--system"));
    }
}
