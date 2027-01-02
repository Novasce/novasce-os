//! O programa de verdade, com um barramento e um Tenancy de mentira: liga sem rede, espera, e o primeiro
//! sinal sai sozinho quando a rede aparece.
#![cfg(target_os = "linux")]
mod comum;
use comum::Tenancy;
use novasce_internet::{Estado, Porque, CAMINHO, NOME};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::blocking::{connection::Builder, Connection};

/// Uma máquina inteira numa pasta: papel, token e config.
struct Maquina {
    pasta: tempfile::TempDir,
    barramento: Child,
    endereco: String,
    programa: Option<Child>,
}

impl Maquina {
    fn nova(papel: &str, api: &str) -> Maquina {
        let pasta = tempfile::tempdir().unwrap();
        let p = pasta.path();
        for d in [
            "etc/novasce",
            "usr/share/novasce",
            "run/novasce-sinal-minuto",
        ] {
            std::fs::create_dir_all(p.join(d)).unwrap();
        }
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(p.join("var/lib/novasce"))
            .unwrap();
        std::fs::write(p.join("etc/novasce/papel"), format!("{papel}\n")).unwrap();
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
        let mut barramento = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .arg(format!("--address=unix:path={}", p.join("bus").display()))
            .stdout(Stdio::piped())
            .spawn()
            .expect("este teste precisa do dbus-daemon (pacote dbus)");
        let mut endereco = String::new();
        BufReader::new(barramento.stdout.take().unwrap())
            .read_line(&mut endereco)
            .unwrap();
        Maquina {
            pasta,
            barramento,
            endereco: endereco.trim().into(),
            programa: None,
        }
    }
    fn caminho(&self) -> &Path {
        self.pasta.path()
    }
    /// O sinal como o systemd o liga, com a porta em que ele conta que está vivo.
    fn ligar(&mut self, systemd: Option<&Path>) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_novasce-sinal"));
        c.args(["minuto", "--raiz"])
            .arg(self.caminho())
            .env("DBUS_SYSTEM_BUS_ADDRESS", &self.endereco)
            .env_remove("NOTIFY_SOCKET");
        if let Some(porta) = systemd {
            c.env("NOTIFY_SOCKET", porta);
        }
        self.programa = Some(c.spawn().unwrap());
    }
    /// A luz caiu: ninguém se despede.
    fn cair(&mut self) {
        let mut p = self.programa.take().unwrap();
        p.kill().unwrap();
        p.wait().unwrap();
    }
    fn estado(&self) -> serde_json::Value {
        let texto = std::fs::read(self.caminho().join("run/novasce-sinal-minuto/estado.json"));
        serde_json::from_slice(&texto.unwrap_or_default()).unwrap_or_default()
    }
    fn situacao(&self) -> String {
        self.estado()["situacao"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }
    fn ultima_foto(&self) -> i64 {
        self.estado()["ultimaFoto"].as_i64().unwrap()
    }
}
impl Drop for Maquina {
    fn drop(&mut self) {
        for p in [self.programa.as_mut(), Some(&mut self.barramento)]
            .into_iter()
            .flatten()
        {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}

/// O `novasce-internet` de mentira: diz o que o teste mandar.
struct Internet(Connection, Arc<Mutex<Estado>>);
struct Falso(Arc<Mutex<Estado>>);
/// Congelado: está no barramento, recebe a pergunta e nunca responde.
struct Congelado;
#[zbus::interface(name = "com.novasce.Internet")]
impl Congelado {
    #[zbus(property)]
    fn estado(&self) -> String {
        std::thread::sleep(Duration::from_secs(600));
        String::new()
    }
}
#[zbus::interface(name = "com.novasce.Internet")]
impl Falso {
    #[zbus(property)]
    fn estado(&self) -> String {
        serde_json::to_string(&*self.0.lock().unwrap()).unwrap()
    }
}
impl Internet {
    fn em(m: &Maquina, tem: bool) -> Internet {
        let e = Arc::new(Mutex::new(estado(tem)));
        let con = Builder::address(m.endereco.as_str())
            .unwrap()
            .build()
            .unwrap();
        con.object_server().at(CAMINHO, Falso(e.clone())).unwrap();
        con.request_name(NOME).unwrap();
        Internet(con, e)
    }
    fn fica(&self, tem: bool) {
        *self.1.lock().unwrap() = estado(tem);
        let mudou = std::collections::HashMap::from([("Estado", zbus::zvariant::Value::from(""))]);
        self.0
            .emit_signal(
                None::<&str>,
                CAMINHO,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(NOME, mudou, Vec::<String>::new()),
            )
            .unwrap();
    }
}
fn estado(tem: bool) -> Estado {
    Estado {
        tem,
        porque: (!tem).then_some(Porque::SemRede),
        desde: None,
        desde_que_ligou: false,
    }
}

fn ate(o_que: &str, f: impl Fn() -> bool) {
    let comeco = Instant::now();
    while !f() {
        assert!(
            comeco.elapsed() < Duration::from_secs(15),
            "não veio: {o_que}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn liga_sem_rede_e_o_primeiro_sinal_sai_quando_ela_aparece() {
    let t = Tenancy::novo();
    let mut m = Maquina::nova("autonoma", &t.api);
    let rede = Internet::em(&m, true);
    m.ligar(None);
    ate("o primeiro sinal", || t.chegou().len() == 1);
    ate("o estado", || m.situacao() == "mandando");

    // A luz cai, e a máquina liga antes da rede.
    m.cair();
    rede.fica(false);
    m.ligar(None);
    ate("perceber que não há rede", || m.situacao() == "sem-rede");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(t.chegou().len(), 1, "sem rede, nem tenta");

    rede.fica(true);
    ate("o sinal da volta", || t.chegou().len() == 2);
    ate("o estado da volta", || m.situacao() == "mandando");

    // A rede que pisca entre dois sinais não inventa um sinal que não saiu.
    let hora = m.ultima_foto();
    std::thread::sleep(Duration::from_millis(1100));
    rede.fica(false);
    rede.fica(true);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!((t.chegou().len(), m.ultima_foto()), (2, hora));
}

/// Ninguém responde pela rede: calar por isso faria uma máquina viva passar por sumida.
#[test]
fn sem_quem_diga_da_rede_ele_tenta() {
    let t = Tenancy::novo();
    let mut m = Maquina::nova("sede", &t.api);
    m.ligar(None);
    ate("o sinal", || t.chegou().len() == 1);
}

/// O serviço da internet congelou: a resposta nunca vem, e o systemd mataria este por não dar sinal de vida.
#[test]
fn com_o_servico_da_internet_congelado_a_foto_sai() {
    let t = Tenancy::novo();
    let mut m = Maquina::nova("sede", &t.api);
    let con = Builder::address(m.endereco.as_str())
        .unwrap()
        .build()
        .unwrap();
    con.object_server().at(CAMINHO, Congelado).unwrap();
    con.request_name(NOME).unwrap();
    m.ligar(None);
    ate("o sinal", || t.chegou().len() == 1);
    ate("o estado", || m.situacao() == "mandando");
}

/// Campo por campo: o que sai da máquina é número, sim ou não, e três palavras fixas. Mais nada.
#[test]
fn nada_sai_alem_de_numero_e_do_nome_generico() {
    let t = Tenancy::novo();
    let mut m = Maquina::nova("sede", &t.api);
    let agentes = m.caminho().join("run/novasce-agentes");
    std::fs::create_dir_all(&agentes).unwrap();
    // A trava mora em /run, que é memória: aqui, um atalho para a memória do computador do teste.
    let trava = tempfile::NamedTempFile::new_in("/dev/shm").unwrap();
    std::os::unix::fs::symlink(trava.path(), agentes.join("rodada.lock")).unwrap();
    let mut rodada = Command::new("flock")
        .arg(trava.path())
        .args(["sleep", "30"])
        .spawn()
        .unwrap();
    ate("a rodada começar", || {
        novasce_core::sistema::rodada_em_andamento(trava.path())
    });
    m.ligar(None);
    ate("o sinal", || t.chegou().len() == 1);
    // Mata o flock; o sleep fica com a trava até acabar, e não atrapalha ninguém.
    let _ = rodada.kill();
    let _ = rodada.wait();

    let p = &t.chegou()[0];
    assert_eq!(p.linha, "POST /os/machine/sessoes HTTP/1.1");
    assert_eq!(p.token, "Bearer nvos_m_teste");
    let chaves = |v: &serde_json::Value| -> Vec<String> {
        let mut c: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        c.sort();
        c
    };
    assert_eq!(
        chaves(&p.corpo),
        ["carga", "memoriaUsadaPct", "saude", "sessoes"]
    );
    assert_eq!(
        p.corpo["sessoes"],
        serde_json::json!([{"id": "agentes", "titulo": "Agentes", "estado": "trabalhando"}])
    );
    assert_eq!(
        chaves(&p.corpo["saude"]),
        [
            "discoLivreGb",
            "discoLivrePct",
            "memDisponivelMb",
            "memTotalMb",
            "nucleos",
            "pressao",
            "swapTotalMb",
            "swapUsadoMb",
            "tempCpu",
            "tempGpu",
            "zram"
        ]
    );
    fn so_numero(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::Object(o) => o.values().all(so_numero),
            v => v.is_number() || v.is_boolean() || v.is_null(),
        }
    }
    assert!(so_numero(&p.corpo["saude"]), "{}", p.corpo["saude"]);
    assert!(p.corpo["saude"]["memTotalMb"].as_u64().unwrap() > 0);
}

/// Anota como quem roda uma sessão faz: o programa de verdade, com o JSON pela entrada padrão.
fn anotar(m: &Maquina, texto: &str) -> std::process::Output {
    let mut p = Command::new(env!("CARGO_BIN_EXE_novasce-sinal"))
        .args(["dia", "--raiz"])
        .arg(m.caminho())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut p.stdin.take().unwrap(), texto.as_bytes()).unwrap();
    p.wait_with_output().unwrap()
}

#[test]
fn o_dia_vai_logo_depois_da_foto_e_o_titulo_da_pessoal_nao_sai() {
    let t = Tenancy::novo();
    let mut m = Maquina::nova("autonoma", &t.api);
    std::fs::create_dir_all(m.caminho().join("var/lib/novasce-dia")).unwrap();
    for texto in [
        r#"{"id":"n1","estado":"rodando","titulo":"Conferir os textos","quem":"Ana","pessoal":false}"#,
        r#"{"id":"n2","estado":"terminou","titulo":"SEGREDO-DA-PESSOA","quem":"Bia","pessoal":true,"resultado":"SEGREDO-DO-FIM"}"#,
    ] {
        let feito = anotar(&m, texto);
        assert!(feito.status.success(), "{feito:?}");
    }
    m.ligar(None);
    ate("o dia", || t.dias().len() == 1);
    assert_eq!(t.chegou().len(), 1, "a foto vai antes, e sozinha");
    let p = &t.dias()[0];
    assert_eq!(p.linha, "POST /os/machine/dia HTTP/1.1");
    assert_eq!(p.token, "Bearer nvos_m_teste");
    assert_eq!(p.corpo["sessoes"][0]["titulo"], "Conferir os textos");
    assert_eq!(p.corpo["sessoes"][0]["estado"], "rodando");
    assert_eq!(p.corpo["sessoes"][1]["quem"], "Bia");
    assert_eq!(p.corpo["sessoes"][1]["pessoal"], true);
    assert!(!p.corpo.to_string().contains("SEGREDO"), "{}", p.corpo);
    ate("o estado", || m.estado()["dia"] == "mandando");
}

/// Duas contas de verdade na pasta como ela nasce na máquina (3733). Trocar de conta pede root: fora dele, o teste diz
/// que não provou, e quem prova é o `tests/imagem.sh`.
#[test]
fn uma_conta_nao_prende_a_anotacao_da_outra() {
    use std::os::unix::{fs::PermissionsExt, process::CommandExt};
    // SAFETY: geteuid não tem efeito colateral.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("pulado: trocar de conta pede root");
        return;
    }
    let t = Tenancy::novo();
    let m = Maquina::nova("autonoma", &t.api);
    let abrir = |p: &Path, modo| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(modo)).unwrap()
    };
    let caderno = m.caminho().join("var/lib/novasce-dia");
    std::fs::create_dir_all(&caderno).unwrap();
    for p in ["", "etc", "etc/novasce", "var", "var/lib"] {
        abrir(&m.caminho().join(p), 0o755);
    }
    abrir(&caderno, 0o3733);
    // O programa, fora da pasta de quem compilou, que as contas não leem.
    let programa = m.caminho().join("novasce-sinal");
    std::fs::copy(env!("CARGO_BIN_EXE_novasce-sinal"), &programa).unwrap();
    let como = |conta: u32, linha: &str| {
        let feito = Command::new("sh")
            .args(["-c", linha])
            .current_dir(m.caminho())
            .uid(conta)
            .gid(conta)
            .output()
            .unwrap();
        (feito.status.success(), format!("{feito:?}"))
    };
    let (foi, saida) = como(1002, "echo plantado > var/lib/novasce-dia/1001-n.json");
    assert!(foi, "{saida}");
    assert!(
        !como(1001, "rm -f var/lib/novasce-dia/1001-n.json").0,
        "a pasta não deixa tirar o da outra"
    );
    for estado in ["rodando", "terminou"] {
        let linha = format!(
            r#"echo '{{"id":"n","estado":"{estado}","titulo":"Da 1001","pessoal":false}}' | ./novasce-sinal dia --raiz ."#
        );
        let (foi, saida) = como(1001, &linha);
        assert!(foi, "{saida}");
    }
    let agora = novasce_sinal::minuto::segundos_de_1970();
    let dia = novasce_sinal::dia::ler(&caderno, agora, "");
    assert_eq!(dia.len(), 1, "{dia:?}");
    assert_eq!(dia[0].titulo.as_deref(), Some("Da 1001"));
    assert_eq!(std::fs::read_dir(&caderno).unwrap().count(), 2);
}

