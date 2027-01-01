//! Núcleo do Novasce OS: config, contrato com o Tenancy, guarda do token e
//! leituras do sistema. Os binários e os apps em Tauri usam só o que está aqui.

pub mod config;
pub mod conta_da_maquina;
pub mod contrato;
pub mod gravar;
pub mod notas;
pub mod registro;
pub mod saude;
pub mod sistema;
pub mod tenancy;
pub mod token;
pub mod versao;

/// Versão do núcleo, a mesma do Cargo.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod testes {
    #[test]
    fn versao_vem_do_cargo() {
        assert_eq!(super::VERSAO, "0.1.0");
    }
}
