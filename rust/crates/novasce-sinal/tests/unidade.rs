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

/// O `/etc` e o `/var` de cada versão também aparecem pelo `/sysroot` e pelo `/ostree`: fechar só o caminho
/// de sempre deixava a senha de Wi-Fi e a chave de SSH a um caminho de distância.
#[test]
fn as_senhas_ficam_fora_do_alcance_por_todos_os_caminhos() {
    let texto = unidade();
    let fechados: Vec<&str> = texto
        .lines()
        .filter_map(|l| l.strip_prefix("InaccessiblePaths="))
        .flat_map(str::split_whitespace)
        .map(|p| p.trim_start_matches('-'))
        .collect();
    for p in ["/etc/NetworkManager", "/etc/ssh", "/sysroot", "/ostree"] {
        assert!(fechados.contains(&p), "{p} aberto");
    }
    // O SELinux não deixa o systemd cobrir estes dois, e com eles na lista o serviço nem ligava (medido numa
    // máquina virtual). Quem fecha o shadow é a permissão 0000, com um root sem poder nenhum e o /etc só de leitura.
    assert!(!fechados.iter().any(|p| p.ends_with("shadow")));
    assert!(texto.contains("\nCapabilityBoundingSet=\n"));
    assert!(texto.contains("\nProtectSystem=strict\n"));
}

/// O pior minuto cabe com folga no prazo do systemd: a pergunta da rede (5 s), a busca do nome (10 s), o
/// pedido (20 s) e a espera até o seguinte (60 s). O dia dela soma outra busca e outro pedido (30 s): 125 s.
#[test]
fn o_systemd_so_mata_quem_travou_mesmo() {
    assert!(unidade().contains("\nWatchdogSec=3min\n"));
}

/// O caderno é de todas as contas e de ninguém: cada uma escreve o seu, e só o sinal lê a lista.
#[test]
fn o_caderno_do_dia_chega_ao_servico_e_ninguem_lista_o_dos_outros() {
    use novasce_sinal::dia::CADERNO;
    // Com o `-`: sem a pasta, o sinal de vida liga do mesmo jeito.
    let linha = format!("\nBindReadOnlyPaths=/var/lib/novasce -{CADERNO}\n");
    assert!(unidade().contains(&linha), "{linha}");
    let p = raiz().join("system_files/usr/lib/tmpfiles.d/novasce-dia.conf");
    let texto = std::fs::read_to_string(p).unwrap();
    let regras: Vec<&str> = texto.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(regras, [format!("d {CADERNO} 3733 root root m:30d")]);
}
