//! O que a tela pede. Cada comando só passa adiante: a lógica e os testes estão no novasce-ajustes.
use crate::Estado;
use novasce_ajustes::falha::{Falha, SistemaReal, Tipo};
use novasce_ajustes::letra::{EstadoLetra, Letra, Nivel};
use novasce_ajustes::partes::{args_completos, Parte, ARGS_ATALHO};
use novasce_ajustes::rede::{EstadoRede, Troca};
use novasce_ajustes::rede_nm::{guardar_na_maquina, Redes};
use novasce_ajustes::som::{self, EstadoSom, Lado};
use novasce_ajustes::{atalho, atualizacao, conta};
use novasce_casa::sinal_local::Senha;
use novasce_casa::sistema::{agora_unix, status_ostree};
use novasce_casa::{abrir, movimento as mov, versoes};
use serde::Serialize;
use tauri::State;

type R<T> = Result<T, Falha>;

#[tauri::command]
pub fn parte_inicial(s: State<Estado>) -> Parte {
    *s.parte.lock().unwrap()
}

#[tauri::command]
pub fn movimento(s: State<Estado>) -> f32 {
    mov::fator_atual(&s.caminhos)
}

fn redes(s: &Estado) -> R<Redes<'static>> {
    Redes::nova(&s.conta, s.conta != s.casa.sede.conta, &guardar_na_maquina)
}

#[tauri::command(async)]
pub fn rede_ler(s: State<Estado>) -> R<EstadoRede> {
    redes(&s)?.ler()
}

#[tauri::command(async)]
pub fn rede_procurar(s: State<Estado>) -> R<()> {
    redes(&s)?.procurar()
}

#[tauri::command(async)]
pub fn rede_ligar_wifi(s: State<Estado>) -> R<()> {
    redes(&s)?.ligar_wifi()
}

/// A senha chega como `Senha`, que não aparece em log.
#[tauri::command(async)]
pub fn rede_trocar(s: State<Estado>, id: String, senha: Option<Senha>) -> R<Troca> {
    redes(&s)?.trocar(&id, senha.as_ref())
}

#[tauri::command(async)]
pub fn rede_deixar_na_maquina(s: State<Estado>) -> R<()> {
    redes(&s)?.deixar_na_maquina()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SomVisao {
    #[serde(flatten)]
    som: EstadoSom,
    /// `None`: a pessoa tirou o atalho.
    atalho: Option<String>,
    /// Falso onde a casa desligou o falar em qualquer campo, ou na conta da Sala.
    fala_em_qualquer_campo: bool,
}

#[tauri::command(async)]
pub fn som_ler(s: State<Estado>) -> R<SomVisao> {
    Ok(SomVisao {
        som: som::ler(&SistemaReal)?,
        atalho: atalho::atual(&s.caminhos),
        fala_em_qualquer_campo: s.casa.voz.qualquer_campo && s.conta != s.casa.sede.conta,
    })
}

#[tauri::command(async)]
pub fn som_volume(valor: u32) -> R<()> {
    som::mudar_volume(&SistemaReal, valor)
}

fn lado(microfone: bool) -> Lado {
    if microfone {
        Lado::Microfone
    } else {
        Lado::Saida
    }
}

#[tauri::command(async)]
pub fn som_calar(microfone: bool, mudo: bool) -> R<()> {
    som::calar(&SistemaReal, lado(microfone), mudo)
}

#[tauri::command(async)]
pub fn som_trocar(microfone: bool, id: String) -> R<()> {
    som::trocar(&SistemaReal, lado(microfone), &id)
}

#[tauri::command(async)]
pub fn letra_ler(s: State<Estado>) -> R<EstadoLetra> {
    Letra::da_pessoa(&SistemaReal, &s.caminhos).ler()
}

#[tauri::command(async)]
pub fn letra_mudar(s: State<Estado>, nivel: Nivel) -> R<EstadoLetra> {
    Letra::da_pessoa(&SistemaReal, &s.caminhos).mudar(nivel)
}

#[tauri::command(async)]
pub fn conta_ler(s: State<Estado>) -> R<conta::EstadoConta> {
    conta::ler(&SistemaReal, &s.caminhos, &s.conta, &s.casa.sede.conta)
}

#[tauri::command(async)]
pub fn conta_meu_dia(s: State<Estado>, ligado: bool) -> R<()> {
    conta::meu_dia(&s.caminhos, ligado)
}

#[tauri::command(async)]
pub fn atualizacao_ler(s: State<Estado>) -> R<atualizacao::EstadoAtualizacao> {
    let status = status_ostree().map_err(|_| Falha::nova(Tipo::SemServico, "O serviço de atualização não respondeu. A sua versão não mudou. Tente de novo."))?;
    let a = &s.casa.atualizacao;
    Ok(atualizacao::montar(&status, agora_unix(), || {
        versoes::buscar_remota(&a.notas_url).unwrap_or_else(|_| versoes::ler_local(&a.notas_local))
    }))
}

#[tauri::command(async)]
pub fn reiniciar(s: State<Estado>) -> R<()> {
    #[cfg(target_os = "linux")]
    let impede = novasce_sede::sessoes::impede_reiniciar(&s.conta, &s.casa.sede.conta);
    #[cfg(not(target_os = "linux"))]
    let impede = {
        let _ = s;
        None
    };
    atualizacao::reiniciar(&SistemaReal, impede)
}

fn abrir_solto(argv: &[&str]) -> R<()> {
    abrir::rodar_solto(argv).map_err(|_| Falha::nova(Tipo::SemServico, "Os ajustes completos não abriram. Procure Configurações do Sistema no menu."))
}

#[tauri::command(async)]
pub fn abrir_completos(parte: Parte) -> R<()> {
    abrir_solto(&args_completos(parte))
}

#[tauri::command(async)]
pub fn abrir_atalhos() -> R<()> {
    abrir_solto(&ARGS_ATALHO)
}
