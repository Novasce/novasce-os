//! O Flatpak escolhe os idiomas do aplicativo pelo ambiente. Com `LC_ALL=C` ele não acha nenhum e baixa
//! todos (medido no 1.14). A saída continua em inglês, que é a que o `motivo` lê.
#![cfg(unix)]
use novasce_casa::flatpak::instalar;
use std::os::unix::fs::PermissionsExt;

#[test]
fn so_as_mensagens_vao_em_ingles_e_o_idioma_da_pessoa_fica() {
    let d = tempfile::tempdir().unwrap();
    let (visto, p) = (d.path().join("visto"), d.path().join("flatpak"));
    let script = format!(
        "#!/bin/sh\necho \"${{LC_ALL-nada}} $LANG $LC_MESSAGES\" >> {}\n",
        visto.display()
    );
    std::fs::write(&p, script).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", d.path());

    std::env::remove_var("LC_ALL");
    std::env::set_var("LANG", "pt_BR.UTF-8");
    instalar("org.exemplo.App").unwrap();
    // Um `LC_ALL` herdado venceria o das mensagens: ele sai, e o idioma dele fica.
    std::env::set_var("LC_ALL", "es_ES.UTF-8");
    instalar("org.exemplo.App").unwrap();

    let visto = std::fs::read_to_string(visto).unwrap();
    let linhas: Vec<&str> = visto.lines().collect();
    let (pt, es) = ("nada pt_BR.UTF-8 C", "nada es_ES.UTF-8 C");
    assert_eq!(linhas, [pt, pt, es, es]);
}
