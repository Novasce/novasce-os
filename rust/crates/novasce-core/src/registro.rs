//! Registro da máquina no Tenancy por código (contrato v2, seção 3).
//! No poll, 200 traz pending ou approved; 403 é recusado; 410 é vencido ou já entregue.
use crate::contrato::{EstadoDoRegistro, PedidoDeRegistro, RespostaDeRegistro};
use crate::tenancy::{ClienteTenancy, ErroTenancy};
use crate::token::{ErroToken, GuardaDoToken, MaquinaSalva};
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum FimDoRegistro {
    Aprovado {
        machine_id: String,
    },
    Negado,
    Expirado,
    /// Quem pediu o código não o quer mais: nada foi guardado.
    Cancelado,
}

#[derive(Debug, thiserror::Error)]
pub enum ErroDoRegistro {
    #[error(transparent)]
    Tenancy(#[from] ErroTenancy),
    #[error(transparent)]
    Token(#[from] ErroToken),
    #[error("o Tenancy aprovou, mas não mandou o token da máquina")]
    SemToken,
}

pub struct Espera<'a> {
    pub intervalo: Duration,
    pub tentativas: u32,
    /// Falso: o papel mudou no meio, e este código registraria a máquina com o papel errado.
    pub ainda_vale: &'a dyn Fn() -> bool,
}

impl Default for Espera<'_> {
    /// De 5 em 5 segundos, por pouco mais que os 10 minutos do código.
    fn default() -> Self {
        Self {
            intervalo: Duration::from_secs(5),
            tentativas: 125,
            ainda_vale: &|| true,
        }
    }
}

pub fn registrar(
    cliente: &ClienteTenancy,
    guarda: &GuardaDoToken,
    pedido: &PedidoDeRegistro,
    espera: &Espera,
    dormir: &dyn Fn(Duration),
    ao_receber_codigo: &mut dyn FnMut(&RespostaDeRegistro),
) -> Result<FimDoRegistro, ErroDoRegistro> {
    let resposta = cliente.registrar(pedido)?;
    ao_receber_codigo(&resposta);
    for _ in 0..espera.tentativas {
        dormir(espera.intervalo);
        if !(espera.ainda_vale)() {
            return Ok(FimDoRegistro::Cancelado);
        }
        let situacao = match cliente.esperar_registro(&resposta.poll_token) {
            Ok(situacao) => situacao,
            Err(ErroTenancy::Proibido(_)) => return Ok(FimDoRegistro::Negado),
            Err(ErroTenancy::Encerrado) => return Ok(FimDoRegistro::Expirado),
            // A internet piscou, ou o Tenancy está subindo: o código continua valendo lá. Desistir aqui
            // perderia uma aprovação que já pode ter sido dada.
            Err(ErroTenancy::Rede(_) | ErroTenancy::Http { status: 500.., .. }) => continue,
            Err(outro) => return Err(outro.into()),
        };
        match situacao.status {
            EstadoDoRegistro::Pending => continue,
            EstadoDoRegistro::Approved => {
                let (Some(machine_id), Some(machine_token)) =
                    (situacao.machine_id, situacao.machine_token)
                else {
                    return Err(ErroDoRegistro::SemToken);
                };
                // O papel pode ter mudado enquanto a resposta vinha.
                if !(espera.ainda_vale)() {
                    return Ok(FimDoRegistro::Cancelado);
                }
                guarda.salvar(&MaquinaSalva {
                    machine_id: machine_id.clone(),
                    machine_token,
                })?;
                return Ok(FimDoRegistro::Aprovado { machine_id });
            }
        }
    }
    Ok(FimDoRegistro::Expirado)
}

/// O que contar a quem espera na tela.
pub enum Aviso<'a> {
    Codigo(&'a RespostaDeRegistro),
    /// O código venceu e outro vem a seguir, sem ninguém pedir.
    Venceu,
}

/// Quantos códigos seguidos o Preparar pede sozinho: uma hora. Depois, só se alguém pedir.
pub const CODIGOS_SEGUIDOS: u32 = 6;

/// Como `registrar`, mas o código vencido troca sozinho, até `codigos` vezes. Quando `avisar` devolve
/// falso (a janela fechou), não pede outro: um código que ninguém vê não serve para nada.
pub fn registrar_trocando_o_vencido(
    cliente: &ClienteTenancy,
    guarda: &GuardaDoToken,
    pedido: &PedidoDeRegistro,
    espera: &Espera,
    dormir: &dyn Fn(Duration),
    codigos: u32,
    avisar: &mut dyn FnMut(Aviso) -> bool,
) -> Result<FimDoRegistro, ErroDoRegistro> {
    for ultimo in (0..codigos).map(|n| n + 1 == codigos) {
        let fim = registrar(cliente, guarda, pedido, espera, dormir, &mut |r| {
            avisar(Aviso::Codigo(r));
        })?;
        if fim != FimDoRegistro::Expirado || ultimo || !avisar(Aviso::Venceu) {
            return Ok(fim);
        }
    }
    Ok(FimDoRegistro::Expirado)
}

