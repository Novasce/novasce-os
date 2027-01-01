//! O que está salvo, item por item, nas quatro pastas da pessoa.
//!
//! Só se diz "Salvo" com prova: no Brain e nos Espaços, o git compara com o que está no GitHub; em
//! Documentos, o arquivo é o mesmo que o rclone anotou na última cópia que terminou.
use crate::documentos::listagem;
use crate::estado::{EstadoSync, Item, Motivo, Situacao};
use crate::git::{git_lista, git_ok};
use crate::versoes;
use novasce_casa::caminhos::Caminhos;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Qual {
    Brain,
    Espacos,
    Documentos,
    Downloads,
}

impl Qual {
    pub fn raiz(self, c: &Caminhos) -> PathBuf {
        match self {
            Qual::Brain => c.brain(),
            Qual::Espacos => c.espacos(),
            Qual::Documentos => c.documentos(),
            Qual::Downloads => c.downloads(),
        }
    }
}

/// Do que mais pede a pessoa ao que menos pede: a pasta mostra o pior do que tem dentro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Marca {
    DuasVersoes,
    SoAqui,
    NaoSei,
    EsperaRede,
    Subindo,
    Salvo,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemPasta {
    /// Dentro da pasta, com barra. É o que volta para abrir.
    pub caminho: String,
    pub nome: String,
    /// A pasta em que está, para quem não está na primeira camada.
    pub dentro_de: Option<String>,
    pub e_pasta: bool,
    pub marca: Marca,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pasta {
    pub existe: bool,
    pub itens: Vec<ItemPasta>,
    /// Quantos pedem atenção além dos que couberam na lista.
    pub fora_da_lista: usize,
    pub frase: String,
}

/// O que a pasta sabe de cada arquivo que não está salvo, e o que há na primeira camada.
struct Conferida {
    pendentes: BTreeMap<String, Marca>,
    /// Apagados aqui e ainda não lá: contam na frase, mas não há o que listar.
    apagados: usize,
    /// O que nunca vai para a nuvem (ignorados, atalhos): só marca o próprio item.
    nunca: HashSet<String>,
    /// Pastas da primeira camada com algo que a nuvem conhece.
    conhecidas: HashSet<String>,
    /// Cópias que já aparecem dentro da nota delas.
    escondidos: HashSet<String>,
}

/// Quantos itens com algo a dizer cabem antes da lista normal.
const ATENCAO: usize = 200;

fn escondido(caminho: &str) -> bool {
    caminho.split('/').any(|p| p.starts_with('.'))
}

fn nome_de(caminho: &str) -> (String, Option<String>) {
    match caminho.rsplit_once('/') {
        Some((p, n)) => (versoes::para_a_tela(n), Some(versoes::para_a_tela(p))),
        None => (versoes::para_a_tela(caminho), None),
    }
}

fn listar(raiz: &Path, c: &Conferida) -> (Vec<ItemPasta>, usize) {
    let mut atencao: Vec<(&String, Marca)> = c
        .pendentes
        .iter()
        .filter(|(p, _)| !escondido(p))
        .map(|(p, m)| (p, *m))
        .collect();
    atencao.sort_by_key(|(_, m)| *m);
    // Os que passam da conta ainda aparecem se estão na primeira camada.
    let fora = atencao
        .iter()
        .skip(ATENCAO)
        .filter(|(p, _)| p.contains('/'))
        .count();
    atencao.truncate(ATENCAO);
    let mut itens: Vec<ItemPasta> = atencao
        .iter()
        .map(|(p, m)| {
            let (nome, dentro_de) = nome_de(p);
            ItemPasta {
                caminho: (*p).clone(),
                nome,
                dentro_de,
                e_pasta: false,
                marca: *m,
            }
        })
        .collect();
    let ja: HashSet<&String> = atencao.iter().map(|(p, _)| *p).collect();
    let mut pior: HashMap<&str, Marca> = HashMap::new();
    for (p, m) in &c.pendentes {
        if let Some((topo, _)) = p.split_once('/') {
            let x = pior.entry(topo).or_insert(*m);
            *x = (*x).min(*m);
        }
    }
    let mut resto: Vec<ItemPasta> = std::fs::read_dir(raiz)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let caminho = e.file_name().to_string_lossy().into_owned();
            if escondido(&caminho) || ja.contains(&caminho) || c.escondidos.contains(&caminho) {
                return None;
            }
            let e_pasta = e.file_type().is_ok_and(|t| t.is_dir());
            let marca = if let Some(m) = c.pendentes.get(&caminho) {
                *m
            } else if c.nunca.contains(&caminho) {
                Marca::SoAqui
            } else if let Some(m) = pior.get(caminho.as_str()) {
                *m
            } else if e_pasta && !c.conhecidas.contains(&caminho) {
                // Pasta vazia, ou só com o que não sobe.
                Marca::SoAqui
            } else {
                Marca::Salvo
            };
            Some(ItemPasta {
                nome: versoes::para_a_tela(&caminho),
                caminho,
                dentro_de: None,
                e_pasta,
                marca,
            })
        })
        .collect();
    resto.sort_by_cached_key(|i| (!i.e_pasta, i.nome.to_lowercase()));
    itens.extend(resto);
    (itens, fora)
}

