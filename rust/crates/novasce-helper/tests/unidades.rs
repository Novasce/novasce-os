//! O que cada papel liga, lido das unidades de verdade em `system_files/`: a condição de cada
//! uma roda aqui com o `grep` da máquina e um arquivo de papel de mentira.
use std::path::PathBuf;
use std::process::Command;

const PAPEIS: [&str; 4] = ["sede", "notebook", "autonoma", "servidor"];

fn unidade(caminho: &str) -> String {
    let raiz =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../system_files/usr/lib/systemd");
    std::fs::read_to_string(raiz.join(caminho)).unwrap_or_else(|e| panic!("{caminho}: {e}"))
}

/// Os papéis em que a unidade liga, pela `ExecCondition` dela.
fn liga_em(caminho: &str) -> Vec<&'static str> {
    let texto = unidade(caminho);
    let condicao = texto
        .lines()
        .find_map(|l| l.strip_prefix("ExecCondition="))
        .unwrap_or_else(|| panic!("{caminho} sem ExecCondition"));
    let palavras: Vec<&str> = condicao.split_whitespace().collect();
    assert_eq!(palavras.first(), Some(&"/usr/bin/grep"));
    assert_eq!(palavras.last(), Some(&"/etc/novasce/papel"));
    let pasta = tempfile::tempdir().unwrap();
    let papel = pasta.path().join("papel");
    PAPEIS
        .into_iter()
        .filter(|p| {
            std::fs::write(&papel, format!("{p}\n")).unwrap();
            Command::new("grep")
                .args(&palavras[1..palavras.len() - 1])
                .arg(&papel)
                .status()
                .unwrap()
                .success()
        })
        .collect()
}

#[test]
fn a_tv_e_so_da_sede() {
    for caminho in [
        "system/novasce-sede-guarda.service",
        "user/novasce-sede.service",
        "user/novasce-tranca.service",
    ] {
        assert_eq!(liga_em(caminho), ["sede"], "{caminho}");
    }
}

#[test]
fn os_agentes_rodam_na_sede_e_na_que_trabalha_sozinha() {
    let caminho = "system/novasce-assistente.service";
    assert_eq!(liga_em(caminho), ["sede", "autonoma"]);
    // Unidade do sistema com usuário próprio: sobe no boot, sem ninguém entrar.
    assert!(unidade(caminho).contains("\nUser=agentes\n"));
    assert!(unidade("system/novasce-assistente.timer").contains("WantedBy=timers.target"));
}

/// O sinal do dia sai em qualquer papel e sem sessão aberta: é unidade do sistema, liga pelo
/// `timers.target` no boot e não tem condição de papel nem de sessão.
#[test]
fn o_sinal_do_dia_nao_depende_de_ninguem_ter_entrado() {
    let timer = unidade("system/novasce-sinal.timer");
    assert!(timer.contains("OnBootSec=") && timer.contains("OnCalendar=daily"));
    assert!(timer.contains("WantedBy=timers.target"));
    let servico = unidade("system/novasce-sinal.service");
    assert!(!servico.contains("ExecCondition") && !servico.contains("graphical"));
}

/// Sem isto, uma falha ao ligar deixaria a versão nova segurada, sem aviso, até o próximo boot.
#[test]
fn a_conferencia_da_volta_tenta_de_novo_com_limite_e_roda_antes_de_cada_busca() {
    let t = unidade("system/novasce-versao.service");
    for linha in [
        "Restart=on-failure",
        "RestartSec=30",
        "StartLimitBurst=5",
        "TimeoutStartSec=2min",
    ] {
        assert!(t.contains(&format!("\n{linha}\n")), "{linha}");
    }
    // Roda sempre: é ela que anota que versão está com as contas em dia.
    assert!(!t.contains("Condition"));
    let busca = unidade("system/uupd.service.d/50-novasce-versao.conf");
    assert!(busca.contains(
        "ExecStartPre=-/usr/bin/timeout 120 /usr/libexec/novasce/novasce-helper versao conferir"
    ));
}

/// Ao desligar, a ordem se inverte: as contas vão de novo depois que todo mundo saiu.
#[test]
fn as_contas_vao_de_novo_ao_desligar_depois_que_todos_sairam() {
    let t = unidade("system/novasce-versao-desligar.service");
    assert!(t.contains("\nExecStop=/usr/libexec/novasce/novasce-helper versao desligar\n"));
    assert!(t.contains("\nRemainAfterExit=yes\n"));
    let antes = t.lines().find(|l| l.starts_with("Before=")).unwrap();
    assert!(antes.contains("systemd-user-sessions.service"));
}
