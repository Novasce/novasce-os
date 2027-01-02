mod comandos;

use novasce_ajustes::partes::{da_abertura, Parte};
use novasce_casa::nucleo::conta_da_maquina::Fato;
use novasce_casa::{ajudante::Ajudante, caminhos::Caminhos, config_casa::ConfigCasa, sistema::conta_atual};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

pub struct Estado {
    pub caminhos: Caminhos,
    pub casa: ConfigCasa,
    pub conta: String,
    pub parte: Mutex<Parte>,
    pub ajudante: Ajudante,
    /// A última conferência dos acessos da máquina, para abrir a página certa de cada um.
    pub acessos: Mutex<Vec<Fato>>,
}

pub fn rodar() {
    // WebKitGTK com placa NVIDIA (a sede) abre em branco sem isto, como no Preparar do M1.
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    let parte = da_abertura(&std::env::args().collect::<Vec<_>>()).unwrap_or_default();
    tauri::Builder::default()
        // Já aberta: vem para a frente, na parte pedida ou onde a pessoa estava.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(p) = da_abertura(&args) {
                *app.state::<Estado>().parte.lock().unwrap() = p;
                let _ = app.emit("ajustes://parte", p);
            }
            if let Some(w) = app.get_webview_window("ajustes") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .manage(Estado {
            caminhos: Caminhos::da_pessoa(),
            casa: ConfigCasa::carregar(),
            conta: conta_atual(),
            parte: Mutex::new(parte),
            ajudante: Ajudante::default(),
            acessos: Mutex::default(),
        })
        .setup(|app| {
            let alca = app.handle().clone();
            std::thread::spawn(move || novasce_internet::ouvir(|_| drop(alca.emit("internet://mudou", ()))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            comandos::parte_inicial,
            comandos::movimento,
            comandos::rede_ler,
            comandos::rede_procurar,
            comandos::rede_ligar_wifi,
            comandos::rede_trocar,
            comandos::rede_deixar_na_maquina,
            comandos::som_ler,
            comandos::som_volume,
            comandos::som_calar,
            comandos::som_trocar,
            comandos::letra_ler,
            comandos::letra_mudar,
            comandos::conta_ler,
            comandos::conta_meu_dia,
            comandos::conta_pergunta_ia,
            comandos::trabalha_sozinha,
            comandos::maquina_ler,
            comandos::maquina_cuida,
            comandos::maquina_gravar,
            comandos::maquina_acessos,
            comandos::maquina_rodada,
            comandos::maquina_tirar,
            comandos::maquina_abrir,
            comandos::atualizacao_ler,
            comandos::reiniciar,
            comandos::versao_aberto,
            comandos::versao_trocar,
            comandos::versao_deixar,
            comandos::versao_soltar,
            comandos::abrir_completos,
            comandos::abrir_atalhos,
        ])
        .run(tauri::generate_context!())
        .expect("Ajustes");
}
