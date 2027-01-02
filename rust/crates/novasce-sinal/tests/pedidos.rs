//! A fila na pasta: o programa de verdade, com um Tenancy de mentira. O que chega, o que sai, e o que nunca vai ao registro.
use novasce_sinal::pedidos::{Estado, Pedido, ESTADO, PASTA};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

const A: &str = "11111111-2222-4333-8444-555555555555";
const B: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
const SEGREDO: &str = "TEXTO-DO-PEDIDO";

/// Responde sempre o que está guardado, e guarda o que pediram.
struct Tenancy {
    api: String,
    resposta: Arc<Mutex<(u16, String)>>,
    pedidos: Arc<Mutex<Vec<String>>>,
}

impl Tenancy {
    fn novo() -> Tenancy {
        let porta = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}", porta.local_addr().unwrap());
        let resposta = Arc::new(Mutex::new((
            200,
            r#"{"data":[],"message":"ok"}"#.to_string(),
        )));
        let pedidos = Arc::new(Mutex::new(Vec::new()));
        let (r, p) = (resposta.clone(), pedidos.clone());
        std::thread::spawn(move || {
            for mut s in porta.incoming().flatten() {
                let mut lido = Vec::new();
                let mut pedaco = [0u8; 4096];
                while !lido.windows(4).any(|j| j == b"\r\n\r\n") {
                    match s.read(&mut pedaco) {
                        Ok(n) if n > 0 => lido.extend_from_slice(&pedaco[..n]),
                        _ => break,
                    }
                }
                p.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&lido).into());
                let (status, corpo) = r.lock().unwrap().clone();
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}",
                    corpo.len()
                );
            }
        });
        Tenancy {
            api,
            resposta,
            pedidos,
        }
    }

    fn responde(&self, status: u16, corpo: &str) {
        *self.resposta.lock().unwrap() = (status, corpo.into());
    }

    fn tem(&self, cartoes: &[(&str, &str)]) {
        let data: Vec<_> = cartoes
            .iter()
            .map(|(id, status)| {
                serde_json::json!({
                    "id": id, "title": format!("{SEGREDO} {id}"), "description": format!("{SEGREDO}\nduas linhas"),
                    "status": status, "kind": "TAREFA", "priority": "NORMAL", "dueAt": null, "assigneeName": "Ana", "product": null
                })
            })
            .collect();
        self.responde(
            200,
            &serde_json::json!({"data": data, "message": "ok"}).to_string(),
        );
    }
}

struct Maquina(tempfile::TempDir);

impl Maquina {
    fn nova(papel: &str, api: &str) -> Maquina {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        for pasta in ["etc/novasce", "usr/share/novasce"] {
            std::fs::create_dir_all(p.join(pasta)).unwrap();
        }
        let mut fechada = std::fs::DirBuilder::new();
        fechada.recursive(true).mode(0o700);
        fechada.create(p.join("var/lib/novasce")).unwrap();
        fechada.mode(0o750).create(p.join(&PASTA[1..])).unwrap();
        std::fs::write(
            p.join("usr/share/novasce/config.toml"),
            format!(
                "tenancy_api = \"{api}\"\ntenancy_web = \"{api}\"\nsala_url = \"{api}/sala\"\n"
            ),
        )
        .unwrap();
        let token = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(p.join("var/lib/novasce/maquina.json"))
            .unwrap();
        serde_json::to_writer(
            token,
            &serde_json::json!({"machineId": "m1", "machineToken": "nvos_m_teste"}),
        )
        .unwrap();
        let m = Maquina(d);
        m.papel(papel);
        m
    }

    fn papel(&self, papel: &str) {
        std::fs::write(
            self.0.path().join("etc/novasce/papel"),
            format!("{papel}\n"),
        )
        .unwrap();
    }

    fn pasta(&self) -> PathBuf {
        self.0.path().join(&PASTA[1..])
    }

    /// Roda uma vez. Nada do que foi escrito num pedido sai na tela, que no serviço é o registro.
    fn traz(&self) -> Output {
        let feito = Command::new(env!("CARGO_BIN_EXE_novasce-sinal"))
            .args(["pedidos", "--raiz"])
            .arg(self.0.path())
            .output()
            .unwrap();
        let dito = format!("{feito:?}");
        assert!(!dito.contains(SEGREDO) && !dito.contains("nvos_"), "{dito}");
        feito
    }

    fn ids(&self) -> Vec<String> {
        let mut l: Vec<String> = std::fs::read_dir(self.pasta())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n != ESTADO)
            .collect();
        l.sort();
        l
    }

    fn estado(&self) -> Estado {
        serde_json::from_slice(&std::fs::read(self.pasta().join(ESTADO)).unwrap()).unwrap()
    }
}

fn arquivo(id: &str) -> String {
    format!("{id}.json")
}

#[test]
fn traz_o_que_espera_a_vez_e_tira_o_que_saiu() {
    let t = Tenancy::novo();
    let m = Maquina::nova("autonoma", &t.api);
    t.tem(&[(A, "BACKLOG"), (B, "FAZENDO")]);
    assert!(m.traz().status.success());
    assert_eq!(
        m.ids(),
        [arquivo(A)],
        "o que alguém já começou não é para pegar"
    );
    let p: Pedido =
        serde_json::from_slice(&std::fs::read(m.pasta().join(arquivo(A))).unwrap()).unwrap();
    assert_eq!(p.id, A);
    assert_eq!(p.titulo, format!("{SEGREDO} {A}"));
    assert_eq!(p.texto, Some(format!("{SEGREDO}\nduas linhas")));
    assert_eq!(p.quem.as_deref(), Some("Ana"));
    let e = m.estado();
    assert_eq!((e.situacao.as_str(), e.pedidos), ("em-dia", 1));
    assert!(e.lida_em.is_some());

    t.tem(&[(B, "BACKLOG")]);
    m.traz();
    assert_eq!(m.ids(), [arquivo(B)]);

    let chegou = t.pedidos.lock().unwrap();
    assert!(chegou
        .iter()
        .all(|p| p.starts_with("GET /os/machine/fila ") && p.contains("Bearer nvos_m_teste")));
}

