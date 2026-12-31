//! O brain no GitHub. Varredura antes de cada envio; conflito vira segunda cópia com o nome da máquina.
//! A junção se monta inteira dentro do git e só então chega à pasta: nenhuma nota fica pela metade.
use crate::git::{
    foi_a_rede, git, git_com, git_cru, git_lista, git_ok, partes, pasta_git, pegar_vez,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Achado {
    pub arquivo: String,
    pub regra: String,
}

pub trait Varredura {
    fn varrer_preparados(&self, repo: &Path) -> Result<Vec<Achado>, String>;
}

pub struct Gitleaks;

impl Varredura for Gitleaks {
    fn varrer_preparados(&self, repo: &Path) -> Result<Vec<Achado>, String> {
        let relatorio =
            std::env::temp_dir().join(format!("novasce-gitleaks-{}.json", std::process::id()));
        let s = Command::new("gitleaks")
            .args([
                "git",
                "--pre-commit",
                "--staged",
                "--redact",
                "--no-banner",
                "--exit-code",
                "0",
                "--report-format",
                "json",
                "--report-path",
            ])
            .arg(&relatorio)
            .arg(repo)
            .output()
            .map_err(|e| format!("gitleaks: {e}"))?;
        if !s.status.success() {
            return Err(String::from_utf8_lossy(&s.stderr).trim().to_string());
        }
        let texto = std::fs::read_to_string(&relatorio).unwrap_or_default();
        let _ = std::fs::remove_file(&relatorio);
        ler_relatorio(&texto)
    }
}

pub fn ler_relatorio(json: &str) -> Result<Vec<Achado>, String> {
    #[derive(Deserialize)]
    struct F {
        #[serde(rename = "File")]
        file: String,
        #[serde(rename = "RuleID")]
        rule: String,
    }
    if json.trim().is_empty() {
        return Ok(vec![]);
    }
    let lista: Vec<F> =
        serde_json::from_str(json).map_err(|e| format!("relatório do gitleaks ilegível: {e}"))?;
    let mut saida: Vec<Achado> = Vec::new();
    for f in lista {
        if !saida.iter().any(|a| a.arquivo == f.file) {
            saida.push(Achado {
                arquivo: f.file,
                regra: f.rule,
            });
        }
    }
    Ok(saida)
}

#[derive(Debug, Clone, PartialEq)]
pub enum ErroBrain {
    SemBrain,
    SemRede,
    /// O GitHub respondeu e disse não: a conexão da conta não vale mais ou falta acesso.
    Recusado,
    /// Outro programa está no meio de uma junção na pasta. Não se mexe nela.
    Ocupado,
    Varredura(String),
    Git(String),
}

impl ErroBrain {
    fn do_git(e: String) -> ErroBrain {
        let m = e.to_lowercase();
        if foi_a_rede(&e) {
            ErroBrain::SemRede
        } else if [
            "authentication failed",
            "could not read username",
            "returned error: 401",
            "returned error: 403",
            "repository not found",
        ]
        .iter()
        .any(|s| m.contains(s))
        {
            ErroBrain::Recusado
        } else {
            ErroBrain::Git(e)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResumoBrain {
    pub enviou: bool,
    /// O GitHub respondeu nesta volta, nem que tenha sido para recusar: há internet.
    pub respondeu: bool,
    pub retidos: Vec<Achado>,
    pub copias: Vec<String>,
    pub erro: Option<ErroBrain>,
}

/// "notas/plano.md" com o texto entre parênteses vira "notas/plano (texto).md".
pub fn nome_da_copia(caminho: &str, texto: &str) -> String {
    com_final(caminho, &format!(" ({texto})"))
}

/// Põe `final_` depois do nome e antes da extensão.
pub fn com_final(caminho: &str, final_: &str) -> String {
    let p = Path::new(caminho);
    let base = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let nome = format!("{base}{final_}{ext}");
    match p
        .parent()
        .map(|x| x.to_string_lossy().to_string())
        .filter(|x| !x.is_empty())
    {
        Some(d) => format!("{d}/{nome}"),
        None => nome,
    }
}

/// O nome da cópia que ainda não é de ninguém. Uma terceira versão não passa por cima da segunda.
fn copia_livre(caminho: &str, maquina: &str, ocupado: impl Fn(&str) -> bool) -> String {
    let primeira = nome_da_copia(caminho, maquina);
    if !ocupado(&primeira) {
        return primeira;
    }
    (2..)
        .map(|n| nome_da_copia(caminho, &format!("{maquina} {n}")))
        .find(|c| !ocupado(c))
        .unwrap_or(primeira)
}

pub fn existe(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// Uma junção (ou um rebase) que alguém começou nesta pasta e não terminou.
pub fn no_meio_de_uma_juncao(repo: &Path) -> bool {
    let g = pasta_git(repo);
    ["MERGE_HEAD", "rebase-merge", "rebase-apply"]
        .iter()
        .any(|n| g.join(n).exists())
}

/// Quanto se espera por uma junção de outro programa antes de tomá-la por abandonada.
const ABANDONADA: Duration = Duration::from_secs(600);

fn sem_etiqueta(texto: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(texto)
        .lines()
        .map(|l| match l.get(..7) {
            Some(m @ ("<<<<<<<" | ">>>>>>>" | "|||||||")) => m.to_string(),
            _ => l.to_string(),
        })
        .collect()
}

/// O nome de uma nota guardada ao lado antes de desfazer a junção.
const NO_MEIO: &str = "no meio da junção";

/// Uma nota da pasta que difere da junção que o git faria sozinho.
struct AoLado {
    caminho: String,
    texto: Vec<u8>,
    /// Onde ficou, e se foi esta volta que a escreveu.
    copia: String,
    nasceu_agora: bool,
}

/// Escreve `texto` ao lado de `caminho`. Se uma volta anterior já guardou o mesmo, usa a que está lá.
fn guardar_ao_lado(repo: &Path, caminho: &str, texto: Vec<u8>) -> std::io::Result<AoLado> {
    let mut nasceu_agora = false;
    let copia = copia_livre(caminho, NO_MEIO, |c| {
        existe(&repo.join(c)) && std::fs::read(repo.join(c)).ok().as_ref() != Some(&texto)
    });
    if !existe(&repo.join(&copia)) {
        std::fs::write(repo.join(&copia), &texto)?;
        nasceu_agora = true;
    }
    Ok(AoLado {
        caminho: caminho.into(),
        texto,
        copia,
        nasceu_agora,
    })
}

/// O que alguém escreveu, resolveu ou criou desde que a junção começou: a pasta contra a árvore que o git
/// montaria sozinho. Nas notas em conflito, só as marcas do git não contam.
fn mexidas(repo: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let refeita = git(
        repo,
        &[
            "merge-tree",
            "--write-tree",
            "-z",
            "--name-only",
            "--no-messages",
            "HEAD",
            "MERGE_HEAD",
        ],
    )?;
    let mut campos = partes(&refeita.stdout).into_iter();
    let arvore = campos.next().ok_or("a junção não respondeu")?;
    let em_conflito = BTreeSet::from_iter(campos);
    let lista = ["diff", "--name-only", "--no-renames", "-z", &arvore];
    let mut saida = Vec::new();
    for caminho in BTreeSet::from_iter(git_lista(repo, &lista)?) {
        // Apagada na pasta: não há texto para guardar.
        let Ok(agora) = std::fs::read(repo.join(&caminho)) else {
            continue;
        };
        let so_as_marcas = em_conflito.contains(&caminho)
            && git_cru(repo, &["show", &format!("{arvore}:{caminho}")])
                .is_ok_and(|m| sem_etiqueta(&m) == sem_etiqueta(&agora));
        if !so_as_marcas {
            saida.push((caminho, agora));
        }
    }
    Ok(saida)
}

/// Junção abandonada (a versão antiga deste serviço fechou no meio, ou alguém começou à mão e foi
/// embora). As duas versões já são commits; o que não é commit nenhum, como a nota já resolvida e a nota
/// nova, se guarda ao lado antes de a pasta voltar ao que era. Se o git não deixa desfazer, nada muda.
fn desfazer_abandonada(repo: &Path) -> Result<(), ErroBrain> {
    if !no_meio_de_uma_juncao(repo) {
        return Ok(());
    }
    let marca = pasta_git(repo).join("MERGE_HEAD");
    let velha = marca
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|t| t >= ABANDONADA);
    if !velha {
        return Err(ErroBrain::Ocupado);
    }
    let mut guardadas = Vec::new();
    let mut nao_deu = None;
    for (caminho, texto) in mexidas(repo).map_err(ErroBrain::Git)? {
        match guardar_ao_lado(repo, &caminho, texto) {
            Ok(g) => guardadas.push(g),
            Err(e) => {
                nao_deu = Some(ErroBrain::Git(e.to_string()));
                break;
            }
        }
    }
    if nao_deu.is_none() && git_ok(repo, &["merge", "--abort"]).is_err() {
        nao_deu = Some(ErroBrain::Ocupado);
    }
    for g in guardadas.iter().filter(|g| g.nasceu_agora) {
        let (copia, nota) = (repo.join(&g.copia), repo.join(&g.caminho));
        // Continua inteira no lugar dela (ou nada se desfez): a cópia não serve para nada.
        if std::fs::read(&nota).is_ok_and(|n| n == g.texto) {
            let _ = std::fs::remove_file(copia);
        } else if !existe(&nota) {
            // A nota nova saiu com a junção: volta com o nome que tinha.
            let _ = std::fs::rename(copia, nota);
        }
    }
    nao_deu.map_or(Ok(()), Err)
}

struct Lado {
    modo: String,
    blob: String,
}

/// Junta o que veio do GitHub. O conflito se resolve numa árvore montada à parte: a nota fica com a
/// versão de lá e a daqui vira a cópia. A pasta só muda no fim, de uma vez, e o git recusa a mudança
/// se alguém escreveu na nota nesse instante: fica para a próxima volta.
fn juntar(repo: &Path, remoto: &str, maquina: &str) -> Result<Vec<String>, String> {
    let nosso = git_ok(repo, &["rev-parse", "HEAD"])?;
    let deles = git_ok(repo, &["rev-parse", remoto])?;
    if git_ok(repo, &["merge-base", "--is-ancestor", &nosso, &deles]).is_ok() {
        git_ok(repo, &["merge", "--ff-only", "-q", &deles])?;
        return Ok(vec![]);
    }
    let s = git(
        repo,
        &[
            "merge-tree",
            "--write-tree",
            "-z",
            "--no-messages",
            &nosso,
            &deles,
        ],
    )?;
    if !matches!(s.status.code(), Some(0 | 1)) {
        return Err(String::from_utf8_lossy(&s.stderr).trim().to_string());
    }
    let mut campos = partes(&s.stdout).into_iter();
    let mut arvore = campos.next().ok_or("a junção não respondeu")?;
    let mut conflitos: BTreeMap<String, [Option<Lado>; 2]> = BTreeMap::new();
    for c in campos {
        let (info, caminho) = c.split_once('\t').ok_or("a junção respondeu pela metade")?;
        let mut i = info.split(' ');
        let (Some(modo), Some(blob), Some(lado)) = (i.next(), i.next(), i.next()) else {
            return Err("a junção respondeu pela metade".into());
        };
        let par = conflitos.entry(caminho.to_string()).or_default();
        if let "2" | "3" = lado {
            par[usize::from(lado == "3")] = Some(Lado {
                modo: modo.into(),
                blob: blob.into(),
            });
        }
    }
    let mut copias = Vec::new();
    if !conflitos.is_empty() {
        let indice = pasta_git(repo).join("novasce-juncao.indice");
        let _ = std::fs::remove_file(&indice);
        git_com(repo, Some(&indice), &["read-tree", &arvore], b"")?;
        let mut na_arvore = git_lista(repo, &["ls-tree", "-r", "-z", "--name-only", &arvore])?;
        let mut mudancas = Vec::new();
        let mut por = |l: &Lado, caminho: &str| {
            mudancas.extend(format!("{} {}\t{caminho}\0", l.modo, l.blob).into_bytes());
        };
        let mut sai = Vec::new();
        for (caminho, par) in &conflitos {
            match par {
                [Some(nossa), Some(delas)] => {
                    let copia = copia_livre(caminho, maquina, |c| {
                        existe(&repo.join(c)) || na_arvore.iter().any(|x| x == c)
                    });
                    por(delas, caminho);
                    por(nossa, &copia);
                    na_arvore.push(copia.clone());
                    copias.push(copia);
                }
                // Um lado apagou e o outro mudou: fica a que existe.
                [Some(l), None] | [None, Some(l)] => por(l, caminho),
                [None, None] => sai.push(caminho.clone()),
            }
        }
        for caminho in sai {
            mudancas.extend(format!("0 {}\t{caminho}\0", "0".repeat(nosso.len())).into_bytes());
        }
        git_com(
            repo,
            Some(&indice),
            &["update-index", "-z", "--index-info"],
            &mudancas,
        )?;
        arvore = git_com(repo, Some(&indice), &["write-tree"], b"")?;
        let _ = std::fs::remove_file(&indice);
    }
    let junto = git_ok(
        repo,
        &[
            "commit-tree",
            &arvore,
            "-p",
            &nosso,
            "-p",
            &deles,
            "-m",
            &format!("Junta o que mudou em outro lugar, em {maquina}"),
        ],
    )?;
    git_ok(repo, &["merge", "--ff-only", "-q", &junto])?;
    Ok(copias)
}

/// Guarda num commit o que mudou na pasta. O arquivo com cara de senha fica de fora, só aqui.
fn guardar_aqui(
    repo: &Path,
    maquina: &str,
    varredura: &dyn Varredura,
    agora: &str,
) -> Result<Vec<Achado>, ErroBrain> {
    git_ok(repo, &["add", "-A"]).map_err(ErroBrain::Git)?;
    let desistir = |e: ErroBrain| {
        let _ = git_ok(repo, &["reset", "-q"]);
        e
    };
    let achados = varredura
        .varrer_preparados(repo)
        .map_err(|e| desistir(ErroBrain::Varredura(e)))?;
    for a in &achados {
        // Se o arquivo não sai do pacote, o pacote não sai daqui.
        git_ok(repo, &["reset", "-q", "--", &a.arquivo])
            .map_err(|e| desistir(ErroBrain::Varredura(e)))?;
    }
    if !git_cru(repo, &["diff", "--cached", "--name-only"])
        .unwrap_or_default()
        .is_empty()
    {
        git_ok(
            repo,
            &[
                "commit",
                "-q",
                "-m",
                &format!("Salvo de {maquina} em {agora}"),
            ],
        )
        .map_err(ErroBrain::Git)?;
    }
    Ok(achados)
}

/// O serviço espera a janela terminar a escolha dela, que leva menos de um segundo.
const ESPERA_A_VEZ: Duration = Duration::from_secs(30);

fn enviar(repo: &Path, maquina: &str, r: &mut ResumoBrain) -> Result<(), ErroBrain> {
    if git_ok(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
        // Pasta nova, sem nota nenhuma ainda.
        return Ok(());
    }
    let ramo = git_ok(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).map_err(ErroBrain::Git)?;
    let remoto = format!("origin/{ramo}");
    let conta = |faixa: String| {
        git_ok(repo, &["rev-list", "--count", &faixa])
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
    };
    // Se outro computador enviou entre o buscar e o enviar, busca de novo uma vez.
    for ultima in [false, true] {
        git_ok(repo, &["fetch", "-q", "origin"]).map_err(ErroBrain::do_git)?;
        r.respondeu = true;
        if conta(format!("HEAD..{remoto}")).unwrap_or(0) > 0 {
            let _vez = pegar_vez(repo, ESPERA_A_VEZ).ok_or(ErroBrain::Ocupado)?;
            r.copias
                .extend(juntar(repo, &remoto, maquina).map_err(ErroBrain::Git)?);
        }
        if conta(format!("{remoto}..HEAD")).unwrap_or(1) == 0 {
            return Ok(());
        }
        match git_ok(repo, &["push", "-q", "origin", &format!("HEAD:{ramo}")]) {
            Ok(_) => {
                r.enviou = true;
                return Ok(());
            }
            Err(e) if !ultima && e.contains("[rejected]") => {}
            Err(e) => return Err(ErroBrain::do_git(e)),
        }
    }
    Ok(())
}

/// Só a parte que não usa a rede: arruma uma junção largada no meio e guarda as notas num commit.
fn guardar(repo: &Path, maquina: &str, varredura: &dyn Varredura, agora: &str) -> ResumoBrain {
    let mut r = ResumoBrain::default();
    if !repo.join(".git").exists() {
        r.erro = Some(ErroBrain::SemBrain);
        return r;
    }
    let guardado = match pegar_vez(repo, ESPERA_A_VEZ) {
        Some(_vez) => {
            desfazer_abandonada(repo).and_then(|()| guardar_aqui(repo, maquina, varredura, agora))
        }
        None => Err(ErroBrain::Ocupado),
    };
    match guardado {
        Ok(achados) => r.retidos = achados,
        Err(e) => r.erro = Some(e),
    }
    r
}

/// Sem rede nenhuma: as notas ficam guardadas aqui, e nada tenta sair.
pub fn sem_rede(repo: &Path, maquina: &str, varredura: &dyn Varredura, agora: &str) -> ResumoBrain {
    let mut r = guardar(repo, maquina, varredura, agora);
    r.erro = r.erro.or(Some(ErroBrain::SemRede));
    r
}

/// Guarda aqui e troca com o GitHub.
pub fn sincronizar_brain(
    repo: &Path,
    maquina: &str,
    varredura: &dyn Varredura,
    agora: &str,
) -> ResumoBrain {
    let mut r = guardar(repo, maquina, varredura, agora);
    if r.erro.is_some() {
        return r;
    }
    if let Err(e) = enviar(repo, maquina, &mut r) {
        r.respondeu |= e == ErroBrain::Recusado;
        r.erro = Some(e);
    }
    r
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    struct SemAchados;
    impl Varredura for SemAchados {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            Ok(vec![])
        }
    }
    struct AchaSenha;
    impl Varredura for AchaSenha {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            Ok(vec![Achado {
                arquivo: "senha.md".into(),
                regra: "generic-api-key".into(),
            }])
        }
    }
    struct Quebrada;
    impl Varredura for Quebrada {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            Err("gitleaks não encontrado".into())
        }
    }

    fn g(dir: &Path, args: &[&str]) {
        let s = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            s.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&s.stderr)
        );
    }

    fn montar() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let remoto = d.path().join("remoto.git");
        g(
            d.path(),
            &[
                "init",
                "-q",
                "--bare",
                "-b",
                "main",
                remoto.to_str().unwrap(),
            ],
        );
        let a = d.path().join("a");
        g(
            d.path(),
            &["clone", "-q", remoto.to_str().unwrap(), a.to_str().unwrap()],
        );
        g(&a, &["config", "user.name", "Teste"]);
        g(&a, &["config", "user.email", "t@t"]);
        g(&a, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        (d, remoto, a)
    }

    fn clonar(remoto: &Path, destino: &Path) {
        g(
            remoto.parent().unwrap(),
            &[
                "clone",
                "-q",
                remoto.to_str().unwrap(),
                destino.to_str().unwrap(),
            ],
        );
        g(destino, &["config", "user.name", "Teste"]);
        g(destino, &["config", "user.email", "t@t"]);
    }

    #[test]
    fn copia_leva_o_nome_da_maquina() {
        assert_eq!(
            nome_da_copia("notas/a.md", "notebook-do-luan"),
            "notas/a (notebook-do-luan).md"
        );
        assert_eq!(nome_da_copia("LEIA", "sede"), "LEIA (sede)");
    }

    #[test]
    fn salva_e_envia() {
        let (_d, remoto, a) = montar();
        std::fs::write(a.join("nota.md"), "oi").unwrap();
        let r = sincronizar_brain(&a, "notebook-a", &SemAchados, "2026-10-23T14:00:00Z");
        assert!(r.enviou && r.erro.is_none(), "{r:?}");
        let b = remoto.parent().unwrap().join("b");
        clonar(&remoto, &b);
        assert_eq!(std::fs::read_to_string(b.join("nota.md")).unwrap(), "oi");
    }

    #[test]
    fn conflito_vira_copia_com_o_nome_da_maquina() {
        let (_d, remoto, a) = montar();
        std::fs::create_dir_all(a.join("notas")).unwrap();
        std::fs::write(a.join("notas/a.md"), "base\n").unwrap();
        sincronizar_brain(&a, "notebook-a", &SemAchados, "t1");
        let b = remoto.parent().unwrap().join("b");
        clonar(&remoto, &b);
        std::fs::write(a.join("notas/a.md"), "versão do A\n").unwrap();
        std::fs::write(b.join("notas/a.md"), "versão do B\n").unwrap();
        assert!(sincronizar_brain(&a, "notebook-a", &SemAchados, "t2").enviou);
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t3");
        assert!(r.erro.is_none(), "{r:?}");
        assert_eq!(r.copias, vec!["notas/a (notebook-b).md".to_string()]);
        assert_eq!(
            std::fs::read_to_string(b.join("notas/a.md")).unwrap(),
            "versão do A\n"
        );
        assert_eq!(
            std::fs::read_to_string(b.join("notas/a (notebook-b).md")).unwrap(),
            "versão do B\n"
        );
        assert!(r.enviou);
    }

    /// Dois computadores com a mesma nota, cada um com a sua mudança. O A já enviou.
    fn dividir(nome: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let (d, remoto, a) = montar();
        std::fs::create_dir_all(a.join(nome).parent().unwrap()).unwrap();
        std::fs::write(a.join(nome), "base\n").unwrap();
        sincronizar_brain(&a, "notebook-a", &SemAchados, "t1");
        let b = d.path().join("b");
        clonar(&remoto, &b);
        std::fs::write(a.join(nome), "do A\n").unwrap();
        std::fs::write(b.join(nome), "do B\n").unwrap();
        assert!(sincronizar_brain(&a, "notebook-a", &SemAchados, "t2").enviou);
        (d, a, b)
    }

    fn ler(p: PathBuf) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn conflito_com_acento_espaco_e_colchete_no_nome_nao_trava_o_brain() {
        for nome in [
            "reuniões/pauta de março.md",
            "plano [1] *.md",
            "-aspas \"x\".md",
        ] {
            let (_d, _a, b) = dividir(nome);
            let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t3");
            assert!(r.erro.is_none() && r.enviou, "{nome}: {r:?}");
            assert_eq!(r.copias, vec![nome_da_copia(nome, "notebook-b")]);
            assert_eq!(ler(b.join(nome)), "do A\n");
            assert_eq!(ler(b.join(&r.copias[0])), "do B\n");
        }
    }

    #[test]
    fn a_terceira_versao_nao_passa_por_cima_da_segunda() {
        let (_d, a, b) = dividir("a.md");
        sincronizar_brain(&b, "notebook-b", &SemAchados, "t3");
        std::fs::write(b.join("a.md"), "do B, de novo\n").unwrap();
        std::fs::write(a.join("a.md"), "do A, de novo\n").unwrap();
        assert!(sincronizar_brain(&a, "notebook-a", &SemAchados, "t4")
            .erro
            .is_none());
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t5");
        let ficou = [
            ler(b.join("a.md")),
            ler(b.join("a (notebook-b).md")),
            ler(b.join("a (notebook-b 2).md")),
        ];
        assert!(r.erro.is_none(), "{r:?}");
        assert_eq!(ficou, ["do A, de novo\n", "do B\n", "do B, de novo\n"]);
    }

    #[test]
    fn apagar_de_um_lado_e_mudar_do_outro_guarda_a_que_existe() {
        for apaga_aqui in [true, false] {
            let (d, remoto, a) = montar();
            std::fs::write(a.join("a.md"), "base\n").unwrap();
            std::fs::write(a.join("outra.md"), "x\n").unwrap();
            sincronizar_brain(&a, "a", &SemAchados, "t1");
            let b = d.path().join("b");
            clonar(&remoto, &b);
            let (muda, apaga) = if apaga_aqui { (&a, &b) } else { (&b, &a) };
            std::fs::write(muda.join("a.md"), "mudou\n").unwrap();
            std::fs::remove_file(apaga.join("a.md")).unwrap();
            sincronizar_brain(&a, "a", &SemAchados, "t2");
            let r = sincronizar_brain(&b, "b", &SemAchados, "t3");
            assert!(r.erro.is_none() && r.copias.is_empty(), "{r:?}");
            assert_eq!(ler(b.join("a.md")), "mudou\n");
        }
    }

    /// Quem escreve na nota bem na hora da junção não perde o que escreveu.
    struct EscreveNaHora(PathBuf);
    impl Varredura for EscreveNaHora {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            std::fs::write(&self.0, "do B, ainda escrevendo\n").unwrap();
            Ok(vec![])
        }
    }

    #[test]
    fn escrever_na_hora_da_juncao_adia_a_juncao_e_nao_perde_nada() {
        let (_d, _a, b) = dividir("a.md");
        let r = sincronizar_brain(&b, "notebook-b", &EscreveNaHora(b.join("a.md")), "t3");
        assert!(matches!(r.erro, Some(ErroBrain::Git(_))), "{r:?}");
        assert_eq!(ler(b.join("a.md")), "do B, ainda escrevendo\n");
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t4");
        assert!(r.erro.is_none(), "{r:?}");
        assert_eq!(ler(b.join("a.md")), "do A\n");
        assert_eq!(ler(b.join("a (notebook-b).md")), "do B, ainda escrevendo\n");
    }

    /// Como a versão anterior deixava a pasta quando fechava no meio da junção.
    fn largar_no_meio(b: &Path, ha: Duration) {
        g(b, &["commit", "-qam", "Salvo de notebook-b em t3"]);
        g(b, &["fetch", "-q"]);
        let _ = git(b, &["merge", "-q", "origin/main"]).unwrap();
        let marca = b.join(".git/MERGE_HEAD");
        let f = std::fs::File::options().append(true).open(marca).unwrap();
        f.set_modified(std::time::SystemTime::now() - ha).unwrap();
        assert!(ler(b.join("a.md")).contains("<<<<<<<"));
    }

    #[test]
    fn fechado_no_meio_da_juncao_as_marcas_do_git_nao_viram_nota() {
        let (_d, _a, b) = dividir("a.md");
        largar_no_meio(&b, ABANDONADA);
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t4");
        assert!(r.erro.is_none() && r.enviou, "{r:?}");
        assert_eq!(ler(b.join("a.md")), "do A\n");
        assert_eq!(ler(b.join("a (notebook-b).md")), "do B\n");
        assert!(!b.join("a (no meio da junção).md").exists());
    }

    #[test]
    fn o_que_a_pessoa_escreveu_por_cima_das_marcas_vira_uma_nota_ao_lado() {
        let (_d, _a, b) = dividir("a.md");
        largar_no_meio(&b, ABANDONADA);
        std::fs::write(b.join("a.md"), "arrumei na mão\n").unwrap();
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t4");
        assert!(r.erro.is_none(), "{r:?}");
        assert_eq!(ler(b.join("a (no meio da junção).md")), "arrumei na mão\n");
        assert_eq!(ler(b.join("a.md")), "do A\n");
        assert_eq!(ler(b.join("a (notebook-b).md")), "do B\n");
    }

    /// Tudo o que está na pasta, menos o git.
    fn pasta(b: &Path) -> BTreeMap<String, String> {
        std::fs::read_dir(b)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name() != ".git")
            .map(|e| (e.file_name().to_string_lossy().into(), ler(e.path())))
            .collect()
    }

    #[test]
    fn a_nota_resolvida_e_a_nota_nova_nao_somem_com_a_juncao_abandonada() {
        let (d, a, b) = dividir("a.md");
        std::fs::write(b.join("minha.md"), "antes\n").unwrap();
        g(&b, &["add", "minha.md"]);
        largar_no_meio(&b, ABANDONADA);
        // Resolveu, deu `git add`, criou uma nota nova, e foi embora sem gravar.
        std::fs::write(b.join("a.md"), "resolvi na mão\n").unwrap();
        std::fs::write(b.join("nova.md"), "ideia nova\n").unwrap();
        g(&b, &["add", "a.md", "nova.md"]);
        // E seguiu escrevendo numa nota que não tem nada com isso.
        std::fs::write(b.join("minha.md"), "depois\n").unwrap();
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t4");
        assert!(r.erro.is_none() && r.enviou, "{r:?}");
        let esperado = BTreeMap::from(
            [
                ("a.md", "do A\n"),
                ("a (notebook-b).md", "do B\n"),
                ("a (no meio da junção).md", "resolvi na mão\n"),
                ("nova.md", "ideia nova\n"),
                ("minha.md", "depois\n"),
            ]
            .map(|(n, t)| (n.to_string(), t.to_string())),
        );
        assert_eq!(pasta(&b), esperado);
        // E chega ao outro computador.
        sincronizar_brain(&a, "notebook-a", &SemAchados, "t5");
        assert_eq!(pasta(&a), esperado);
        drop(d);
    }

    #[test]
    fn a_copia_que_uma_volta_interrompida_ja_guardou_nao_se_repete() {
        let (_d, _a, b) = dividir("a.md");
        largar_no_meio(&b, ABANDONADA);
        std::fs::write(b.join("a.md"), "resolvi\n").unwrap();
        g(&b, &["add", "a.md"]);
        std::fs::write(b.join("a.md"), "mudei depois do add\n").unwrap();
        // Uma volta que caiu antes de desfazer já tinha guardado esta.
        std::fs::write(b.join("a (no meio da junção).md"), "resolvi\n").unwrap();
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t4");
        // O git não desfaz por cima do que mudou depois do `git add`: a junção fica com quem a começou.
        assert_eq!(r.erro, Some(ErroBrain::Ocupado));
        g(&b, &["add", "a.md"]);
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t5");
        assert!(r.erro.is_none(), "{r:?}");
        let p = pasta(&b);
        assert_eq!(p["a (no meio da junção).md"], "resolvi\n");
        assert_eq!(p["a (no meio da junção 2).md"], "mudei depois do add\n");
        assert_eq!(p.len(), 4, "{p:?}");
    }

    #[test]
    fn se_nao_da_para_desfazer_nada_se_mexe_e_nenhuma_copia_nasce_a_cada_volta() {
        let (d, remoto, a) = montar();
        let linhas = |x: &str, y: &str| format!("{x}\n1\n2\n3\n4\n5\n{y}\n");
        std::fs::write(a.join("a.md"), "base\n").unwrap();
        std::fs::write(a.join("longa.md"), linhas("alto", "pé")).unwrap();
        sincronizar_brain(&a, "a", &SemAchados, "t1");
        let b = d.path().join("b");
        clonar(&remoto, &b);
        std::fs::write(a.join("a.md"), "do A\n").unwrap();
        std::fs::write(a.join("longa.md"), linhas("alto do A", "pé")).unwrap();
        sincronizar_brain(&a, "a", &SemAchados, "t2");
        std::fs::write(b.join("a.md"), "do B\n").unwrap();
        std::fs::write(b.join("longa.md"), linhas("alto", "pé do B")).unwrap();
        largar_no_meio(&b, ABANDONADA);
        // O git juntou esta sozinho, e a pessoa escreveu por cima: ele recusa desfazer.
        std::fs::write(b.join("longa.md"), "escrevi por cima\n").unwrap();
        std::fs::write(b.join("a.md"), "resolvi\n").unwrap();
        g(&b, &["add", "a.md"]);
        let indice = || git_ok(&b, &["ls-files", "-s"]).unwrap();
        let antes = (pasta(&b), indice());
        for t in ["t3", "t4", "t5"] {
            let r = sincronizar_brain(&b, "b", &SemAchados, t);
            assert_eq!(r.erro, Some(ErroBrain::Ocupado));
            assert_eq!((pasta(&b), indice()), antes);
            assert!(b.join(".git/MERGE_HEAD").exists());
        }
        // Quem começou termina, e tudo sobe.
        g(&b, &["add", "-A"]);
        g(&b, &["commit", "-qm", "terminei"]);
        assert!(sincronizar_brain(&b, "b", &SemAchados, "t6").enviou);
    }

    #[test]
    fn juncao_de_outro_programa_que_acabou_de_comecar_fica_em_paz() {
        let (_d, _a, b) = dividir("a.md");
        largar_no_meio(&b, Duration::ZERO);
        let antes = ler(b.join("a.md"));
        let r = sincronizar_brain(&b, "notebook-b", &SemAchados, "t4");
        assert_eq!(r.erro, Some(ErroBrain::Ocupado));
        assert_eq!(ler(b.join("a.md")), antes);
        assert!(b.join(".git/MERGE_HEAD").exists());
    }

    struct AchaNoColchete;
    impl Varredura for AchaNoColchete {
        fn varrer_preparados(&self, _: &Path) -> Result<Vec<Achado>, String> {
            Ok(vec![Achado {
                arquivo: "acesso [x].md".into(),
                regra: "r".into(),
            }])
        }
    }

    #[test]
    fn senha_em_nome_com_colchete_tambem_fica_so_aqui() {
        let (d, remoto, a) = montar();
        std::fs::write(a.join("acesso [x].md"), "chave").unwrap();
        std::fs::write(a.join("ok.md"), "nota").unwrap();
        assert!(sincronizar_brain(&a, "n", &AchaNoColchete, "t").enviou);
        let b = d.path().join("b");
        clonar(&remoto, &b);
        assert!(b.join("ok.md").exists() && !b.join("acesso [x].md").exists());
    }

    #[test]
    fn sem_o_github_a_nota_fica_guardada_aqui_e_sobe_depois() {
        let (_d, remoto, a) = montar();
        std::fs::write(a.join("a.md"), "x\n").unwrap();
        assert!(sincronizar_brain(&a, "a", &SemAchados, "t1").enviou);
        let longe = remoto.with_extension("longe");
        std::fs::rename(&remoto, &longe).unwrap();
        std::fs::write(a.join("a.md"), "y\n").unwrap();
        let r = sincronizar_brain(&a, "a", &SemAchados, "t2");
        assert!(r.erro.is_some() && !r.enviou);
        assert_eq!(git_ok(&a, &["show", "HEAD:a.md"]).unwrap(), "y");
        std::fs::rename(&longe, &remoto).unwrap();
        assert!(sincronizar_brain(&a, "a", &SemAchados, "t3").enviou);
    }

    #[test]
    fn arquivo_com_senha_fica_so_aqui() {
        let (_d, remoto, a) = montar();
        std::fs::write(a.join("senha.md"), "chave").unwrap();
        std::fs::write(a.join("ok.md"), "nota").unwrap();
        let r = sincronizar_brain(&a, "n", &AchaSenha, "t");
        assert_eq!(r.retidos.len(), 1);
        assert!(r.enviou);
        let b = remoto.parent().unwrap().join("b");
        clonar(&remoto, &b);
        assert!(b.join("ok.md").exists());
        assert!(!b.join("senha.md").exists());
        assert!(a.join("senha.md").exists());
    }

    #[test]
    fn sem_rede_guarda_aqui_e_a_volta_manda_tudo() {
        let (_d, remoto, a) = montar();
        std::fs::write(a.join("um.md"), "um").unwrap();
        // O endereço não existe: se tentasse a rede, o erro seria do git, e não o nosso.
        let longe = a.join("nao-existe").to_string_lossy().to_string();
        g(&a, &["remote", "set-url", "origin", &longe]);
        let r = sem_rede(&a, "n", &SemAchados, "t1");
        assert_eq!((r.erro, r.respondeu), (Some(ErroBrain::SemRede), false));
        std::fs::write(a.join("dois.md"), "dois").unwrap();
        sem_rede(&a, "n", &SemAchados, "t2");
        g(
            &a,
            &["remote", "set-url", "origin", remoto.to_str().unwrap()],
        );
        let r = sincronizar_brain(&a, "n", &SemAchados, "t3");
        assert!(r.enviou && r.respondeu);
        let b = remoto.parent().unwrap().join("b");
        clonar(&remoto, &b);
        assert!(b.join("um.md").exists() && b.join("dois.md").exists());
    }

    #[test]
    fn varredura_quebrada_nada_sai() {
        let (_d, _remoto, a) = montar();
        std::fs::write(a.join("x.md"), "x").unwrap();
        let r = sincronizar_brain(&a, "n", &Quebrada, "t");
        assert!(matches!(r.erro, Some(ErroBrain::Varredura(_))));
        assert!(!r.enviou);
    }

    #[test]
    fn sem_brain() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            sincronizar_brain(d.path(), "n", &SemAchados, "t").erro,
            Some(ErroBrain::SemBrain)
        );
    }

    #[test]
    fn le_o_relatorio_do_gitleaks() {
        let a = ler_relatorio(r#"[{"File":"notas/x.md","RuleID":"github-pat","StartLine":3},{"File":"notas/x.md","RuleID":"generic-api-key","StartLine":9}]"#).unwrap();
        assert_eq!(
            a,
            vec![Achado {
                arquivo: "notas/x.md".into(),
                regra: "github-pat".into()
            }]
        );
        assert_eq!(ler_relatorio("").unwrap(), vec![]);
    }
}
