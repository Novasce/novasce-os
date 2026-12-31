//! "Qual fica?": a nota que mudou em dois lugares, e a escolha da pessoa.
//!
//! Quem diz que duas notas são versões de uma só é o histórico: a junção que criou a cópia está lá,
//! com as duas versões. Não há lista à parte para se perder, e outro computador vê o mesmo.
//!
//! A regra de quem tira uma versão da pasta: antes, ela está num commit. Cada passo na pasta é uma
//! troca de nome, que acontece inteira ou não acontece.
use crate::brain::{com_final, existe, no_meio_de_uma_juncao, Varredura};
use crate::git::{git, git_com, git_cru, git_lista, git_ok, partes, pasta_git, pegar_vez};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::time::Duration;

/// Uma versão na tela. `hash` é o que a pessoa viu: se mudar, a escolha não vale mais.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Versao {
    pub caminho: String,
    pub hash: String,
    /// "A deste computador", "A do celular".
    pub titulo: String,
    /// Em milissegundos, para a tela dizer a hora do lugar.
    pub quando: Option<i64>,
    /// A primeira linha que só esta versão tem.
    pub linha: Option<String>,
    /// Quando ela só tem linhas a menos: a primeira que falta.
    pub falta: Option<String>,
    /// Quantas outras linhas mudam além da mostrada.
    pub mais: usize,
    /// Falso para imagem, PDF ou nota grande demais para comparar.
    pub da_para_ler: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Nota {
    /// O caminho da nota dentro do brain, que também a identifica.
    pub caminho: String,
    pub versoes: Vec<Versao>,
}

/// O que a tela mostrou, devolvido junto com a escolha.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Vista {
    pub caminho: String,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "tipo", content = "caminho")]
pub enum Escolha {
    /// Fica só esta versão, com o nome da nota.
    Fica(String),
    /// Cada versão vira uma nota.
    Todas,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ErroEscolha {
    /// O serviço está gravando, ou outro programa está mexendo no brain.
    Ocupado,
    /// Alguma versão mudou depois que a tela a mostrou. Nada foi mexido.
    Mudou,
    /// Uma versão parece ter senha: ela não entra no histórico, então não sai da pasta.
    Senha(String),
    NaoDeu(String),
}

/// "notas/a (notebook).md" pode ser cópia de "notas/a.md". Só o histórico confirma.
fn base_da_copia(caminho: &str) -> Option<String> {
    let (pasta, nome) = match caminho.rsplit_once('/') {
        Some((p, n)) => (format!("{p}/"), n),
        None => (String::new(), caminho),
    };
    let (miolo, ext) = match nome.rfind('.') {
        Some(i) if i > 0 => nome.split_at(i),
        _ => (nome, ""),
    };
    let sem = miolo.strip_suffix(')')?;
    let (base, _) = sem.rsplit_once(" (")?;
    (!base.is_empty()).then(|| format!("{pasta}{base}{ext}"))
}

/// A junção que criou a cópia: os dois lados dela têm a nota, cada um com a sua versão.
#[derive(Debug, Clone)]
struct Origem {
    daqui: String,
    de_la: String,
}

#[derive(Debug, Clone)]
struct Copia {
    caminho: String,
    base: String,
    origem: Origem,
}

fn e_arquivo(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_file())
}

fn blob(repo: &Path, commit: &str, caminho: &str) -> Option<String> {
    git_ok(
        repo,
        &[
            "rev-parse",
            "--verify",
            "-q",
            &format!("{commit}:{caminho}"),
        ],
    )
    .ok()
}

/// As notas com mais de uma versão, com as cópias de cada uma.
fn grupos(repo: &Path) -> Result<BTreeMap<String, Vec<Copia>>, String> {
    let arquivos: HashSet<String> = git_lista(repo, &["ls-files", "-z"])?.into_iter().collect();
    let candidatas: BTreeMap<&String, String> = arquivos
        .iter()
        .filter_map(|a| Some((a, base_da_copia(a)?)))
        .filter(|(a, b)| {
            arquivos.contains(b) && e_arquivo(&repo.join(a)) && e_arquivo(&repo.join(b))
        })
        .collect();
    let mut achadas: BTreeMap<String, Copia> = BTreeMap::new();
    let nomes: Vec<&str> = candidatas.keys().map(|a| a.as_str()).collect();
    for lote in nomes.chunks(400) {
        let mut args = vec![
            "log",
            "--merges",
            "-m",
            "--no-renames",
            "--diff-filter=A",
            "--name-only",
            "-z",
            "--format=%x01%H %P",
            "--",
        ];
        args.extend(lote);
        let mut commit: Vec<String> = Vec::new();
        for p in partes(&git_cru(repo, &args)?) {
            let p = p.trim_start_matches('\n');
            if let Some(c) = p.strip_prefix('\u{1}') {
                commit = c.split_whitespace().map(String::from).collect();
                continue;
            }
            let (Some(base), [junto, daqui, de_la]) =
                (candidatas.get(&p.to_string()), commit.as_slice())
            else {
                continue;
            };
            // A mais nova vale, e o log vem da mais nova para a mais velha.
            if achadas.contains_key(p) {
                continue;
            }
            let copia = blob(repo, junto, p);
            if copia.is_some()
                && copia == blob(repo, daqui, base)
                && blob(repo, de_la, base).is_some()
            {
                achadas.insert(
                    p.to_string(),
                    Copia {
                        caminho: p.to_string(),
                        base: base.clone(),
                        origem: Origem {
                            daqui: daqui.clone(),
                            de_la: de_la.clone(),
                        },
                    },
                );
            }
        }
    }
    let mut saida: BTreeMap<String, Vec<Copia>> = BTreeMap::new();
    for c in achadas.values() {
        // Cópia de cópia é versão da mesma nota.
        let mut raiz = c.base.clone();
        while let Some(acima) = achadas.get(&raiz) {
            raiz = acima.base.clone();
        }
        saida.entry(raiz).or_default().push(c.clone());
    }
    Ok(saida)
}