/// Sem ninguém anotar, a lista vazia vai: é ela que diz ao Tenancy que esta máquina conta o dia.
#[test]
fn sem_caderno_vai_a_lista_vazia() {
    let t = Tenancy::novo();
    let mut m = Maquina::nova("sede", &t.api);
    m.ligar(None);
    ate("o dia", || t.dias().len() == 1);
    assert_eq!(t.dias()[0].corpo, serde_json::json!({"sessoes": []}));
}

/// O Tenancy de antes da página, e o que recusa: o sinal de vida não pode pagar por isso.
#[test]
fn o_dia_recusado_nao_mexe_no_sinal() {
    for (status, como) in [
        (404, "tenancy-sem-a-pagina"),
        (400, "recusado"),
        (401, "recusado"),
        (500, "sem-resposta"),
    ] {
        let t = Tenancy::novo();
        t.o_dia_responde(status);
        let mut m = Maquina::nova("sede", &t.api);
        m.ligar(None);
        ate("a resposta do dia", || m.estado()["dia"] == como);
        assert_eq!(m.situacao(), "mandando", "{status}");
        assert_eq!((t.chegou().len(), t.dias().len()), (1, 1));
    }
}

#[test]
fn na_maquina_de_uma_pessoa_nada_se_anota_e_quem_chama_nao_cai() {
    let t = Tenancy::novo();
    let m = Maquina::nova("notebook", &t.api);
    let caderno = m.caminho().join("var/lib/novasce-dia");
    std::fs::create_dir_all(&caderno).unwrap();
    let feito = anotar(&m, r#"{"id":"n1","estado":"rodando"}"#);
    assert!(feito.status.success());
    assert_eq!(std::fs::read_dir(caderno).unwrap().count(), 0);
}

/// Quem mandasse o pedido inteiro por engano leva um erro, e não uma anotação.
#[test]
fn campo_que_nao_existe_e_recusado() {
    let t = Tenancy::novo();
    let m = Maquina::nova("sede", &t.api);
    let caderno = m.caminho().join("var/lib/novasce-dia");
    std::fs::create_dir_all(&caderno).unwrap();
    for texto in [
        r#"{"id":"n1","estado":"rodando","pedido":"o texto inteiro"}"#,
        r#"{"id":"../n1","estado":"rodando"}"#,
        r#"{"id":"n1","estado":"pensando"}"#,
        "isto não é JSON",
    ] {
        assert!(!anotar(&m, texto).status.success(), "{texto}");
    }
    assert_eq!(std::fs::read_dir(caderno).unwrap().count(), 0);
}

#[test]
fn na_maquina_de_uma_pessoa_e_com_o_sem_coletor_ele_sai_sem_mandar_nada() {
    let t = Tenancy::novo();
    for (papel, sem_coletor) in [("notebook", false), ("sede", true), ("autonoma", true)] {
        let mut m = Maquina::nova(papel, &t.api);
        if sem_coletor {
            std::fs::write(m.caminho().join("etc/novasce/sem-coletor"), "").unwrap();
        }
        m.ligar(None);
        let fim = m.programa.take().unwrap().wait().unwrap();
        assert!(fim.success(), "{papel}");
    }
    assert!(t.chegou().is_empty() && t.dias().is_empty());
}

#[test]
fn token_recusado_fica_dito_e_o_programa_continua_de_pe() {
    let t = Tenancy::novo();
    t.passa_a_responder(401);
    let mut m = Maquina::nova("sede", &t.api);
    let rede = Internet::em(&m, true);
    let porta = m.caminho().join("notify");
    let systemd = UnixDatagram::bind(&porta).unwrap();
    systemd
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    m.ligar(Some(&porta));
    let ouvir = || {
        let mut b = [0u8; 1024];
        let n = systemd.recv(&mut b).expect("o systemd não ouviu nada");
        String::from_utf8_lossy(&b[..n]).into_owned()
    };
    assert_eq!(ouvir(), "READY=1");
    let vivo = ouvir();
    assert!(vivo.starts_with("WATCHDOG=1\nSTATUS=O token desta máquina não vale mais."));
    assert!(!vivo.contains("nvos_m_"));
    assert_eq!(m.situacao(), "token-recusado");

    // A volta da rede acorda o programa, que não tenta de novo com o mesmo token.
    rede.fica(false);
    rede.fica(true);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(t.chegou().len(), 1);
    assert_eq!(m.programa.as_mut().unwrap().try_wait().unwrap(), None);
}
