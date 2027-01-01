//! Por que não deu, em uma frase, e o tipo da falha, que escolhe o estado da tela.
//! Também o jeito único de rodar um comando do sistema, para o teste pôr um de mentira.
use serde::Serialize;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tipo {
    /// O sistema não deixa esta conta fazer: a tela diz e abre o painel completo.
    SemPermissao,
    /// O serviço ou o programa do sistema não respondeu.
    SemServico,
    /// Falta a senha, ou a que veio não serve.
    Senha,
    /// O pedido foi feito e não deu certo.
    NaoDeu,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Falha {
    pub tipo: Tipo,
    pub mensagem: String,
}

impl Falha {
    pub fn nova(tipo: Tipo, mensagem: impl Into<String>) -> Falha {
        Falha {
            tipo,
            mensagem: mensagem.into(),
        }
    }
}

pub trait Sistema {
    /// Roda e devolve o que o comando escreveu. A mensagem da falha não vai para a tela.
    fn rodar(&self, argv: &[&str]) -> Result<String, String>;
    /// O mesmo, para o que leva mais que os 10 segundos de uma leitura.
    fn rodar_sem_pressa(&self, argv: &[&str]) -> Result<String, String> {
        self.rodar(argv)
    }
}

pub struct SistemaReal;

impl Sistema for SistemaReal {
    fn rodar(&self, argv: &[&str]) -> Result<String, String> {
        rodar_ate("10", argv)
    }
    fn rodar_sem_pressa(&self, argv: &[&str]) -> Result<String, String> {
        rodar_ate("180", argv)
    }
}

fn rodar_ate(segundos: &str, argv: &[&str]) -> Result<String, String> {
    // O `timeout` do coreutils: um serviço parado não prende a tela em "carregando".
    // C.UTF-8: número com ponto e nome de aparelho com acento.
    let saida = Command::new("timeout")
        .arg(segundos)
        .args(argv)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if saida.status.success() {
        Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&saida.stderr).trim().to_string())
    }
}

#[cfg(test)]
pub mod falso {
    use super::Sistema;
    use std::cell::RefCell;

    type Resposta = Box<dyn Fn(&[&str]) -> Result<String, String>>;

    /// Guarda o que foi pedido e responde pela função do teste.
    pub struct Falso {
        pub pedidos: RefCell<Vec<String>>,
        responder: Resposta,
    }

    impl Falso {
        pub fn novo(f: impl Fn(&[&str]) -> Result<String, String> + 'static) -> Falso {
            Falso {
                pedidos: RefCell::new(vec![]),
                responder: Box::new(f),
            }
        }
    }

    impl Sistema for Falso {
        fn rodar(&self, argv: &[&str]) -> Result<String, String> {
            self.pedidos.borrow_mut().push(argv.join(" "));
            (self.responder)(argv)
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_falha_chega_a_tela_com_tipo_e_frase() {
        let f = Falha::nova(Tipo::SemPermissao, "Esta conta não muda a rede.");
        assert_eq!(
            serde_json::to_string(&f).unwrap(),
            r#"{"tipo":"sem-permissao","mensagem":"Esta conta não muda a rede."}"#
        );
    }

    #[test]
    fn comando_que_falha_ou_nao_existe_vira_erro() {
        assert_eq!(SistemaReal.rodar(&["echo", "oi"]).unwrap(), "oi\n");
        assert!(SistemaReal.rodar(&["false"]).is_err());
        assert!(SistemaReal.rodar(&["novasce-nao-existe"]).is_err());
    }
}
