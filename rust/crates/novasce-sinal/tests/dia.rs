//! O caderno do dia dela: o que entra, o que se guarda e o que sai.
use novasce_core::contrato::{EstadoNoDia, SessaoDoDia};
use novasce_sinal::dia::{
    anotar, dividir, ler, uma_linha, Aviso, LETRAS_DE_QUEM, MAIS_ARQUIVOS, MAIS_LUGARES,
    MAIS_SESSOES,
};
use std::os::unix::fs::{symlink, MetadataExt};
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
        pedido: None,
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

/// A pasta é de todas as contas: uma delas poderia pôr um atalho com o nome da anotação de outra.
#[test]
fn anotar_nao_escreve_por_dentro_de_um_atalho() {
    let d = tempfile::tempdir().unwrap();
    let alheio = d.path().join("alheio");
    std::fs::write(&alheio, "de alguém").unwrap();
    let nome = d.path().join(format!("{}-n1.json", eu()));
    std::os::unix::fs::symlink(&alheio, &nome).unwrap();
    diz(d.path(), AGORA, r#"{"id":"n1","estado":"rodando"}"#);
    assert_eq!(std::fs::read_to_string(&alheio).unwrap(), "de alguém");
    assert!(std::fs::symlink_metadata(&nome).unwrap().is_file());
    assert_eq!(ler(d.path(), AGORA, BOOT).len(), 1);
}

/// O mesmo id depois do fim, ou depois de a máquina religar, é outra sessão: não herda que a de antes não era
/// pessoal, nem a hora, nem o lugar dela no Tenancy.
#[test]
fn o_id_reusado_comeca_do_zero() {
    for fim in [Some(r#"{"id":"n","estado":"terminou"}"#), None] {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let antes = r#"{"id":"n","estado":"rodando","titulo":"De ontem","pessoal":false}"#;
        diz(p, AGORA - 24 * HORA, antes);
        if let Some(fim) = fim {
            diz(p, AGORA - 23 * HORA, fim);
        }
        let de_ontem = ler(p, AGORA, BOOT)[0].clone();
        let aviso = serde_json::from_str(r#"{"id":"n","estado":"rodando","quem":"Ana"}"#).unwrap();
        anotar(p, eu(), aviso, AGORA, "boot-b").unwrap();
        let hoje = &ler(p, AGORA, "boot-b")[0];
        assert_eq!((hoje.pessoal, &hoje.titulo), (true, &None));
        assert_eq!(hoje.comecou_em, AGORA);
        assert_ne!(hoje.id, de_ontem.id);
    }
}

/// No meio da sessão também: o título novo precisa dizer de novo que não é pessoal.
#[test]
fn titulo_novo_sem_dizer_se_e_pessoal_nao_aparece() {
    let d = tempfile::tempdir().unwrap();
    for texto in [
        r#"{"id":"n","estado":"rodando","titulo":"Aberto","pessoal":false}"#,
        r#"{"id":"n","estado":"rodando","titulo":"SEGREDO"}"#,
    ] {
        diz(d.path(), AGORA, texto);
    }
    assert_eq!(ler(d.path(), AGORA, BOOT)[0].titulo, None);
    assert!(!no_disco(d.path()).contains("SEGREDO"));
}

#[test]
fn a_que_volta_depois_do_sim_noutro_processo_nao_aparece_caida() {
    let d = tempfile::tempdir().unwrap();
    let mut foi = std::process::Command::new("true").spawn().unwrap();
    let texto = format!(r#"{{"id":"n","estado":"espera","processo":{}}}"#, foi.id());
    diz(d.path(), AGORA, &texto);
    foi.wait().unwrap();
    diz(d.path(), AGORA, r#"{"id":"n","estado":"rodando"}"#);
    assert_eq!(ler(d.path(), AGORA, BOOT)[0].estado, EstadoNoDia::Rodando);
}

/// Cem sessões esquecidas de uma conta não escondem as três da outra.
#[test]
fn passando_do_teto_as_contas_dividem_o_lugar() {
    let uma = |id: String, estado| SessaoDoDia {
        id,
        titulo: None,
        quem: None,
        pessoal: true,
        estado,
        comecou_em: AGORA,
        mudou_em: Some(AGORA),
        resultado: None,
        pedido: None,
    };
    let cheia = (0..100).map(|i| uma(format!("1-{i}"), EstadoNoDia::Espera));
    let outra = (0..3).map(|i| uma(format!("2-{i}"), EstadoNoDia::Terminou));
    let dia = dividir(vec![cheia.collect(), outra.collect()]);
    assert_eq!(dia.len(), MAIS_SESSOES);
    assert_eq!(dia.iter().filter(|s| s.id.starts_with("2-")).count(), 3);
}

/// O nome que quem roda a sessão deu pode dizer do que se trata: a máquina manda uma impressão dele.
#[test]
fn o_id_que_sai_nao_diz_do_que_se_trata_e_nao_muda() {
    let d = tempfile::tempdir().unwrap();
    diz(d.path(), AGORA, r#"{"id":"terapia","estado":"rodando"}"#);
    let id = |quando| ler(d.path(), quando, BOOT)[0].id.clone();
    assert_eq!(id(AGORA), format!("{}-0a7e22ebe8ee5ee0", eu()));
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
        AGORA - 169 * HORA,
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

/// `quem` é o único texto que sai também na pessoal: passa pela mesma limpeza do título, na entrada e na saída.
#[test]
fn quem_mandou_passa_pela_mesma_limpeza_do_titulo() {
    let sujo = "Ana\n/var/home/ana/x.md ana@exemplo.com\u{202e} nvos_m_0123456789abcdef";
    let limpo = "Ana (caminho) (e-mail) (oculto)";
    let d = tempfile::tempdir().unwrap();
    for pessoal in [true, false] {
        let texto =
            serde_json::json!({"id": "n", "estado": "rodando", "quem": sujo, "pessoal": pessoal});
        diz(d.path(), AGORA, &texto.to_string());
        assert_eq!(ler(d.path(), AGORA, BOOT)[0].quem.as_deref(), Some(limpo));
        let no_disco = no_disco(d.path());
        assert!(!no_disco.contains("exemplo") && !no_disco.contains("/home"));
    }
    // Escrito à mão, sem passar pelo programa.
    let texto = serde_json::json!({
        "titulo": null, "quem": format!("{sujo} {}", "a ".repeat(99)), "pessoal": true, "estado": "rodando",
        "comecou": AGORA, "mudou": AGORA, "resultado": null, "processo": null, "boot": "boot-a"
    });
    let nome = d.path().join(format!("{}-n.json", eu()));
    std::fs::write(nome, texto.to_string()).unwrap();
    let quem = ler(d.path(), AGORA, BOOT)[0].quem.clone().unwrap();
    assert!(quem.starts_with(limpo), "{quem}");
    assert_eq!(quem.chars().count(), LETRAS_DE_QUEM);
}

/// Outra conta criou antes o arquivo com o nome da anotação desta. A pasta não deixa tirar o dela, e a anotação vai
/// para o nome seguinte. Aqui a dona é a conta ao lado, e quem plantou é quem roda o teste; com duas contas de verdade,
/// a prova é o `processo.rs` (só como root) e o `tests/imagem.sh`.
#[test]
fn o_nome_ocupado_por_outra_conta_nao_prende_a_anotacao() {
    let d = tempfile::tempdir().unwrap();
    let dona = eu() + 1;
    let nome = |fim: &str| d.path().join(format!("{dona}-n1{fim}.json"));
    let fora = d.path().join("fora");
    std::fs::write(&fora, "de alguém").unwrap();
    std::fs::write(nome(""), "plantado").unwrap();
    symlink(&fora, nome("~1")).unwrap();
    std::fs::create_dir(nome("~2")).unwrap();
    let aviso = || serde_json::from_str(r#"{"id":"n1","estado":"rodando"}"#).unwrap();
    anotar(d.path(), dona, aviso(), AGORA, BOOT).unwrap();
    assert!(std::fs::read_to_string(nome("~3"))
        .unwrap()
        .contains("rodando"));
    assert_eq!(std::fs::read_to_string(nome("")).unwrap(), "plantado");
    assert_eq!(std::fs::read_to_string(&fora).unwrap(), "de alguém");
    // Com todos os nomes tomados, quem chamou fica sabendo.
    for n in 4..MAIS_LUGARES {
        std::fs::write(nome(&format!("~{n}")), "plantado").unwrap();
    }
    assert!(anotar(d.path(), dona, aviso(), AGORA, BOOT).is_err());
}

/// A que já está num nome seguinte continua nele, mesmo que o primeiro fique livre depois: é a mesma sessão.
#[test]
fn a_anotacao_no_nome_seguinte_continua_sendo_a_mesma_sessao() {
    let d = tempfile::tempdir().unwrap();
    diz(d.path(), AGORA, r#"{"id":"n1","estado":"rodando"}"#);
    let antes = ler(d.path(), AGORA, BOOT);
    let nome = |fim: &str| d.path().join(format!("{}-n1{fim}.json", eu()));
    std::fs::rename(nome(""), nome("~7")).unwrap();
    assert_eq!(ler(d.path(), AGORA, BOOT), antes);
    diz(d.path(), AGORA + 60, r#"{"id":"n1","estado":"terminou"}"#);
    let depois = ler(d.path(), AGORA + 60, BOOT);
    assert_eq!((depois.len(), &depois[0].id), (1, &antes[0].id));
    assert_eq!(depois[0].estado, EstadoNoDia::Terminou);
    assert!(nome("~7").exists() && !nome("").exists());
}

/// O que não é um arquivo desta conta nem entra na conta: milhares de nomes plantados não escondem a sessão dela.
#[test]
fn o_plantado_nao_gasta_o_lugar_da_conta() {
    let d = tempfile::tempdir().unwrap();
    // Fora da pasta, com uma anotação boa: o atalho para ele não vale.
    let fora = tempfile::tempdir().unwrap();
    diz(
        fora.path(),
        AGORA,
        r#"{"id":"fora","titulo":"SEGREDO","pessoal":false,"estado":"rodando"}"#,
    );
    let alvo = fora.path().join(format!("{}-fora.json", eu()));
    assert!(alvo.exists());
    for i in 0..MAIS_ARQUIVOS * 2 {
        symlink(&alvo, d.path().join(format!("{}-a{i}.json", eu()))).unwrap();
    }
    let tomada = d.path().join(format!("{}-tomada.json", eu()));
    let _porta = std::os::unix::net::UnixListener::bind(tomada).unwrap();
    // Dez, porque a ordem da pasta é ao acaso: contando os nomes, alguma ficaria de fora.
    for i in 0..10 {
        let texto =
            format!(r#"{{"id":"n{i}","titulo":"Dela","pessoal":false,"estado":"rodando"}}"#);
        diz(d.path(), AGORA, &texto);
    }
    let dia = ler(d.path(), AGORA, BOOT);
    assert_eq!(dia.len(), 10);
    assert!(dia.iter().all(|s| s.titulo.as_deref() == Some("Dela")));
}

/// Com o dono trocado de verdade, que só o root consegue. Fora dele, o teste diz que não provou.
#[test]
fn arquivo_de_outro_dono_com_este_numero_nao_aparece_nem_conta() {
    if eu() != 0 {
        eprintln!("pulado: trocar o dono de um arquivo pede root");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let boa = r#"{"id":"n1","titulo":"Dela","pessoal":false,"estado":"rodando"}"#;
    diz(d.path(), AGORA, boa);
    let molde = std::fs::read_to_string(d.path().join("0-n1.json")).unwrap();
    let escrever = |nome: String, titulo: &str, dono: u32| {
        let onde = d.path().join(nome);
        std::fs::write(&onde, molde.replace("Dela", titulo)).unwrap();
        std::os::unix::fs::chown(&onde, Some(dono), None).unwrap();
        assert_eq!(std::fs::metadata(&onde).unwrap().uid(), dono);
    };
    for i in 0..=MAIS_ARQUIVOS {
        escrever(format!("1001-p{i}.json"), "Plantado", 1002);
    }
    escrever("1001-n1~1.json".into(), "Da 1001", 1001);
    let dia = ler(d.path(), AGORA, BOOT);
    let mut titulos: Vec<_> = dia.iter().filter_map(|s| s.titulo.as_deref()).collect();
    titulos.sort_unstable();
    assert_eq!(titulos, ["Da 1001", "Dela"]);
}

/// O pedido da fila que a sessão faz: vai o id, nunca o texto, e nunca na pessoal.
#[test]
fn a_sessao_diz_de_que_pedido_e() {
    const PEDIDO: &str = "11111111-2222-4333-8444-555555555555";
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let comeca = format!(
        r#"{{"id":"n1","estado":"rodando","titulo":"Textos","pessoal":false,"pedido":"{PEDIDO}"}}"#
    );
    diz(p, AGORA, &comeca);
    // Quem termina não precisa dizer de novo.
    diz(p, AGORA + 60, r#"{"id":"n1","estado":"terminou"}"#);
    assert_eq!(ler(p, AGORA + 60, BOOT)[0].pedido.as_deref(), Some(PEDIDO));
    diz(
        p,
        AGORA + 70,
        r#"{"id":"n1","estado":"terminou","pessoal":true}"#,
    );
    assert_eq!(ler(p, AGORA + 70, BOOT)[0].pedido, None);
    assert!(!no_disco(p).contains(PEDIDO));
    // Outra sessão com o mesmo id, depois de acabada, não herda o pedido.
    diz(p, AGORA + 80, &comeca);
    diz(p, AGORA + 90, r#"{"id":"n1","estado":"terminou"}"#);
    diz(
        p,
        AGORA + 99,
        r#"{"id":"n1","estado":"rodando","pessoal":false}"#,
    );
    assert_eq!(ler(p, AGORA + 99, BOOT)[0].pedido, None);

    for ruim in [
        "o texto inteiro",
        "",
        "11111111-2222-4333-8444-55555555555G",
        "../x",
    ] {
        let aviso: Aviso = serde_json::from_value(
            serde_json::json!({"id": "n2", "estado": "rodando", "pedido": ruim}),
        )
        .unwrap();
        assert!(anotar(p, eu(), aviso, AGORA, BOOT).is_err(), "{ruim}");
    }
}

/// Sem pedido, o relato é o de antes, e a anotação de uma versão anterior continua valendo.
#[test]
fn sem_pedido_o_relato_nao_muda() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    diz(
        p,
        AGORA,
        r#"{"id":"n1","estado":"rodando","pessoal":false}"#,
    );
    let relato = serde_json::to_value(ler(p, AGORA, BOOT)).unwrap();
    assert!(relato[0].get("pedido").is_none(), "{relato}");
    let antiga = no_disco(p).replace(r#","pedido":null"#, "");
    assert!(!antiga.contains("pedido"));
    std::fs::write(p.join(format!("{}-n1.json", eu())), antiga).unwrap();
    assert_eq!(ler(p, AGORA, BOOT).len(), 1);
}
