//! O caminho inteiro num barramento de verdade e à parte: um NetworkManager de mentira cai e volta,
//! o serviço da casa guarda a hora, e quem ouve fica sabendo sem perguntar.
#![cfg(target_os = "linux")]
use novasce_internet::{ler_em, ouvir_em, servico::servir, Estado, Porque};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::Value;

const LIGOU: i64 = 1_000;

struct Barramento {
    processo: Child,
    endereco: String,
    pasta: tempfile::TempDir,
}
impl Drop for Barramento {
    fn drop(&mut self) {
        let _ = self.processo.kill();
        let _ = self.processo.wait();
    }
}
impl Barramento {
    fn novo() -> Barramento {
        let pasta = tempfile::tempdir().unwrap();
        let mut processo = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .arg(format!(
                "--address=unix:path={}",
                pasta.path().join("bus").display()
            ))
            .stdout(Stdio::piped())
            .spawn()
            .expect("este teste precisa do dbus-daemon (pacote dbus)");
        let mut endereco = String::new();
        BufReader::new(processo.stdout.take().unwrap())
            .read_line(&mut endereco)
            .unwrap();
        Barramento {
            processo,
            endereco: endereco.trim().into(),
            pasta,
        }
    }
    fn ligar(&self) -> Connection {
        Builder::address(self.endereco.as_str())
            .unwrap()
            .build()
            .unwrap()
    }
    fn arquivo(&self) -> PathBuf {
        self.pasta.path().join("estado.json")
    }
    /// O serviço da casa, num fio. Fechar a conexão devolvida é ele cair.
    fn servico(&self) -> Connection {
        let con = self.ligar();
        let (copia, arquivo) = (con.clone(), self.arquivo());
        std::thread::spawn(move || servir(&copia, &arquivo, LIGOU));
        con
    }
    fn ouvinte(&self) -> Receiver<Option<Estado>> {
        let (tx, rx) = channel();
        let con = self.ligar();
        std::thread::spawn(move || {
            ouvir_em(&con, &mut |e| {
                let _ = tx.send(e);
            })
        });
        rx
    }
}

#[derive(Clone)]
struct Rede {
    conferencia: u32,
    estado: u32,
    principal: &'static str,
    wifi: bool,
}
const BOA: Rede = Rede {
    conferencia: 4,
    estado: 70,
    principal: "802-11-wireless",
    wifi: true,
};
const MUDA: Rede = Rede {
    conferencia: 3,
    estado: 60,
    ..BOA
};
const DESLIGADA: Rede = Rede {
    conferencia: 1,
    estado: 20,
    principal: "",
    wifi: false,
};

struct Falso(Arc<Mutex<Rede>>);
#[zbus::interface(name = "org.freedesktop.NetworkManager")]
impl Falso {
    #[zbus(property)]
    fn connectivity(&self) -> u32 {
        self.0.lock().unwrap().conferencia
    }
    #[zbus(property)]
    fn state(&self) -> u32 {
        self.0.lock().unwrap().estado
    }
    #[zbus(property)]
    fn primary_connection_type(&self) -> String {
        self.0.lock().unwrap().principal.into()
    }
    #[zbus(property)]
    fn wireless_enabled(&self) -> bool {
        self.0.lock().unwrap().wifi
    }
    #[zbus(property)]
    fn wireless_hardware_enabled(&self) -> bool {
        true
    }
}

struct Nm(Connection, Arc<Mutex<Rede>>);
impl Nm {
    fn em(b: &Barramento, rede: Rede) -> Nm {
        const RAIZ: &str = "/org/freedesktop/NetworkManager";
        let rede = Arc::new(Mutex::new(rede));
        let con = b.ligar();
        con.object_server().at(RAIZ, Falso(rede.clone())).unwrap();
        con.request_name("org.freedesktop.NetworkManager").unwrap();
        Nm(con, rede)
    }
    fn fica(&self, rede: Rede) {
        *self.1.lock().unwrap() = rede.clone();
        let mudou =
            std::collections::HashMap::from([("Connectivity", Value::from(rede.conferencia))]);
        self.0
            .emit_signal(
                None::<&str>,
                "/org/freedesktop/NetworkManager",
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(
                    "org.freedesktop.NetworkManager",
                    mudou,
                    Vec::<String>::new(),
                ),
            )
            .unwrap();
    }
}