/// "às 14:05", "ontem às 14:05" ou "em 28/12 às 09:00", na hora do lugar.
pub fn quando(rfc: &str, agora: chrono::DateTime<chrono::Local>) -> Option<String> {
    let q = rfc
        .parse::<chrono::DateTime<chrono::Utc>>()
        .ok()?
        .with_timezone(&chrono::Local);
    let hora = q.format("%H:%M");
    Some(match (agora.date_naive() - q.date_naive()).num_days() {
        i64::MIN..=0 => format!("às {hora}"),
        1 => format!("ontem às {hora}"),
        _ => format!("em {} às {hora}", q.format("%d/%m")),
    })
}

/// "desde 14:05", para o que começou e ainda dura.
fn desde(rfc: Option<&str>, agora: chrono::DateTime<chrono::Local>) -> String {
    match rfc.and_then(|r| quando(r, agora)) {
        Some(q) => format!(" desde {}", q.strip_prefix("às ").unwrap_or(&q)),
        None => String::new(),
    }
}

/// O que se pode acreditar do serviço que faz a cópia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Servico {
    /// Fora do ar, ou calado há tempo demais: o último recado dele não vale.
    Calado,
    /// Acabou de abrir e ainda não terminou a primeira volta.
    Comecando,
    Responde,
}

/// Uma volta dele leva uns minutos, e uma cópia grande dá notícia no caminho.
const CALADO_MINUTOS: i64 = 30;

impl Servico {
    pub fn ler(c: &Caminhos, e: &EstadoSync, agora: chrono::DateTime<chrono::Local>) -> Servico {
        let Some(abriu) = crate::estado::vivo_desde(c) else {
            return Servico::Calado;
        };
        let falou = e
            .visto
            .as_deref()
            .and_then(|v| v.parse::<chrono::DateTime<chrono::Utc>>().ok());
        let ha_pouco =
            |t: chrono::DateTime<chrono::Utc>| (agora.to_utc() - t).num_minutes() < CALADO_MINUTOS;
        match falou {
            Some(f) if f >= abriu && ha_pouco(f) => Servico::Responde,
            Some(f) if f >= abriu => Servico::Calado,
            _ if ha_pouco(abriu) => Servico::Comecando,
            _ => Servico::Calado,
        }
    }
}

/// O que dizer do que ainda não subiu, conforme o que o serviço contou por último.
fn marca_do_que_falta(item: &Item, s: Servico) -> Marca {
    match s {
        Servico::Calado => return Marca::NaoSei,
        Servico::Comecando => return Marca::Subindo,
        Servico::Responde => {}
    }
    match (item.estado, item.motivo) {
        (Situacao::Problema, Some(Motivo::SemRede)) => Marca::EsperaRede,
        (Situacao::Problema, Some(Motivo::Senha)) => Marca::Subindo,
        (Situacao::Problema | Situacao::Desligado, _) => Marca::SoAqui,
        _ => Marca::Subindo,
    }
}

/// `faltam`: quantos arquivos ainda não subiram.
fn frase_da_copia(
    item: &Item,
    s: Servico,
    faltam: usize,
    visto: Option<&str>,
    agora: chrono::DateTime<chrono::Local>,
) -> String {
    const CONFERINDO: &str = "Conferindo com a nuvem. Pode continuar trabalhando.";
    match s {
        Servico::Calado => {
            return format!(
                "Não sei se está tudo salvo: a cópia não responde{}.",
                desde(visto, agora)
            )
        }
        Servico::Comecando => return CONFERINDO.into(),
        Servico::Responde => {}
    }
    match (item.estado, item.motivo) {
        (Situacao::Problema, Some(Motivo::SemRede)) => format!(
            "Sem internet{}. O que mudar aqui sobe quando ela voltar.",
            desde(item.desde.as_deref(), agora)
        ),
        (Situacao::Problema, _) => item
            .mensagem
            .clone()
            .unwrap_or_else(|| "A cópia parou. O que está aqui continua aqui.".into()),
        _ if faltam == 1 => "Subindo 1 arquivo. Pode continuar trabalhando.".into(),
        _ if faltam > 1 => format!("Subindo {faltam} arquivos. Pode continuar trabalhando."),
        (Situacao::Salvo, _) => match item.quando.as_deref().and_then(|q| quando(q, agora)) {
            Some(q) => format!("Tudo salvo. Última cópia {q}."),
            None => "Tudo salvo.".into(),
        },
        _ => CONFERINDO.into(),
    }
}

fn nao_existe(frase: &str) -> Pasta {
    Pasta {
        existe: false,
        itens: vec![],
        fora_da_lista: 0,
        frase: frase.into(),
    }
}

/// O que mudou aqui e ainda não está no GitHub: na pasta e nos commits que não subiram.
struct Pendencias {
    mudados: Vec<String>,
    apagados: Vec<String>,
    ignorados: Vec<String>,
}

