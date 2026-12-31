//! O que esta conta já mandou e o que ela respondeu ("Resolveu", "Ainda não"). É o recibo: um pedido
//! só entra aqui depois que o Tenancy confirmou.
use crate::pedido::Via;
use novasce_casa::chamado::MeuChamado;
use novasce_casa::{arquivo_privado, json_atomico};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::PathBuf;

const LIMITE: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Retorno {
    pub resolvido: bool,
    /// O `createdAt` da última resposta que a pessoa tinha visto. Resposta mais nova pergunta de novo.
    #[serde(default)]
    pub ate: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Enviado {
    /// Vazio quando o chamado não nasceu desta fila.
    #[serde(default)]
    pub id_local: String,
    pub ticket_id: String,
    #[serde(default)]
    pub numero: Option<String>,
    #[serde(default)]
    pub texto: String,
    pub via: Via,
    #[serde(default)]
    pub retorno: Option<Retorno>,
}

pub struct Registro {
    pasta: PathBuf,
}

impl Registro {
    pub fn em(pasta: PathBuf) -> Registro {
        Registro { pasta }
    }

    pub fn da_pessoa(c: &novasce_casa::caminhos::Caminhos) -> Registro {
        Registro::em(c.estado_novasce().join("chamados"))
    }

    pub fn ler(&self) -> Vec<Enviado> {
        json_atomico::ler(&self.pasta.join("enviados.json"))
    }

    pub fn por_local(&self, id: &str) -> Option<Enviado> {
        self.ler()
            .into_iter()
            .find(|e| !id.is_empty() && e.id_local == id)
    }

    fn mudar(&self, f: impl FnOnce(&mut Vec<Enviado>)) -> io::Result<()> {
        std::fs::create_dir_all(&self.pasta)?;
        let trava = File::create(self.pasta.join("enviados.trava"))?;
        trava.lock()?;
        let mut l = self.ler();
        f(&mut l);
        let excesso = l.len().saturating_sub(LIMITE);
        l.drain(..excesso);
        let b = serde_json::to_vec_pretty(&l).map_err(io::Error::other)?;
        arquivo_privado::gravar(&self.pasta.join("enviados.json"), &b)
    }

    pub fn anotar(&self, e: &Enviado) -> io::Result<()> {
        self.mudar(|l| {
            l.retain(|x| x.ticket_id != e.ticket_id);
            l.push(e.clone());
        })
    }

    pub fn anotar_retorno(&self, ticket_id: &str, via: Via, r: Retorno) -> io::Result<()> {
        self.mudar(|l| match l.iter_mut().find(|e| e.ticket_id == ticket_id) {
            Some(e) => e.retorno = Some(r),
            None => l.push(Enviado {
                id_local: String::new(),
                ticket_id: ticket_id.into(),
                numero: None,
                texto: String::new(),
                via,
                retorno: Some(r),
            }),
        })
    }

    fn copia(&self, via: Via) -> PathBuf {
        self.pasta.join(match via {
            Via::Pessoa => "respostas-pessoa.json",
            Via::Maquina => "respostas-maquina.json",
        })
    }

    /// A última lista que veio do Tenancy, para ler as respostas sem internet.
    pub fn respostas_guardadas(&self, via: Via) -> Vec<MeuChamado> {
        json_atomico::ler(&self.copia(via))
    }

    pub fn guardar_respostas(&self, via: Via, l: &[MeuChamado]) {
        if let Ok(b) = serde_json::to_vec(l) {
            let _ = arquivo_privado::gravar(&self.copia(via), &b);
        }
    }
}
