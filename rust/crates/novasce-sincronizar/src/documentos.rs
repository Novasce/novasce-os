//! Documentos ↔ Google Drive com rclone bisync. Conflito nunca sobrescreve.
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const FILTROS: &str = "- .~lock.*#\n- ~$*\n- *.tmp\n- .directory\n- .Trash-*/**\n";

pub struct ConfigDocs {
    pub local: PathBuf,
    pub remoto: String,
    pub maquina: String,
    pub filtros: PathBuf,
    pub cache_bisync: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ErroDocs {
    SemRemoto,
    PrecisaResync,
    SemRede,
    Falhou(String),
}

pub fn remoto_de(pasta: &str) -> String {
    format!("gdrive:{pasta}")
}

/// Não há anotação nenhuma de onde partir. A de antes (`.lst-old`) serve: o rclone se recupera por ela.
pub fn precisa_resync(c: &ConfigDocs) -> bool {
    !std::fs::read_dir(&c.cache_bisync)
        .map(|it| {
            it.flatten().any(|e| {
                let nome = e.file_name();
                let nome = nome.to_string_lossy();
                nome.ends_with(".path1.lst") || nome.ends_with(".path1.lst-old")
            })
        })
        .unwrap_or(false)
}

/// `do_zero`: compara os dois lados sem saber o que mudou, com a hora de agora em algarismos. A versão mais
/// nova vence, e a outra fica ao lado com o nome da máquina e essa hora, que a janela Nuvem reconhece como
/// "Duas versões". Sozinho, o `--resync` do rclone faria a daqui passar por cima da mais nova de lá.
pub fn args_bisync(c: &ConfigDocs, do_zero: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = vec![
        "bisync".into(),
        c.local.to_string_lossy().into(),
        c.remoto.clone(),
    ];
    for x in [
        "--conflict-resolve",
        "path2",
        "--conflict-loser",
        "num",
        "--conflict-suffix",
        &c.maquina,
        "--suffix-keep-extension",
        "--resilient",
        "--recover",
        "--max-lock",
        "2m",
        "--create-empty-src-dirs",
        "--use-json-log",
        "--stats",
        "2s",
        "--stats-log-level",
        "NOTICE",
    ] {
        a.push(x.into());
    }
    a.push("--filters-file".into());
    a.push(c.filtros.to_string_lossy().into());
    if let Some(hora) = do_zero {
        a.extend(["--resync", "--resync-mode", "newer", "--suffix"].map(String::from));
        a.push(format!(".{}{hora}", c.maquina));
    }
    a
}

pub fn progresso(linha: &str) -> Option<u8> {
    let v: serde_json::Value = serde_json::from_str(linha).ok()?;
    let bytes = v["stats"]["bytes"].as_f64()?;
    let total = v["stats"]["totalBytes"].as_f64()?;
    (total > 0.0).then(|| ((bytes / total) * 100.0).clamp(0.0, 100.0) as u8)
}

/// Só estas frases pedem para refazer do zero. As falhas passageiras também falam em `--resync`: "Error is
/// retryable without --resync", e "Must run --resync to recover", de que o `--recover` dá conta sozinho; se
/// não der, a volta seguinte diz que não achou a anotação.
const PEDE_DO_ZERO: [&str; 3] = [
    "cannot find prior",
    "(must run --resync)",
    "out of sync, run --resync",
];

/// O texto de uma linha do registro do rclone, que sai em JSON.
fn dito(linha: &str) -> String {
    serde_json::from_str::<serde_json::Value>(linha)
        .ok()
        .and_then(|v| v["msg"].as_str().map(str::to_string))
        .unwrap_or_else(|| linha.to_string())
}

pub fn classificar(saida: &str) -> ErroDocs {
    if PEDE_DO_ZERO.iter().any(|t| saida.contains(t)) {
        ErroDocs::PrecisaResync
    } else if [
        "no such host",
        "dial tcp",
        "network is unreachable",
        "i/o timeout",
    ]
    .iter()
    .any(|t| saida.contains(t))
    {
        ErroDocs::SemRede
    } else if saida.contains("Bisync aborted") {
        ErroDocs::Falhou("A próxima tentativa é sozinha.".into())
    } else {
        ErroDocs::Falhou(
            dito(
                saida
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or(""),
            )
            .chars()
            .take(200)
            .collect(),
        )
    }
}

/// O nome entre aspas como o Go o escreve na listagem do rclone.
fn sem_aspas(t: &str) -> Option<String> {
    let mut letras = t.trim().strip_prefix('"')?.strip_suffix('"')?.chars();
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(c) = letras.next() {
        let digitos = match (c, if c == '\\' { letras.next()? } else { c }) {
            ('\\', 'x') => 2,
            ('\\', 'u') => 4,
            ('\\', 'U') => 8,
            ('\\', outra) => {
                bytes.push(match outra {
                    'n' => b'\n',
                    't' => b'\t',
                    'r' => b'\r',
                    'a' => 7,
                    'b' => 8,
                    'v' => 11,
                    'f' => 12,
                    o => u8::try_from(o).ok()?,
                });
                continue;
            }
            _ => {
                bytes.extend(c.to_string().into_bytes());
                continue;
            }
        };
        let n = u32::from_str_radix(&letras.by_ref().take(digitos).collect::<String>(), 16).ok()?;
        if digitos == 2 {
            bytes.push(u8::try_from(n).ok()?);
        } else {
            bytes.extend(char::from_u32(n)?.to_string().into_bytes());
        }
    }
    String::from_utf8(bytes).ok()
}

/// O que estava igual aqui e no Drive quando a última cópia terminou: tamanho e hora (ms) de cada
/// arquivo. É a anotação do próprio rclone; sem ela, não há cópia terminada.
pub fn listagem(cache_bisync: &Path) -> Option<HashMap<String, (u64, i64)>> {
    let mais_nova = std::fs::read_dir(cache_bisync)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".path1.lst"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())?;
    let texto = std::fs::read_to_string(mais_nova.path()).ok()?;
    Some(texto.lines().filter_map(linha_da_listagem).collect())
}

