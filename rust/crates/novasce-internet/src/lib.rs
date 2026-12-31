//! Tem internet? Se não, por que e desde quando. É a fonte única da casa: quem responde é o
//! serviço da máquina (`main.rs`), que só ouve o NetworkManager e nunca usa a rede.
//!
//! O serviço é da máquina, e não da sessão: a hora da queda sobrevive a fechar a sessão. Ela mora em
//! `/run`, que o reinício apaga: máquina que ligou sem rede diz desde quando ligou, sem inventar.
use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
mod cliente;
#[cfg(target_os = "linux")]
pub mod servico;
#[cfg(target_os = "linux")]
pub use cliente::{conferir, ler, ler_em, ouvir, ouvir_em};
#[cfg(target_os = "linux")]
pub use servico::ler_do_sistema;

pub const NOME: &str = "com.novasce.Internet";
pub const CAMINHO: &str = "/com/novasce/Internet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Porque {
    WifiDesligado,
    /// O Wi-Fi está ligado (ou nem existe) e nenhuma rede está conectada.
    SemRede,
    /// Conectado no Wi-Fi, e a internet não responde.
    WifiMudo,
    /// Cabo ligado, e a internet não responde.
    CaboMudo,
    /// Outro tipo de rede (celular, VPN), e a internet não responde.
    RedeMuda,
    /// A rede pede que a pessoa entre numa página antes.
    Pagina,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    pub tem: bool,
    pub porque: Option<Porque>,
    /// Segundos de 1970. `None`: ninguém viu a queda, e a tela não diz hora nenhuma.
    pub desde: Option<i64>,
    /// `desde` é quando o computador ligou, e não quando a rede caiu.
    pub desde_que_ligou: bool,
}

impl Estado {
    fn com() -> Estado {
        Estado {
            tem: true,
            porque: None,
            desde: None,
            desde_que_ligou: false,
        }
    }
}

/// O que o NetworkManager diz, sem interpretar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leitura {
    /// `Connectivity`: 4 inteira, 3 só a rede, 2 pede página, 1 nenhuma, 0 não sabe.
    pub conferencia: u32,
    /// `State`: 70 é na internet.
    pub estado: u32,
    /// `PrimaryConnectionType`: por onde a máquina sairia para a internet. Vazio: por lugar nenhum.
    pub principal: String,
    pub wifi: bool,
}

/// Por que não há internet. `None`: há.
pub fn porque(l: &Leitura) -> Option<Porque> {
    const NO_AR: u32 = 70;
    match l.conferencia {
        4 => return None,
        2 => return Some(Porque::Pagina),
        // Sem a conferência ligada, vale o que o sistema acha.
        0 if l.estado >= NO_AR => return None,
        _ => {}
    }
    Some(match l.principal.as_str() {
        "802-11-wireless" => Porque::WifiMudo,
        "802-3-ethernet" => Porque::CaboMudo,
        "" if !l.wifi => Porque::WifiDesligado,
        "" => Porque::SemRede,
        _ => Porque::RedeMuda,
    })
}

/// O estado seguinte. `antes` é `None` só na primeira leitura desde que a máquina ligou. `agora` é
/// `None` quando a queda aconteceu com o serviço parado: a hora dela ninguém sabe.
pub fn seguinte(
    antes: Option<&Estado>,
    porque: Option<Porque>,
    agora: Option<i64>,
    ligou: i64,
) -> Estado {
    let Some(p) = porque else {
        return Estado::com();
    };
    let (desde, desde_que_ligou) = match antes {
        // Trocar de motivo no meio da falta não muda a hora da queda.
        Some(a) if !a.tem => (a.desde, a.desde_que_ligou),
        Some(_) => (agora, false),
        None => (Some(ligou), true),
    };
    Estado {
        tem: false,
        porque: Some(p),
        desde,
        desde_que_ligou,
    }
}

/// O motivo lido agora, com a hora que o serviço guardou. Sem o serviço, o motivo vai sem hora.
pub fn com_hora(porque: Option<Porque>, do_servico: Option<Estado>) -> Estado {
    match (porque, do_servico) {
        (None, _) => Estado::com(),
        (Some(_), Some(e)) if !e.tem => Estado { porque, ..e },
        (Some(_), _) => Estado {
            tem: false,
            porque,
            desde: None,
            desde_que_ligou: false,
        },
    }
}

/// O último estado visto, para quem precisa saber a qualquer hora sem perguntar de novo.
#[derive(Clone, Default)]
pub struct Vigia(std::sync::Arc<std::sync::Mutex<Option<Estado>>>);

impl Vigia {
    /// Ouve o serviço num fio à parte. `ao_voltar` roda cada vez que a internet volta de uma queda.
    pub fn nova(ao_voltar: impl Fn() + Send + 'static) -> Vigia {
        let v = Vigia::default();
        let copia = v.clone();
        std::thread::spawn(move || {
            ouvir(|e| {
                if copia.anotar(e) {
                    ao_voltar();
                }
            })
        });
        v
    }

    /// `true`: a internet acabou de voltar.
    fn anotar(&self, e: Option<Estado>) -> bool {
        let mut atual = self.0.lock().unwrap();
        let voltou = atual.as_ref().is_some_and(|a| !a.tem) && e.as_ref().is_some_and(|e| e.tem);
        // O serviço que sumiu por um instante não apaga a queda: a volta dele ainda conta.
        if e.is_some() || atual.as_ref().is_some_and(|a| a.tem) {
            *atual = e;
        }
        voltou
    }

