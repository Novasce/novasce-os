use crate::Estado;
use base64::Engine;
use novasce_casa::chaveiro::{Chaveiro, CONTA_TENANCY};
use novasce_casa::sinal_local::ErroLocal;
use novasce_casa::sistema::{self, conta_atual};
use novasce_casa::{abrir, descobertas, loja::Visao, movimento as mov, versoes};
use novasce_chamados::dados_maquina::montar;
use novasce_chamados::esqueci;
use novasce_chamados::fila::Fila;
use novasce_chamados::meus::Meus;
use novasce_chamados::pedido::{rota_para, Correio, ErroEnvio, Pedido, Resultado, Via};
use novasce_chamados::registro::Registro;
use novasce_voz::gravacao::Gravador;
use novasce_voz::vocabulario::{aplicar, carregar};
use novasce_voz::whisper::{threads_padrao, transcrever, Whisper};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{Manager, State};

pub fn reduzir_png(png: &[u8], largura_max: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(png).map_err(|e| e.to_string())?;
    let img = if img.width() > largura_max { img.resize(largura_max, u32::MAX, image::imageops::FilterType::Triangle) } else { img };
    let mut saida = std::io::Cursor::new(Vec::new());
    img.write_to(&mut saida, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(saida.into_inner())
}

/// O retrato que está na tela da pessoa. O `id` amarra o que ela viu ao que vai: retrato trocado
/// depois disso (a Ajuda chamada de novo) não sai no lugar do que ela conferiu.
pub struct Retrato {
    pub id: u64,
    pub png: Vec<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetratoVisao {
    id: u64,
    imagem: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparoPedido {
    maquina: Option<String>,
    versao: Option<String>,
    /// Só quando o pedido sai pela máquina: o serviço dela anota de que conta ele veio.
    conta: Option<String>,
    retrato: Option<RetratoVisao>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoVisao {
    tipo: &'static str,
    numero: Option<String>,
    mensagem: Option<String>,
    /// O pedido guardado, para o "Tentar agora".
    id: Option<String>,
}

impl From<Resultado> for ResultadoVisao {
    fn from(r: Resultado) -> Self {
        let (tipo, numero, mensagem, id) = match r {
            Resultado::Enviado(e) => ("enviado", e.numero, None, None),
            Resultado::Guardado { id_local } => ("guardado", None, None, Some(id_local)),
            Resultado::Recusado { mensagem } => ("recusado", None, Some(mensagem), None),
        };
        ResultadoVisao { tipo, numero, mensagem, id }
    }
}

/// O que vai junto. Lido uma vez, para a tela: o que sai é o que a pessoa leu, e o pedido é guardado
/// na hora, sem esperar o serviço da máquina.
#[derive(Clone)]
pub struct VaiJunto {
    maquina: Option<String>,
    versao: Option<String>,
}

fn ler_vai_junto(s: &Estado) -> VaiJunto {
    let v = VaiJunto {
        maquina: s.sinal.maquina().ok().map(|m| m.name),
        versao: sistema::status_ostree().ok().and_then(|st| st.atual.and_then(|a| a.versao)),
    };
    *s.vai_junto.lock().unwrap() = Some(v.clone());
    v
}

fn com_correio<T>(s: &Estado, f: impl FnOnce(&Correio) -> T) -> T {
    let rota = rota_para(&conta_atual(), &s.casa.sede.conta, s.chaveiro.ler(CONTA_TENANCY), &s.config.tenancy_api);
    f(&Correio {
        rota: &rota,
        fila: &Fila::da_pessoa(&s.caminhos),
        registro: &Registro::da_pessoa(&s.caminhos),
        agora: &|| sistema::agora_unix().max(0) as u64,
    })
}

#[tauri::command(async)]
pub fn internet() -> Option<novasce_internet::Estado> {
    novasce_internet::ler()
}

/// Não saiu por causa da rede: o sistema confere na hora, e assim avisa a volta à tela.
fn conferir_se_guardou(r: Resultado) -> ResultadoVisao {
    if matches!(r, Resultado::Guardado { .. }) {
        novasce_internet::conferir();
    }
    r.into()
}

#[tauri::command]
pub fn tela_inicial(s: State<Estado>) -> crate::argumentos::TelaInicial {
    s.inicial.lock().unwrap().clone()
}

#[tauri::command(async)]
pub fn preparar_pedido(s: State<Estado>) -> PreparoPedido {
    let retrato = s.print.lock().unwrap().as_ref().and_then(|r| {
        let b = reduzir_png(&r.png, 960).ok()?;
        Some(RetratoVisao { id: r.id, imagem: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)) })
    });
    let VaiJunto { maquina, versao } = ler_vai_junto(&s);
    let pela_maquina = com_correio(&s, |c| c.rota.principal().via() == Via::Maquina);
    PreparoPedido { maquina, versao, conta: pela_maquina.then(conta_atual), retrato }
}

/// `retrato` é o `id` do que a pessoa está vendo; `None` quando ela tirou. Se não for mais o mesmo, não vai.
pub fn retrato_visto(atual: Option<&Retrato>, visto: Option<u64>) -> Option<Vec<u8>> {
    atual.filter(|r| visto == Some(r.id)).map(|r| r.png.clone())
}

#[tauri::command(async)]
pub fn enviar_pedido(s: State<Estado>, texto: String, retrato: Option<u64>) -> ResultadoVisao {
    let lido = s.vai_junto.lock().unwrap().clone();
    let VaiJunto { maquina, versao } = lido.unwrap_or_else(|| ler_vai_junto(&s));
    let print = retrato_visto(s.print.lock().unwrap().as_ref(), retrato);
    let pedido = Pedido { texto: texto.trim().into(), print, dados_maquina: montar(maquina.as_deref(), versao.as_deref()) };
    let r = com_correio(&s, |c| c.enviar_ou_guardar(&pedido));
    let _ = descobertas::marcar(&s.caminhos, descobertas::Descoberta::PediuAjuda);
    if !matches!(r, Resultado::Recusado { .. }) {
        // Já foi, ou está na fila: o próximo pedido não leva o retrato deste.
        *s.print.lock().unwrap() = None;
    }
    conferir_se_guardou(r)
}

#[tauri::command(async)]
pub fn tentar_agora(s: State<Estado>, id: String) -> ResultadoVisao {
    conferir_se_guardou(com_correio(&s, |c| c.tentar(&id)))
}

#[tauri::command(async)]
pub fn meus_pedidos(s: State<Estado>, buscar: bool) -> Meus {
    com_correio(&s, |c| c.meus(buscar))
}

#[tauri::command(async)]
pub fn responder_pedido(s: State<Estado>, id: String, resolveu: bool, ate: Option<String>) -> Result<(), String> {
    com_correio(&s, |c| c.responder(&id, resolveu, ate)).map_err(|e| match e {
        ErroEnvio::Recusado { mensagem, .. } => format!("A Novasce não recebeu. {mensagem}"),
        // O Tenancy pode estar fora do ar com a internet de pé: a frase não culpa quem não tem culpa.
        _ if novasce_internet::ler().is_some_and(|e| e.tem) => {
            novasce_internet::conferir();
            "O Tenancy não respondeu, e a sua resposta não saiu. Toque de novo daqui a pouco.".into()
        }
        _ => "Sem internet. Toque de novo quando ela voltar.".into(),
    })
}

/// O pedido que ficou sem resposta é este chamado.
#[tauri::command(async)]
pub fn pedido_e_este(s: State<Estado>, id: String, ticket_id: String) -> Result<(), String> {
    com_correio(&s, |c| c.e_este(&id, &ticket_id))
}

#[tauri::command(async)]
pub fn mandar_de_novo(s: State<Estado>, id: String) -> ResultadoVisao {
    conferir_se_guardou(com_correio(&s, |c| c.mandar_de_novo(&id)))
}

#[tauri::command(async)]
pub fn apagar_pedido(s: State<Estado>, id: String) -> Result<(), String> {
    com_correio(&s, |c| c.apagar(&id)).then_some(()).ok_or_else(|| "Tente de novo daqui a pouco.".into())
}

#[tauri::command(async)]
pub fn ditar_iniciar(s: State<Estado>) -> Result<(), String> {
    let g = Gravador::iniciar().map_err(|_| "Nenhum microfone, e o seu texto continua aqui. Ligue um, ou veja o Som nos Ajustes.".to_string())?;
    *s.gravador.lock().unwrap() = Some(g);
    Ok(())
}

#[tauri::command]
pub fn ditar_nivel(s: State<Estado>) -> f32 {
    s.gravador.lock().unwrap().as_ref().map(|g| g.nivel()).unwrap_or(0.0)
}

#[tauri::command(async)]
pub fn ditar_parar(s: State<Estado>) -> Result<String, String> {
    let g = s.gravador.lock().unwrap().take().ok_or("Nada estava sendo ouvido.")?;
    let v = &s.casa.voz;
    let modelo = if std::path::Path::new(&v.modelo).exists() { v.modelo.clone() } else { v.modelo_reserva.clone() };
    let w = Whisper { binario: v.whisper.clone().into(), modelo: modelo.into(), threads: threads_padrao() };
    let voc = carregar(&v.vocabulario, &s.caminhos.config_novasce().join("voz-vocabulario.toml"));
    let texto = transcrever(&w, &g.parar(), &voc.prompt, &s.caminhos.runtime_novasce()).map_err(|e| e.texto().to_string())?;
    let _ = descobertas::marcar(&s.caminhos, descobertas::Descoberta::Falou);
    Ok(aplicar(&voc, &texto))
}

#[tauri::command(async)]
pub fn loja(s: State<Estado>) -> Visao {
    s.loja.visao()
}

/// Volta logo: a instalação segue por conta própria, e a tela pergunta por ela em `loja`.
#[tauri::command(async)]
pub fn loja_instalar(app: tauri::AppHandle, s: State<Estado>, id: String) -> Result<(), String> {
    if s.loja.comecar(&id)? {
        let loja = s.loja.clone();
        std::thread::spawn(move || {
            loja.terminar(&id);
            // A pessoa fechou a janela no meio: acabou a última instalação, a Ajuda sai de vez.
            if !loja.instalando() && app.state::<Estado>().fechada.load(Ordering::SeqCst) {
                app.exit(0);
            }
        });
    }
    Ok(())
}

#[tauri::command(async)]
pub fn loja_abrir(s: State<Estado>, id: String) -> Result<(), String> {
    s.loja.abrir(&id)
}

#[tauri::command(async)]
pub fn loja_completa(s: State<Estado>) -> Result<(), String> {
    s.loja.abrir_completa()
}

/// O nome da janela é o que a pessoa abriu: "Loja" e "Senhas" não aparecem como "Ajuda" na lista de janelas.
#[tauri::command]
pub fn nome_da_janela(app: tauri::AppHandle, nome: String) {
    if let Some(w) = app.get_webview_window("central") {
        let _ = w.set_title(&nome);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EsqueciVisao {
    svg: String,
    titulo: String,
    linha: String,
}

/// Por que o código da senha não apareceu. Só diz que falta registrar quando falta mesmo.
fn sem_codigo(e: &ErroLocal) -> &'static str {
    match e {
        ErroLocal::SemRede(_) => "Sem internet, e o código precisa dela. A senha não mudou. Fale com quem administra, ou espere: ele aparece quando ela voltar.",
        ErroLocal::Recusado { codigo: 412, .. } => "Esta máquina ainda não foi registrada. Fale com quem administra.",
        _ => "O código não veio, e a senha não mudou. Fale com quem administra.",
    }
}

#[tauri::command(async)]
pub fn esqueci(s: State<Estado>) -> Result<EsqueciVisao, String> {
    let m = s.sinal.maquina().map_err(|e| sem_codigo(&e).to_string())?;
    let (titulo, linha) = esqueci::textos(&m.name, m.owner.as_ref().map(|o| o.first_name.as_str()));
    Ok(EsqueciVisao { svg: esqueci::qr_svg(&esqueci::url_esqueci(&s.config.tenancy_web, &m.id), 156)?, titulo, linha })
}

#[derive(Serialize)]
pub struct NovidadeVisao {
    versao: String,
    linha: String,
}

#[tauri::command]
pub fn novidades(s: State<Estado>) -> Vec<NovidadeVisao> {
    let notas = versoes::ler_local(&s.casa.atualizacao.notas_local);
    let atual = sistema::status_ostree().ok().and_then(|st| st.atual.and_then(|a| a.versao)).unwrap_or_else(|| "9999".into());
    versoes::recentes(&notas, &atual, 3).into_iter().map(|v| NovidadeVisao { versao: v.versao.clone(), linha: v.linha.clone() }).collect()
}

#[tauri::command(async)]
pub fn abrir_comecar() -> Result<(), String> {
    abrir::rodar_solto(&["novasce-comecar"])
}

#[tauri::command(async)]
pub fn abrir_url(s: State<Estado>, url: String) -> Result<(), String> {
    if url.starts_with('/') {
        return abrir::abrir_tenancy(&s.config.tenancy_web, &url);
    }
    if !url.starts_with("https://") {
        return Err("Endereço inválido.".into());
    }
    abrir::abrir_url(&url)
}

#[tauri::command]
pub fn fechar_janela(app: tauri::AppHandle, rotulo: String) {
    if let Some(w) = app.get_webview_window(&rotulo) {
        let _ = w.hide();
    }
    if app.webview_windows().values().all(|w| !w.is_visible().unwrap_or(false)) && !crate::fica_por_tras(&app) {
        app.exit(0);
    }
}

#[tauri::command]
pub fn movimento(s: State<Estado>) -> f32 {
    mov::fator_atual(&s.caminhos)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_codigo_da_senha_so_culpa_o_registro_quando_falta_registro() {
        let recusado = |codigo| ErroLocal::Recusado { codigo, mensagem: "cru".into() };
        assert!(sem_codigo(&ErroLocal::SemRede("x".into())).starts_with("Sem internet"));
        assert!(sem_codigo(&recusado(412)).contains("registrada"));
        for e in [recusado(500), ErroLocal::SemServico("x".into())] {
            assert!(!sem_codigo(&e).contains("registrada") && !sem_codigo(&e).contains("cru"));
        }
    }

    #[test]
    fn so_vai_o_retrato_que_a_pessoa_viu() {
        let r = Retrato { id: 7, png: b"PNG".to_vec() };
        assert_eq!(retrato_visto(Some(&r), Some(7)).as_deref(), Some(&b"PNG"[..]));
        assert_eq!(retrato_visto(Some(&r), None), None);
        assert_eq!(retrato_visto(Some(&r), Some(6)), None);
        assert_eq!(retrato_visto(None, Some(7)), None);
    }
}