fn pendencias(repo: &Path) -> Result<Pendencias, String> {
    let mut p = Pendencias {
        mudados: vec![],
        apagados: vec![],
        ignorados: vec![],
    };
    for l in git_lista(
        repo,
        &[
            "status",
            "--porcelain",
            "-z",
            "-uall",
            "--no-renames",
            "--ignored=matching",
        ],
    )? {
        let (Some(marca), Some(caminho)) = (l.get(..2), l.get(3..)) else {
            continue;
        };
        let caminho = caminho.trim_end_matches('/').to_string();
        match marca {
            "!!" => p.ignorados.push(caminho),
            m if m.contains('D') => p.apagados.push(caminho),
            _ => p.mudados.push(caminho),
        }
    }
    let ramo = git_ok(repo, &["symbolic-ref", "--short", "HEAD"])?;
    if git_ok(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
        // Pasta nova, sem nenhum commit: o `status` já disse tudo.
        return Ok(p);
    }
    let remoto = format!("refs/remotes/origin/{ramo}");
    let subiu = git_ok(repo, &["rev-parse", "--verify", "-q", &remoto]).is_ok();
    let campos = if subiu {
        git_lista(
            repo,
            &[
                "diff",
                "--name-status",
                "-z",
                "--no-renames",
                &format!("{remoto}...HEAD"),
            ],
        )?
    } else {
        // Nunca subiu nada: tudo o que está guardado falta subir.
        git_lista(repo, &["ls-tree", "-r", "-z", "--name-only", "HEAD"])?
            .into_iter()
            .flat_map(|c| ["A".to_string(), c])
            .collect()
    };
    for par in campos.chunks(2) {
        if let [marca, caminho] = par {
            if marca == "D" {
                p.apagados.push(caminho.clone());
            } else {
                p.mudados.push(caminho.clone());
            }
        }
    }
    Ok(p)
}

fn conferir_brain(raiz: &Path, item: &Item, s: Servico) -> Result<Conferida, String> {
    let p = pendencias(raiz)?;
    let falta = marca_do_que_falta(item, s);
    let mut pendentes: BTreeMap<String, Marca> =
        p.mudados.into_iter().map(|c| (c, falta)).collect();
    let apagados: HashSet<String> = p
        .apagados
        .into_iter()
        .filter(|c| !pendentes.contains_key(c))
        .collect();
    pendentes.retain(|c, _| raiz.join(c).symlink_metadata().is_ok());
    for r in &item.retidos {
        if let Some(m) = pendentes.get_mut(r) {
            *m = Marca::SoAqui;
        }
    }
    let duvidas = versoes::em_duvida(raiz)?;
    let mut escondidos = HashSet::new();
    for (nota, copias) in duvidas {
        for c in copias {
            pendentes.remove(&c);
            escondidos.insert(c);
        }
        pendentes.insert(nota, Marca::DuasVersoes);
    }
    let conhecidas = git_lista(raiz, &["ls-files", "-z"])?
        .iter()
        .filter_map(|c| c.split_once('/').map(|(t, _)| t.to_string()))
        .collect();
    Ok(Conferida {
        pendentes,
        apagados: apagados.len(),
        nunca: p.ignorados.into_iter().collect(),
        conhecidas,
        escondidos,
    })
}

fn quantos(c: &Conferida) -> usize {
    c.apagados
        + c.pendentes
            .values()
            .filter(|m| matches!(m, Marca::Subindo | Marca::EsperaRede | Marca::NaoSei))
            .count()
}

fn ler_brain(
    c: &Caminhos,
    e: &EstadoSync,
    s: Servico,
    agora: chrono::DateTime<chrono::Local>,
) -> Pasta {
    let raiz = c.brain();
    if !raiz.join(".git").exists() {
        return nao_existe("O brain ainda não foi criado. Abra o Começar.");
    }
    let Ok(conferida) = conferir_brain(&raiz, &e.brain, s) else {
        return sem_resposta(&raiz, "Não sei o que está salvo: o brain não respondeu.");
    };
    let duas = conferida
        .pendentes
        .values()
        .filter(|m| **m == Marca::DuasVersoes)
        .count();
    let frase = if duas > 0 {
        crate::estado::frase_duas_versoes(duas)
    } else {
        frase_da_copia(&e.brain, s, quantos(&conferida), e.visto.as_deref(), agora)
    };
    let (itens, fora_da_lista) = listar(&raiz, &conferida);
    Pasta {
        existe: true,
        itens,
        fora_da_lista,
        frase,
    }
}

/// A pasta está ali, mas quem sabe dela não respondeu: mostra os nomes e não inventa estado.
fn sem_resposta(raiz: &Path, frase: &str) -> Pasta {
    let mut itens = listar(raiz, &vazia()).0;
    for i in &mut itens {
        i.marca = Marca::NaoSei;
    }
    Pasta {
        existe: true,
        itens,
        fora_da_lista: 0,
        frase: frase.into(),
    }
}

fn vazia() -> Conferida {
    Conferida {
        pendentes: BTreeMap::new(),
        apagados: 0,
        nunca: HashSet::new(),
        conhecidas: HashSet::new(),
        escondidos: HashSet::new(),
    }
}