/// Os caminhos de cada nota com mais de uma versão: a nota e as cópias dela.
pub fn em_duvida(repo: &Path) -> Result<BTreeMap<String, Vec<String>>, String> {
    Ok(grupos(repo)?
        .into_iter()
        .map(|(n, c)| (n, c.into_iter().map(|c| c.caminho).collect()))
        .collect())
}

/// De onde veio, pela mensagem e por quem gravou o commit. Sem pista, a tela diz que não sabe.
fn de_onde(mensagem: &str, quem: &str, maquina: &str) -> String {
    let salvo = mensagem
        .strip_prefix("Salvo de ")
        .and_then(|r| r.split_once(" em "))
        .map(|(m, _)| m);
    let tudo = format!("{mensagem} {quem}").to_lowercase();
    if salvo == Some(maquina) {
        "A deste computador".into()
    } else if ["celular", "iphone", "ipad", "android", "mobile"]
        .iter()
        .any(|p| tudo.contains(p))
    {
        "A do celular".into()
    } else if let Some(m) = salvo {
        let artigo = match m.split('-').next().unwrap_or("") {
            "notebook" | "computador" | "pc" | "mac" => "do",
            "sede" | "sala" | "maquina" => "da",
            _ => "de",
        };
        format!("A {artigo} {}", m.replace('-', " "))
    } else if quem.contains("GitHub") {
        "A do site do GitHub".into()
    } else {
        "A de outro lugar".into()
    }
}

/// O último commit que mexeu na nota, visto daquele lado.
fn ultima_mudanca(repo: &Path, de: &str, caminho: &str) -> Option<(String, String, i64)> {
    let s = git_cru(
        repo,
        &[
            "log",
            "-1",
            "-z",
            "--format=%ct%x00%an, %cn%x00%s",
            de,
            "--",
            caminho,
        ],
    )
    .ok()?;
    let p = partes(&s);
    let [quando, quem, mensagem] = p.as_slice() else {
        return None;
    };
    Some((
        mensagem.clone(),
        quem.clone(),
        quando.trim().parse::<i64>().ok()? * 1000,
    ))
}

/// Nota maior que isto não se compara linha a linha.
const GRANDE: u64 = 2 * 1024 * 1024;

fn ler_texto(p: &Path) -> Option<String> {
    let m = p.symlink_metadata().ok()?;
    if !m.is_file() || m.len() > GRANDE {
        return None;
    }
    let b = std::fs::read(p).ok()?;
    (!b.contains(&0)).then(|| String::from_utf8(b).ok())?
}

fn hash_do_arquivo(repo: &Path, caminho: &str, arquivo: &Path) -> Result<String, String> {
    if !e_arquivo(arquivo) {
        return Err("não é um arquivo".into());
    }
    git_ok(
        repo,
        &[
            "hash-object",
            "--path",
            caminho,
            "--",
            &arquivo.to_string_lossy(),
        ],
    )
}

fn hash_na_pasta(repo: &Path, caminho: &str) -> Result<String, String> {
    hash_do_arquivo(repo, caminho, &repo.join(caminho))
}

const LINHA_CABE: usize = 240;

/// Texto de nota é só texto: sai o que não se vê e o que inverte a leitura, e corta o que não cabe.
pub fn para_a_tela(linha: &str) -> String {
    let limpa: String = linha
        .trim()
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        })
        .collect();
    if limpa.chars().count() > LINHA_CABE {
        let corte: String = limpa.chars().take(LINHA_CABE).collect();
        format!("{}…", corte.trim_end())
    } else {
        limpa
    }
}

struct Muda {
    linha: Option<String>,
    falta: Option<String>,
    mais: usize,
}

