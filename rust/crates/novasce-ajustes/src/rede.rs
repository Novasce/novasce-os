//! As redes na forma que a tela mostra. A conversa com o NetworkManager está em `rede_nm.rs`.
use crate::falha::{Falha, Tipo};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Internet {
    Sim,
    /// A rede pede que a pessoa entre numa página antes.
    Pagina,
    /// Há rede, mas ela não chega à internet.
    SoRede,
    Nao,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wifi {
    Ligado,
    Desligado,
    /// Desligado por uma tecla ou chave do próprio computador.
    Travado,
    SemPlaca,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Seguranca {
    Aberta,
    Senha,
    /// WEP ou rede de empresa com cadastro: só pelo painel completo.
    Outra,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rede {
    /// O nome da rede em hexadecimal: nome de rede é uma sequência de bytes, não um texto.
    pub id: String,
    pub nome: String,
    pub sinal: u8,
    pub seguranca: Seguranca,
    pub conectada: bool,
    pub guardada: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoRede {
    pub internet: Internet,
    /// Desde quando está sem rede nenhuma, em segundos de 1970. `None` quando o sistema não sabe.
    pub sem_rede_desde: Option<i64>,
    pub cabo: bool,
    pub wifi: Wifi,
    pub redes: Vec<Rede>,
    /// A rede em uso ainda é só desta conta: a máquina fica sem ela até a pessoa entrar.
    pub so_da_conta: bool,
    /// Há quantos segundos o computador procurou redes.
    pub procurou_ha: Option<u64>,
    pub pode_trocar: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Troca {
    pub nome: String,
    pub da_maquina: bool,
}

/// `Connectivity` do NetworkManager; sem a conferência ligada (0), vale o `State` dele.
pub fn internet(conferencia: u32, estado: u32) -> Internet {
    const NO_AR: u32 = 70;
    match conferencia {
        4 => Internet::Sim,
        2 => Internet::Pagina,
        3 => Internet::SoRede,
        1 => Internet::Nao,
        _ if estado >= NO_AR => Internet::Sim,
        _ => Internet::Nao,
    }
}

/// O tipo de chave que o perfil leva, pelas marcas que o roteador anuncia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chave {
    Nenhuma,
    Owe,
    Psk,
    Sae,
    Outra,
}

impl Chave {
    /// Roteador que aceita WPA2 (sozinho ou junto do WPA3) usa `wpa-psk`; só WPA3 usa `sae`.
    pub fn de(marcas: u32, wpa: u32, rsn: u32) -> Chave {
        const PRIVADA: u32 = 0x1;
        const PSK: u32 = 0x100;
        const SAE: u32 = 0x400;
        const OWE: u32 = 0x800;
        let todas = wpa | rsn;
        if todas & PSK != 0 {
            Chave::Psk
        } else if todas & SAE != 0 {
            Chave::Sae
        } else if todas & OWE != 0 {
            Chave::Owe
        } else if todas != 0 || marcas & PRIVADA != 0 {
            Chave::Outra
        } else {
            Chave::Nenhuma
        }
    }

    pub fn seguranca(self) -> Seguranca {
        match self {
            Chave::Nenhuma | Chave::Owe => Seguranca::Aberta,
            Chave::Psk | Chave::Sae => Seguranca::Senha,
            Chave::Outra => Seguranca::Outra,
        }
    }

    pub fn no_perfil(self) -> Option<&'static str> {
        match self {
            Chave::Psk => Some("wpa-psk"),
            Chave::Sae => Some("sae"),
            Chave::Owe => Some("owe"),
            Chave::Nenhuma | Chave::Outra => None,
        }
    }

    /// Confere antes de pedir ao sistema: senha fora do formato nunca chega a derrubar a rede.
    pub fn aceita(self, senha: &str) -> Result<(), Falha> {
        let recusa = |m: &str| Err(Falha::nova(Tipo::Senha, m));
        if self == Chave::Sae {
            if senha.is_empty() || senha.len() > 128 || senha.chars().any(char::is_control) {
                return recusa("Digite a senha da rede.");
            }
            return Ok(());
        }
        let hexa = senha.len() == 64 && senha.chars().all(|c| c.is_ascii_hexdigit());
        if hexa || (8..=63).contains(&senha.len()) && senha.chars().all(|c| matches!(c, ' '..='~'))
        {
            Ok(())
        } else if senha.chars().any(|c| !matches!(c, ' '..='~')) {
            recusa("A senha de Wi-Fi não leva acento. Confira e tente de novo.")
        } else {
            recusa("A senha de Wi-Fi tem de 8 a 63 letras ou números.")
        }
    }
}

pub fn id_de(ssid: &[u8]) -> String {
    ssid.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn nome_de(ssid: &[u8]) -> String {
    String::from_utf8_lossy(ssid)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Um roteador por nome (o de sinal mais forte), a conectada no alto e as outras por sinal. Quem
/// tem o mesmo sinal segue a ordem do nome, para a lista não ficar trocando de lugar.
pub fn arrumar(redes: Vec<Rede>) -> Vec<Rede> {
    let mut v: Vec<Rede> = Vec::new();
    for r in redes {
        match v.iter_mut().find(|x| x.id == r.id) {
            Some(x) => {
                if (r.conectada, r.sinal) > (x.conectada, x.sinal) {
                    *x = r;
                }
            }
            None => v.push(r),
        }
    }
    // Degraus de 25, os mesmos do desenho do sinal: variação pequena não reordena.
    v.sort_by_key(|r| {
        (
            !r.conectada,
            !r.guardada,
            std::cmp::Reverse(r.sinal.div_ceil(25)),
            r.nome.to_lowercase(),
        )
    });
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    fn rede(nome: &str, sinal: u8, conectada: bool) -> Rede {
        Rede {
            id: id_de(nome.as_bytes()),
            nome: nome.into(),
            sinal,
            seguranca: Seguranca::Senha,
            conectada,
            guardada: conectada,
        }
    }

    #[test]
    fn a_internet_sai_da_conferencia_do_sistema() {
        assert_eq!(internet(4, 70), Internet::Sim);
        assert_eq!(internet(2, 60), Internet::Pagina);
        assert_eq!(internet(3, 60), Internet::SoRede);
        assert_eq!(internet(1, 20), Internet::Nao);
        assert_eq!(internet(0, 70), Internet::Sim);
        assert_eq!(internet(0, 20), Internet::Nao);
    }

    #[test]
    fn a_chave_sai_das_marcas_do_roteador() {
        assert_eq!(Chave::de(0, 0, 0), Chave::Nenhuma);
        assert_eq!(Chave::de(1, 0, 0x188), Chave::Psk);
        assert_eq!(Chave::de(1, 0, 0x588), Chave::Psk);
        assert_eq!(Chave::de(1, 0, 0x488), Chave::Sae);
        assert_eq!(Chave::de(0, 0, 0x888), Chave::Owe);
        assert_eq!(Chave::de(1, 0, 0x288), Chave::Outra);
        assert_eq!(Chave::de(1, 0, 0), Chave::Outra);
    }

    #[test]
    fn senha_fora_do_formato_nao_segue_nem_aparece_na_frase() {
        for s in ["", "curta", "senha com ç aqui", &"x".repeat(65)] {
            let f = Chave::Psk.aceita(s).unwrap_err();
            assert_eq!(f.tipo, Tipo::Senha);
            assert!(s.is_empty() || !f.mensagem.contains(s));
        }
        assert!(Chave::Psk.aceita("oito1234").is_ok());
        assert!(Chave::Psk.aceita(&"a1".repeat(32)).is_ok());
        assert!(Chave::Sae.aceita("ção").is_ok());
        assert!(Chave::Sae.aceita("").is_err());
    }

    #[test]
    fn um_por_nome_com_a_conectada_no_alto_e_sem_pular() {
        let v = arrumar(vec![
            rede("Vizinho", 90, false),
            rede("Casa", 30, true),
            rede("Casa", 80, false),
            rede("Bar", 55, false),
            rede("Ana", 52, false),
        ]);
        let nomes: Vec<_> = v.iter().map(|r| r.nome.as_str()).collect();
        assert_eq!(nomes, ["Casa", "Vizinho", "Ana", "Bar"]);
        assert!(v[0].conectada);
        assert_eq!(nome_de(b"Caf\xc3\xa9\n\xff"), "Café \u{fffd}");
        assert_eq!(id_de(b"\x0aZ"), "0a5a");
    }
}