/// Os espaços vêm do GitHub e ninguém os envia por aqui: o que muda neles fica só neste computador.
fn ler_espacos(c: &Caminhos) -> Pasta {
    let raiz = c.espacos();
    if !raiz.is_dir() {
        return nao_existe("Nenhum espaço neste computador ainda. Traga pelo Começar.");
    }
    let mut itens = listar(&raiz, &vazia()).0;
    itens.retain(|i| i.e_pasta);
    for i in &mut itens {
        let r = raiz.join(&i.caminho);
        i.marca = if !r.join(".git").exists() {
            Marca::SoAqui
        } else {
            match pendencias(&r) {
                Ok(p) if p.mudados.is_empty() && p.apagados.is_empty() => Marca::Salvo,
                Ok(_) => Marca::SoAqui,
                Err(_) => Marca::NaoSei,
            }
        };
    }
    let so_aqui = itens.iter().filter(|i| i.marca == Marca::SoAqui).count();
    let frase = if itens.is_empty() {
        "Nenhum espaço neste computador ainda. Traga pelo Começar.".into()
    } else if so_aqui == 1 {
        "Um espaço tem mudança só neste computador. Ela não sobe sozinha.".into()
    } else if so_aqui > 1 {
        format!("{so_aqui} espaços têm mudança só neste computador. Ela não sobe sozinha.")
    } else if itens.iter().any(|i| i.marca == Marca::NaoSei) {
        "Não sei se está tudo salvo: um espaço não respondeu.".into()
    } else {
        "Os espaços estão no GitHub. O que você mudar neles não sobe sozinho.".into()
    };
    Pasta {
        existe: true,
        itens,
        fora_da_lista: 0,
        frase,
    }
}

/// Mais arquivos que isto não se conferem um a um de cada vez que a janela lê.
const MUITOS: usize = 100_000;

/// Todos os arquivos da pasta, com tamanho e hora. `None` se há arquivos demais.
fn percorrer(raiz: &Path) -> Option<Vec<(String, std::fs::Metadata)>> {
    let mut achados = Vec::new();
    let mut fila = vec![(raiz.to_path_buf(), String::new())];
    while let Some((pasta, prefixo)) = fila.pop() {
        for e in std::fs::read_dir(&pasta).into_iter().flatten().flatten() {
            let caminho = format!("{prefixo}{}", e.file_name().to_string_lossy());
            // Não segue atalho: a cópia também não segue.
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                fila.push((e.path(), format!("{caminho}/")));
            } else {
                achados.push((caminho, m));
                if achados.len() > MUITOS {
                    return None;
                }
            }
        }
    }
    Some(achados)
}

/// Rascunho de editor e trava de programa: a cópia pula (`documentos::FILTROS`) e a tela também.
fn passageiro(caminho: &str) -> bool {
    let n = caminho.rsplit('/').next().unwrap_or(caminho);
    n.starts_with("~$") || n.ends_with(".tmp")
}

fn conferir_documentos(
    raiz: &Path,
    cache: &Path,
    maquina: &str,
    falta: Marca,
) -> Option<Conferida> {
    let copiados = listagem(cache).unwrap_or_default();
    let mut c = vazia();
    let todos = percorrer(raiz)?;
    let nomes: HashSet<&str> = todos.iter().map(|(p, _)| p.as_str()).collect();
    for (caminho, m) in &todos {
        if escondido(caminho) || passageiro(caminho) {
            c.escondidos.insert(caminho.clone());
            continue;
        }
        if let Some((topo, _)) = caminho.split_once('/') {
            c.conhecidas.insert(topo.into());
        }
        if !m.is_file() {
            c.nunca.insert(caminho.clone());
            continue;
        }
        if let Some(original) = original_da_copia(caminho, maquina) {
            if nomes.contains(original.as_str()) {
                c.escondidos.insert(caminho.clone());
                c.pendentes.insert(original, Marca::DuasVersoes);
                continue;
            }
        }
        let igual = copiados.get(caminho).is_some_and(|(tamanho, ms)| {
            let agora = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
            *tamanho == m.len() && agora.is_some_and(|a| (a - ms).abs() <= 1)
        });
        if !igual {
            c.pendentes.entry(caminho.clone()).or_insert(falta);
        }
    }
    Some(c)
}

/// "rel.notebook-ana1.pdf" é a cópia que o rclone guardou de "rel.pdf" quando os dois lados mudaram.
fn original_da_copia(caminho: &str, maquina: &str) -> Option<String> {
    let (pasta, nome) = match caminho.rsplit_once('/') {
        Some((p, n)) => (format!("{p}/"), n),
        None => (String::new(), caminho),
    };
    let i = nome.rfind(&format!(".{maquina}"))?;
    let resto = &nome[i + 1 + maquina.len()..];
    let numero = resto.len() - resto.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let ext = &resto[numero..];
    (i > 0 && numero > 0 && (ext.is_empty() || ext.starts_with('.')))
        .then(|| format!("{pasta}{}{ext}", &nome[..i]))
}