    /// `None`: ninguém sabe (o serviço não respondeu). Quem usa a rede segue tentando, como antes.
    pub fn tem(&self) -> Option<bool> {
        self.0.lock().unwrap().as_ref().map(|e| e.tem)
    }

    pub fn fora(&self) -> bool {
        self.tem() == Some(false)
    }
}

/// Falta internet agora? Sem resposta do serviço, não.
pub fn fora() -> bool {
    ler().is_some_and(|e| !e.tem)
}

#[cfg(not(target_os = "linux"))]
pub fn ler() -> Option<Estado> {
    None
}
#[cfg(not(target_os = "linux"))]
pub fn ouvir(_f: impl FnMut(Option<Estado>)) {}
#[cfg(not(target_os = "linux"))]
pub fn conferir() {}

#[cfg(test)]
mod testes {
    use super::*;

    fn l(conferencia: u32, estado: u32, principal: &str, wifi: bool) -> Leitura {
        Leitura {
            conferencia,
            estado,
            principal: principal.into(),
            wifi,
        }
    }

    #[test]
    fn cada_falta_tem_o_seu_motivo() {
        const W: &str = "802-11-wireless";
        for (leitura, esperado) in [
            (l(4, 70, W, true), None),
            (l(0, 70, W, true), None),
            (l(1, 20, "", false), Some(Porque::WifiDesligado)),
            (l(1, 20, "", true), Some(Porque::SemRede)),
            (l(3, 60, W, true), Some(Porque::WifiMudo)),
            (l(1, 60, W, true), Some(Porque::WifiMudo)),
            (l(0, 60, W, true), Some(Porque::WifiMudo)),
            // Cabo sem internet com o Wi-Fi desligado: o problema é o cabo.
            (l(3, 60, "802-3-ethernet", false), Some(Porque::CaboMudo)),
            (l(3, 60, "gsm", true), Some(Porque::RedeMuda)),
            (l(2, 60, W, true), Some(Porque::Pagina)),
        ] {
            assert_eq!(porque(&leitura), esperado, "{leitura:?}");
        }
    }

    #[test]
    fn a_hora_e_a_da_queda_e_nao_muda_com_o_motivo() {
        let com = seguinte(None, None, Some(50), 10);
        assert!(com.tem && com.desde.is_none());
        let caiu = seguinte(Some(&com), Some(Porque::WifiMudo), Some(100), 10);
        assert_eq!((caiu.desde, caiu.desde_que_ligou), (Some(100), false));
        let desligou = seguinte(Some(&caiu), Some(Porque::WifiDesligado), Some(200), 10);
        assert_eq!(desligou.desde, Some(100));
        assert_eq!(desligou.porque, Some(Porque::WifiDesligado));
        assert!(seguinte(Some(&desligou), None, Some(300), 10).tem);
    }

    #[test]
    fn ligou_sem_rede_diz_desde_que_ligou_e_continua_dizendo() {
        let e = seguinte(None, Some(Porque::SemRede), Some(50), 10);
        assert_eq!((e.desde, e.desde_que_ligou), (Some(10), true));
        let depois = seguinte(Some(&e), Some(Porque::Pagina), Some(90), 10);
        assert_eq!((depois.desde, depois.desde_que_ligou), (Some(10), true));
    }

    #[test]
    fn queda_que_ninguem_viu_nao_ganha_hora() {
        let e = seguinte(Some(&Estado::com()), Some(Porque::SemRede), None, 10);
        assert_eq!((e.tem, e.desde, e.desde_que_ligou), (false, None, false));
    }

    #[test]
    fn a_tela_usa_a_hora_do_servico_e_sem_ele_fica_sem_hora() {
        let caiu = seguinte(Some(&Estado::com()), Some(Porque::WifiMudo), Some(100), 10);
        assert!(com_hora(None, Some(caiu.clone())).tem);
        let e = com_hora(Some(Porque::WifiDesligado), Some(caiu));
        assert_eq!(
            (e.porque, e.desde),
            (Some(Porque::WifiDesligado), Some(100))
        );
        for servico in [None, Some(Estado::com())] {
            let e = com_hora(Some(Porque::SemRede), servico);
            assert_eq!((e.tem, e.desde), (false, None));
        }
    }

    #[test]
    fn a_volta_e_avisada_uma_vez_e_o_servico_que_some_nao_conta() {
        let v = Vigia::default();
        let fora = seguinte(None, Some(Porque::SemRede), Some(1), 1);
        assert_eq!(v.tem(), None);
        assert!(!v.anotar(Some(Estado::com())), "nunca caiu");
        assert!(!v.anotar(Some(fora)));
        assert!(v.fora());
        assert!(!v.anotar(None));
        assert!(v.fora(), "o serviço reiniciou no meio da queda");
        assert!(v.anotar(Some(Estado::com())));
        assert!(!v.anotar(Some(Estado::com())));
        assert!(!v.anotar(None));
        assert_eq!(v.tem(), None);
    }

    #[test]
    fn o_que_a_tela_recebe() {
        let e = seguinte(Some(&Estado::com()), Some(Porque::WifiMudo), Some(100), 10);
        let json = r#"{"tem":false,"porque":"wifi-mudo","desde":100,"desdeQueLigou":false}"#;
        assert_eq!(serde_json::to_string(&e).unwrap(), json);
        assert_eq!(serde_json::from_str::<Estado>(json).unwrap(), e);
    }
}
