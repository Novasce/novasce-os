//! Pedir ajuda: o chamado sai pela pessoa (token no chaveiro) ou pela máquina (sinal local).
//! Sem internet, o pedido fica guardado e sai sozinho depois.
pub mod dados_maquina;
#[cfg(test)]
mod entrega;
pub mod esqueci;
pub mod fila;
pub mod login;
pub mod meus;
pub mod pedido;
pub mod registro;
pub mod respostas;
