//! Escolhas da pessoa que valem para vários apps.
use crate::{caminhos::Caminhos, json_atomico};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferencias {
    /// "Abrir o Meu dia ao chegar de manhã". Vem marcado.
    pub manha: bool,
    /// "Perguntar à IA pela busca". Vem desligado (docs/pedir-pela-busca.md). Quem também lê é o `tarefas.py` da busca.
    pub pergunta_ia: bool,
}

impl Default for Preferencias {
    fn default() -> Self {
        Preferencias {
            manha: true,
            pergunta_ia: false,
        }
    }
}

fn caminho(c: &Caminhos) -> std::path::PathBuf {
    c.config_novasce().join("preferencias.json")
}

pub fn ler(c: &Caminhos) -> Preferencias {
    json_atomico::ler(&caminho(c))
}

pub fn gravar(c: &Caminhos, p: &Preferencias) -> std::io::Result<()> {
    json_atomico::gravar(&caminho(c), p)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn manha_vem_marcada_e_grava() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        assert!(ler(&c).manha);
        gravar(
            &c,
            &Preferencias {
                manha: false,
                ..ler(&c)
            },
        )
        .unwrap();
        assert!(!ler(&c).manha);
    }

    /// O nome é o que o `tarefas.py` procura, e quem já tinha o arquivo de antes continua sem a IA.
    #[test]
    fn a_pergunta_a_ia_vem_desligada_e_tem_o_nome_que_a_busca_le() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        std::fs::create_dir_all(c.config_novasce()).unwrap();
        std::fs::write(caminho(&c), r#"{"manha":false}"#).unwrap();
        assert!(!ler(&c).pergunta_ia && !ler(&c).manha);
        gravar(
            &c,
            &Preferencias {
                pergunta_ia: true,
                ..ler(&c)
            },
        )
        .unwrap();
        let texto = std::fs::read_to_string(caminho(&c)).unwrap();
        assert!(texto.contains(r#""perguntaIa": true"#), "{texto}");
    }
}
