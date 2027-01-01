//! Os Ajustes da casa: rede, som, letra, conta e atualização, sempre como a pessoa, sem root.
//! Aqui fica o que funciona; a tela (`apps/ajustes`) só mostra.
pub mod atalho;
pub mod atualizacao;
pub mod conta;
pub mod falha;
pub mod letra;
pub mod partes;
pub mod rede;
#[cfg(target_os = "linux")]
pub mod rede_nm;
pub mod som;
pub mod versao;
