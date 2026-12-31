mod argumentos;
mod comandos;

use argumentos::TelaInicial;
use novasce_casa::{caminhos::Caminhos, chaveiro::ChaveiroSistema, config_casa::ConfigCasa, loja::Loja, nucleo::Config, sinal_local::SinalLocal};
use novasce_voz::gravacao::Gravador;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

pub struct Estado {
    pub caminhos: Caminhos,
    pub config: Config,
    pub casa: ConfigCasa,
    pub chaveiro: ChaveiroSistema,
    pub sinal: SinalLocal,
    pub inicial: Mutex<TelaInicial>,
    pub print: Mutex<Option<comandos::Retrato>>,
    pub vai_junto: Mutex<Option<comandos::VaiJunto>>,
    pub gravador: Mutex<Option<Gravador>>,
    pub loja: Arc<Loja>,
    /// A janela foi fechada com uma instalação em curso: a Ajuda sai quando ela acabar.
    pub fechada: AtomicBool,
}

/// Fechar a janela não derruba uma instalação no meio.
pub fn fica_por_tras(app: &tauri::AppHandle) -> bool {
    let s = app.state::<Estado>();
    let fica = s.loja.instalando();
    s.fechada.store(fica, Ordering::SeqCst);
    // Acabou entre a pergunta e a anotação: ninguém mais vai mandar sair.
    fica && s.loja.instalando()
}

/// Tira o print da tela atual. A janela da Ajuda ainda está escondida, então o print mostra onde a pessoa travou.
pub fn tirar_print(c: &Caminhos) -> Option<comandos::Retrato> {
    static VEZ: AtomicU64 = AtomicU64::new(1);
    let destino = c.runtime_novasce().join("print-ajuda.png");
    let _ = std::fs::create_dir_all(c.runtime_novasce());
    let ok = std::process::Command::new("spectacle")
        .args(["--background", "--nonotify", "--fullscreen", "--output"])
        .arg(&destino)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let bytes = ok.then(|| std::fs::read(&destino).ok()).flatten();
    let _ = std::fs::remove_file(&destino);
    let png = comandos::reduzir_png(&bytes?, 1920).ok()?;
    Some(comandos::Retrato { id: VEZ.fetch_add(1, Ordering::Relaxed), png })
}

fn mostrar(app: &tauri::AppHandle, t: &TelaInicial) {
    if let Some(w) = app.get_webview_window("central") {
        let _ = w.show();
        let _ = w.set_focus();
    }
    let _ = app.emit("ajuda://tela", t.clone());
}

pub fn rodar() {
    // WebKitGTK com placa NVIDIA (a sede) abre em branco sem isto, como no Preparar do M1.
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    let caminhos = Caminhos::da_pessoa();
    let inicial = argumentos::ler(&std::env::args().collect::<Vec<_>>());
    let print = if argumentos::precisa_print(&inicial) { tirar_print(&caminhos) } else { None };
    let config = Config::carregar().expect("config.toml da máquina");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            app.state::<Estado>().fechada.store(false, Ordering::SeqCst);
            let t = argumentos::ler(&args);
            if argumentos::precisa_print(&t) {
                if let Some(w) = app.get_webview_window("central") {
                    let _ = w.hide();
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
                let s = app.state::<Estado>();
                *s.print.lock().unwrap() = tirar_print(&s.caminhos);
            }
            *app.state::<Estado>().inicial.lock().unwrap() = t.clone();
            mostrar(app, &t);
        }))
        .manage(Estado {
            chaveiro: ChaveiroSistema::da_pessoa(&caminhos),
            caminhos,
            config,
            casa: ConfigCasa::carregar(),
            sinal: SinalLocal::padrao(),
            inicial: Mutex::new(inicial.clone()),
            print: Mutex::new(print),
            vai_junto: Mutex::new(None),
            gravador: Mutex::new(None),
            loja: Arc::new(Loja::da_imagem()),
            fechada: AtomicBool::new(false),
        })
        .on_window_event(|janela, evento| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = evento {
                if fica_por_tras(janela.app_handle()) {
                    api.prevent_close();
                    let _ = janela.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            comandos::internet,
            comandos::tela_inicial,
            comandos::preparar_pedido,
            comandos::enviar_pedido,
            comandos::tentar_agora,
            comandos::meus_pedidos,
            comandos::responder_pedido,
            comandos::pedido_e_este,
            comandos::mandar_de_novo,
            comandos::apagar_pedido,
            comandos::ditar_iniciar,
            comandos::ditar_nivel,
            comandos::ditar_parar,
            comandos::loja,
            comandos::loja_instalar,
            comandos::loja_abrir,
            comandos::loja_completa,
            comandos::nome_da_janela,
            comandos::esqueci,
            comandos::novidades,
            comandos::abrir_comecar,
            comandos::abrir_url,
            comandos::fechar_janela,
            comandos::movimento,
        ])
        .setup(move |app| {
            mostrar(app.handle(), &inicial);
            let alca = app.handle().clone();
            std::thread::spawn(move || novasce_internet::ouvir(|e| drop(alca.emit("internet://mudou", e))));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Ajuda");
}
