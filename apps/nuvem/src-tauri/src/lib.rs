mod comandos;

use novasce_casa::caminhos::Caminhos;
use std::sync::{Mutex, OnceLock};
use tauri::{Emitter, Manager};

pub struct Estado {
    pub caminhos: Caminhos,
    /// O nome deste computador, perguntado uma vez só ao serviço da máquina.
    pub maquina: OnceLock<String>,
    /// A janela foi aberta pelo sinal, por causa de uma nota com duas versões.
    pub na_pergunta: Mutex<bool>,
}

fn pede_pergunta(args: &[String]) -> bool {
    args.iter().skip(1).any(|a| a == "duas-versoes")
}

pub fn rodar() {
    // WebKitGTK com placa NVIDIA (a sede) abre em branco sem isto, como no Preparar do M1.
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    let na_pergunta = pede_pergunta(&std::env::args().collect::<Vec<_>>());
    tauri::Builder::default()
        // Já aberta: vem para a frente, na pergunta ou onde a pessoa estava.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if pede_pergunta(&args) {
                *app.state::<Estado>().na_pergunta.lock().unwrap() = true;
                let _ = app.emit("nuvem://pergunta", ());
            }
            if let Some(w) = app.get_webview_window("nuvem") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .manage(Estado {
            caminhos: Caminhos::da_pessoa(),
            maquina: OnceLock::new(),
            na_pergunta: Mutex::new(na_pergunta),
        })
        .invoke_handler(tauri::generate_handler![
            comandos::pergunta_inicial,
            comandos::movimento,
            comandos::pasta_ler,
            comandos::nota_ler,
            comandos::nota_escolher,
            comandos::abrir,
            comandos::abrir_comecar,
        ])
        .run(tauri::generate_context!())
        .expect("Nuvem");
}

#[cfg(test)]
mod testes {
    use super::pede_pergunta;

    #[test]
    fn so_o_sinal_com_duas_versoes_abre_na_pergunta() {
        let a = |l: &[&str]| pede_pergunta(&l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert!(a(&["novasce-nuvem", "duas-versoes"]));
        assert!(!a(&["novasce-nuvem"]) && !a(&["duas-versoes"]));
    }
}