/// O que esta versão tem que nenhuma outra tem. Se só tem a menos, o que lhe falta.
fn o_que_muda(minha: &str, outras: &[&str]) -> Muda {
    let linhas = |t: &str| -> Vec<String> {
        t.lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    };
    let minhas = linhas(minha);
    let delas: HashSet<String> = outras.iter().flat_map(|t| linhas(t)).collect();
    let so_minhas: Vec<&String> = minhas.iter().filter(|l| !delas.contains(*l)).collect();
    if let Some(l) = so_minhas.first() {
        return Muda {
            linha: Some(para_a_tela(l)),
            falta: None,
            mais: so_minhas.len() - 1,
        };
    }
    let tenho: HashSet<&String> = minhas.iter().collect();
    let mut vistas = HashSet::new();
    let faltam: Vec<String> = outras
        .iter()
        .flat_map(|t| linhas(t))
        .filter(|l| !tenho.contains(l) && vistas.insert(l.clone()))
        .collect();
    Muda {
        falta: faltam.first().map(|l| para_a_tela(l)),
        mais: faltam.len().saturating_sub(1),
        linha: None,
    }
}

fn montar(repo: &Path, maquina: &str, nota: &str, copias: &[Copia]) -> Result<Nota, String> {
    // A nota e cada cópia, com o lado da junção de onde cada uma veio.
    let mut lados: Vec<(String, String, String)> = Vec::new();
    if let Some(c) = copias.iter().find(|c| c.base == nota) {
        lados.push((nota.into(), c.origem.de_la.clone(), nota.into()));
    }
    for c in copias {
        lados.push((c.caminho.clone(), c.origem.daqui.clone(), c.base.clone()));
    }
    // O hash antes do texto: se a nota mudar entre os dois, a escolha é recusada, e não aceita às cegas.
    let hashes = lados
        .iter()
        .map(|(p, ..)| hash_na_pasta(repo, p))
        .collect::<Result<Vec<_>, _>>()?;
    let textos: Vec<Option<String>> = lados
        .iter()
        .map(|(p, ..)| ler_texto(&repo.join(p)))
        .collect();
    let mut versoes = Vec::new();
    for (i, (caminho, ..)) in lados.iter().enumerate() {
        // Fechar no meio da escolha pode deixar os nomes trocados: vale o conteúdo, não o nome.
        let lado = lados
            .iter()
            .find(|(_, c, b)| blob(repo, c, b).as_ref() == Some(&hashes[i]))
            .unwrap_or(&lados[i]);
        let intacta = blob(repo, &lado.1, &lado.2).as_ref() == Some(&hashes[i]);
        let de = ultima_mudanca(repo, &lado.1, &lado.2);
        let titulo = de.as_ref().map_or_else(
            || "A de outro lugar".to_string(),
            |(m, q, _)| de_onde(m, q, maquina),
        );
        // Mexida depois da junção: a hora é a da pasta.
        let quando = if intacta {
            de.map(|d| d.2)
        } else {
            repo.join(caminho)
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .and_then(|d| i64::try_from(d.as_millis()).ok())
        };
        let legiveis = textos.iter().all(Option::is_some);
        let muda = textos[i].as_ref().filter(|_| legiveis).map(|minha| {
            let outras: Vec<&str> = textos
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .filter_map(|(_, t)| t.as_deref())
                .collect();
            o_que_muda(minha, &outras)
        });
        versoes.push(Versao {
            caminho: caminho.clone(),
            hash: hashes[i].clone(),
            titulo,
            quando,
            da_para_ler: muda.is_some(),
            mais: muda.as_ref().map_or(0, |m| m.mais),
            falta: muda.as_ref().and_then(|m| m.falta.clone()),
            linha: muda.and_then(|m| m.linha),
        });
    }
    // A deste computador primeiro, como a pessoa espera.
    versoes.sort_by_key(|v| v.titulo != "A deste computador");
    Ok(Nota {
        caminho: nota.into(),
        versoes,
    })
}

/// A nota com as suas versões, ou nada se ela já não tem duas.
pub fn ler_nota(repo: &Path, maquina: &str, nota: &str) -> Result<Option<Nota>, String> {
    match grupos(repo)?.get(nota) {
        Some(c) => montar(repo, maquina, nota, c).map(Some),
        None => Ok(None),
    }
}

/// Troca os dois nomes de uma vez: em nenhum instante a nota some da pasta.
fn trocar(a: &Path, b: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes());
        let (a, b) = (c(a)?, c(b)?);
        // SAFETY: dois caminhos terminados em zero, vivos durante a chamada.
        let r = unsafe {
            libc::renameat2(
                libc::AT_FDCWD,
                a.as_ptr(),
                libc::AT_FDCWD,
                b.as_ptr(),
                libc::RENAME_EXCHANGE,
            )
        };
        if r == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        // Só para testar fora do Linux: três nomes, sem a garantia de uma vez só.
        let meio = a.with_extension("novasce-troca");
        std::fs::rename(a, &meio)?;
        std::fs::rename(b, a)?;
        std::fs::rename(&meio, b)
    }
}

/// Muda o nome sem passar por cima de ninguém.
fn mudar_nome(de: &Path, para: &Path) -> std::io::Result<()> {
    std::fs::hard_link(de, para)?;
    std::fs::remove_file(de)
}

