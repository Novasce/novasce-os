//! Os comandos que a tela do Preparar chama. O que pede administrador vai pelo pkexec para o
//! novasce-helper; o resto lê o sistema direto. A lógica e os testes estão no novasce-preparo, e a rede é a
//! dos Ajustes (novasce-ajustes).
use crate::Estado;
use novasce_ajustes::falha::Falha;
use novasce_ajustes::maquina as conta_da_maquina;
use novasce_ajustes::rede::{EstadoRede, Troca};
use novasce_ajustes::rede_nm::{guardar_na_maquina, Redes};
use novasce_casa::nucleo::conta_da_maquina::ContaDaMaquina;
use novasce_casa::sinal_local::{Senha, SinalLocal};
use novasce_core::contrato::Papel;
use novasce_core::sistema::{nome_da_maquina, nvidia_antiga, placa_nvidia, CAMINHO_VARIANTE};
use novasce_preparo::andamento::{Andamento, Passo, Pessoa, Registro};
use novasce_preparo::maquina::{self, NoTenancy};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize)]
pub struct Inicio {
    #[serde(flatten)]
    andamento: Andamento,
    papel: Option<Papel>,
    contas: Vec<String>,
    nome: String,
    /// O nome e o e-mail que a que trabalha sozinha já tem: a pergunta 4 volta preenchida.
    conta: Option<ContaDaMaquina>,
}

/// Em que pergunta a pessoa estava.
#[tauri::command(async)]
pub fn comecar(s: State<Estado>) -> Inicio {
    let (andamento, fatos) = s.preparo.comecar(|pergunta| {
        let no_tenancy = if pergunta {
            maquina::no_tenancy(&SinalLocal::padrao())
        } else {
            NoTenancy::NaoSei
        };
        maquina::ler(Path::new("/"), &s.conta, no_tenancy)
    });
    Inicio {
        andamento,
        papel: fatos.papel,
        contas: fatos.contas,
        nome: nome_da_maquina(),
        conta: conta_da_maquina::guardada(Path::new("/")),
    }
}

#[tauri::command(async)]
pub fn avancar(s: State<Estado>, passo: Passo, registro: Option<Registro>) {
    s.preparo.avancar(passo, registro);
}

/// "É outra pessoa": a que estava escolhida sai.
#[tauri::command(async)]
pub fn trocar_pessoa(s: State<Estado>) {
    s.preparo.anotar_pessoa(None);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacaDeVideo {
    nvidia: Option<String>,
    nvidia_antiga: bool,
    variante_da_imagem: String,
}

#[tauri::command(async)]
pub fn placa_de_video() -> PlacaDeVideo {
    let lspci = Command::new("/usr/bin/lspci")
        .arg("-nn")
        .output()
        .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
        .unwrap_or_default();
    let variante = std::fs::read_to_string(CAMINHO_VARIANTE)
        .map(|t| t.trim().to_string())
        .unwrap_or_else(|_| "padrao".to_string());
    PlacaDeVideo {
        nvidia: placa_nvidia(&lspci),
        nvidia_antiga: nvidia_antiga(&lspci),
        variante_da_imagem: variante,
    }
}

/// Quem prepara é sempre quem administra: aqui a conta da TV não entra.
fn redes(s: &Estado) -> Result<Redes<'static>, Falha> {
    Redes::nova(&s.conta, true, &guardar_na_maquina)
}

#[tauri::command(async)]
pub fn rede_ler(s: State<Estado>) -> Result<EstadoRede, Falha> {
    redes(&s)?.ler()
}

#[tauri::command(async)]
pub fn rede_procurar(s: State<Estado>) -> Result<(), Falha> {
    redes(&s)?.procurar()
}

#[tauri::command(async)]
pub fn rede_ligar_wifi(s: State<Estado>) -> Result<(), Falha> {
    redes(&s)?.ligar_wifi()
}

