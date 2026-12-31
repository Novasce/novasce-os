//! Troca um arquivo de uma vez: escreve ao lado e muda o nome. Se faltar luz no meio, vale o antigo ou o
//! novo, nunca um pedaço.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Onde o arquivo espera a vez. Numa pasta `.d` ele fica um nível acima: o plasmalogin lê todo arquivo de
/// `/etc/plasmalogin.conf.d`, com qualquer nome, e o que uma queda deixasse ali valeria como configuração.
pub fn ao_lado(alvo: &Path) -> PathBuf {
    let pasta = alvo.parent().unwrap_or(Path::new("."));
    let pasta = match pasta.extension() {
        Some(fim) if fim == "d" => pasta.parent().unwrap_or(pasta),
        _ => pasta,
    };
    let nome = alvo.file_name().unwrap_or_default().to_string_lossy();
    pasta.join(format!(".{nome}.{}.novo", std::process::id()))
}

/// Grava `conteudo` em `caminho` com a permissão `modo`. A pasta já existe. Se `caminho` for um link, o
/// alvo é que troca.
pub fn de_uma_vez(caminho: &Path, conteudo: &[u8], modo: u32) -> io::Result<()> {
    let alvo = fs::canonicalize(caminho).unwrap_or_else(|_| caminho.to_path_buf());
    let novo = ao_lado(&alvo);
    let _ = fs::remove_file(&novo);
    let escrito = (|| {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(modo)
            .open(&novo)?;
        fs::set_permissions(&novo, fs::Permissions::from_mode(modo))?;
        f.write_all(conteudo)?;
        por_no_lugar(&novo, &alvo)
    })();
    if escrito.is_err() {
        let _ = fs::remove_file(&novo);
    }
    escrito
}

/// Leva para o lugar um arquivo já escrito ao lado (`ao_lado`), depois de ele estar mesmo no disco.
pub fn por_no_lugar(novo: &Path, alvo: &Path) -> io::Result<()> {
    File::open(novo)?.sync_all()?;
    fs::rename(novo, alvo)?;
    if let Some(pasta) = alvo.parent() {
        // A troca de nome também precisa chegar ao disco; sem isso, uma queda agora devolve o antigo inteiro.
        let _ = File::open(pasta).and_then(|p| p.sync_all());
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes(pasta: &Path) -> Vec<String> {
        let mut nomes: Vec<_> = fs::read_dir(pasta)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        nomes.sort();
        nomes
    }

    #[test]
    fn troca_o_arquivo_inteiro_com_a_permissao_pedida_e_sem_resto() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("papel");
        fs::write(&p, "sede\n").unwrap();
        // Quem já tinha o arquivo aberto segue lendo o antigo inteiro: é outro arquivo, não o mesmo cortado.
        let aberto = File::open(&p).unwrap();
        de_uma_vez(&p, b"autonoma\n", 0o640).unwrap();
        assert_eq!(io::read_to_string(aberto).unwrap(), "sede\n");
        assert_eq!(fs::read_to_string(&p).unwrap(), "autonoma\n");
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(nomes(d.path()), ["papel"]);
    }

    #[test]
    fn numa_pasta_d_a_espera_fica_fora_dela() {
        let d = tempfile::tempdir().unwrap();
        let pasta = d.path().join("plasmalogin.conf.d");
        fs::create_dir(&pasta).unwrap();
        let p = pasta.join("50-novasce-sede.conf");
        assert_eq!(ao_lado(&p).parent(), Some(d.path()));
        de_uma_vez(&p, b"[Autologin]\n", 0o644).unwrap();
        assert_eq!(nomes(&pasta), ["50-novasce-sede.conf"]);
        assert_eq!(nomes(d.path()), ["plasmalogin.conf.d"]);
    }

    #[test]
    fn quando_nao_da_o_antigo_fica_e_nao_sobra_resto() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("ocupado");
        fs::create_dir(&p).unwrap();
        fs::write(p.join("dentro"), "x").unwrap();
        assert!(de_uma_vez(&p, b"y", 0o644).is_err());
        assert_eq!(nomes(d.path()), ["ocupado"]);
        assert_eq!(fs::read_to_string(p.join("dentro")).unwrap(), "x");
    }

    #[test]
    fn link_continua_link_e_o_alvo_e_que_troca() {
        let d = tempfile::tempdir().unwrap();
        let (real, link) = (d.path().join("real"), d.path().join("link"));
        fs::write(&real, "velho").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        de_uma_vez(&link, b"novo", 0o644).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "novo");
    }
}
