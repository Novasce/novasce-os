//! A rede cai no meio de instalar a IA: nada roda pela metade, nada parece pronto, e a volta termina.
//! O `curl` e o `npm` são de mentira, na pasta da pessoa, que vem antes no PATH da instalação.
#![cfg(unix)]
use novasce_comecar::falhas::da_instalacao;
use novasce_comecar::ias::{instalada, instaladas, instalar, Ia};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn programa(casa: &Path, nome: &str, texto: &str) {
    let pasta = casa.join(".local/bin");
    std::fs::create_dir_all(&pasta).unwrap();
    let p = pasta.join(nome);
    std::fs::write(&p, format!("#!/bin/sh\n{texto}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_rede_que_cai_no_meio_da_instalacao_nao_deixa_rastro_e_a_volta_termina() {
    let d = tempfile::tempdir().unwrap();
    let casa = d.path();
    let rastro = casa.join("rodou-pela-metade");
    let pronto = casa.join(".local/bin/claude");

    // Metade do instalador chegou, e a rede caiu.
    programa(
        casa,
        "curl",
        &format!(
            "echo 'touch {}'; echo 'curl: (56) Recv failure: Connection reset by peer' >&2; exit 56",
            rastro.display()
        ),
    );
    let e = instalar(Ia::Claude, casa).unwrap_err();
    assert!(!rastro.exists(), "rodou meio instalador");
    assert!(!instalada(Ia::Claude, casa));
    assert_eq!(da_instalacao(Ia::Claude, &e, false).tipo, "sem-internet");

    // O npm desiste do mesmo jeito.
    programa(casa, "npm", "echo 'npm error code ENOTFOUND' >&2; exit 1");
    let e = instalar(Ia::Chatgpt, casa).unwrap_err();
    assert_eq!(da_instalacao(Ia::Chatgpt, &e, false).tipo, "sem-internet");
    assert!(instaladas(casa).is_empty());

    // A rede voltou: a mesma chamada termina, e a que já está pronta não se instala de novo.
    programa(
        casa,
        "curl",
        &format!("echo 'touch {0}; chmod +x {0}'", pronto.display()),
    );
    instalar(Ia::Claude, casa).unwrap();
    assert_eq!(instaladas(casa), ["claude"]);
    programa(casa, "curl", "exit 9");
    instalar(Ia::Claude, casa).unwrap();
}