/// Outra conta da máquina não lê: o grupo da pasta é o da conta que roda as sessões.
#[test]
fn so_o_dono_e_o_grupo_leem() {
    let t = Tenancy::novo();
    let m = Maquina::nova("autonoma", &t.api);
    t.tem(&[(A, "BACKLOG")]);
    m.traz();
    for nome in [arquivo(A), ESTADO.to_string()] {
        let modo = std::fs::metadata(m.pasta().join(&nome)).unwrap().mode();
        assert_eq!(modo & 0o777, 0o640, "{nome}");
    }
}

#[test]
fn o_que_nao_mudou_nao_se_regrava_e_o_registro_so_fala_quando_muda() {
    let t = Tenancy::novo();
    let m = Maquina::nova("autonoma", &t.api);
    t.tem(&[(A, "BACKLOG")]);
    let primeira = String::from_utf8(m.traz().stdout).unwrap();
    assert_eq!(primeira, "A fila dela: em-dia, 1 esperando.\n");
    let antes = std::fs::metadata(m.pasta().join(arquivo(A))).unwrap().ino();
    assert!(m.traz().stdout.is_empty());
    let depois = std::fs::metadata(m.pasta().join(arquivo(A))).unwrap().ino();
    assert_eq!(antes, depois);
}

/// A rede que cai não apaga a fila, e a hora diz de quando ela é. A máquina que perdeu o acesso não fica com nada.
#[test]
fn sem_resposta_guarda_o_que_tinha_e_recusada_esvazia() {
    let t = Tenancy::novo();
    let m = Maquina::nova("autonoma", &t.api);
    t.tem(&[(A, "BACKLOG")]);
    m.traz();
    let lida = m.estado().lida_em;
    for (status, corpo) in [
        (500, "{}"),
        (429, "{}"),
        (200, "<html>entre na rede</html>"),
    ] {
        t.responde(status, corpo);
        assert!(m.traz().status.success());
        assert_eq!(m.ids(), [arquivo(A)], "{status}");
        let e = m.estado();
        assert_eq!(
            (e.situacao.as_str(), e.lida_em, e.pedidos),
            ("sem-resposta", lida, 1)
        );
    }
    for status in [401, 403, 404] {
        t.tem(&[(A, "BACKLOG")]);
        m.traz();
        t.responde(status, "{}");
        m.traz();
        assert_eq!(m.ids(), Vec::<String>::new(), "{status}");
        assert_eq!(m.estado().situacao, "recusado");
    }
}

/// O id vira nome de arquivo: o que não é um id de cartão não entra.
#[test]
fn id_estranho_nao_vira_arquivo() {
    let t = Tenancy::novo();
    let m = Maquina::nova("autonoma", &t.api);
    let maiusculo = B.to_uppercase();
    t.tem(&[
        ("../../../etc/novasce/papel", "BACKLOG"),
        ("estado", "BACKLOG"),
        ("", "BACKLOG"),
        (&maiusculo, "BACKLOG"),
        (A, "BACKLOG"),
    ]);
    m.traz();
    assert_eq!(m.ids(), [arquivo(A)]);
    let papel = std::fs::read_to_string(m.0.path().join("etc/novasce/papel")).unwrap();
    assert_eq!(papel, "autonoma\n");
}

/// Só na que trabalha sozinha. Nas outras nada se pergunta ao Tenancy, e o que havia sai.
#[test]
fn nos_outros_papeis_nada_se_traz() {
    let t = Tenancy::novo();
    t.tem(&[(A, "BACKLOG")]);
    let m = Maquina::nova("autonoma", &t.api);
    m.traz();
    assert_eq!(m.ids().len(), 1);
    for papel in ["sede", "notebook", "outro"] {
        m.papel(papel);
        assert!(m.traz().status.success());
        assert!(m.ids().is_empty(), "{papel}");
        assert_eq!(m.estado().situacao, "desligada");
    }
    assert_eq!(t.pedidos.lock().unwrap().len(), 1);
}

fn do_repositorio(caminho: &str) -> String {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    std::fs::read_to_string(raiz.join(caminho)).unwrap()
}

/// Nasce desligado: nenhum script de montagem o liga, e o serviço sozinho não tem como ser ligado no boot.
#[test]
fn nada_liga_os_pedidos_sozinho() {
    let servico = do_repositorio("system_files/usr/lib/systemd/system/novasce-pedidos.service");
    assert!(!servico.contains("[Install]"));
    // Com uma condição, a máquina que mudou de papel ficaria com os pedidos no disco: quem confere é o programa.
    assert!(!servico.contains("\nExecCondition="));
    assert!(servico.contains("\nStateDirectory=novasce-pedidos\nStateDirectoryMode=0750\n"));
    assert!(servico.contains("\nGroup=agentes\n"));
    let montagem = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../build_files");
    for e in std::fs::read_dir(montagem).unwrap() {
        let onde = e.unwrap().path();
        if onde.extension().is_some_and(|f| f == "sh") {
            let texto = std::fs::read_to_string(&onde).unwrap();
            assert!(!texto.contains("novasce-pedidos"), "{}", onde.display());
        }
    }
}