/// Tira da pasta uma versão que está num commit. Se alguém escreveu nela nesse instante, ela volta.
fn retirar(repo: &Path, caminho: &str, hash: &str) -> Result<(), ErroEscolha> {
    let nao = |e: std::io::Error| ErroEscolha::NaoDeu(e.to_string());
    let saida = pasta_git(repo).join("novasce-saiu");
    std::fs::create_dir_all(&saida).map_err(nao)?;
    let fora = (0..)
        .map(|n| saida.join(format!("{hash}-{n}")))
        .find(|p| !existe(p))
        .unwrap_or_else(|| saida.join(hash));
    let dentro = repo.join(caminho);
    std::fs::rename(&dentro, &fora).map_err(nao)?;
    if hash_do_arquivo(repo, caminho, &fora).as_deref() == Ok(hash) {
        std::fs::remove_file(&fora).map_err(nao)
    } else {
        mudar_nome(&fora, &dentro).map_err(nao)?;
        Err(ErroEscolha::Mudou)
    }
}

/// O nome livre para a versão que vira nota: "plano 2.md", "plano 3.md".
fn nome_de_nota(repo: &Path, nota: &str) -> String {
    (2..)
        .map(|n| com_final(nota, &format!(" {n}")))
        .find(|c| !existe(&repo.join(c)))
        .unwrap_or_else(|| nota.into())
}

/// Garante que cada versão está num commit, exatamente como a pessoa a viu.
fn guardar(
    repo: &Path,
    maquina: &str,
    varredura: &dyn Varredura,
    agora: &str,
    vistas: &[Vista],
) -> Result<(), ErroEscolha> {
    let no_commit = |v: &Vista| blob(repo, "HEAD", &v.caminho).as_ref() == Some(&v.hash);
    let faltam: Vec<&str> = vistas
        .iter()
        .filter(|v| !no_commit(v))
        .map(|v| v.caminho.as_str())
        .collect();
    if !faltam.is_empty() {
        let com = |inicio: &[&str]| -> Result<String, ErroEscolha> {
            let args: Vec<&str> = inicio.iter().chain(&faltam).copied().collect();
            git_ok(repo, &args).map_err(ErroEscolha::NaoDeu)
        };
        com(&["add", "--"])?;
        let achados = varredura.varrer_preparados(repo);
        let com_senha = match &achados {
            Ok(l) => l
                .iter()
                .find(|a| faltam.contains(&a.arquivo.as_str()))
                .map(|a| ErroEscolha::Senha(a.arquivo.clone())),
            Err(e) => Some(ErroEscolha::NaoDeu(e.clone())),
        };
        if let Some(e) = com_senha {
            com(&["reset", "-q", "--"])?;
            return Err(e);
        }
        // O disco confirma antes de qualquer versão sair da pasta.
        com(&[
            "-c",
            "core.fsync=all",
            "commit",
            "-q",
            "-m",
            &format!("Salvo de {maquina} em {agora}"),
            "--",
        ])?;
    }
    if vistas.iter().all(no_commit) {
        Ok(())
    } else {
        Err(ErroEscolha::Mudou)
    }
}

/// Quanto a janela espera pelo serviço antes de dizer que ele está gravando.
const ESPERA_A_VEZ: Duration = Duration::from_secs(8);

pub fn escolher(
    repo: &Path,
    maquina: &str,
    varredura: &dyn Varredura,
    agora: &str,
    nota: &str,
    vistas: &[Vista],
    escolha: &Escolha,
) -> Result<(), ErroEscolha> {
    escolher_passo_a_passo(
        repo,
        maquina,
        varredura,
        agora,
        nota,
        vistas,
        escolha,
        &mut |_| true,
    )
}

