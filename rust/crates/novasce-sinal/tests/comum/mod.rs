//! Um Tenancy de mentira, no próprio computador: guarda o que chegou e responde o que o teste mandar.
#![allow(dead_code)]
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct Pedido {
    pub linha: String,
    pub token: String,
    pub corpo: serde_json::Value,
}

pub struct Tenancy {
    pub api: String,
    responde: Arc<AtomicU16>,
    /// Os segundos do `Retry-After`. Zero: não pede nada.
    espera: Arc<AtomicU64>,
    /// O que a rota do dia responde. As outras respondem o `responde`.
    dia_responde: Arc<AtomicU16>,
    chegou: Arc<Mutex<Vec<Pedido>>>,
}

const DIA: &str = "POST /os/machine/dia ";

impl Tenancy {
    pub fn novo() -> Tenancy {
        let porta = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}", porta.local_addr().unwrap());
        let responde = Arc::new(AtomicU16::new(204));
        let chegou = Arc::new(Mutex::new(Vec::new()));
        let espera = Arc::new(AtomicU64::new(0));
        let dia_responde = Arc::new(AtomicU16::new(204));
        let (r, e, c) = (responde.clone(), espera.clone(), chegou.clone());
        let d = dia_responde.clone();
        std::thread::spawn(move || {
            for s in porta.incoming().flatten() {
                let carregar = |a: &AtomicU16| a.load(Ordering::SeqCst);
                let status = (carregar(&r), carregar(&d));
                atender(s, status, e.load(Ordering::SeqCst), &c);
            }
        });
        Tenancy {
            api,
            responde,
            espera,
            dia_responde,
            chegou,
        }
    }

    pub fn passa_a_responder(&self, status: u16) {
        self.responde.store(status, Ordering::SeqCst);
    }

    pub fn pede_espera(&self, segundos: u64) {
        self.espera.store(segundos, Ordering::SeqCst);
    }

    pub fn o_dia_responde(&self, status: u16) {
        self.dia_responde.store(status, Ordering::SeqCst);
    }

    /// As fotos, que são o sinal de vida.
    pub fn chegou(&self) -> Vec<Pedido> {
        self.da_rota(false)
    }

    /// O dia dela, que vai logo depois de cada foto.
    pub fn dias(&self) -> Vec<Pedido> {
        self.da_rota(true)
    }

    fn da_rota(&self, dia: bool) -> Vec<Pedido> {
        let tudo = self.chegou.lock().unwrap();
        tudo.iter()
            .filter(|p| p.linha.starts_with(DIA) == dia)
            .cloned()
            .collect()
    }
}

fn atender(mut s: TcpStream, (foto, dia): (u16, u16), espera: u64, chegou: &Mutex<Vec<Pedido>>) {
    let mut lido = Vec::new();
    let mut pedaco = [0u8; 4096];
    let (cabeca, tamanho, token) = loop {
        let n = s.read(&mut pedaco).unwrap_or(0);
        if n == 0 {
            return;
        }
        lido.extend_from_slice(&pedaco[..n]);
        let Some(fim) = lido.windows(4).position(|j| j == b"\r\n\r\n") else {
            continue;
        };
        let cabeca = String::from_utf8_lossy(&lido[..fim]).into_owned();
        let campo = |nome: &str| {
            cabeca.lines().find_map(|l| {
                let (n, v) = l.split_once(':')?;
                n.eq_ignore_ascii_case(nome).then(|| v.trim().to_string())
            })
        };
        let tamanho: usize = campo("content-length").map_or(0, |v| v.parse().unwrap());
        let token = campo("authorization").unwrap_or_default();
        lido.drain(..fim + 4);
        break (cabeca, tamanho, token);
    };
    while lido.len() < tamanho {
        let n = s.read(&mut pedaco).unwrap_or(0);
        if n == 0 {
            return;
        }
        lido.extend_from_slice(&pedaco[..n]);
    }
    let linha: String = cabeca.lines().next().unwrap_or_default().into();
    let status = if linha.starts_with(DIA) { dia } else { foto };
    chegou.lock().unwrap().push(Pedido {
        linha,
        token,
        corpo: serde_json::from_slice(&lido).unwrap(),
    });
    let espera = match espera {
        0 => String::new(),
        s => format!("Retry-After: {s}\r\n"),
    };
    let _ = write!(
        s,
        "HTTP/1.1 {status} x\r\n{espera}Content-Length: 0\r\nConnection: close\r\n\r\n"
    );
}
