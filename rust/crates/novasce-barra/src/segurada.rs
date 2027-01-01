//! Depois de uma volta de versão, a busca por versão nova fica segurada até alguém decidir. Passados 14
//! dias, a barra lembra, e de novo a cada 7, para a máquina não ficar antiga sem ninguém saber.
use novasce_casa::caminhos::Caminhos;
use novasce_casa::json_atomico;
use novasce_casa::nucleo::versao::{self, Contas, Segura, CONTAS, SEGURA};
use novasce_casa::nucleo::{ler_papel, CAMINHO_PAPEL};
use novasce_casa::sistema::status_ostree_json;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const TITULO: &str = "Esta máquina está sem atualização do sistema";
const REPETE: i64 = 7 * 86_400;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lembrado {
    quando: i64,
    /// De que volta foi o lembrete: uma volta nova começa a conta de novo.
    desde: i64,
}

fn caminho(c: &Caminhos) -> PathBuf {
    c.estado_novasce().join("versao-segurada.json")
}

/// `falta`: há conta ou senha que só existe na outra versão. Aí ela pode estar parada sem ninguém ter voltado.
fn decidir(s: &Segura, falta: bool, l: &Lembrado, agora: i64) -> Option<String> {
    let cedo = l.desde == s.desde && agora - l.quando < REPETE;
    (s.hora_de_lembrar(agora) && !cedo).then(|| {
        if falta {
            return format!(
                "Faz {} dias que a busca por versão nova espera: há conta ou senha que só existe na outra versão guardada. Quem administra decide em Ajustes, Atualização.",
                s.dias(agora)
            );
        }
        format!(
            "Faz {} dias que ela voltou para a versão {}, e a nova não entra sozinha. Quem administra decide em Ajustes, Atualização.",
            s.dias(agora),
            s.antes
        )
    })
}

/// Com prazo, a busca volta sozinha e não há o que lembrar. Menos quando há conta que só existe na outra
/// versão: aí ela espera alguém decidir, em qualquer papel.
fn solta_sozinha(prazo: bool, falta: bool) -> bool {
    prazo && !falta
}

/// O texto do lembrete, se for a hora, e a marca de que ele apareceu (`marcar`). Na conta da Sala, que não
/// é de ninguém, não aparece.
pub fn lembrar(c: &Caminhos, conta_sede: bool, agora: i64) -> Option<(String, Lembrado)> {
    if conta_sede {
        return None;
    }
    // O registro é um arquivo pequeno, e quase nunca existe: só com ele se pergunta ao sistema.
    let s = Segura::ler(Path::new(SEGURA))?;
    let v = versao::ler(&status_ostree_json().ok()?).ok()?;
    let falta = Contas::ler(Path::new(CONTAS)).is_some_and(|c| c.falta);
    let prazo = versao::tem_prazo(ler_papel(Path::new(CAMINHO_PAPEL)));
    if !s.vale_em(&v) || solta_sozinha(prazo, falta) {
        return None;
    }
    let texto = decidir(&s, falta, &json_atomico::ler(&caminho(c)), agora)?;
    let marca = Lembrado {
        quando: agora,
        desde: s.desde,
    };
    Some((texto, marca))
}

/// Só depois que o aviso apareceu: logo na chegada, o serviço de avisos pode ainda não estar de pé.
pub fn marcar(c: &Caminhos, marca: &Lembrado) {
    let _ = json_atomico::gravar(&caminho(c), marca);
}

#[cfg(test)]
mod testes {
    use super::*;

    const DIA: i64 = 86_400;

    #[test]
    fn so_lembra_onde_a_busca_espera_alguem() {
        assert!(solta_sozinha(true, false));
        assert!(!solta_sozinha(true, true) && !solta_sozinha(false, false));
    }

    #[test]
    fn lembra_no_14o_dia_e_de_novo_a_cada_7() {
        let s = Segura {
            antes: "2026.11.21.1".into(),
            nova: "2026.11.28.1".into(),
            desde: 100,
        };
        let nunca = Lembrado::default();
        assert_eq!(decidir(&s, false, &nunca, 100 + 13 * DIA), None);
        let texto = decidir(&s, false, &nunca, 100 + 14 * DIA).unwrap();
        assert!(texto.starts_with("Faz 14 dias que ela voltou para a versão 2026.11.21.1"));
        assert!(!texto.contains(['\u{2014}', '\u{00b7}']));
        let espera = decidir(&s, true, &nunca, 100 + 14 * DIA).unwrap();
        assert!(espera.starts_with("Faz 14 dias") && !espera.contains("voltou"));
        let ja = Lembrado {
            quando: 100 + 14 * DIA,
            desde: 100,
        };
        assert_eq!(decidir(&s, false, &ja, 100 + 20 * DIA), None);
        assert!(decidir(&s, false, &ja, 100 + 21 * DIA).is_some());
        // O lembrete da volta anterior não cala o desta.
        let outra = Lembrado { desde: 1, ..ja };
        assert!(decidir(&s, false, &outra, 100 + 15 * DIA).is_some());
    }
}