/// `-        2 - - 2026-12-31T14:59:30.415675391+0000 "sub/b.txt"`
fn linha_da_listagem(l: &str) -> Option<(String, (u64, i64))> {
    let i = l.find('"')?;
    let nome = sem_aspas(&l[i..])?;
    let mut campos = l[..i].split_whitespace();
    if campos.next()? != "-" {
        return None;
    }
    let tamanho = campos.next()?.parse().ok()?;
    let hora = campos.nth(2)?;
    let ms = chrono::DateTime::parse_from_str(hora, "%Y-%m-%dT%H:%M:%S%.f%z")
        .ok()?
        .timestamp_millis();
    Some((nome, (tamanho, ms)))
}

/// Roda um bisync. `ao_progresso` recebe o percentual enquanto sobe e desce.
pub fn rodar(c: &ConfigDocs, mut ao_progresso: impl FnMut(u8)) -> Result<(), ErroDocs> {
    std::fs::create_dir_all(&c.local).map_err(|e| ErroDocs::Falhou(e.to_string()))?;
    std::fs::write(&c.filtros, FILTROS).map_err(|e| ErroDocs::Falhou(e.to_string()))?;
    let hora = chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
    let do_zero = precisa_resync(c).then_some(hora.as_str());
    let mut filho = Command::new("rclone")
        .args(args_bisync(c, do_zero))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ErroDocs::Falhou(e.to_string()))?;
    let mut tudo = String::new();
    if let Some(err) = filho.stderr.take() {
        for linha in BufReader::new(err).lines().map_while(Result::ok) {
            if let Some(p) = progresso(&linha) {
                ao_progresso(p);
            }
            tudo.push_str(&linha);
            tudo.push('\n');
        }
    }
    let status = filho.wait().map_err(|e| ErroDocs::Falhou(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(classificar(&tudo))
    }
}

