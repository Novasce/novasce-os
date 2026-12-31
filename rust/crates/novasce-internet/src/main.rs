//! `servir` é o serviço da máquina. Os outros são para script: não usam a rede.
use std::process::ExitCode;

const USO: &str = "Uso: novasce-internet servir|agora|esperar\n  agora    diz o estado; sai com 1 se falta internet e 2 se não souber\n  esperar  volta quando houver internet";

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    use novasce_internet::{ler, ouvir, servico};
    match std::env::args().nth(1).as_deref() {
        Some("servir") => {
            let stat = std::fs::read_to_string("/proc/stat").unwrap_or_default();
            let ligou = servico::quando_ligou(&stat).expect("btime no /proc/stat");
            let r = zbus::blocking::Connection::system()
                .and_then(|con| servico::servir(&con, servico::GUARDADO.as_ref(), ligou));
            eprintln!("novasce-internet: o barramento caiu: {r:?}");
            ExitCode::FAILURE
        }
        Some("agora") => match ler() {
            Some(e) => {
                println!("{}", serde_json::to_string(&e).unwrap_or_default());
                ExitCode::from(u8::from(!e.tem))
            }
            None => ExitCode::from(2),
        },
        Some("esperar") => {
            ouvir(|e| {
                if e.is_some_and(|e| e.tem) {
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
