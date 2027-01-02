//! O caderno do dia dela: o que entra, o que se guarda e o que sai.
use novasce_core::contrato::{EstadoNoDia, SessaoDoDia};
use novasce_sinal::dia::{anotar, ler, uma_linha, Aviso, MAIS_SESSOES};
use std::path::Path;

const HORA: i64 = 3600;
const AGORA: i64 = 1_798_862_400;
const BOOT: &str = "boot-a\n";

fn eu() -> u32 {
    // SAFETY: geteuid não tem efeito colateral.
    unsafe { libc::geteuid() }
}

fn diz(pasta: &Path, quando: i64, texto: &str) {
    let aviso: Aviso = serde_json::from_str(texto).unwrap();
    anotar(pasta, eu(), aviso, quando, BOOT).unwrap();
}

fn no_disco(pasta: &Path) -> String {
    std::fs::read_dir(pasta)
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect()
}

#[test]
fn do_comeco_ao_fim_com_as_horas_certas() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    diz(
        p,
        AGORA,
        r#"{"id":"n1","estado":"rodando","titulo":"Conferir os textos","quem":"Ana","pessoal":false}"#,
    );
    // Dizer de novo que está rodando não muda a hora.
    diz(p, AGORA + 60, r#"{"id":"n1","estado":"rodando"}"#);
    let esperado = SessaoDoDia {
        id: ler(p, AGORA, BOOT)[0].id.clone(),
        titulo: Some("Conferir os textos".into()),
        quem: Some("Ana".into()),
        pessoal: false,
        estado: EstadoNoDia::Rodando,
        comecou_em: AGORA,
        mudou_em: Some(AGORA),
        resultado: None,
    };
    assert_eq!(ler(p, AGORA + 90, BOOT), std::slice::from_ref(&esperado));

    diz(p, AGORA + 120, r#"{"id":"n1","estado":"espera"}"#);
    assert_eq!(
        ler(p, AGORA + 130, BOOT)[0],
        SessaoDoDia {
            estado: EstadoNoDia::Espera,
            mudou_em: Some(AGORA + 120),
            ..esperado.clone()
        }
    );

    diz(
        p,
        AGORA + 300,
        r#"{"id":"n1","estado":"terminou","resultado":"12 conferidos"}"#,
    );
    assert_eq!(
        ler(p, AGORA + 310, BOOT)[0],
        SessaoDoDia {
            estado: EstadoNoDia::Terminou,
            mudou_em: Some(AGORA + 300),
            resultado: Some("12 conferidos".into()),
            ..esperado
        }
    );
}

/// O título da sessão pessoal não chega nem ao disco. E quem não diz se é pessoal é tratado como pessoal.
#[test]
fn o_titulo_da_pessoal_nao_se_guarda() {
    for pessoal in [r#""pessoal":true,"#, ""] {
        let d = tempfile::tempdir().unwrap();
        let texto = format!(
            r#"{{"id":"n1",{pessoal}"estado":"terminou","titulo":"SEGREDO","quem":"Bia","resultado":"SEGREDO"}}"#
        );
        diz(d.path(), AGORA, &texto);
        assert!(!no_disco(d.path()).contains("SEGREDO"));
        let s = &ler(d.path(), AGORA, BOOT)[0];
        assert_eq!((&s.titulo, &s.resultado), (&None, &None));
        assert_eq!((s.pessoal, s.quem.as_deref()), (true, Some("Bia")));
    }
}

#[test]
fn a_que_vira_pessoal_perde_o_titulo_que_tinha() {
    let d = tempfile::tempdir().unwrap();
    diz(
        d.path(),
        AGORA,
        r#"{"id":"n1","estado":"rodando","titulo":"SEGREDO","pessoal":false}"#,
    );
    diz(
        d.path(),
        AGORA,
        r#"{"id":"n1","estado":"rodando","pessoal":true}"#,
    );
    assert!(!no_disco(d.path()).contains("SEGREDO"));
}

/// O nome que quem roda a sessão deu pode dizer do que se trata: a máquina manda uma impressão dele.
#[test]
fn o_id_que_sai_nao_diz_do_que_se_trata_e_nao_muda() {
    let d = tempfile::tempdir().unwrap();
    diz(d.path(), AGORA, r#"{"id":"terapia","estado":"rodando"}"#);
    let id = |quando| ler(d.path(), quando, BOOT)[0].id.clone();
    assert_eq!(id(AGORA), format!("{}-e1364a0d3f4e2123", eu()));
    assert_eq!(id(AGORA), id(AGORA + 60));
}

/// Arquivo escrito à mão, sem passar pelo programa: a saída confere de novo.
#[test]
fn o_arquivo_escrito_a_mao_passa_pela_mesma_regra() {
    let d = tempfile::tempdir().unwrap();
    let escrever = |nome: &str, pessoal: bool| {
        let texto = serde_json::json!({
            "titulo": format!("SEGREDO /etc/novasce/x {}", "a ".repeat(400)), "quem": "Ana", "pessoal": pessoal,
            "estado": "terminou", "comecou": AGORA + HORA, "mudou": AGORA + HORA, "resultado": "SEGREDO",
            "processo": null, "boot": "boot-a"
        });
        std::fs::write(d.path().join(nome), texto.to_string()).unwrap();
    };
    escrever(&format!("{}-aberta.json", eu()), false);
    escrever(&format!("{}-pessoal.json", eu()), true);
    escrever(&format!("{}-outra.json", eu() + 1), false); // diz que é de outra conta
    escrever("sem-conta.json", false);
    escrever(&format!("{}-.oculto.json", eu()), false);
    let dia = ler(d.path(), AGORA, BOOT);
    assert_eq!(dia.len(), 2);
    let (pessoal, aberta): (Vec<_>, Vec<_>) = dia.iter().partition(|s| s.pessoal);
    assert_eq!((&pessoal[0].titulo, &pessoal[0].resultado), (&None, &None));
    let titulo = aberta[0].titulo.as_deref().unwrap();
    assert!(titulo.starts_with("SEGREDO (caminho) a a"), "{titulo}");
    assert_eq!(titulo.chars().count(), 120);
    // Relógio adiantado não inventa o futuro.
    assert_eq!(aberta[0].mudou_em, Some(AGORA));
}

#[test]
fn atalho_cano_arquivo_grande_e_estragado_nao_entram_nem_prendem() {
    let d = tempfile::tempdir().unwrap();
    let nome = |n: &str| d.path().join(format!("{}-{n}.json", eu()));
    diz(
        d.path(),
        AGORA,
        r#"{"id":"boa","estado":"rodando","titulo":"boa","pessoal":false}"#,
    );
    std::os::unix::fs::symlink(nome("boa"), nome("atalho")).unwrap();
    std::fs::write(nome("grande"), vec![b' '; 9 * 1024]).unwrap();
    std::fs::write(nome("estragado"), "{").unwrap();
    std::fs::create_dir(nome("pasta")).unwrap();
    let cano = std::ffi::CString::new(nome("cano").to_str().unwrap()).unwrap();
    // SAFETY: o caminho é uma string terminada em zero que vive até o fim da chamada.
    assert_eq!(unsafe { libc::mkfifo(cano.as_ptr(), 0o600) }, 0);
    let dia = ler(d.path(), AGORA, BOOT);
    assert_eq!(dia.len(), 1);
    assert_eq!(dia[0].titulo.as_deref(), Some("boa"));
    assert!(ler(&d.path().join("nao-existe"), AGORA, BOOT).is_empty());
}

#[test]
fn a_que_morreu_sem_avisar_caiu_e_a_que_espera_um_sim_continua() {
    let d = tempfile::tempdir().unwrap();
    let mut viva = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    for estado in ["rodando", "espera"] {
        let texto = format!(
            r#"{{"id":"{estado}","titulo":"{estado}","pessoal":false,"estado":"{estado}","processo":{}}}"#,
            viva.id()
        );
        diz(d.path(), AGORA, &texto);
    }
    let estados = |boot| -> Vec<(EstadoNoDia, Option<i64>)> {
        let mut dia = ler(d.path(), AGORA + 60, boot);
        dia.sort_by_key(|s| s.titulo.clone()); // espera, rodando
        dia.iter().map(|s| (s.estado, s.mudou_em)).collect()
    };
    let espera = (EstadoNoDia::Espera, Some(AGORA));
    let rodando = (EstadoNoDia::Rodando, Some(AGORA));
    // A hora da queda ninguém viu: vai sem ela.
    let caiu = (EstadoNoDia::Caiu, None);
    assert_eq!(estados(BOOT), [espera, rodando]);
    assert_eq!(estados("boot-b"), [espera, caiu], "a máquina religou");
    viva.kill().unwrap();
    viva.wait().unwrap();
    assert_eq!(estados(BOOT), [espera, caiu], "o programa morreu");
}

#[test]
fn as_abertas_primeiro_as_velhas_fora_e_nunca_mais_que_o_teto() {
    let d = tempfile::tempdir().unwrap();
    diz(
        d.path(),
        AGORA - 90 * HORA,
        r#"{"id":"aberta","titulo":"aberta","pessoal":false,"estado":"espera"}"#,
    );
    diz(
        d.path(),
        AGORA - 49 * HORA,
        r#"{"id":"velha","titulo":"velha","pessoal":false,"estado":"terminou"}"#,
    );
    for i in 0..MAIS_SESSOES as i64 + 5 {
        diz(
            d.path(),
            AGORA - i * 60,
            &format!(r#"{{"id":"n{i}","titulo":"n{i}","pessoal":false,"estado":"terminou"}}"#),
        );
    }
    let dia = ler(d.path(), AGORA, BOOT);
    assert_eq!(dia.len(), MAIS_SESSOES);
    let titulo = |i: usize| dia[i].titulo.as_deref().unwrap();
    assert_eq!((titulo(0), titulo(1)), ("aberta", "n0"));
    assert!((0..dia.len()).all(|i| titulo(i) != "velha"));
}

#[test]
fn o_texto_vira_uma_linha_sem_o_que_nao_pode_sair() {
    for (entra, sai) in [
        ("  Conferir\n os \t textos ", "Conferir os textos"),
        (
            "\u{202e}virado\u{200b} e \u{1b}[31mcolorido",
            "virado e [31mcolorido",
        ),
        (
            "li /var/home/ana/x.md e ~/notas",
            "li (caminho) e (caminho)",
        ),
        ("mudei src/modules/os.ts, pronto", "mudei (caminho) pronto"),
        ("abri https://exemplo.com/a?b=1", "abri (endereço)"),
        ("escrevi a ana@exemplo.com hoje", "escrevi a (e-mail) hoje"),
        ("token nvos_m_0123456789abcdef", "token (oculto)"),
        ("CHAVE=a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6", "(oculto)"),
        // O que parece, e não é.
        (
            "site e/ou app, 31/12/2026, 2/3 prontos",
            "site e/ou app, 31/12/2026, 2/3 prontos",
        ),
        (
            "R$ 1.240,50 em 3 notas... fim",
            "R$ 1.240,50 em 3 notas... fim",
        ),
        (
            "interinstitucionalizacaodesproporcional",
            "interinstitucionalizacaodesproporcional",
        ),
    ] {
        assert_eq!(uma_linha(entra, 120).as_deref(), Some(sai), "{entra:?}");
    }
    assert_eq!(uma_linha(" \n\u{200b} ", 120), None);
    assert_eq!(
        uma_linha(&"é".repeat(130), 120).unwrap().chars().count(),
        120
    );
}
