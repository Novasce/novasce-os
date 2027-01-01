//! Onde o sinal de minuto em minuto liga, lido da unidade de verdade em `system_files/`.
use std::path::{Path, PathBuf};
use std::process::Command;

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn unidade() -> String {
    let p = raiz().join("system_files/usr/lib/systemd/system/novasce-sinal-minuto.service");
    std::fs::read_to_string(p).unwrap()
}

/// Roda as condições da unidade, com `/etc/novasce` numa pasta de mentira.
fn liga(etc: &Path) -> bool {
    let texto = unidade();
    let condicoes: Vec<&str> = texto
        .lines()
        .filter_map(|l| l.strip_prefix("ExecCondition=/usr/bin/"))
        .collect();
    assert_eq!(condicoes.len(), 2);
    condicoes.iter().all(|c| {
        let c = c.replace("/etc/novasce", etc.to_str().unwrap());
        let mut partes = c.split_whitespace();
        Command::new(partes.next().unwrap())
            .args(partes)
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    })
}

#[test]
fn liga_na_sede_e_na_que_trabalha_sozinha_e_nunca_na_de_uma_pessoa() {
    let etc = tempfile::tempdir().unwrap();
    assert!(!liga(etc.path()), "máquina sem papel");
    for (papel, esperado) in [("sede", true), ("autonoma", true), ("notebook", false)] {
        std::fs::write(etc.path().join("papel"), format!("{papel}\n")).unwrap();
        assert_eq!(liga(etc.path()), esperado, "{papel}");
    }
}

#[test]
fn com_o_sem_coletor_nao_liga() {
    let etc = tempfile::tempdir().unwrap();
    std::fs::write(etc.path().join("papel"), "sede\n").unwrap();
    std::fs::write(etc.path().join("sem-coletor"), "").unwrap();
    assert!(!liga(etc.path()));
}

#[test]
fn liga_no_boot_sem_ninguem_entrar_e_o_systemd_vigia() {
    let u = unidade();
    for linha in [
        "WantedBy=multi-user.target",
        "Restart=always",
        "Type=notify",
        "StartLimitIntervalSec=0",
    ] {
        assert!(u.lines().any(|l| l == linha), "{linha}");
    }
    assert!(u.contains("\nWatchdogSec="));
    // Sem isto ele não ouve a volta da rede: a pasta /var/run, onde procuraria, some com a /var.
    assert!(u.contains("\nTemporaryFileSystem=/var:ro\n"));
    assert!(
        u.contains("\nEnvironment=DBUS_SYSTEM_BUS_ADDRESS=unix:path=/run/dbus/system_bus_socket\n")
    );
    assert!(!u.contains("graphical"));
    let servicos = std::fs::read_to_string(raiz().join("build_files/60-servicos.sh")).unwrap();
    assert!(servicos.contains("novasce-sinal-minuto.service"));
}