/// "R7M2PX" vira "R7M 2PX", como no canvas (prancha 1).
pub fn formatar_codigo(codigo: &str) -> String {
    if codigo.is_ascii() && codigo.len() == 6 {
        let (a, b) = codigo.split_at(3);
        format!("{a} {b}")
    } else {
        codigo.to_string()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::contrato::{Papel, Variante};

    fn pedido() -> PedidoDeRegistro {
        PedidoDeRegistro {
            role: Papel::Notebook,
            variant: Variante::Padrao,
            hostname: "novasce".into(),
            os_version: "2026.10.24.1".into(),
        }
    }

    fn sem_dormir(_: Duration) {}

    fn rapido(tentativas: u32) -> Espera<'static> {
        Espera {
            intervalo: Duration::ZERO,
            tentativas,
            ainda_vale: &|| true,
        }
    }

    /// Devolve o servidor e a rota criada: a rota precisa ficar viva no teste.
    fn servidor_com_codigo() -> (mockito::ServerGuard, mockito::Mock) {
        let mut servidor = mockito::Server::new();
        let rota = servidor
            .mock("POST", "/os/machines/pair")
            .with_status(201)
            .with_header("content-type", "application/json")
            .with_body(
                r#"{"pairingCode":"R7M2PX","pollToken":"pt_1","expiresAt":"2026-10-24T12:10:00Z"}"#,
            )
            .create();
        (servidor, rota)
    }

    /// A rota da espera, ainda sem `.create()`: cada teste cria (e pode pôr `.expect`).
    fn espera(servidor: &mut mockito::ServerGuard, status: usize, corpo: &str) -> mockito::Mock {
        servidor
            .mock("GET", "/os/machines/pair/pt_1")
            .with_status(status)
            .with_header("content-type", "application/json")
            .with_body(corpo)
    }

    #[test]
    fn aprovado_avisa_o_codigo_e_guarda_o_token() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(
            &mut servidor,
            200,
            r#"{"status":"approved","machineId":"m1","machineToken":"nvos_m_abc"}"#,
        )
        .create();
        let pasta = tempfile::tempdir().unwrap();
        let guarda = GuardaDoToken::em(pasta.path().join("novasce/maquina.json"));
        let mut codigos = Vec::new();
        let fim = registrar(
            &ClienteTenancy::novo(&servidor.url()),
            &guarda,
            &pedido(),
            &rapido(3),
            &sem_dormir,
            &mut |r| codigos.push(r.pairing_code.clone()),
        )
        .unwrap();
        assert_eq!(
            fim,
            FimDoRegistro::Aprovado {
                machine_id: "m1".into()
            }
        );
        assert_eq!(codigos, vec!["R7M2PX".to_string()]);
        assert_eq!(guarda.ler().unwrap().unwrap().machine_token, "nvos_m_abc");
    }

    #[test]
    fn recusado_403_vira_negado_e_nao_guarda_nada() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(
            &mut servidor,
            403,
            r#"{"statusCode":403,"message":"Código recusado"}"#,
        )
        .create();
        let pasta = tempfile::tempdir().unwrap();
        let guarda = GuardaDoToken::em(pasta.path().join("maquina.json"));
        let fim = registrar(
            &ClienteTenancy::novo(&servidor.url()),
            &guarda,
            &pedido(),
            &rapido(3),
            &sem_dormir,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fim, FimDoRegistro::Negado);
        assert_eq!(guarda.ler().unwrap(), None);
    }

    #[test]
    fn vencido_ou_ja_entregue_410_vira_expirado() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(
            &mut servidor,
            410,
            r#"{"statusCode":410,"message":"Código expirado"}"#,
        )
        .create();
        let pasta = tempfile::tempdir().unwrap();
        let guarda = GuardaDoToken::em(pasta.path().join("maquina.json"));
        let fim = registrar(
            &ClienteTenancy::novo(&servidor.url()),
            &guarda,
            &pedido(),
            &rapido(3),
            &sem_dormir,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fim, FimDoRegistro::Expirado);
        assert_eq!(guarda.ler().unwrap(), None);
    }

    #[test]
    fn pendente_ate_acabar_as_tentativas_vira_expirado() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let rota = espera(&mut servidor, 200, r#"{"status":"pending"}"#)
            .expect(3)
            .create();
        let pasta = tempfile::tempdir().unwrap();
        let guarda = GuardaDoToken::em(pasta.path().join("maquina.json"));
        let fim = registrar(
            &ClienteTenancy::novo(&servidor.url()),
            &guarda,
            &pedido(),
            &rapido(3),
            &sem_dormir,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fim, FimDoRegistro::Expirado);
        rota.assert();
    }

    /// Pede com `codigos` de limite e devolve o fim e o que a tela ouviu.
    fn trocando(url: &str, codigos: u32, janela_aberta: bool) -> (FimDoRegistro, Vec<String>) {
        let pasta = tempfile::tempdir().unwrap();
        let mut ouvido = Vec::new();
        let fim = registrar_trocando_o_vencido(
            &ClienteTenancy::novo(url),
            &GuardaDoToken::em(pasta.path().join("maquina.json")),
            &pedido(),
            &rapido(2),
            &sem_dormir,
            codigos,
            &mut |aviso| {
                ouvido.push(match aviso {
                    Aviso::Codigo(r) => r.pairing_code.clone(),
                    Aviso::Venceu => "venceu".into(),
                });
                janela_aberta
            },
        )
        .unwrap();
        (fim, ouvido)
    }

    #[test]
    fn codigo_vencido_troca_sozinho_avisa_e_para_no_limite() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(&mut servidor, 410, "{}").expect(3).create();
        let (fim, ouvido) = trocando(&servidor.url(), 3, true);
        assert_eq!(fim, FimDoRegistro::Expirado);
        assert_eq!(ouvido, ["R7M2PX", "venceu", "R7M2PX", "venceu", "R7M2PX"]);
    }

    #[test]
    fn janela_fechada_nao_pede_outro_codigo() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(&mut servidor, 410, "{}").expect(1).create();
        let (fim, ouvido) = trocando(&servidor.url(), 3, false);
        assert_eq!(fim, FimDoRegistro::Expirado);
        assert_eq!(ouvido, ["R7M2PX", "venceu"]);
    }

    /// Voltar e escolher outro papel cancela o código de antes, mesmo que alguém o aprove depois.
    #[test]
    fn o_codigo_pedido_com_outro_papel_nao_registra_a_maquina() {
        for ainda_vale_por in [1, 2] {
            let (mut servidor, _codigo) = servidor_com_codigo();
            let _espera = espera(
                &mut servidor,
                200,
                r#"{"status":"approved","machineId":"m1","machineToken":"nvos_m_abc"}"#,
            )
            .create();
            let pasta = tempfile::tempdir().unwrap();
            let guarda = GuardaDoToken::em(pasta.path().join("maquina.json"));
            // Muda antes de perguntar, ou enquanto a resposta vem.
            let vezes = std::cell::Cell::new(0);
            let ainda_vale = || {
                vezes.set(vezes.get() + 1);
                vezes.get() < ainda_vale_por
            };
            let fim = registrar_trocando_o_vencido(
                &ClienteTenancy::novo(&servidor.url()),
                &guarda,
                &pedido(),
                &Espera {
                    ainda_vale: &ainda_vale,
                    ..rapido(3)
                },
                &sem_dormir,
                3,
                &mut |_| true,
            )
            .unwrap();
            assert_eq!(fim, FimDoRegistro::Cancelado);
            assert_eq!(guarda.ler().unwrap(), None);
        }
    }

    #[test]
    fn recusado_nao_troca_sozinho() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(&mut servidor, 403, r#"{"message":"não"}"#)
            .expect(1)
            .create();
        let (fim, ouvido) = trocando(&servidor.url(), 3, true);
        assert_eq!(fim, FimDoRegistro::Negado);
        assert_eq!(ouvido, ["R7M2PX"]);
    }

    #[test]
    fn a_internet_que_pisca_na_espera_nao_perde_a_aprovacao() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let caiu = espera(&mut servidor, 503, "{}").expect(1).create();
        let _aprovou = espera(
            &mut servidor,
            200,
            r#"{"status":"approved","machineId":"m1","machineToken":"nvos_m_abc"}"#,
        )
        .create();
        let (fim, _) = trocando(&servidor.url(), 1, true);
        assert!(matches!(fim, FimDoRegistro::Aprovado { .. }));
        caiu.assert();
    }

    #[test]
    fn aprovado_sem_token_e_erro() {
        let (mut servidor, _codigo) = servidor_com_codigo();
        let _espera = espera(
            &mut servidor,
            200,
            r#"{"status":"approved","machineId":"m1"}"#,
        )
        .create();
        let pasta = tempfile::tempdir().unwrap();
        let guarda = GuardaDoToken::em(pasta.path().join("maquina.json"));
        let erro = registrar(
            &ClienteTenancy::novo(&servidor.url()),
            &guarda,
            &pedido(),
            &rapido(3),
            &sem_dormir,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(erro, ErroDoRegistro::SemToken));
    }

    #[test]
    fn sem_o_modulo_os_o_erro_diz_isso() {
        let mut servidor = mockito::Server::new();
        let _rota = servidor
            .mock("POST", "/os/machines/pair")
            .with_status(404)
            .create();
        let pasta = tempfile::tempdir().unwrap();
        let guarda = GuardaDoToken::em(pasta.path().join("maquina.json"));
        let erro = registrar(
            &ClienteTenancy::novo(&servidor.url()),
            &guarda,
            &pedido(),
            &rapido(3),
            &sem_dormir,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(
            erro,
            ErroDoRegistro::Tenancy(ErroTenancy::SemModulo)
        ));
    }

    #[test]
    fn codigo_aparece_em_dois_blocos() {
        assert_eq!(formatar_codigo("R7M2PX"), "R7M 2PX");
        assert_eq!(formatar_codigo("ABC"), "ABC");
    }
}