/// `segue` é chamado antes de cada passo; responder falso é o programa fechar ali (só nos testes).
#[allow(clippy::too_many_arguments)]
fn escolher_passo_a_passo(
    repo: &Path,
    maquina: &str,
    varredura: &dyn Varredura,
    agora: &str,
    nota: &str,
    vistas: &[Vista],
    escolha: &Escolha,
    segue: &mut dyn FnMut(&str) -> bool,
) -> Result<(), ErroEscolha> {
    let mut passo = |nome: &str| {
        if segue(nome) {
            Ok(())
        } else {
            Err(ErroEscolha::NaoDeu(format!("fechado antes de {nome}")))
        }
    };
    let nao = |e: std::io::Error| ErroEscolha::NaoDeu(e.to_string());
    let _vez = pegar_vez(repo, ESPERA_A_VEZ).ok_or(ErroEscolha::Ocupado)?;
    if no_meio_de_uma_juncao(repo) {
        return Err(ErroEscolha::Ocupado);
    }
    // Os caminhos são os do histórico, não os que a tela mandou.
    let copias = grupos(repo)
        .map_err(ErroEscolha::NaoDeu)?
        .remove(nota)
        .ok_or(ErroEscolha::Mudou)?;
    let agora_na_pasta: BTreeSet<(String, String)> = std::iter::once(nota.to_string())
        .chain(copias.iter().map(|c| c.caminho.clone()))
        .map(|p| hash_na_pasta(repo, &p).map(|h| (p, h)))
        .collect::<Result<_, _>>()
        .map_err(|_| ErroEscolha::Mudou)?;
    let mostradas: BTreeSet<(String, String)> = vistas
        .iter()
        .map(|v| (v.caminho.clone(), v.hash.clone()))
        .collect();
    let hash = |p: &str| {
        vistas
            .iter()
            .find(|v| v.caminho == p)
            .map(|v| v.hash.clone())
            .ok_or(ErroEscolha::Mudou)
    };
    if agora_na_pasta != mostradas {
        return Err(ErroEscolha::Mudou);
    }
    if let Escolha::Fica(c) = escolha {
        hash(c)?;
    }
    passo("guardar")?;
    guardar(repo, maquina, varredura, agora, vistas)?;

    let mut mexidos: BTreeSet<String> = mostradas.into_iter().map(|(p, _)| p).collect();
    let feito = match escolha {
        Escolha::Todas => {
            for c in &copias {
                passo("dar nome de nota")?;
                let novo = nome_de_nota(repo, nota);
                mudar_nome(&repo.join(&c.caminho), &repo.join(&novo)).map_err(nao)?;
                mexidos.insert(novo);
            }
            "as versões viraram notas"
        }
        Escolha::Fica(fica) => {
            let mut saem: Vec<(String, String)> = Vec::new();
            for c in &copias {
                if c.caminho != *fica {
                    saem.push((c.caminho.clone(), hash(&c.caminho)?));
                }
            }
            if fica != nota {
                passo("trocar os nomes")?;
                let (a, b) = (repo.join(fica), repo.join(nota));
                trocar(&a, &b).map_err(nao)?;
                let certo = hash_do_arquivo(repo, fica, &b).as_ref() == Ok(&hash(fica)?)
                    && hash_do_arquivo(repo, nota, &a).as_ref() == Ok(&hash(nota)?);
                if !certo {
                    // Alguém escreveu nesse instante: cada uma volta ao seu lugar.
                    trocar(&a, &b).map_err(nao)?;
                    return Err(ErroEscolha::Mudou);
                }
                saem.push((fica.clone(), hash(nota)?));
            }
            for (caminho, h) in &saem {
                passo("tirar a outra")?;
                retirar(repo, caminho, h)?;
            }
            "ficou uma versão"
        }
    };
    passo("registrar")?;
    // Se o registro falhar, a pasta já está certa e a próxima volta do serviço o faz.
    let caminhos: Vec<&str> = mexidos.iter().map(String::as_str).collect();
    let _ = registrar(
        repo,
        &format!("Salvo de {maquina} em {agora}: {feito}"),
        &caminhos,
    );
    Ok(())
}

