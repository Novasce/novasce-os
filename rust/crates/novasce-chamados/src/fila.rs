//! Pedidos que ainda não chegaram: uma pasta por pedido, com pedido.json e print.png.
//! Todo pedido entra aqui antes de sair, e só sai quando o Tenancy confirma. Por isso o aplicativo
//! fechado no meio do envio não perde nada.
use crate::pedido::{Pedido, Via};
use novasce_casa::arquivo_privado;
use serde::{Deserialize, Serialize};
use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Fila {
    pasta: PathBuf,
}

/// Uma saída que ficou sem resposta. Antes de mandar de novo, os chamados que não estavam em
/// `conhecidos` são conferidos: um deles pode ser este pedido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tentativa {
    pub via: Via,
    pub em: u64,
    /// `None`: a lista de antes não veio.
    #[serde(default)]
    pub conhecidos: Option<Vec<String>>,
}

/// Um chamado que pode ser o pedido que ficou sem resposta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Talvez {
    pub ticket_id: String,
    pub numero: Option<String>,
    pub titulo: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub pedido: Pedido,
    pub tentativa: Option<Tentativa>,
    /// Só a pessoa sabe se já chegou: espera ela dizer.
    pub conferir: Option<Vec<Talvez>>,
    pub recusa: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Guardado {
    texto: String,
    dados_maquina: serde_json::Value,
    #[serde(default)]
    tentativa: Option<Tentativa>,
    #[serde(default)]
    conferir: Option<Vec<Talvez>>,
    #[serde(default)]
    recusa: Option<String>,
}

const PEDIDO: &str = "pedido.json";
const PRINT: &str = "print.png";

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

impl Fila {
    pub fn em(pasta: PathBuf) -> Fila {
        Fila { pasta }
    }

    pub fn da_pessoa(c: &novasce_casa::caminhos::Caminhos) -> Fila {
        Fila::em(c.estado_novasce().join("chamados/fila"))
    }

    fn recusados(&self) -> PathBuf {
        self.pasta.with_file_name("recusados")
    }

    /// Um por vez: a barra e a Ajuda esvaziam a mesma fila. A trava some com o processo.
    /// Espera até `espera`; ocupada, devolve `None`.
    pub fn travar(&self, espera: Duration) -> Option<File> {
        let caminho = self.pasta.with_file_name("fila.trava");
        std::fs::create_dir_all(caminho.parent()?).ok()?;
        let f = File::create(caminho).ok()?;
        let fim = std::time::Instant::now() + espera;
        loop {
            match f.try_lock() {
                Ok(()) => return Some(f),
                Err(TryLockError::WouldBlock) if std::time::Instant::now() < fim => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                Err(_) => return None,
            }
        }
    }

