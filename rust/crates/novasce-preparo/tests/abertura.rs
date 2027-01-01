//! Quando o Preparar abre sozinho: roda o script de verdade, com os caminhos trocados por uma pasta de
//! teste. A máquina que já foi preparada não vê nada disto depois de atualizar.
use std::path::Path;
use std::process::Command;

fn script() -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../system_files/usr/libexec/novasce/abrir-preparar");
    std::fs::read_to_string(p).unwrap()
}

/// Abriu? `grupos`: o que o `id -nG` responde para a conta que entrou.
fn abre(preparada: bool, grupos: &str, argumento: &str) -> bool {
    let d = tempfile::tempdir().unwrap();
    let em = |n: &str| d.path().join(n).display().to_string();
    let texto = script();
    for original in ["/etc/novasce/preparado", "exec /usr/bin/novasce-preparar"] {
        assert_eq!(texto.matches(original).count(), 1, "{original}");
    }
    let texto = texto
        .replace("/etc/novasce/preparado", &em("preparado"))
        .replace(
            "exec /usr/bin/novasce-preparar",
            &format!("touch {}", em("abriu")),
        )
        .replace("id -nG", &format!("echo {grupos}"));
    if preparada {
        // Como qualquer versão antiga deixou: só importa existir.
        std::fs::write(em("preparado"), "ok\n").unwrap();
    }
    let saida = Command::new("bash")
        .args(["-c", &texto, "abrir-preparar", argumento])
        .status()
        .unwrap();
    assert!(saida.success());
    d.path().join("abriu").exists()
}

#[test]
fn maquina_ja_preparada_nao_ve_nada_depois_de_atualizar() {
    assert!(!abre(true, "ana wheel", ""));
    assert!(!abre(true, "ana", ""));
}

#[test]
fn maquina_nova_abre_sozinho_so_para_quem_administra() {
    assert!(abre(false, "ana wheel", ""));
    assert!(!abre(false, "ana", ""));
}

#[test]
fn pelo_menu_abre_sempre() {
    assert!(abre(true, "ana", "--sempre"));
}

#[test]
fn a_entrada_automatica_usa_esse_script_sem_o_sempre() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../system_files/etc/xdg/autostart/novasce-preparar.desktop");
    let atalho = std::fs::read_to_string(p).unwrap();
    assert!(atalho
        .lines()
        .any(|l| l == "Exec=/usr/libexec/novasce/abrir-preparar"));
}