fn ler_documentos(
    c: &Caminhos,
    e: &EstadoSync,
    s: Servico,
    maquina: &str,
    agora: chrono::DateTime<chrono::Local>,
) -> Pasta {
    let raiz = c.documentos();
    if !raiz.is_dir() {
        return nao_existe("A pasta Documentos ainda não existe.");
    }
    let desligado = s == Servico::Responde && e.documentos.estado == Situacao::Desligado;
    let cache = crate::documentos::cache_bisync_padrao(&c.casa);
    let falta = marca_do_que_falta(&e.documentos, s);
    let Some(conferida) = conferir_documentos(&raiz, &cache, maquina, falta) else {
        return sem_resposta(
            &raiz,
            "Não sei dizer arquivo por arquivo: Documentos tem arquivos demais para conferir aqui.",
        );
    };
    let duas = conferida
        .pendentes
        .values()
        .filter(|m| **m == Marca::DuasVersoes)
        .count();
    let frase = if desligado {
        "Documentos ainda não vai para a nuvem. Para ligar, abra o Começar.".into()
    } else if duas == 1 {
        "Um documento tem duas versões, lado a lado na pasta. Nada foi apagado.".into()
    } else if duas > 1 {
        format!("{duas} documentos têm duas versões, lado a lado na pasta. Nada foi apagado.")
    } else {
        frase_da_copia(
            &e.documentos,
            s,
            quantos(&conferida),
            e.visto.as_deref(),
            agora,
        )
    };
    let (itens, fora_da_lista) = listar(&raiz, &conferida);
    Pasta {
        existe: true,
        itens,
        fora_da_lista,
        frase,
    }
}

fn ler_downloads(c: &Caminhos) -> Pasta {
    let raiz = c.downloads();
    let mut itens = listar(&raiz, &vazia()).0;
    for i in &mut itens {
        i.marca = Marca::SoAqui;
    }
    Pasta {
        existe: raiz.is_dir(),
        itens,
        fora_da_lista: 0,
        frase: "Downloads não vai para a nuvem. O que for para guardar, mude para Documentos."
            .into(),
    }
}

pub fn ler(c: &Caminhos, qual: Qual, maquina: &str) -> Pasta {
    let e: EstadoSync = novasce_casa::json_atomico::ler(&crate::estado::caminho(c));
    let agora = chrono::Local::now();
    let s = Servico::ler(c, &e, agora);
    match qual {
        Qual::Brain => ler_brain(c, &e, s, agora),
        Qual::Espacos => ler_espacos(c),
        Qual::Documentos => ler_documentos(c, &e, s, maquina, agora),
        Qual::Downloads => ler_downloads(c),
    }
}

