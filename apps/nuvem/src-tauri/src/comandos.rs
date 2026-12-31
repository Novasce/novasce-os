//! O que a tela pede. Cada comando só passa adiante: a lógica e os testes estão no novasce-sincronizar.
use crate::Estado;
use novasce_casa::{abrir as casa_abrir, movimento as mov};
use novasce_sincronizar::brain::Gitleaks;
use novasce_sincronizar::estado::nome_desta_maquina;
use novasce_sincronizar::pastas::{self, Pasta, Qual};
use novasce_sincronizar::versoes::{self, ErroEscolha, Escolha, Nota, Vista};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct Falha {
    tipo: &'static str,
    mensagem: String,
}

fn falha(tipo: &'static str, mensagem: impl Into<String>) -> Falha {
    Falha { tipo, mensagem: mensagem.into() }
}

impl From<ErroEscolha> for Falha {
    fn from(e: ErroEscolha) -> Falha {
        match e {
            ErroEscolha::Ocupado => falha("ocupado", "O brain está sendo salvo agora. Nada foi mexido: tente de novo em instantes."),
            ErroEscolha::Mudou => falha("mudou", "A nota mudou agora há pouco. Nada saiu da pasta: olhe de novo e escolha."),
            ErroEscolha::Senha(a) => falha("senha", format!("{} parece ter uma senha e não entra no histórico. Tire a senha e escolha de novo. Nada foi mexido.", versoes::para_a_tela(&a))),
            ErroEscolha::NaoDeu(m) => {
                eprintln!("novasce-nuvem: {m}");
                falha("nao-deu", "Não deu para guardar a escolha. As versões continuam no brain.")
            }
        }
    }
}

type R<T> = Result<T, Falha>;

fn maquina(s: &Estado) -> &str {
    s.maquina.get_or_init(nome_desta_maquina)
}

/// A nota em que a janela abre, se foi o sinal que a chamou. Vale uma vez.
#[tauri::command(async)]
pub fn pergunta_inicial(s: State<Estado>) -> Option<String> {
    if !std::mem::take(&mut *s.na_pergunta.lock().unwrap()) {
        return None;
    }
    versoes::em_duvida(&s.caminhos.brain()).ok()?.into_keys().next()
}

#[tauri::command]
pub fn movimento(s: State<Estado>) -> f32 {
    mov::fator_atual(&s.caminhos)
}

#[tauri::command(async)]
pub fn pasta_ler(s: State<Estado>, qual: Qual) -> Pasta {
    pastas::ler(&s.caminhos, qual, maquina(&s))
}

#[tauri::command(async)]
pub fn nota_ler(s: State<Estado>, nota: String) -> R<Option<Nota>> {
    versoes::ler_nota(&s.caminhos.brain(), maquina(&s), &nota)
        .map_err(|_| falha("nao-deu", "O brain não respondeu. As versões continuam lá."))
}

#[tauri::command(async)]
pub fn nota_escolher(s: State<Estado>, nota: String, vistas: Vec<Vista>, escolha: Escolha) -> R<()> {
    let agora = chrono::Utc::now().to_rfc3339();
    Ok(versoes::escolher(&s.caminhos.brain(), maquina(&s), &Gitleaks, &agora, &nota, &vistas, &escolha)?)
}

/// Mostra no gerenciador de arquivos do KDE. O arquivo em si nunca se abre por aqui.
#[tauri::command(async)]
pub fn abrir(s: State<Estado>, qual: Qual, caminhos: Vec<String>) -> R<()> {
    let args = pastas::args_abrir(&s.caminhos, qual, &caminhos).ok_or_else(|| falha("nao-deu", "Este item já não está na pasta."))?;
    casa_abrir::rodar_solto(&args.iter().map(String::as_str).collect::<Vec<_>>())
        .map_err(|_| falha("nao-deu", "O gerenciador de arquivos não abriu."))
}

#[tauri::command(async)]
pub fn abrir_comecar() -> R<()> {
    casa_abrir::rodar_solto(&["/usr/bin/novasce-comecar"]).map_err(|_| falha("nao-deu", "O Começar não abriu. Procure por ele no menu."))
}