pub fn cache_bisync_padrao(casa: &Path) -> PathBuf {
    casa.join(".cache/rclone/bisync")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cfg(d: &Path) -> ConfigDocs {
        ConfigDocs {
            local: d.join("Documentos"),
            remoto: remoto_de("Novasce OS/Documentos"),
            maquina: "notebook-do-luan".into(),
            filtros: d.join("filtros.txt"),
            cache_bisync: d.join("bisync"),
        }
    }

    #[test]
    fn argumentos_do_bisync() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg(d.path());
        let a = args_bisync(&c, None);
        assert_eq!(a[0], "bisync");
        assert_eq!(a[2], "gdrive:Novasce OS/Documentos");
        for par in [
            ["--conflict-resolve", "path2"],
            ["--conflict-loser", "num"],
            ["--conflict-suffix", "notebook-do-luan"],
            ["--max-lock", "2m"],
        ] {
            let i = a.iter().position(|x| x == par[0]).unwrap();
            assert_eq!(a[i + 1], par[1]);
        }
        assert!(
            a.contains(&"--suffix-keep-extension".to_string())
                && a.contains(&"--use-json-log".to_string())
        );
        assert!(!a.contains(&"--resync".to_string()));
        // Do zero, a mais nova vence e a outra fica ao lado. Fora daí, nada ganha outro nome.
        assert!(!a.contains(&"--suffix".to_string()));
        let zero = args_bisync(&c, Some("20261231130500"));
        assert_eq!(
            zero[a.len()..],
            [
                "--resync",
                "--resync-mode",
                "newer",
                "--suffix",
                ".notebook-do-luan20261231130500"
            ]
        );
    }

    #[test]
    fn primeira_vez_ate_existir_a_listagem() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg(d.path());
        assert!(precisa_resync(&c));
        std::fs::create_dir_all(&c.cache_bisync).unwrap();
        std::fs::write(
            c.cache_bisync
                .join("home_luan_Documentos..gdrive_Novasce OS_Documentos.path1.lst"),
            "",
        )
        .unwrap();
        assert!(!precisa_resync(&c));
        // Falhou no meio: sobra a anotação de antes, e o rclone se recupera por ela.
        let nome = c
            .cache_bisync
            .join("home_luan_Documentos..gdrive_Novasce OS_Documentos.path1.lst");
        std::fs::rename(&nome, nome.with_extension("lst-old")).unwrap();
        assert!(!precisa_resync(&c));
        std::fs::rename(
            nome.with_extension("lst-old"),
            nome.with_extension("lst-err"),
        )
        .unwrap();
        assert!(precisa_resync(&c));
    }

    #[test]
    fn progresso_do_log_json() {
        assert_eq!(
            progresso(
                r#"{"level":"notice","msg":"...","stats":{"bytes":620,"totalBytes":1000},"time":"x"}"#
            ),
            Some(62)
        );
        assert_eq!(
            progresso(r#"{"level":"notice","stats":{"bytes":0,"totalBytes":0}}"#),
            None
        );
        assert_eq!(progresso("texto solto"), None);
    }

    #[test]
    fn erro_do_rclone_vira_motivo() {
        assert_eq!(classificar("ERROR : Bisync critical error: cannot find prior Path1 or Path2 listings, likely due to critical error on prior run. Must run --resync to recover."), ErroDocs::PrecisaResync);
        assert_eq!(
            classificar(
                "Failed to create file system: dial tcp: lookup www.googleapis.com: no such host"
            ),
            ErroDocs::SemRede
        );
        assert!(matches!(classificar("outra coisa"), ErroDocs::Falhou(_)));
        // Copiado do rclone 1.76.1: a falha passageira também fala em --resync.
        let linha = |m: &str| format!(r#"{{"time":"x","level":"error","msg":"{m}"}}"#);
        let passageira =
            linha("Bisync aborted. Error is retryable without --resync due to --resilient mode.");
        let recupera_sozinho = linha("Bisync aborted. Must run --resync to recover.");
        for (causa, fim, esperado) in [
            (
                "Bisync critical error: empty current Path2 listing: x",
                &passageira,
                None,
            ),
            (
                "Failed to copy: read tcp: dial tcp: i/o timeout",
                &recupera_sozinho,
                Some(ErroDocs::SemRede),
            ),
            (
                "Bisync critical error: filters file has changed (must run --resync): f",
                &passageira,
                Some(ErroDocs::PrecisaResync),
            ),
            (
                "Bisync critical error: cannot find prior Path1 or Path2 listings, likely",
                &passageira,
                Some(ErroDocs::PrecisaResync),
            ),
            (
                "Bisync critical error: path1 and path2 are out of sync, run --resync to recover",
                &passageira,
                Some(ErroDocs::PrecisaResync),
            ),
        ] {
            let esperado = esperado
                .unwrap_or_else(|| ErroDocs::Falhou("A próxima tentativa é sozinha.".into()));
            assert_eq!(
                classificar(&format!("{}\n{fim}\n", linha(causa))),
                esperado,
                "{causa}"
            );
        }
    }

    #[test]
    fn le_a_anotacao_que_o_rclone_deixa() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(listagem(d.path()), None);
        // Copiado de uma rodada de verdade do rclone 1.71, com nomes de exemplo.
        let texto = concat!(
            "# bisync listing v1 from 2026-12-31T14:59:30.462780773+0000\n",
            "-        3 - - 2026-12-31T14:59:30.415675391+0000 \"nota \\\"x\\\" ção.md\"\n",
            "d       -1 - - 2026-12-31T14:59:30.415675391+0000 \"sub\"\n",
            "-       20 md5:abc - 2026-12-31T14:59:31.000000000+0000 \"sub/a\\u00a0b\\\\.txt\"\n",
        );
        std::fs::write(d.path().join("x..y.path1.lst"), texto).unwrap();
        let l = listagem(d.path()).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l["nota \"x\" ção.md"], (3, 1_798_729_170_415));
        assert_eq!(l["sub/a\u{a0}b\\.txt"], (20, 1_798_729_171_000));
    }

    #[test]
    fn filtros_ignoram_arquivo_temporario() {
        assert!(FILTROS.contains("- .~lock.*#") && FILTROS.contains("- ~$*"));
    }
}
