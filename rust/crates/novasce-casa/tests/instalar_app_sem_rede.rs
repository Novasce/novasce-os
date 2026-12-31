//! A rede cai no meio de instalar um aplicativo da Loja: ele não aparece como instalado, a linha diz que
//! foi a internet, e tentar de novo termina. O `flatpak` é de mentira, no PATH só deste teste.
#![cfg(unix)]
use novasce_casa::config_casa::SecaoLoja;
use novasce_casa::flatpak::Motivo;
use novasce_casa::loja::{EstaMaquina, Estado, Loja};
use std::os::unix::fs::PermissionsExt;

const APP: &str = "org.exemplo.App";

#[test]
fn a_rede_que_cai_no_meio_nao_perde_nada_e_a_volta_termina() {
    let d = tempfile::tempdir().unwrap();
    let (rede, lista) = (d.path().join("rede"), d.path().join("lista"));
    let p = d.path().join("flatpak");
    std::fs::write(
        &p,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n\
             list) cat {lista} 2>/dev/null; exit 0;;\n\
             install) [ -e {rede} ] || {{ echo 'error: While pulling: Could not resolve host' >&2; exit 1; }}; echo {APP} > {lista};;\n\
             esac\n",
            lista = lista.display(),
            rede = rede.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    let antes = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{antes}", d.path().display()));

    let secao = SecaoLoja {
        aplicativos: vec![APP.into()],
        completa: vec![],
    };
    let loja = Loja::nova(secao, Box::new(EstaMaquina));
    let instalar = || {
        assert_eq!(loja.comecar(APP), Ok(true));
        loja.terminar(APP);
        let app = loja.visao().aplicativos.remove(0);
        (app.estado, app.motivo)
    };
    assert_eq!(instalar(), (Estado::Disponivel, Some(Motivo::Rede)));
    std::fs::write(&rede, "").unwrap();
    assert_eq!(instalar(), (Estado::Instalado, None));
}
