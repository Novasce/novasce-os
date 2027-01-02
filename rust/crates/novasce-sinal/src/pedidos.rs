//! Os pedidos que as pessoas puseram na fila desta máquina, numa pasta para quem roda as sessões. Ler
//! `docs/pedir-algo-a-ela.md`.
//!
//! Só traz: não abre sessão, não escolhe o que rodar e não mexe na fila. Nasce desligado (`novasce-pedidos.timer`) e só vale
//! na máquina que trabalha sozinha. O texto é de uma pessoa para uma IA: vai do Tenancy ao arquivo, e a mais lugar nenhum.
use crate::dia::id_de_pedido;
use novasce_core::config::{Config, CONFIG_DA_IMAGEM, CONFIG_DA_MAQUINA};
use novasce_core::contrato::{CartaoDaFila, Papel};
use novasce_core::gravar;
use novasce_core::sistema::{ler_papel, CAMINHO_PAPEL};
use novasce_core::tenancy::{ClienteTenancy, ErroTenancy};
use novasce_core::token::{GuardaDoToken, CAMINHO_DA_MAQUINA};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Um arquivo por pedido, com o id dele no nome. Quem cria a pasta é o serviço: do root, e o grupo `agentes` lê.
pub const PASTA: &str = "/var/lib/novasce-pedidos";
/// Como foi a última leitura. Não é um id de pedido, e por isso não se confunde com um.
pub const ESTADO: &str = "estado.json";
/// Só quem está no grupo da pasta lê.
const MODO: u32 = 0o640;
/// O que espera a vez no Quadro. O que alguém já começou não é mais para pegar.
const ESPERA_A_VEZ: &str = "BACKLOG";
/// O Tenancy corta nos mesmos tamanhos; aqui é para um servidor errado não encher o disco.
const MAIS_PEDIDOS: usize = 50;
const LETRAS_DO_TITULO: usize = 200;
const LETRAS_DO_TEXTO: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pedido {
    /// Volta ao Tenancy em `novasce-sinal dia`, no campo `pedido`.
    pub id: String,
    pub titulo: String,
    pub texto: Option<String>,
    /// De quem é o cartão.
    pub quem: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    /// `em-dia`, `sem-resposta` (a pasta é a da última leitura), `recusado`, `sem-registro` ou `desligada`.
    pub situacao: String,
    /// Segundos de 1970 da última leitura que deu certo. Velha, a pasta pode ter pedido que a pessoa já tirou.
    pub lida_em: Option<i64>,
    pub pedidos: usize,
}

/// Traz a fila uma vez. Devolve a frase do registro só quando algo mudou, sem nada do que está escrito num pedido.
pub fn trazer(raiz: &Path, agora: i64) -> Result<Option<String>, String> {
    let de = |caminho: &str| raiz.join(caminho.trim_start_matches('/'));
    let pasta = de(PASTA);
    if !pasta.is_dir() {
        return Err(format!(
            "Falta a pasta {PASTA}: quem a cria é o serviço novasce-pedidos."
        ));
    }
    let antes = ler_estado(&pasta);
    let (situacao, lida_em, pedidos) = match ler_papel(&de(CAMINHO_PAPEL)) {
        Some(Papel::Autonoma) => da_fila(&de, antes.lida_em, agora)?,
        _ => ("desligada", None, Some(Vec::new())),
    };
    let quantos = match pedidos {
        Some(lista) => {
            guardar(&pasta, &lista).map_err(|e| format!("Não gravei em {PASTA}: {e}"))?
        }
        None => antes.pedidos,
    };
    let novo = Estado {
        situacao: situacao.into(),
        lida_em,
        pedidos: quantos,
    };
    let texto = serde_json::to_vec(&novo).map_err(|e| e.to_string())?;
    gravar::de_uma_vez(&pasta.join(ESTADO), &texto, MODO)
        .map_err(|e| format!("Não gravei em {PASTA}: {e}"))?;
    let mudou = (&antes.situacao, antes.pedidos) != (&novo.situacao, quantos);
    Ok(mudou.then(|| format!("A fila dela: {situacao}, {quantos} esperando.")))
}

type Lida = (&'static str, Option<i64>, Option<Vec<Pedido>>);

/// A situação, a hora da última leitura boa e o que deve ficar na pasta (`None`: o que já está lá).
fn da_fila(
    de: &dyn Fn(&str) -> PathBuf,
    lida_antes: Option<i64>,
    agora: i64,
) -> Result<Lida, String> {
    let config = Config::carregar_de(&de(CONFIG_DA_IMAGEM), &de(CONFIG_DA_MAQUINA))
        .map_err(|e| e.to_string())?;
    let salva = GuardaDoToken::em(de(CAMINHO_DA_MAQUINA))
        .ler()
        .map_err(|e| e.to_string())?;
    let Some(maquina) = salva else {
        return Ok(("sem-registro", None, Some(Vec::new())));
    };
    let fila = ClienteTenancy::novo(&config.tenancy_api).fila(&maquina.machine_token);
    Ok(match fila {
        Ok(cartoes) => ("em-dia", Some(agora), Some(esperam(cartoes))),
        // A rede que falha não apaga o que chegou: a hora diz de quando é.
        // Resposta que não é do Tenancy (a tela de entrar de uma rede) também é não ter resposta.
        Err(ErroTenancy::Rede(_) | ErroTenancy::Http { .. } | ErroTenancy::Formato(_)) => {
            ("sem-resposta", lida_antes, None)
        }
        // Esta máquina não lê mais a fila: o que as pessoas escreveram não fica nela.
        Err(_) => ("recusado", None, Some(Vec::new())),
    })
}

fn esperam(cartoes: Vec<CartaoDaFila>) -> Vec<Pedido> {
    let curto = |t: String, teto| t.chars().take(teto).collect::<String>();
    cartoes
        .into_iter()
        // O id vira nome de arquivo.
        .filter(|c| c.status == ESPERA_A_VEZ && id_de_pedido(&c.id))
        .take(MAIS_PEDIDOS)
        .map(|c| Pedido {
            id: c.id,
            titulo: curto(c.title, LETRAS_DO_TITULO),
            texto: c.description.map(|t| curto(t, LETRAS_DO_TEXTO)),
            quem: c.assignee_name,
        })
        .collect()
}

/// Deixa na pasta exatamente estes: o que saiu da fila sai daqui, e o que não mudou não se regrava.
fn guardar(pasta: &Path, pedidos: &[Pedido]) -> io::Result<usize> {
    for e in fs::read_dir(pasta)? {
        let onde = e?.path();
        let nome = onde.file_name().unwrap_or_default().to_string_lossy();
        let fica = nome == ESTADO || pedidos.iter().any(|p| nome == nome_do(p));
        if !fica && nome.ends_with(".json") {
            fs::remove_file(&onde)?;
        }
    }
    for p in pedidos {
        let onde = pasta.join(nome_do(p));
        let texto = serde_json::to_vec(p)?;
        if fs::read(&onde).ok().as_deref() != Some(&texto) {
            gravar::de_uma_vez(&onde, &texto, MODO)?;
        }
    }
    Ok(pedidos.len())
}

fn nome_do(p: &Pedido) -> String {
    format!("{}.json", p.id)
}

fn ler_estado(pasta: &Path) -> Estado {
    fs::read(pasta.join(ESTADO))
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default()
}