/// O que o gerenciador de arquivos mostra: a pasta aberta, ou o arquivo escolhido dentro da dele.
/// Nunca abre o arquivo em si, e nada fora da pasta serve.
pub fn args_abrir(c: &Caminhos, qual: Qual, caminhos: &[String]) -> Option<Vec<String>> {
    let raiz = qual.raiz(c);
    let mut alvos = Vec::new();
    for p in caminhos {
        let dentro = Path::new(p)
            .components()
            .all(|x| matches!(x, std::path::Component::Normal(_)));
        let alvo = raiz.join(p);
        if !dentro || alvo.symlink_metadata().is_err() {
            return None;
        }
        alvos.push(alvo);
    }
    let texto = |p: &Path| p.to_string_lossy().into_owned();
    Some(match alvos.as_slice() {
        [] if raiz.is_dir() => vec!["dolphin".into(), texto(&raiz)],
        [] => return None,
        [um] if um.symlink_metadata().is_ok_and(|m| m.is_dir()) => {
            vec!["dolphin".into(), texto(um)]
        }
        _ => ["dolphin".to_string(), "--select".to_string()]
            .into_iter()
            .chain(alvos.iter().map(|p| texto(p)))
            .collect(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::brain::{sincronizar_brain, Achado, Varredura};
    use crate::estado::{com_memoria, do_resumo_brain, problema, segurar_vivo};
    use novasce_casa::json_atomico;

    struct Limpa;
    impl Varredura for Limpa {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            Ok(vec![])
        }
    }

    struct Casa {
        d: tempfile::TempDir,
        c: Caminhos,
        vivo: Option<std::fs::File>,
    }

    fn g(dir: &Path, args: &[&str]) {
        git_ok(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    impl Casa {
        /// Uma conta com o brain ligado a um GitHub de mentira e o serviço de pé.
        fn nova() -> Casa {
            let d = tempfile::tempdir().unwrap();
            let c = Caminhos::em(d.path());
            std::fs::create_dir_all(&c.casa).unwrap();
            g(d.path(), &["init", "-q", "--bare", "-b", "main", "r.git"]);
            let r = d.path().join("r.git");
            g(&c.casa, &["clone", "-q", r.to_str().unwrap(), "Brain"]);
            let b = c.brain();
            g(&b, &["symbolic-ref", "HEAD", "refs/heads/main"]);
            g(&b, &["config", "user.name", "Teste"]);
            g(&b, &["config", "user.email", "t@t"]);
            let vivo = Some(segurar_vivo(&c).unwrap());
            Casa { d, c, vivo }
        }
        fn nota(&self, nome: &str, texto: &str) {
            let p = self.c.brain().join(nome);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, texto).unwrap();
        }
        /// Uma volta do serviço no brain, como em `main.rs`.
        fn volta(&self) {
            let agora = chrono::Utc::now().to_rfc3339();
            let r = sincronizar_brain(&self.c.brain(), "notebook-ana", &Limpa, &agora);
            self.gravar(|e| {
                e.brain = com_memoria(&e.brain, do_resumo_brain(&r, &agora), &agora);
            });
        }
        fn gravar(&self, f: impl FnOnce(&mut EstadoSync)) {
            let p = crate::estado::caminho(&self.c);
            let mut e: EstadoSync = json_atomico::ler(&p);
            f(&mut e);
            e.visto = Some(chrono::Utc::now().to_rfc3339());
            json_atomico::gravar(&p, &e).unwrap();
        }
        fn ver(&self, q: Qual) -> (Vec<(String, Marca)>, String) {
            let p = ler(&self.c, q, "notebook-ana");
            (
                p.itens.into_iter().map(|i| (i.caminho, i.marca)).collect(),
                p.frase,
            )
        }
    }

    fn par(nome: &str, m: Marca) -> (String, Marca) {
        (nome.to_string(), m)
    }

    #[test]
    fn brain_salvo_subindo_e_sem_rede() {
        let casa = Casa::nova();
        casa.nota("diário/hoje.md", "a\n");
        casa.nota("plano.md", "a\n");
        // O serviço abriu e ainda não falou: nada de "Salvo" antes da hora.
        let (itens, frase) = casa.ver(Qual::Brain);
        assert!(itens.iter().all(|(_, m)| *m != Marca::Salvo), "{itens:?}");
        assert_eq!(frase, "Conferindo com a nuvem. Pode continuar trabalhando.");

        casa.volta();
        let (itens, frase) = casa.ver(Qual::Brain);
        assert_eq!(
            itens,
            [par("diário", Marca::Salvo), par("plano.md", Marca::Salvo)]
        );
        assert!(frase.starts_with("Tudo salvo. Última cópia às "), "{frase}");

        casa.nota("diário/hoje.md", "b\n");
        let (itens, frase) = casa.ver(Qual::Brain);
        assert_eq!(
            itens,
            [
                par("diário/hoje.md", Marca::Subindo),
                par("diário", Marca::Subindo),
                par("plano.md", Marca::Salvo)
            ]
        );
        assert_eq!(frase, "Subindo 1 arquivo. Pode continuar trabalhando.");

        // Sem rede a nota vira commit aqui, e continua esperando.
        std::fs::rename(casa.d.path().join("r.git"), casa.d.path().join("longe")).unwrap();
        casa.volta();
        casa.gravar(|e| e.brain.motivo = Some(Motivo::SemRede));
        let (itens, frase) = casa.ver(Qual::Brain);
        assert_eq!(itens[0], par("diário/hoje.md", Marca::EsperaRede));
        assert_eq!(itens[2], par("plano.md", Marca::Salvo));
        assert!(
            frase.starts_with("Sem internet desde ") && frase.ends_with("sobe quando ela voltar."),
            "{frase}"
        );
    }

    #[test]
    fn nota_apagada_conta_ate_o_github_saber() {
        let casa = Casa::nova();
        casa.nota("a.md", "a\n");
        casa.nota("b.md", "b\n");
        casa.volta();
        std::fs::remove_file(casa.c.brain().join("a.md")).unwrap();
        assert_eq!(
            casa.ver(Qual::Brain).1,
            "Subindo 1 arquivo. Pode continuar trabalhando."
        );
        casa.volta();
        assert!(casa.ver(Qual::Brain).1.starts_with("Tudo salvo."));
    }

    #[test]
    fn com_o_servico_fora_do_ar_a_tela_diz_que_nao_sabe() {
        let mut casa = Casa::nova();
        casa.nota("a.md", "a\n");
        casa.volta();
        casa.nota("b.md", "b\n");
        // Solta a trava, e não só fecha o arquivo: um `git` que outro teste abre neste instante herda uma
        // cópia dele, e por um momento o serviço ainda pareceria de pé.
        casa.vivo.take().unwrap().unlock().unwrap();
        let (itens, frase) = casa.ver(Qual::Brain);
        // O que o GitHub já tem, tem; do resto não se sabe.
        assert_eq!(
            itens,
            [par("b.md", Marca::NaoSei), par("a.md", Marca::Salvo)]
        );
        assert!(
            frase.starts_with("Não sei se está tudo salvo: a cópia não responde desde "),
            "{frase}"
        );
        // Com o git sem responder, nem isso.
        std::fs::write(casa.c.brain().join(".git/HEAD"), "lixo").unwrap();
        let (itens, frase) = casa.ver(Qual::Brain);
        assert!(itens.iter().all(|(_, m)| *m == Marca::NaoSei) && itens.len() == 2);
        assert_eq!(frase, "Não sei o que está salvo: o brain não respondeu.");
    }

    #[test]
    fn servico_calado_ha_muito_tempo_nao_vale() {
        let casa = Casa::nova();
        let agora = chrono::Local::now();
        let e = |min: i64| EstadoSync {
            visto: Some((agora.to_utc() - chrono::Duration::minutes(min)).to_rfc3339()),
            ..Default::default()
        };
        let abriu = |min: u64| {
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(min * 60);
            casa.vivo.as_ref().unwrap().set_modified(t).unwrap();
        };
        abriu(120);
        assert_eq!(Servico::ler(&casa.c, &e(2), agora), Servico::Responde);
        assert_eq!(Servico::ler(&casa.c, &e(45), agora), Servico::Calado);
        assert_eq!(Servico::ler(&casa.c, &e(300), agora), Servico::Calado);
        abriu(1);
        assert_eq!(Servico::ler(&casa.c, &e(300), agora), Servico::Comecando);
    }

    #[test]
    fn duas_versoes_vem_primeiro_e_uma_vez_so() {
        let casa = Casa::nova();
        casa.nota("notas/a.md", "base\n");
        casa.nota("z.md", "z\n");
        casa.volta();
        let outro = casa.d.path().join("outro");
        g(casa.d.path(), &["clone", "-q", "r.git", "outro"]);
        std::fs::write(outro.join("notas/a.md"), "de lá\n").unwrap();
        g(
            &outro,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@t",
                "commit",
                "-qam",
                "Salvo de celular em t",
            ],
        );
        g(&outro, &["push", "-q", "origin", "HEAD:main"]);
        casa.nota("notas/a.md", "daqui\n");
        casa.volta();
        casa.nota("z.md", "z2\n");
        let (itens, frase) = casa.ver(Qual::Brain);
        assert_eq!(
            itens,
            [
                par("notas/a.md", Marca::DuasVersoes),
                par("z.md", Marca::Subindo),
                par("notas", Marca::DuasVersoes),
            ]
        );
        assert_eq!(
            frase,
            "Uma nota do Brain tem duas versões. Ela espera você, sem pressa."
        );
        let n = versoes::ler_nota(&casa.c.brain(), "notebook-ana", "notas/a.md")
            .unwrap()
            .unwrap();
        assert_eq!(n.versoes[1].titulo, "A do celular");
    }

    #[test]
    fn arquivo_com_cara_de_senha_aparece_como_so_aqui() {
        let casa = Casa::nova();
        casa.nota("a.md", "a\n");
        casa.volta();
        casa.nota("acesso.md", "chave\n");
        let frase = "acesso.md parece ter uma senha e ficou só neste computador.";
        casa.gravar(|e| {
            e.brain = Item {
                retidos: vec!["acesso.md".into()],
                ..problema(Motivo::Senha, frase)
            }
        });
        let (itens, dita) = casa.ver(Qual::Brain);
        assert_eq!(itens[0], par("acesso.md", Marca::SoAqui));
        assert_eq!(dita, frase);
    }

    /// A anotação do rclone, com o tamanho e a hora que o arquivo tem agora.
    fn anotar(c: &Caminhos, nomes: &[&str]) {
        let cache = crate::documentos::cache_bisync_padrao(&c.casa);
        std::fs::create_dir_all(&cache).unwrap();
        let mut t = String::from("# bisync listing v1 from x\n");
        for n in nomes {
            let m = c.documentos().join(n).metadata().unwrap();
            let hora: chrono::DateTime<chrono::Utc> = m.modified().unwrap().into();
            t += &format!(
                "- {:8} - - {} \"{n}\"\n",
                m.len(),
                hora.format("%Y-%m-%dT%H:%M:%S%.9f%z")
            );
        }
        std::fs::write(cache.join("a..b.path1.lst"), t).unwrap();
    }

    #[test]
    fn documentos_seguem_a_anotacao_do_rclone() {
        let casa = Casa::nova();
        let docs = casa.c.documentos();
        std::fs::create_dir_all(docs.join("sub")).unwrap();
        for n in [
            "a.pdf",
            "rel.pdf",
            "rel.notebook-ana1.pdf",
            "sub/b.txt",
            "~$x.docx",
        ] {
            std::fs::write(docs.join(n), n).unwrap();
        }
        casa.gravar(|_| {});
        let (itens, frase) = casa.ver(Qual::Documentos);
        assert!(
            itens
                .iter()
                .all(|(_, m)| *m != Marca::Salvo && *m != Marca::Subindo),
            "{itens:?}"
        );
        assert_eq!(
            frase,
            "Documentos ainda não vai para a nuvem. Para ligar, abra o Começar."
        );

        anotar(&casa.c, &["a.pdf", "rel.pdf", "sub/b.txt"]);
        let agora = chrono::Utc::now().to_rfc3339();
        casa.gravar(|e| {
            e.documentos = Item {
                estado: Situacao::Salvo,
                quando: Some(agora),
                ..Item::default()
            }
        });
        let (itens, frase) = casa.ver(Qual::Documentos);
        assert_eq!(
            itens,
            [
                par("rel.pdf", Marca::DuasVersoes),
                par("sub", Marca::Salvo),
                par("a.pdf", Marca::Salvo)
            ]
        );
        assert_eq!(
            frase,
            "Um documento tem duas versões, lado a lado na pasta. Nada foi apagado."
        );

        std::fs::remove_file(docs.join("rel.notebook-ana1.pdf")).unwrap();
        std::fs::write(docs.join("sub/b.txt"), "mudou").unwrap();
        let (itens, frase) = casa.ver(Qual::Documentos);
        assert_eq!(itens[0], par("sub/b.txt", Marca::Subindo));
        assert_eq!(frase, "Subindo 1 arquivo. Pode continuar trabalhando.");
    }

    #[test]
    fn copia_de_documento_so_com_o_nome_desta_maquina() {
        let f = |n: &str| original_da_copia(n, "notebook-ana");
        assert_eq!(f("x/rel.notebook-ana12.pdf").as_deref(), Some("x/rel.pdf"));
        assert_eq!(f("LEIA.notebook-ana1").as_deref(), Some("LEIA"));
        for n in [
            "rel.v2.pdf",
            "rel.notebook-ana.pdf",
            "rel.notebook-ana1x.pdf",
            ".notebook-ana1.pdf",
        ] {
            assert_eq!(f(n), None, "{n}");
        }
    }

    #[test]
    fn espacos_e_downloads_nao_prometem_o_que_ninguem_faz() {
        let casa = Casa::nova();
        assert!(!ler(&casa.c, Qual::Espacos, "m").existe);
        casa.nota("a.md", "a\n");
        casa.volta();
        std::fs::create_dir_all(casa.c.espacos()).unwrap();
        let r = casa.d.path().join("r.git");
        g(
            &casa.c.espacos(),
            &["clone", "-q", r.to_str().unwrap(), "Studio"],
        );
        let (itens, frase) = casa.ver(Qual::Espacos);
        assert_eq!(itens, [par("Studio", Marca::Salvo)]);
        assert_eq!(
            frase,
            "Os espaços estão no GitHub. O que você mudar neles não sobe sozinho."
        );
        std::fs::write(casa.c.espacos().join("Studio/a.md"), "mudei\n").unwrap();
        assert_eq!(casa.ver(Qual::Espacos).0, [par("Studio", Marca::SoAqui)]);

        std::fs::create_dir_all(casa.c.downloads()).unwrap();
        std::fs::write(casa.c.downloads().join("x.zip"), "x").unwrap();
        let (itens, frase) = casa.ver(Qual::Downloads);
        assert_eq!(itens, [par("x.zip", Marca::SoAqui)]);
        assert_eq!(
            frase,
            "Downloads não vai para a nuvem. O que for para guardar, mude para Documentos."
        );
    }

    #[test]
    fn abrir_vai_ao_gerenciador_de_arquivos_e_nunca_sai_da_pasta() {
        let casa = Casa::nova();
        casa.nota("sub/-a.desktop", "x");
        let raiz = casa.c.brain();
        let abrir = |p: &[&str]| {
            let p: Vec<String> = p.iter().map(|x| x.to_string()).collect();
            args_abrir(&casa.c, Qual::Brain, &p)
        };
        let em = |p: &str| raiz.join(p).to_string_lossy().into_owned();
        assert_eq!(
            abrir(&["sub/-a.desktop"]).unwrap(),
            ["dolphin", "--select", &em("sub/-a.desktop")]
        );
        assert_eq!(abrir(&["sub"]).unwrap(), ["dolphin", &em("sub")]);
        assert_eq!(abrir(&[]).unwrap(), ["dolphin", &raiz.to_string_lossy()]);
        for p in ["../r.git", "/etc/passwd", "sub/../../x", "nada.md"] {
            assert_eq!(abrir(&[p]), None, "{p}");
        }
    }

    #[test]
    fn a_hora_se_diz_como_se_fala() {
        let l = |d: u32, h: u32| {
            use chrono::TimeZone;
            chrono::Local
                .with_ymd_and_hms(2026, 12, d, h, 5, 0)
                .unwrap()
        };
        let q = |d, h| quando(&l(d, h).to_rfc3339(), l(31, 15)).unwrap();
        assert_eq!(q(31, 14), "às 14:05");
        assert_eq!(q(30, 23), "ontem às 23:05");
        assert_eq!(q(28, 9), "em 28/12 às 09:05");
        assert_eq!(
            desde(Some(&l(31, 14).to_rfc3339()), l(31, 15)),
            " desde 14:05"
        );
        assert_eq!(desde(None, l(31, 15)), "");
    }

    #[test]
    fn mil_notas_com_todas_mudadas_se_leem_depressa() {
        let casa = Casa::nova();
        for n in 0..1000 {
            casa.nota(&format!("nota {n:04}.md"), "a\n");
        }
        casa.volta();
        let medir = |o_que: &str| {
            let t = std::time::Instant::now();
            let p = ler(&casa.c, Qual::Brain, "notebook-ana");
            let ms = t.elapsed().as_millis();
            println!("mil notas, {o_que}: {ms} ms");
            assert!(ms < 2000, "{o_que}: {ms} ms");
            p
        };
        assert_eq!(medir("todas salvas").itens.len(), 1000);
        for n in 0..1000 {
            casa.nota(&format!("nota {n:04}.md"), "bb\n");
        }
        let p = medir("todas mudadas");
        assert_eq!((p.itens.len(), p.fora_da_lista), (1000, 0));
        assert_eq!(
            p.frase,
            "Subindo 1000 arquivos. Pode continuar trabalhando."
        );
    }
}