    /// O retrato entra antes do pedido.json: quem lê a fila nunca vê o pedido sem ele.
    pub fn guardar(&self, p: &Pedido) -> io::Result<String> {
        let id = format!("{:032x}", nanos());
        let dir = self.pasta.join(&id);
        let gravado = (|| {
            if let Some(b) = &p.print {
                arquivo_privado::gravar(&dir.join(PRINT), b)?;
            }
            self.gravar(&Item {
                id: id.clone(),
                pedido: p.clone(),
                tentativa: None,
                conferir: None,
                recusa: None,
            })
        })();
        if let Err(e) = gravado {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(id)
    }

    /// Grava o estado do item. O retrato não muda.
    pub fn gravar(&self, i: &Item) -> io::Result<()> {
        let pasta = if i.recusa.is_some() {
            self.recusados()
        } else {
            self.pasta.clone()
        };
        let g = Guardado {
            texto: i.pedido.texto.clone(),
            dados_maquina: i.pedido.dados_maquina.clone(),
            tentativa: i.tentativa.clone(),
            conferir: i.conferir.clone(),
            recusa: i.recusa.clone(),
        };
        let b = serde_json::to_vec_pretty(&g).map_err(io::Error::other)?;
        arquivo_privado::gravar(&pasta.join(&i.id).join(PEDIDO), &b)
    }

    fn ler_um(pasta: &Path, id: String) -> Option<Item> {
        let dir = pasta.join(&id);
        let g: Guardado = serde_json::from_slice(&std::fs::read(dir.join(PEDIDO)).ok()?).ok()?;
        Some(Item {
            id,
            pedido: Pedido {
                texto: g.texto,
                print: std::fs::read(dir.join(PRINT)).ok(),
                dados_maquina: g.dados_maquina,
            },
            tentativa: g.tentativa,
            conferir: g.conferir,
            recusa: g.recusa,
        })
    }

    fn ler(pasta: &Path) -> Vec<Item> {
        let mut ids: Vec<String> = std::fs::read_dir(pasta)
            .map(|it| {
                it.flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        ids.sort();
        ids.into_iter()
            .filter_map(|id| Self::ler_um(pasta, id))
            .collect()
    }

    pub fn itens(&self) -> Vec<Item> {
        Self::ler(&self.pasta)
    }

    /// Os que o Tenancy recusou, inclusive os de versões antigas, que não guardavam o motivo.
    pub fn itens_recusados(&self) -> Vec<Item> {
        let mut l = Self::ler(&self.recusados());
        for i in &mut l {
            i.recusa.get_or_insert_with(String::new);
        }
        l
    }

    pub fn item(&self, id: &str) -> Option<Item> {
        self.itens()
            .into_iter()
            .chain(self.itens_recusados())
            .find(|i| i.id == id)
    }

    /// Tem pedido que a máquina ainda pode mandar sozinha.
    pub fn tem_pendentes(&self) -> bool {
        self.itens().iter().any(|i| i.conferir.is_none())
    }

    /// O retrato sai primeiro: se a pasta não puder ser apagada, ele não fica.
    pub fn remover(&self, id: &str) {
        // Um nome vazio ou com barra apagaria a fila inteira, ou algo fora dela.
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return;
        }
        for pasta in [self.pasta.clone(), self.recusados()] {
            let dir = pasta.join(id);
            let _ = std::fs::remove_file(dir.join(PRINT));
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Recusado pelo Tenancy: sai da fila, mas não é apagado. Meus pedidos mostra.
    pub fn descartar(&self, i: &Item, motivo: &str) {
        let destino = self.recusados();
        let _ = std::fs::create_dir_all(&destino);
        if std::fs::rename(self.pasta.join(&i.id), destino.join(&i.id)).is_ok() {
            let _ = self.gravar(&Item {
                tentativa: None,
                conferir: None,
                recusa: Some(motivo.into()),
                ..i.clone()
            });
        }
    }

    /// A pessoa mandou tentar de novo: volta para a fila como pedido que nunca saiu.
    pub fn devolver(&self, id: &str) -> io::Result<()> {
        let Some(i) = self.item(id) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        if i.recusa.is_some() {
            std::fs::create_dir_all(&self.pasta)?;
            std::fs::rename(self.recusados().join(id), self.pasta.join(id))?;
        }
        self.gravar(&Item {
            tentativa: None,
            conferir: None,
            recusa: None,
            ..i
        })
    }

    /// Retrato de um pedido que não terminou de ser guardado (a máquina desligou no meio).
    pub fn limpar_restos(&self) {
        let agora = nanos();
        for e in std::fs::read_dir(&self.pasta)
            .into_iter()
            .flatten()
            .flatten()
        {
            let nome = e.file_name().to_string_lossy().into_owned();
            let velho = u128::from_str_radix(&nome, 16)
                .is_ok_and(|n| agora.saturating_sub(n) > 600 * 1_000_000_000);
            if velho && !e.path().join(PEDIDO).exists() {
                self.remover(&nome);
            }
        }
    }
}
