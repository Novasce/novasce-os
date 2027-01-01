//! Os Documentos com o rclone de verdade, entre duas pastas locais. Sem o rclone (o CI não tem), o teste
//! não roda e diz isso. Medido no 1.76.1, o da imagem.
use novasce_sincronizar::documentos::{cache_bisync_padrao, rodar, ConfigDocs, ErroDocs};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

fn pasta(d: &Path) -> BTreeMap<String, String> {
    std::fs::read_dir(d)
        .unwrap()
        .flatten()
        .map(|e| {
            let texto = std::fs::read_to_string(e.path()).unwrap();
            (e.file_name().to_string_lossy().into(), texto)
        })
        .collect()
}

fn escrever(arquivo: &Path, texto: &str, ha_horas: u64) {
    std::fs::write(arquivo, texto).unwrap();
    let hora = SystemTime::now() - Duration::from_secs(ha_horas * 3600);
    let f = std::fs::File::options().write(true).open(arquivo).unwrap();
    f.set_modified(hora).unwrap();
}

#[test]
fn falha_passageira_nao_refaz_a_copia_e_refazer_nao_perde_a_versao_mais_nova() {
    if Command::new("rclone").arg("version").output().is_err() {
        eprintln!("sem o rclone: não rodou");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("HOME", d.path());
    std::env::remove_var("XDG_CACHE_HOME");
    let (aqui, la) = (d.path().join("aqui"), d.path().join("la"));
    std::fs::create_dir(&aqui).unwrap();
    std::fs::create_dir(&la).unwrap();
    let c = ConfigDocs {
        local: aqui.clone(),
        remoto: la.to_string_lossy().into(),
        maquina: "notebook-ana".into(),
        filtros: d.path().join("filtros.txt"),
        cache_bisync: cache_bisync_padrao(d.path()),
    };
    let volta = || rodar(&c, |_| ());
    for nome in ["viz.txt", "meu.txt", "igual.txt"] {
        escrever(&aqui.join(nome), "base", 9);
    }
    assert_eq!(volta(), Ok(()));
    assert_eq!(volta(), Ok(()));

    // O outro lado some por um instante, com uma mudança de cada lado esperando.
    escrever(&la.join("viz.txt"), "de lá, mais novo", 1);
    escrever(&aqui.join("meu.txt"), "daqui", 1);
    let longe = d.path().join("longe");
    std::fs::rename(&la, &longe).unwrap();
    std::fs::create_dir(&la).unwrap();
    let falhou = volta().unwrap_err();
    assert!(
        matches!(&falhou, ErroDocs::Falhou(m) if !m.contains('{')),
        "{falhou:?}"
    );
    std::fs::remove_dir(&la).unwrap();
    std::fs::rename(&longe, &la).unwrap();
    assert_eq!(volta(), Ok(()));
    let certo = [
        ("igual.txt", "base"),
        ("meu.txt", "daqui"),
        ("viz.txt", "de lá, mais novo"),
    ];
    let certo = BTreeMap::from(certo.map(|(n, t)| (n.to_string(), t.to_string())));
    assert_eq!((pasta(&aqui), pasta(&la)), (certo.clone(), certo));

    // A anotação se perdeu, e cada lado mudou o que o outro também mudou.
    std::fs::remove_dir_all(&c.cache_bisync).unwrap();
    escrever(&la.join("viz.txt"), "lá, novo", 1);
    escrever(&aqui.join("viz.txt"), "aqui, velho", 5);
    escrever(&la.join("meu.txt"), "lá, velho", 5);
    escrever(&aqui.join("meu.txt"), "aqui, novo", 1);
    escrever(&la.join("igual.txt"), "base", 2);
    assert_eq!(volta(), Ok(()));
    assert_eq!(volta(), Ok(()));
    let ficou = pasta(&aqui);
    assert_eq!(ficou, pasta(&la));
    assert_eq!(ficou["viz.txt"], "lá, novo");
    assert_eq!(ficou["meu.txt"], "aqui, novo");
    // As que perderam ficam ao lado, com o nome que a janela Nuvem reconhece como outra versão.
    let ao_lado: Vec<&String> = ficou
        .iter()
        .filter(|(n, _)| n.contains(".notebook-ana"))
        .map(|(_, t)| t)
        .collect();
    assert_eq!(ao_lado, ["lá, velho", "aqui, velho"]);
    assert_eq!(ficou.len(), 5, "o que é igual não ganha cópia: {ficou:?}");
}
