mod comandos;

use novasce_casa::{ajudante::Ajudante, caminhos::Caminhos, sistema::conta_atual};
use novasce_preparo::andamento::Preparo;

pub struct Estado {
    conta: String,
    ajudante: Ajudante,
    preparo: Preparo,
}

fn main() {
    let arquivo = Caminhos::da_pessoa().estado_novasce().join("preparar.json");
    tauri::Builder::default()
        .manage(Estado {
            conta: conta_atual(),
            ajudante: Ajudante::default(),
            preparo: Preparo::em(arquivo),
        })
        .invoke_handler(tauri::generate_handler![
            comandos::comecar,
            comandos::avancar,
            comandos::trocar_pessoa,
            comandos::placa_de_video,
            comandos::rede_ler,
            comandos::rede_procurar,
            comandos::rede_ligar_wifi,
            comandos::rede_trocar,
            comandos::rede_deixar_na_maquina,
            comandos::definir_papel,
            comandos::registrar,
            comandos::ja_registrada,
            comandos::listar_time,
            comandos::criar_conta,
            comandos::quem_cuida,
            comandos::guardar_nome,
            comandos::preparar_sede,
            comandos::concluir,
            comandos::reiniciar,
            comandos::fechar,
        ])
        .run(tauri::generate_context!())
        .expect("o Preparar não abriu");
}
