//! A barra do alto: sinais de senhas, ajuda e atualização; Meu dia de manhã; respostas dos chamados; busca.
pub mod atualizacao;
pub mod busca;
pub mod janela;
pub mod manha;
pub mod partida;
#[cfg(target_os = "linux")]
pub mod rede;
pub mod segurada;
pub mod volta;
