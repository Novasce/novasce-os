//! A conta da máquina que trabalha sozinha: o nome e o e-mail dela, e cada acesso que ela usa.
//! O nome é só para as pessoas: o hostname, que é o número da máquina, não muda com ele.
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Qualquer conta lê; só o ajudante grava.
pub const CAMINHO_DA_CONTA: &str = "/etc/novasce/conta-da-maquina.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContaDaMaquina {
    pub nome: String,
    /// `None`: ela ainda não tem, e a casa não inventa um.
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ContaInvalida {
    #[error("O nome vai de 1 a 40 letras, números, espaços, pontos ou hífens, e começa com letra ou número.")]
    Nome,
    #[error("Este e-mail não parece certo. Confira, ou deixe em branco para pôr depois.")]
    Email,
}

fn nome_valido(nome: &str) -> bool {
    nome.chars().count() <= 40
        && nome.chars().next().is_some_and(char::is_alphanumeric)
        && nome
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.'))
}

pub fn email_valido(email: &str) -> bool {
    let Some((antes, dominio)) = email.split_once('@') else {
        return false;
    };
    let alfanumerico = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    email.len() <= 254
        && alfanumerico(antes.chars().next())
        && antes
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
        && dominio.contains('.')
        && dominio.split('.').all(|parte| {
            alfanumerico(parte.chars().next())
                && alfanumerico(parte.chars().last())
                && parte.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

impl ContaDaMaquina {
    /// Confere o que a pessoa digitou. Um e-mail em branco é "ainda não tem".
    pub fn nova(nome: &str, email: &str) -> Result<ContaDaMaquina, ContaInvalida> {
        let (nome, email) = (nome.trim(), email.trim());
        if !nome_valido(nome) {
            return Err(ContaInvalida::Nome);
        }
        if !email.is_empty() && !email_valido(email) {
            return Err(ContaInvalida::Email);
        }
        Ok(ContaDaMaquina {
            nome: nome.into(),
            email: (!email.is_empty()).then(|| email.into()),
        })
    }
}

/// O que está gravado. Arquivo que falta, estragado ou com valor que o ajudante não gravaria: `None`.
pub fn ler(caminho: &Path) -> Option<ContaDaMaquina> {
    let c: ContaDaMaquina = serde_json::from_slice(&std::fs::read(caminho).ok()?).ok()?;
    ContaDaMaquina::nova(&c.nome, c.email.as_deref().unwrap_or_default()).ok()
}

/// Cada acesso da máquina. O levantamento está em `docs/conta-da-maquina.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Qual {
    Registro,
    Git,
    GithubBrain,
    GithubAgentes,
    Claude,
    Codex,
    Email,
    Drive,
    Bitwarden,
    Tailscale,
}

impl Qual {
    pub const TODOS: [Qual; 10] = [
        Qual::Registro,
        Qual::Git,
        Qual::GithubBrain,
        Qual::GithubAgentes,
        Qual::Claude,
        Qual::Codex,
        Qual::Email,
        Qual::Drive,
        Qual::Bitwarden,
        Qual::Tailscale,
    ];

    /// Sai por aqui, com a ferramenta oficial dele. Os outros a tela só explica.
    pub fn sai_por_aqui(self) -> bool {
        matches!(self, Qual::Git | Qual::Claude | Qual::Codex | Qual::Drive)
    }
}

impl std::str::FromStr for Qual {
    type Err = String;
    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        serde_json::from_value(texto.into()).map_err(|_| "Não conheço esse acesso.".to_string())
    }
}

/// O que se sabe de um acesso. Nunca leva o valor dele: só se existe e em que conta entrou.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fato {
    pub qual: Qual,
    /// `None`: a ferramenta não disse.
    pub tem: Option<bool>,
    /// O e-mail da conta, quando a ferramenta diz.
    pub conta: Option<String>,
    /// Nasceu para esta máquina e não depende da conta de ninguém.
    pub da_maquina: bool,
    /// `dono/nome`, no GitHub.
    pub repositorio: Option<String>,
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_e_email_certos_passam_e_o_email_pode_faltar() {
        let c = ContaDaMaquina::nova(" Máquina Exemplo 2 ", " maquina@exemplo.com ").unwrap();
        assert_eq!(
            (c.nome.as_str(), c.email.as_deref()),
            ("Máquina Exemplo 2", Some("maquina@exemplo.com"))
        );
        assert_eq!(ContaDaMaquina::nova("Oficina", "  ").unwrap().email, None);
    }

    #[test]
    fn nada_que_pareca_opcao_comando_ou_linha_nova_passa() {
        let comprido = "a".repeat(41);
        for nome in [
            "", "  ", "-c", "--global", "a\nb", "a;b", "$(id)", "a`id`", "a<b>", "a/b", "a=b",
            &comprido,
        ] {
            assert_eq!(
                ContaDaMaquina::nova(nome, ""),
                Err(ContaInvalida::Nome),
                "{nome:?}"
            );
        }
        for email in [
            "maquina",
            "@exemplo.com",
            "-x@exemplo.com",
            "a@exemplo",
            "a@b@exemplo.com",
            "a b@exemplo.com",
            "a@exemplo.com\nx",
            "a@-exemplo.com",
            "a@exemplo..com",
            "$(id)@exemplo.com",
            "<a@exemplo.com>",
        ] {
            assert_eq!(
                ContaDaMaquina::nova("Oficina", email),
                Err(ContaInvalida::Email),
                "{email:?}"
            );
        }
    }

    #[test]
    fn arquivo_que_falta_ou_estragado_e_como_nao_ter() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("conta.json");
        assert_eq!(ler(&c), None);
        for ruim in ["{", "{}", r#"{"nome":"--global"}"#] {
            std::fs::write(&c, ruim).unwrap();
            assert_eq!(ler(&c), None, "{ruim}");
        }
        std::fs::write(&c, r#"{"nome":"Oficina"}"#).unwrap();
        assert_eq!(ler(&c).unwrap().nome, "Oficina");
    }

    #[test]
    fn cada_acesso_tem_um_nome_que_vai_e_volta() {
        for q in Qual::TODOS {
            let texto = serde_json::to_value(q).unwrap();
            assert_eq!(texto.as_str().unwrap().parse(), Ok(q));
        }
        assert!("tudo".parse::<Qual>().is_err());
    }
}