fn proximo(rx: &Receiver<Option<Estado>>) -> Option<Estado> {
    rx.recv_timeout(Duration::from_secs(10))
        .expect("ninguém avisou")
}
/// Pula o "não sei" de quando o serviço ainda não subiu.
fn sabido(rx: &Receiver<Option<Estado>>) -> Estado {
    loop {
        if let Some(e) = proximo(rx) {
            return e;
        }
    }
}
fn agora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn a_queda_ganha_hora_e_a_volta_apaga_tudo() {
    let b = Barramento::novo();
    let nm = Nm::em(&b, BOA);
    let _servico = b.servico();
    let rx = b.ouvinte();
    assert!(sabido(&rx).tem);

    let antes = agora();
    nm.fica(MUDA);
    let caiu = sabido(&rx);
    assert_eq!(caiu.porque, Some(Porque::WifiMudo));
    let desde = caiu.desde.unwrap();
    assert!((antes..=agora()).contains(&desde) && !caiu.desde_que_ligou);

    nm.fica(DESLIGADA);
    let desligou = sabido(&rx);
    assert_eq!(desligou.porque, Some(Porque::WifiDesligado));
    assert_eq!(desligou.desde, Some(desde), "a hora é a da queda");

    // Quem chega depois (outra sessão) recebe a mesma hora.
    assert_eq!(ler_em(&b.ligar()), Some(desligou));

    nm.fica(BOA);
    let voltou = sabido(&rx);
    assert!(voltou.tem && voltou.desde.is_none());
}

#[test]
fn a_hora_sobrevive_ao_servico_reiniciar_e_nao_e_inventada() {
    let b = Barramento::novo();
    let nm = Nm::em(&b, DESLIGADA);
    let servico = b.servico();
    let ligou = sabido(&b.ouvinte());
    assert_eq!((ligou.desde, ligou.desde_que_ligou), (Some(LIGOU), true));

    servico.close().unwrap();
    let segundo = b.servico();
    let rx = b.ouvinte();
    assert_eq!(sabido(&rx), ligou);
    nm.fica(BOA);
    assert!(sabido(&rx).tem);

    // Cai com o serviço parado: falta internet, e a hora ninguém sabe.
    segundo.close().unwrap();
    nm.fica(MUDA);
    let _terceiro = b.servico();
    let e = sabido(&b.ouvinte());
    assert_eq!((e.tem, e.desde, e.desde_que_ligou), (false, None, false));
}

#[test]
fn sem_o_networkmanager_ninguem_sabe_e_quando_ele_chega_avisa() {
    let b = Barramento::novo();
    let _servico = b.servico();
    let rx = b.ouvinte();
    assert_eq!(proximo(&rx), None);
    let _nm = Nm::em(&b, BOA);
    assert!(sabido(&rx).tem);
}

#[test]
fn rede_que_pisca_sem_parar_nao_trava_ninguem() {
    let b = Barramento::novo();
    let nm = Nm::em(&b, BOA);
    let _servico = b.servico();
    let rx = b.ouvinte();
    assert!(sabido(&rx).tem);
    for n in 0..1000 {
        nm.fica(if n % 2 == 0 { MUDA } else { BOA });
    }
    nm.fica(DESLIGADA);
    while sabido(&rx).porque != Some(Porque::WifiDesligado) {}
}

/// O script da Sala decide por estes códigos: só o 1 a faz parar de tentar.
#[test]
fn o_programa_separa_rede_nenhuma_de_rede_sem_resposta() {
    let b = Barramento::novo();
    let rodar = |o_que: &str| {
        Command::new(env!("CARGO_BIN_EXE_novasce-internet"))
            .arg(o_que)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &b.endereco)
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };
    let agora = || rodar("agora").wait().unwrap().code();
    assert_eq!(agora(), Some(2));
    let nm = Nm::em(&b, DESLIGADA);
    let _servico = b.servico();
    let rx = b.ouvinte();
    sabido(&rx);
    assert_eq!(agora(), Some(1));

    // Quem espera sem rede nenhuma acorda com a rede que aparece, mesmo muda.
    let mut espera = rodar("esperar");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(espera.try_wait().unwrap(), None);
    nm.fica(MUDA);
    assert_eq!(espera.wait().unwrap().code(), Some(0));
    assert_eq!(agora(), Some(3));

    // Quem começa a esperar com a rede muda só acorda com a internet.
    let mut espera = rodar("esperar");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(espera.try_wait().unwrap(), None);
    nm.fica(BOA);
    assert_eq!(espera.wait().unwrap().code(), Some(0));
    assert_eq!(agora(), Some(0));
}
