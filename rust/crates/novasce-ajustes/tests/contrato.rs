//! A forma em que a rede chega às telas. O `estado-rede.json` é o mesmo que o teste do Preparar lê: mudou
//! aqui, a tela que não acompanhar cai no teste, e não na máquina.
use novasce_ajustes::rede::{EstadoRede, Rede, Seguranca, Wifi};

#[test]
fn a_rede_chega_as_telas_nesta_forma() {
    let estado = EstadoRede {
        internet: novasce_internet::com_hora(None, None),
        cabo: false,
        wifi: Wifi::Ligado,
        redes: vec![Rede {
            id: "52656465".into(),
            nome: "Rede Exemplo".into(),
            sinal: 82,
            seguranca: Seguranca::Senha,
            conectada: true,
            guardada: true,
        }],
        so_da_conta: false,
        pode_trocar: true,
        da_sala: false,
    };
    let esperado: serde_json::Value =
        serde_json::from_str(include_str!("estado-rede.json")).unwrap();
    assert_eq!(serde_json::to_value(estado).unwrap(), esperado);
}