#[tauri::command(async)]
pub fn rede_trocar(s: State<Estado>, id: String, senha: Option<Senha>) -> Result<Troca, Falha> {
    redes(&s)?.trocar(&id, senha.as_ref())
}

#[tauri::command(async)]
pub fn rede_deixar_na_maquina(s: State<Estado>) -> Result<(), Falha> {
    redes(&s)?.deixar_na_maquina()
}

/// Grava o papel e devolve o nome que a máquina passou a ter.
#[tauri::command(async)]
pub fn definir_papel(s: State<Estado>, papel: Papel) -> Result<String, String> {
    s.ajudante.pedir(&["papel", papel.como_texto()], None, "papel")?;
    Ok(nome_da_maquina())
}

/// Abre o registro e devolve na hora. Cada linha do ajudante vira o evento "registro".
#[tauri::command(async)]
pub fn registrar(app: AppHandle, s: State<Estado>) -> Result<(), String> {
    s.ajudante
        .acompanhar(&["registrar"], move |evento| {
            let _ = app.emit("registro", evento);
        })
        .map(|_| ())
}

/// A aprovação pode ter chegado para um código de antes, com a janela fechada.
#[tauri::command(async)]
pub fn ja_registrada() -> bool {
    matches!(maquina::no_tenancy(&SinalLocal::padrao()), NoTenancy::Sim(_))
}

#[tauri::command(async)]
pub fn listar_time(s: State<Estado>) -> Result<Value, String> {
    Ok(s.ajudante.pedir(&["time"], None, "time")?["pessoas"].clone())
}

/// A senha chega como `Senha`, que não aparece em log, e segue pela entrada padrão do ajudante.
#[tauri::command(async)]
pub fn criar_conta(s: State<Estado>, pessoa: Pessoa, senha: Senha) -> Result<String, String> {
    s.preparo.anotar_pessoa(Some(pessoa.clone()));
    let mut args = vec!["criar-conta", "--nome", pessoa.nome.as_str(), "--email", pessoa.email.as_str()];
    if let Some(id) = pessoa.id.as_deref() {
        args.extend(["--dono", id]);
    }
    let conta = s.ajudante.pedir(&args, Some(&senha), "conta")?;
    s.preparo.anotar_pessoa(None);
    Ok(conta["login"].as_str().unwrap_or_default().to_string())
}

/// Quem cuida da que trabalha sozinha, pelo que o Tenancy diz.
#[tauri::command(async)]
pub fn quem_cuida() -> conta_da_maquina::QuemCuida {
    conta_da_maquina::quem_cuida(SinalLocal::padrao().maquina())
}

/// O nome e o e-mail da máquina, e a autoria do git. Repetir dá no mesmo. Devolve o aviso de que só o git não
/// mudou: isso se acerta depois, e não prende ninguém aqui.
#[tauri::command(async)]
pub fn guardar_nome(s: State<Estado>, nome: String, email: String) -> Result<Option<String>, Falha> {
    conta_da_maquina::guardar(&s.ajudante, &nome, &email).map(|g| g.aviso)
}

#[tauri::command(async)]
pub fn preparar_sede(s: State<Estado>) -> Result<(), String> {
    s.ajudante.pedir(&["preparar-sede"], None, "sede").map(|_| ())
}

#[tauri::command(async)]
pub fn concluir(s: State<Estado>) -> Result<(), String> {
    s.ajudante.pedir(&["concluir"], None, "concluido")?;
    s.preparo.terminar();
    Ok(())
}

#[tauri::command(async)]
pub fn reiniciar() -> Result<(), String> {
    let saida = Command::new("/usr/bin/systemctl")
        .arg("reboot")
        .output()
        .map_err(|e| format!("O sistema não reiniciou: {e}"))?;
    if saida.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&saida.stderr).trim().to_string())
    }
}

#[tauri::command]
pub fn fechar(app: AppHandle) {
    app.exit(0);
}
