//! O git da casa: sem pergunta na tela, nome de arquivo sempre ao pé da letra e uma vez de cada um.
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn comando(repo: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("git");
    c.args(args)
        .current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        // Uma nota chamada "plano [1].md" é um nome, não um padrão de busca.
        .env("GIT_LITERAL_PATHSPECS", "1")
        // Só ler não disputa a trava do índice com quem está gravando.
        .env("GIT_OPTIONAL_LOCKS", "0")
        // As frases de erro saem em inglês: é por elas que se sabe se foi a rede.
        .env("LC_ALL", "C");
    c
}

pub fn git(repo: &Path, args: &[&str]) -> Result<Output, String> {
    comando(repo, args).output().map_err(|e| e.to_string())
}

fn erro(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).trim().to_string()
}

pub fn git_ok(repo: &Path, args: &[&str]) -> Result<String, String> {
    let s = git(repo, args)?;
    if s.status.success() {
        Ok(String::from_utf8_lossy(&s.stdout).trim().to_string())
    } else {
        Err(erro(&s))
    }
}

/// Saída sem mexer em nada: conteúdo de nota e listas separadas por zero.
pub fn git_cru(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let s = git(repo, args)?;
    if s.status.success() {
        Ok(s.stdout)
    } else {
        Err(erro(&s))
    }
}

/// Lista separada por zero. Com `-z` o git não troca acento por código no nome do arquivo.
pub fn git_lista(repo: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    Ok(partes(&git_cru(repo, args)?))
}

pub fn partes(b: &[u8]) -> Vec<String> {
    b.split(|x| *x == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect()
}

/// Um comando que recebe a entrada pelo cano, com um índice à parte quando se monta uma árvore.
pub fn git_com(
    repo: &Path,
    indice: Option<&Path>,
    args: &[&str],
    entrada: &[u8],
) -> Result<String, String> {
    let mut c = comando(repo, args);
    if let Some(i) = indice {
        c.env("GIT_INDEX_FILE", i);
    }
    let mut filho = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut e) = filho.stdin.take() {
        e.write_all(entrada).map_err(|e| e.to_string())?;
    }
    let s = filho.wait_with_output().map_err(|e| e.to_string())?;
    if s.status.success() {
        Ok(String::from_utf8_lossy(&s.stdout).trim().to_string())
    } else {
        Err(erro(&s))
    }
}

/// A pasta do git do brain (`.git`, ou para onde ele aponta).
pub fn pasta_git(repo: &Path) -> PathBuf {
    git_ok(repo, &["rev-parse", "--absolute-git-dir"])
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo.join(".git"))
}

/// Quem segura mexe nas notas; quem espera, espera. Solta sozinha se o programa fechar.
pub struct Vez(#[allow(dead_code)] File);

/// O serviço e a janela mexem na mesma pasta: um de cada vez.
pub fn pegar_vez(repo: &Path, ate: Duration) -> Option<Vez> {
    let arquivo = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(pasta_git(repo).join("novasce.vez"))
        .ok()?;
    let comeco = Instant::now();
    loop {
        if arquivo.try_lock().is_ok() {
            return Some(Vez(arquivo));
        }
        if comeco.elapsed() >= ate {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A saída de erro do git fala de rede? Recusa do GitHub (403, conta que não vale mais) não é rede.
pub fn foi_a_rede(erro: &str) -> bool {
    const SINAIS: [&str; 11] = [
        "could not resolve",
        "couldn't connect",
        "failed to connect",
        "could not connect",
        "unable to access",
        "connection timed out",
        "connection refused",
        "connection reset",
        "operation timed out",
        "network is unreachable",
        "early eof",
    ];
    let e = erro.to_lowercase();
    !e.contains("returned error") && SINAIS.iter().any(|s| e.contains(s))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_do_github_nao_e_falta_de_internet() {
        assert!(foi_a_rede(
            "fatal: unable to access 'https://github.com/a/b.git/': Could not resolve host: github.com"
        ));
        assert!(!foi_a_rede(
            "fatal: unable to access 'https://github.com/a/b.git/': The requested URL returned error: 403"
        ));
        assert!(!foi_a_rede(
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled"
        ));
    }

    #[test]
    fn a_vez_e_de_um_so_e_volta_quando_ele_sai() {
        let d = tempfile::tempdir().unwrap();
        git_ok(d.path(), &["init", "-q"]).unwrap();
        let curto = Duration::from_millis(60);
        let vez = pegar_vez(d.path(), curto).unwrap();
        assert!(pegar_vez(d.path(), curto).is_none());
        drop(vez);
        assert!(pegar_vez(d.path(), curto).is_some());
    }
}
