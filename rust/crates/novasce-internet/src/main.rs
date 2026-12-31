//! `servir` é o serviço da máquina. Os outros são para script: não usam a rede.
use std::process::ExitCode;

const USO: &str = "Uso: novasce-internet servir|agora|esperar\n  agora    diz o estado; sai com 1 se não há rede nenhuma, 3 se há rede e a internet não responde, 2 se não souber\n  esperar  volta quando a internet voltar, ou quando aparecer uma rede";

/// Com 1, tentar é à toa. Com 3, a tela avisa e quem trabalha tenta do mesmo jeito.
#[cfg(target_os = "linux")]
fn codigo(e: Option<&novasce_internet::Estado>) -> u8 {
    match e {
        None => 2,
        Some(e) if e.tem => 0,
        Some(e) if e.sem_rede() => 1,
        Some(_) => 3,
    }
}

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    use novasce_internet::{ler, ouvir, servico, Vigia};
    match std::env::args().nth(1).as_deref() {
        Some("servir") => {
            let stat = std::fs::read_to_string("/proc/stat").unwrap_or_default();
            let ligou = servico::quando_ligou(&stat).expect("btime no /proc/stat");
            let r = zbus::blocking::Connection::system()
                .and_then(|con| servico::servir(&con, servico::GUARDADO.as_ref(), ligou));
            eprintln!("novasce-internet: o barramento caiu: {r:?}");
            ExitCode::FAILURE
        }
        Some("agora") => {
            let e = ler();
            if let Some(e) = &e {
                println!("{}", serde_json::to_string(e).unwrap_or_default());
            }
            ExitCode::from(codigo(e.as_ref()))
        }
        Some("esperar") => {
            let visto = Vigia::default();
            ouvir(|e| {
                if visto.anotar(e) || visto.tem() == Some(true) {
                    std::process::exit(0);
                }
            });
            ExitCode::FAILURE
        }
        _ => {
            eprintln!("{USO}");
            ExitCode::from(2)
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("{USO}\nSó roda no Linux.");
    ExitCode::FAILURE
}
