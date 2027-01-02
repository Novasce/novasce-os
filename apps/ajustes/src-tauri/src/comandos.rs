//! O que a tela pede. Cada comando só passa adiante: a lógica e os testes estão no novasce-ajustes.
use crate::Estado;
use novasce_ajustes::falha::{Falha, SistemaReal, Tipo};
use novasce_ajustes::letra::{EstadoLetra, Letra, Nivel};
use novasce_ajustes::partes::{args_completos, Parte, ARGS_ATALHO};
use novasce_ajustes::rede::{EstadoRede, Troca};
use novasce_ajustes::rede_nm::{guardar_na_maquina, Redes};
use novasce_ajustes::som::{self, EstadoSom, Lado};
use novasce_ajustes::versao::{self, Anotado, Pedido};
use novasce_ajustes::{atalho, atualizacao, conta, maquina};
use novasce_casa::nucleo::conta_da_maquina::{Fato, Qual};
use novasce_casa::nucleo::versao::{self as guardadas, tem_prazo, Contas, Segura, CONTAS, SEGURA};
use novasce_casa::nucleo::{ler_papel, nome_da_maquina, Config, CAMINHO_PAPEL};
use novasce_casa::sinal_local::{Senha, SinalLocal};
use novasce_casa::sistema::{agora_unix, ler_status_ostree, status_ostree_json};
use novasce_casa::{abrir, movimento as mov, versoes};
use serde::Serialize;
use std::path::Path;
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
    conta::ler(&SistemaReal, &s.caminhos, &s.conta, &s.casa.sede.conta, Path::new("/"))
}

#[tauri::command(async)]
pub fn conta_meu_dia(s: State<Estado>, ligado: bool) -> R<()> {
    conta::meu_dia(&s.caminhos, ligado)
}

#[tauri::command(async)]
pub fn conta_pergunta_ia(s: State<Estado>, ligado: bool) -> R<()> {
    conta::pergunta_ia(&s.caminhos, ligado)
}

/// A parte "A conta da máquina" só existe na que trabalha sozinha.
#[tauri::command]
pub fn trabalha_sozinha() -> bool {
    maquina::trabalha_sozinha(Path::new("/"))
}

#[tauri::command(async)]
pub fn maquina_ler(s: State<Estado>) -> R<maquina::EstadoMaquina> {
    maquina::ler(&SistemaReal, Path::new("/"), &s.conta, nome_da_maquina())
}

#[tauri::command(async)]
pub fn maquina_cuida() -> maquina::QuemCuida {
    maquina::quem_cuida(SinalLocal::padrao().maquina())
}

/// `true`: a máquina virou a autora do git. `false`: falta o e-mail, e o autor ficou como estava.
#[tauri::command(async)]
pub fn maquina_gravar(s: State<Estado>, nome: String, email: String) -> R<bool> {
    maquina::gravar(&s.ajudante, &nome, &email)
}

fn lista(s: &Estado, fatos: Vec<Fato>) -> Vec<maquina::Acesso> {
    let dela = maquina::guardada(Path::new("/")).and_then(|c| c.email);
    let linhas = maquina::montar(&fatos, dela.as_deref(), &maquina_cuida().cuida);
    *s.acessos.lock().unwrap() = fatos;
    linhas
}

#[tauri::command(async)]
pub fn maquina_acessos(s: State<Estado>) -> R<Vec<maquina::Acesso>> {
    Ok(lista(&s, maquina::conferir(&s.ajudante)?))
}

/// Os agentes estão numa rodada? Só para avisar antes do segundo toque.
#[tauri::command(async)]
pub fn maquina_rodada() -> bool {
    maquina::rodada(Path::new("/"))
}

#[tauri::command(async)]
pub fn maquina_tirar(s: State<Estado>, qual: Qual) -> R<Vec<maquina::Acesso>> {
    Ok(lista(&s, maquina::tirar(&s.ajudante, qual)?))
}

/// A tela diz qual; o endereço sai daqui.
#[tauri::command(async)]
pub fn maquina_abrir(s: State<Estado>, qual: Qual) -> R<()> {
    let falhou = || Falha::nova(Tipo::NaoDeu, "A página não abriu. Tente de novo.");
    let fato = s.acessos.lock().unwrap().iter().find(|f| f.qual == qual).cloned().ok_or_else(falhou)?;
    let web = Config::carregar().map_err(|_| falhou())?.tenancy_web;
    let url = maquina::pagina(&fato, &web).ok_or_else(falhou)?;
    abrir::abrir_url(&url).map_err(|_| falhou())
}

#[tauri::command(async)]
pub fn atualizacao_ler(s: State<Estado>) -> R<atualizacao::EstadoAtualizacao> {
    let sem_resposta = |_| Falha::nova(Tipo::SemServico, "O serviço de atualização não respondeu. A sua versão não mudou. Tente de novo.");
    let json = status_ostree_json().map_err(sem_resposta)?;
    let (status, lista) = (ler_status_ostree(&json).map_err(sem_resposta)?, guardadas::ler(&json).map_err(sem_resposta)?);
    let anotado = Anotado {
        segura: Segura::ler(Path::new(SEGURA)),
        contas: Contas::ler(Path::new(CONTAS)),
        prazo: tem_prazo(ler_papel(Path::new(CAMINHO_PAPEL))),
        administra: versao::administra(&SistemaReal, &s.conta),
    };
    let volta = versao::montar(&lista, &anotado, agora_unix(), Path::new("/"));
    let a = &s.casa.atualizacao;
    Ok(atualizacao::montar(&status, volta, agora_unix(), || {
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

/// O que alguém perderia se a máquina reiniciasse agora, uma frase por coisa.
#[tauri::command(async)]
pub fn versao_aberto(s: State<Estado>) -> Vec<String> {
    aberto(&s)
}

fn aberto(s: &Estado) -> Vec<String> {
    #[allow(unused_mut)]
    let mut l = versao::aberto_na_conta(&SistemaReal, &s.caminhos, &s.conta);
    #[cfg(target_os = "linux")]
    l.splice(0..0, novasce_sede::sessoes::tudo_o_que_impede(&s.conta, &s.casa.sede.conta));
    l
}

#[tauri::command(async)]
pub fn versao_trocar(s: State<Estado>, pedido: Pedido) -> R<()> {
    versao::trocar(&SistemaReal, &versao::ajudante, pedido, &aberto(&s))
}

fn ajudante(acao: &str) -> R<()> {
    versao::ajudante(acao).map(|_| ()).map_err(|m| Falha::nova(Tipo::NaoDeu, m))
}

#[tauri::command(async)]
pub fn versao_deixar() -> R<()> {
    ajudante("deixar")
}

#[tauri::command(async)]
pub fn versao_soltar() -> R<()> {
    ajudante("soltar")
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
