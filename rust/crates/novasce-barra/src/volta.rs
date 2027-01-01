//! Quando a barra tenta de novo o que depende da internet. Sem rede nenhuma ela não tenta: quem a acorda
//! é o sistema, na volta. Com rede ligada e sem resposta, ou quando ninguém sabe, segue no mesmo ritmo.
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// De quanto em quanto tempo a fila tenta sair com a internet de pé (o Tenancy pode estar fora).
pub const PASSO: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rodada {
    pub fila: bool,
    pub respostas: bool,
}

/// As respostas são buscadas a cada três passos, e logo que a internet volta.
pub fn rodada(sem_rede: bool, voltou: bool, passo: u32) -> Rodada {
    Rodada {
        fila: !sem_rede,
        respostas: !sem_rede && (voltou || passo % 3 == 1),
    }
}

/// Espera o passo ou a volta da internet, o que vier antes. `true`: foi a volta.
pub fn esperar(volta: &Receiver<()>, passo: Duration) -> bool {
    match volta.recv_timeout(passo) {
        // A rede pode piscar várias vezes: vale por uma.
        Ok(()) => {
            while volta.try_recv().is_ok() {}
            true
        }
        Err(RecvTimeoutError::Timeout) => false,
        Err(RecvTimeoutError::Disconnected) => {
            std::thread::sleep(passo);
            false
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc::channel;

    const NADA: Rodada = Rodada {
        fila: false,
        respostas: false,
    };

    #[test]
    fn sem_rede_nada_bate_na_rede_e_na_volta_sai_tudo() {
        for passo in 0..100 {
            assert_eq!(rodada(true, false, passo), NADA);
        }
        let tudo = Rodada {
            fila: true,
            respostas: true,
        };
        assert_eq!(rodada(false, true, 0), tudo);
        assert_eq!(rodada(false, false, 1), tudo);
        assert!(rodada(false, false, 2).fila && !rodada(false, false, 2).respostas);
    }

    #[test]
    fn a_volta_acorda_na_hora_e_piscar_conta_uma_vez() {
        let (tx, rx) = channel();
        for _ in 0..3 {
            tx.send(()).unwrap();
        }
        assert!(esperar(&rx, Duration::from_secs(60)));
        assert!(!esperar(&rx, Duration::from_millis(1)));
        drop(tx);
        assert!(!esperar(&rx, Duration::from_millis(1)));
    }
}