fn registrar(repo: &Path, mensagem: &str, caminhos: &[&str]) -> Result<(), String> {
    let lista: Vec<u8> = caminhos
        .iter()
        .flat_map(|c| format!("{c}\0").into_bytes())
        .collect();
    let de = ["--pathspec-from-file=-", "--pathspec-file-nul"];
    git_com(repo, None, &["add", "-A", de[0], de[1]], &lista)?;
    // Commit sem mudança (só trocou o que já era igual) não é erro.
    let limpo = git(repo, &["diff", "--cached", "--quiet"])?
        .status
        .success();
    if !limpo {
        git_com(
            repo,
            None,
            &["commit", "-q", "-m", mensagem, de[0], de[1]],
            &lista,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::brain::{nome_da_copia, sincronizar_brain, Achado, ErroBrain};
    use std::path::PathBuf;

    struct Limpa;
    impl Varredura for Limpa {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            Ok(vec![])
        }
    }

    const NOTA: &str = "reuniões/pauta de março.md";
    const AGORA: &str = "2026-12-31T14:05:00Z";

    fn g(dir: &Path, args: &[&str]) {
        git_ok(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    struct Dois {
        _d: tempfile::TempDir,
        a: PathBuf,
        b: PathBuf,
    }

    /// Dois computadores e o GitHub de mentira, com a nota igual nos dois.
    fn dois(nota: &str, base: &str) -> Dois {
        let d = tempfile::tempdir().unwrap();
        let r = d.path().join("r.git");
        g(d.path(), &["init", "-q", "--bare", "-b", "main", "r.git"]);
        let clonar = |nome: &str| {
            g(d.path(), &["clone", "-q", r.to_str().unwrap(), nome]);
            let p = d.path().join(nome);
            g(&p, &["config", "user.name", "Teste"]);
            g(&p, &["config", "user.email", "t@t"]);
            p
        };
        let a = clonar("a");
        g(&a, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        escrever(&a, nota, base);
        salvar(&a, "notebook-a");
        let b = clonar("b");
        Dois { _d: d, a, b }
    }

    fn escrever(repo: &Path, nota: &str, texto: &str) {
        let p = repo.join(nota);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, texto).unwrap();
    }

    fn salvar(repo: &Path, maquina: &str) {
        let r = sincronizar_brain(repo, maquina, &Limpa, AGORA);
        assert_eq!(r.erro, None::<ErroBrain>);
    }

    fn montar_versoes(quantas: usize) -> (Dois, Vec<String>) {
        let c = dois(NOTA, "base\n");
        let mut textos = Vec::new();
        for n in 1..quantas {
            let (da, db) = (format!("do A, vez {n}\n"), format!("do B, vez {n}\n"));
            escrever(&c.a, NOTA, &da);
            escrever(&c.b, NOTA, &db);
            salvar(&c.a, "notebook-a");
            salvar(&c.b, "notebook-b");
            if n + 1 == quantas {
                textos.push(da);
            }
            textos.push(db);
        }
        (c, textos)
    }

    /// `quantas` versões da mesma nota no computador B, cada uma com o seu texto. Monta uma vez e
    /// copia: são dezenas de casos.
    fn com_versoes(quantas: usize) -> (Dois, Vec<String>) {
        use std::sync::OnceLock;
        static MODELO: [OnceLock<(Dois, Vec<String>)>; 2] = [OnceLock::new(), OnceLock::new()];
        let (modelo, textos) = MODELO[quantas - 2].get_or_init(|| montar_versoes(quantas));
        let d = tempfile::tempdir().unwrap();
        for nome in ["a", "b", "r.git"] {
            let s = std::process::Command::new("cp")
                .arg("-a")
                .arg(modelo.a.with_file_name(nome))
                .arg(d.path())
                .status();
            assert!(s.unwrap().success());
        }
        let r = d.path().join("r.git");
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        for p in [&a, &b] {
            g(p, &["remote", "set-url", "origin", r.to_str().unwrap()]);
        }
        (Dois { _d: d, a, b }, textos.clone())
    }

    fn vistas(n: &Nota) -> Vec<Vista> {
        n.versoes
            .iter()
            .map(|v| Vista {
                caminho: v.caminho.clone(),
                hash: v.hash.clone(),
            })
            .collect()
    }

    fn nota(repo: &Path) -> Option<Nota> {
        ler_nota(repo, "notebook-b", NOTA).unwrap()
    }

    fn da_pasta(repo: &Path) -> BTreeSet<String> {
        std::fs::read_dir(repo.join("reuniões"))
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
            .collect()
    }

    /// O texto está em algum commit a que o ramo chega?
    fn no_historico<'a>(repo: &Path, textos: impl IntoIterator<Item = &'a String>) -> bool {
        let objetos = git_ok(
            repo,
            &["rev-list", "--objects", "--no-object-names", "HEAD"],
        )
        .unwrap();
        let objetos: HashSet<&str> = objetos.lines().collect();
        textos.into_iter().all(|t| {
            let h = git_com(repo, None, &["hash-object", "--stdin"], t.as_bytes()).unwrap();
            objetos.contains(h.as_str())
        })
    }

    fn todas_as_escolhas(n: &Nota) -> Vec<Escolha> {
        n.versoes
            .iter()
            .map(|v| Escolha::Fica(v.caminho.clone()))
            .chain([Escolha::Todas])
            .collect()
    }

    fn fazer(repo: &Path, n: &Nota, e: &Escolha) -> Result<(), ErroEscolha> {
        escolher(repo, "notebook-b", &Limpa, AGORA, NOTA, &vistas(n), e)
    }

    #[test]
    fn a_tela_diz_de_onde_cada_versao_veio_e_a_linha_que_muda() {
        let c = dois("plano.md", "# Plano\ncomum\nfim\n");
        escrever(
            &c.a,
            "plano.md",
            "# Plano\ncomum\nsexta às 10h\nmais uma\nfim\n",
        );
        escrever(
            &c.b,
            "plano.md",
            "# Plano\ncomum\n<b>quinta</b> $(rm -rf ~)\nfim\n",
        );
        salvar(&c.a, "notebook-a");
        salvar(&c.b, "notebook-b");
        let n = ler_nota(&c.b, "notebook-b", "plano.md").unwrap().unwrap();
        let resumo: Vec<_> = n
            .versoes
            .iter()
            .map(|v| (v.titulo.as_str(), v.linha.as_deref().unwrap(), v.mais))
            .collect();
        assert_eq!(
            resumo,
            [
                ("A deste computador", "<b>quinta</b> $(rm -rf ~)", 0),
                ("A do notebook a", "sexta às 10h", 1),
            ]
        );
        assert!(n.versoes.iter().all(|v| v.quando.is_some()));
        // No outro computador a mesma pergunta aparece, com os nomes do lado de lá.
        salvar(&c.a, "notebook-a");
        let la = ler_nota(&c.a, "notebook-a", "plano.md").unwrap().unwrap();
        assert_eq!(la.versoes[0].linha.as_deref(), Some("sexta às 10h"));
        assert_eq!(la.versoes[1].titulo, "A do notebook b");
    }

    #[test]
    fn nota_com_parenteses_no_nome_nao_e_versao_de_ninguem() {
        let c = dois("plano.md", "x\n");
        escrever(&c.a, "plano (rascunho).md", "y\n");
        salvar(&c.a, "notebook-a");
        assert!(em_duvida(&c.a).unwrap().is_empty());
    }

    #[test]
    fn de_onde_veio() {
        for (m, q, t) in [
            ("Salvo de meu em t", "Ana, Ana", "A deste computador"),
            ("Salvo de sede em t", "Ana, Ana", "A da sede"),
            ("Salvo de celular em t", "Ana, Ana", "A do celular"),
            ("vault backup (mobile)", "Ana, Ana", "A do celular"),
            ("Update plano.md", "Ana, GitHub", "A do site do GitHub"),
            ("arrumei", "Ana, Ana", "A de outro lugar"),
        ] {
            assert_eq!(de_onde(m, q, "meu"), t, "{m}");
        }
    }

    #[test]
    fn cada_escolha_deixa_a_pasta_certa_e_as_outras_no_historico() {
        for quantas in [2, 3] {
            let escolhas = todas_as_escolhas(&nota(&com_versoes(quantas).0.b).unwrap());
            assert_eq!(escolhas.len(), quantas + 1);
            for i in 0..escolhas.len() {
                let (c, textos) = com_versoes(quantas);
                let n = nota(&c.b).unwrap();
                let e = &todas_as_escolhas(&n)[i];
                let quer = match e {
                    Escolha::Fica(p) => {
                        BTreeSet::from([std::fs::read_to_string(c.b.join(p)).unwrap()])
                    }
                    Escolha::Todas => textos.iter().cloned().collect(),
                };
                fazer(&c.b, &n, e).unwrap();
                assert_eq!(da_pasta(&c.b), quer, "{e:?}");
                assert!(c.b.join(NOTA).exists());
                assert_eq!(nota(&c.b), None, "a pergunta não volta");
                assert!(no_historico(&c.b, &textos), "{e:?}");
                // E o outro computador recebe a mesma escolha, sem pergunta.
                salvar(&c.b, "notebook-b");
                salvar(&c.a, "notebook-a");
                assert_eq!(da_pasta(&c.a), quer);
                assert!(em_duvida(&c.a).unwrap().is_empty());
            }
        }
    }

    #[test]
    fn fechado_em_qualquer_passo_com_duas_versoes_nada_se_perde() {
        fechar_em_cada_passo(2);
    }

    #[test]
    fn fechado_em_qualquer_passo_com_tres_versoes_nada_se_perde() {
        fechar_em_cada_passo(3);
    }

    fn fechar_em_cada_passo(quantas: usize) {
        for i in 0..=quantas {
            for fecha_em in 0.. {
                let (c, textos) = com_versoes(quantas);
                let n = nota(&c.b).unwrap();
                let e = todas_as_escolhas(&n)[i].clone();
                let mut dado = 0;
                let r = escolher_passo_a_passo(
                    &c.b,
                    "notebook-b",
                    &Limpa,
                    AGORA,
                    NOTA,
                    &vistas(&n),
                    &e,
                    &mut |_| {
                        dado += 1;
                        dado <= fecha_em
                    },
                );
                if r.is_ok() {
                    assert!(fecha_em >= 3, "faltou passo: {fecha_em}");
                    break;
                }
                let caso = format!("{quantas} versões, {e:?}, fechado no passo {fecha_em}");
                let tem = |repo: &Path| {
                    assert!(no_historico(repo, &textos), "{caso}: fora do histórico");
                    assert!(repo.join(NOTA).exists(), "{caso}: a nota sumiu");
                };
                tem(&c.b);
                // O serviço volta, grava o que achou e a pessoa termina, se ainda houver pergunta.
                salvar(&c.b, "notebook-b");
                tem(&c.b);
                if let Some(n) = nota(&c.b) {
                    fazer(&c.b, &n, &Escolha::Fica(n.versoes[0].caminho.clone())).unwrap();
                }
                assert_eq!(nota(&c.b), None, "{caso}");
                tem(&c.b);
            }
        }
    }

    #[test]
    fn nota_que_muda_enquanto_a_pessoa_escolhe_nao_sai_da_pasta() {
        let (c, _) = com_versoes(2);
        let n = nota(&c.b).unwrap();
        for muda in vistas(&n) {
            escrever(&c.b, &muda.caminho, &format!("mudou em {}\n", muda.caminho));
            let antes = da_pasta(&c.b);
            for e in todas_as_escolhas(&n) {
                assert_eq!(fazer(&c.b, &n, &e), Err(ErroEscolha::Mudou));
                assert_eq!(da_pasta(&c.b), antes);
            }
        }
        // Lida de novo, a escolha vale, e a que ninguém tinha gravado entra no histórico antes de sair.
        let n = nota(&c.b).unwrap();
        let antes = da_pasta(&c.b);
        fazer(&c.b, &n, &Escolha::Fica(NOTA.into())).unwrap();
        assert_eq!(da_pasta(&c.b).len(), 1);
        assert!(no_historico(&c.b, &antes));
    }

    #[test]
    fn nota_que_muda_no_instante_da_troca_volta_ao_lugar() {
        for i in 0..2 {
            let (c, _) = com_versoes(2);
            let n = nota(&c.b).unwrap();
            let e = Escolha::Fica(n.versoes[i].caminho.clone());
            let perde = n.versoes[1 - i].caminho.clone();
            let r = escolher_passo_a_passo(
                &c.b,
                "notebook-b",
                &Limpa,
                AGORA,
                NOTA,
                &vistas(&n),
                &e,
                &mut |p| {
                    if p == "trocar os nomes" || p == "tirar a outra" {
                        escrever(&c.b, &perde, "escrito no último instante\n");
                    }
                    true
                },
            );
            assert_eq!(r, Err(ErroEscolha::Mudou), "{e:?}");
            assert!(da_pasta(&c.b).contains("escrito no último instante\n"));
            assert_eq!(da_pasta(&c.b).len(), 2);
        }
    }

    #[test]
    fn versao_com_cara_de_senha_nao_entra_no_historico_e_por_isso_nao_sai() {
        struct Acha;
        impl Varredura for Acha {
            fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
                Ok(vec![Achado {
                    arquivo: NOTA.into(),
                    regra: "r".into(),
                }])
            }
        }
        let (c, _) = com_versoes(2);
        escrever(&c.b, NOTA, "chave\n");
        let n = nota(&c.b).unwrap();
        let antes = da_pasta(&c.b);
        for e in todas_as_escolhas(&n) {
            let r = escolher(&c.b, "notebook-b", &Acha, AGORA, NOTA, &vistas(&n), &e);
            assert_eq!(r, Err(ErroEscolha::Senha(NOTA.into())));
            assert_eq!(da_pasta(&c.b), antes);
        }
        assert!(!no_historico(&c.b, &["chave\n".to_string()]));
        assert!(git(&c.b, &["diff", "--cached", "--quiet"])
            .unwrap()
            .status
            .success());
    }

    #[test]
    fn com_o_servico_gravando_a_escolha_espera_e_nada_muda() {
        let (c, _) = com_versoes(2);
        let n = nota(&c.b).unwrap();
        let antes = da_pasta(&c.b);
        let vez = pegar_vez(&c.b, Duration::ZERO).unwrap();
        assert_eq!(fazer(&c.b, &n, &Escolha::Todas), Err(ErroEscolha::Ocupado));
        assert_eq!(da_pasta(&c.b), antes);
        drop(vez);
        fazer(&c.b, &n, &Escolha::Todas).unwrap();
    }

    #[test]
    fn as_duas_nao_passam_por_cima_de_uma_nota_que_ja_existe() {
        let (c, textos) = com_versoes(2);
        escrever(&c.b, "reuniões/pauta de março 2.md", "outra nota\n");
        fazer(&c.b, &nota(&c.b).unwrap(), &Escolha::Todas).unwrap();
        assert!(c.b.join("reuniões/pauta de março 3.md").exists());
        let p = da_pasta(&c.b);
        assert!(p.contains("outra nota\n") && textos.iter().all(|t| p.contains(t)));
    }

    #[test]
    fn a_tela_nao_manda_mexer_em_arquivo_que_nao_e_versao() {
        let (c, _) = com_versoes(2);
        escrever(&c.b, "reuniões/outra.md", "outra\n");
        let n = nota(&c.b).unwrap();
        for alvo in ["reuniões/outra.md", "../fora.md", "/etc/passwd"] {
            let mut v = vistas(&n);
            let e = Escolha::Fica(alvo.into());
            assert_eq!(fazer(&c.b, &n, &e), Err(ErroEscolha::Mudou));
            v[0].caminho = alvo.into();
            let r = escolher(&c.b, "notebook-b", &Limpa, AGORA, NOTA, &v, &Escolha::Todas);
            assert_eq!(r, Err(ErroEscolha::Mudou));
        }
        assert_eq!(da_pasta(&c.b).len(), 3);
        let de_fora = escolher(&c.b, "b", &Limpa, AGORA, "../x", &[], &Escolha::Todas);
        assert_eq!(de_fora, Err(ErroEscolha::Mudou));
        assert_eq!(nome_da_copia("a.md", "b"), "a (b).md");
    }

    #[test]
    fn texto_de_nota_chega_a_tela_so_como_texto() {
        assert_eq!(para_a_tela("  a\u{202e}b\u{0007}\tc\u{200b} "), "ab c");
        let longa = "x".repeat(1000);
        assert_eq!(para_a_tela(&longa).chars().count(), LINHA_CABE + 1);
        let m = o_que_muda("a\nb\n", &["a\nb\nc\nd\n"]);
        assert_eq!((m.linha, m.falta.as_deref(), m.mais), (None, Some("c"), 1));
        assert_eq!(base_da_copia("a/b.c (x).md").as_deref(), Some("a/b.c.md"));
        assert_eq!(base_da_copia("a (x)/b.md"), None);
        assert_eq!(base_da_copia(" (x).md"), None);
    }
}
