//! O caminho do pedido: guarda, manda e só diz que chegou quando o Tenancy confirma.
//!
//! O Tenancy não tem como reconhecer um pedido repetido. Quem evita os dois é a máquina: antes de
//! mandar, anota os chamados que a pessoa já tinha; se a resposta se perder, procura o pedido entre
//! os novos antes de mandar outra vez.
use crate::fila::{Fila, Item, Talvez, Tentativa};
use crate::registro::{Enviado, Registro, Retorno};
use novasce_casa::chamado::{criado_de, Criado, MeuChamado};
use novasce_casa::multipart::{corpo, fronteira_nova, Parte};
use novasce_casa::nucleo::{ErroTenancy, Tenancy};
use novasce_casa::sinal_local::{ErroLocal, SinalLocal};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Pedido {
    pub texto: String,
    pub print: Option<Vec<u8>>,
    pub dados_maquina: serde_json::Value,
}

/// Por onde o pedido sai: com o acesso da pessoa ou com o da máquina.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    Pessoa,
    Maquina,
}

#[derive(Debug, PartialEq)]
pub enum ErroEnvio {
    /// Sem internet, ou o Tenancy fora do ar por um momento. Vale tentar de novo.
    SemRede(String),
    /// Respondeu, mas não dá para entender: não confirma nem recusa.
    SemConfirmacao(String),
    /// O Tenancy disse não. O pedido não entrou.
    Recusado { codigo: u16, mensagem: String },
}

pub trait Envio {
    fn via(&self) -> Via;
    fn enviar(&self, p: &Pedido) -> Result<Criado, ErroEnvio>;
    fn respostas(&self, since: Option<&str>) -> Result<Vec<MeuChamado>, ErroEnvio>;
    fn retorno(&self, ticket_id: &str, resolvido: bool) -> Result<(), ErroEnvio>;
}

/// Erro do servidor, espera ou excesso de pedidos: não é um não.
fn de_status(codigo: u16, mensagem: String) -> ErroEnvio {
    match codigo {
        0 | 408 | 425 | 429 | 500..=599 => ErroEnvio::SemRede(mensagem),
        _ => ErroEnvio::Recusado { codigo, mensagem },
    }
}

fn de_tenancy(e: ErroTenancy) -> ErroEnvio {
    match e {
        ErroTenancy::SemRede(m) => ErroEnvio::SemRede(m),
        ErroTenancy::Status { codigo, mensagem } => de_status(codigo, mensagem),
        ErroTenancy::Formato(m) => ErroEnvio::SemConfirmacao(m),
    }
}

fn de_local(e: ErroLocal) -> ErroEnvio {
    match e {
        ErroLocal::SemRede(m) | ErroLocal::SemServico(m) => ErroEnvio::SemRede(m),
        ErroLocal::Recusado { codigo, mensagem } => de_status(codigo, mensagem),
        ErroLocal::Formato(m) => ErroEnvio::SemConfirmacao(m),
    }
}

/// Só o identificador do chamado confirma que ele existe.
fn confirmado(c: Criado) -> Result<Criado, ErroEnvio> {
    if c.ticket_id.trim().is_empty() || c.ticket_id == "null" {
        return Err(ErroEnvio::SemConfirmacao(
            "a resposta veio sem o chamado".into(),
        ));
    }
    Ok(c)
}

pub struct EnvioPessoa {
    tenancy: Tenancy,
}

impl EnvioPessoa {
    pub fn novo(tenancy_api: &str, token: String) -> Self {
        EnvioPessoa {
            tenancy: Tenancy::new(tenancy_api, Some(token)),
        }
    }
}

impl Envio for EnvioPessoa {
    fn via(&self) -> Via {
        Via::Pessoa
    }

    fn enviar(&self, p: &Pedido) -> Result<Criado, ErroEnvio> {
        let info = p.dados_maquina.to_string();
        let mut partes = vec![
            Parte::Texto {
                nome: "text",
                valor: &p.texto,
            },
            Parte::Texto {
                nome: "machineInfo",
                valor: &info,
            },
        ];
        if let Some(b) = p.print.as_deref() {
            partes.push(Parte::Arquivo {
                nome: "screenshot",
                arquivo: "print.png",
                tipo: "image/png",
                dados: b,
            });
        }
        let (tipo, b) = corpo(&partes, &fronteira_nova());
        self.tenancy
            .post_bytes("/os/tickets", &tipo, &b)
            .map_err(de_tenancy)
            .and_then(|v| confirmado(criado_de(&v)))
    }

    fn respostas(&self, since: Option<&str>) -> Result<Vec<MeuChamado>, ErroEnvio> {
        let caminho = match since {
            Some(s) => format!("/os/tickets/mine?since={}", s.replace('+', "%2B")),
            None => "/os/tickets/mine".into(),
        };
        self.tenancy.get(&caminho).map_err(de_tenancy)
    }

    fn retorno(&self, ticket_id: &str, resolvido: bool) -> Result<(), ErroEnvio> {
        self.tenancy
            .post_sem_resposta(
                &format!("/os/tickets/{ticket_id}/feedback"),
                &serde_json::json!({ "resolved": resolvido }),
            )
            .map_err(de_tenancy)
    }
}

pub struct EnvioMaquina {
    sinal: SinalLocal,
}

impl EnvioMaquina {
    pub fn novo(sinal: SinalLocal) -> Self {
        EnvioMaquina { sinal }
    }
}

impl Envio for EnvioMaquina {
    fn via(&self) -> Via {
        Via::Maquina
    }

    fn enviar(&self, p: &Pedido) -> Result<Criado, ErroEnvio> {
        self.sinal
            .chamado(&p.texto, p.dados_maquina.clone(), p.print.as_deref())
            .map_err(de_local)
            .and_then(confirmado)
    }
    fn respostas(&self, since: Option<&str>) -> Result<Vec<MeuChamado>, ErroEnvio> {
        self.sinal.respostas(since).map_err(de_local)
    }
    fn retorno(&self, ticket_id: &str, resolvido: bool) -> Result<(), ErroEnvio> {
        self.sinal.retorno(ticket_id, resolvido).map_err(de_local)
    }
}

/// Os caminhos desta conta. O principal leva os pedidos novos; o da máquina continua aberto para
/// conferir e responder os que saíram por ele antes de a pessoa entrar no Tenancy.
pub struct Rota {
    principal: Box<dyn Envio>,
    maquina: Option<Box<dyn Envio>>,
}

impl Rota {
    pub fn nova(principal: Box<dyn Envio>, maquina: Option<Box<dyn Envio>>) -> Rota {
        Rota { principal, maquina }
    }

    pub fn principal(&self) -> &dyn Envio {
        self.principal.as_ref()
    }

    pub fn por(&self, via: Via) -> Option<&dyn Envio> {
        if self.principal.via() == via {
            return Some(self.principal.as_ref());
        }
        self.maquina.as_deref().filter(|e| e.via() == via)
    }
}

/// A conta Sede sempre pede pela máquina. A pessoa pede com o próprio token; sem ele, pela máquina.
pub fn rota_para(
    conta: &str,
    conta_sede: &str,
    token_pessoa: Option<String>,
    tenancy_api: &str,
) -> Rota {
    let maquina = || Box::new(EnvioMaquina::novo(SinalLocal::padrao())) as Box<dyn Envio>;
    match token_pessoa {
        Some(t) if conta != conta_sede => {
            Rota::nova(Box::new(EnvioPessoa::novo(tenancy_api, t)), Some(maquina()))
        }
        _ => Rota::nova(maquina(), None),
    }
}

/// O servidor pode ainda estar gravando um pedido que ficou sem resposta (o limite é de 40 s).
const CARENCIA_S: u64 = 60;
/// Quanto a Ajuda espera a barra terminar de esvaziar a fila.
const ESPERA_DA_TRAVA: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, PartialEq)]
pub enum Resultado {
    Enviado(Enviado),
    Guardado { id_local: String },
    Recusado { mensagem: String },
}

enum Passo {
    Chegou(Enviado),
    SemRede,
    /// Fica na fila: ainda na carência, ou esperando a pessoa dizer se já chegou.
    Espera,
    Recusado(String),
}

/// Letras e números, em minúsculas: o título do chamado pode vir cortado ou com outra pontuação.
fn so_letras(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn mesmo_pedido(titulo: &str, texto: &str) -> bool {
    let (t, x) = (so_letras(titulo), so_letras(texto));
    if t.is_empty() || x.is_empty() {
        return false;
    }
    let comprido = |s: &str| s.chars().count() >= 12;
    t == x || (comprido(&t) && x.contains(&t)) || (comprido(&x) && t.contains(&x))
}

pub struct Correio<'a> {
    pub rota: &'a Rota,
    pub fila: &'a Fila,
    pub registro: &'a Registro,
    /// Segundos desde 1970, lidos na hora de cada saída: a fila pode levar minutos.
    pub agora: &'a dyn Fn() -> u64,
}

impl Correio<'_> {
    /// Guarda primeiro, manda depois: fechar o aplicativo no meio não perde o pedido.
    pub fn enviar_ou_guardar(&self, p: &Pedido) -> Resultado {
        let Ok(id) = self.fila.guardar(p) else {
            return self.enviar_sem_guardar(p);
        };
        let Some(_trava) = self.fila.travar(ESPERA_DA_TRAVA) else {
            return Resultado::Guardado { id_local: id };
        };
        match self.levar_um(&id) {
            // Aqui a pessoa ainda está com o texto na tela: o recusado não precisa ficar guardado.
            Resultado::Recusado { mensagem } => {
                self.fila.remover(&id);
                Resultado::Recusado { mensagem }
            }
            r => r,
        }
    }

    /// Disco cheio é um bom motivo para pedir ajuda: sem onde guardar, manda direto.
    fn enviar_sem_guardar(&self, p: &Pedido) -> Resultado {
        let envio = self.rota.principal();
        match envio.enviar(p) {
            Ok(c) => {
                Resultado::Enviado(self.anotar("", &p.texto, c.ticket_id, c.numero, envio.via()))
            }
            Err(ErroEnvio::Recusado { mensagem, .. }) => Resultado::Recusado { mensagem },
            Err(_) => Resultado::Recusado {
                mensagem: "Não deu para guardar nem para confirmar. Veja em Meus pedidos se ele chegou antes de mandar de novo.".into(),
            },
        }
    }

    /// Tenta agora um pedido guardado. Quem chama já não tem a trava.
    pub fn tentar(&self, id: &str) -> Resultado {
        match self.fila.travar(ESPERA_DA_TRAVA) {
            Some(_trava) => self.levar_um(id),
            None => Resultado::Guardado {
                id_local: id.into(),
            },
        }
    }

    fn levar_um(&self, id: &str) -> Resultado {
        if let Some(e) = self.registro.por_local(id) {
            self.fila.remover(id);
            return Resultado::Enviado(e);
        }
        let Some(item) = self.fila.item(id) else {
            return Resultado::Recusado {
                mensagem: "Este pedido não está mais guardado.".into(),
            };
        };
        match self.levar(item) {
            Passo::Chegou(e) => Resultado::Enviado(e),
            Passo::Recusado(mensagem) => Resultado::Recusado { mensagem },
            Passo::SemRede | Passo::Espera => Resultado::Guardado {
                id_local: id.into(),
            },
        }
    }

    /// Manda o que estava guardado, na ordem. Para no primeiro sem rede. Se a fila estiver com a
    /// Ajuda, deixa para a próxima volta.
    pub fn esvaziar_fila(&self) -> Vec<Enviado> {
        let Some(_trava) = self.fila.travar(Duration::ZERO) else {
            return vec![];
        };
        self.fila.limpar_restos();
        let mut chegaram = Vec::new();
        for item in self.fila.itens() {
            match self.levar(item) {
                Passo::Chegou(e) => chegaram.push(e),
                Passo::SemRede => break,
                Passo::Espera | Passo::Recusado(_) => {}
            }
        }
        chegaram
    }

    /// Um passo do pedido, sempre com a trava na mão.
    fn levar(&self, mut item: Item) -> Passo {
        if let Some(e) = self.registro.por_local(&item.id) {
            self.fila.remover(&item.id);
            return Passo::Chegou(e);
        }
        if item.conferir.is_some() || item.recusa.is_some() {
            return Passo::Espera;
        }
        if let Some(t) = item.tentativa.clone() {
            if let Some(p) = self.procurar(&mut item, &t) {
                return p;
            }
        }
        let envio = self.rota.principal();
        let conhecidos = match envio.respostas(None) {
            Ok(l) => Some(l.into_iter().map(|c| c.id).collect()),
            Err(ErroEnvio::SemRede(_)) => return Passo::SemRede,
            // A lista não veio, mas o Tenancy está de pé: o pedido sai assim mesmo.
            Err(_) => None,
        };
        item.tentativa = Some(Tentativa {
            via: envio.via(),
            em: (self.agora)(),
            conhecidos,
        });
        if self.fila.gravar(&item).is_err() {
            return Passo::Espera;
        }
        match envio.enviar(&item.pedido) {
            Ok(c) => Passo::Chegou(self.chegou(&item, c.ticket_id, c.numero, envio.via())),
            // A lista acabou de vir: o problema pode ser só deste pedido, e os outros seguem.
            Err(ErroEnvio::SemRede(_) | ErroEnvio::SemConfirmacao(_)) => Passo::Espera,
            Err(ErroEnvio::Recusado { mensagem, .. }) => {
                self.fila.descartar(&item, &mensagem);
                Passo::Recusado(mensagem)
            }
        }
    }

    /// O pedido já saiu uma vez e a resposta se perdeu. `None`: com certeza não chegou, pode mandar.
    fn procurar(&self, item: &mut Item, t: &Tentativa) -> Option<Passo> {
        // Saiu com o acesso da pessoa, que não está mais aqui: espera ela entrar de novo.
        let Some(envio) = self.rota.por(t.via) else {
            return Some(Passo::Espera);
        };
        let na_carencia = (self.agora)()
            .checked_sub(t.em)
            .is_some_and(|s| s < CARENCIA_S);
        let lista = match envio.respostas(None) {
            Ok(l) => l,
            Err(ErroEnvio::SemRede(_)) => return Some(Passo::SemRede),
            Err(_) if na_carencia => return Some(Passo::Espera),
            Err(_) => return Some(self.perguntar(item, vec![])),
        };
        let anotados = self.registro.ler();
        let novos: Vec<MeuChamado> = lista
            .into_iter()
            .filter(|c| !t.conhecidos.as_ref().is_some_and(|k| k.contains(&c.id)))
            .filter(|c| !anotados.iter().any(|e| e.ticket_id == c.id))
            .collect();
        // Sem a lista de antes, um chamado antigo com o mesmo texto enganaria: quem diz é a pessoa.
        if t.conhecidos.is_some() {
            if let Some(c) = novos
                .iter()
                .find(|c| mesmo_pedido(&c.title, &item.pedido.texto))
            {
                return Some(Passo::Chegou(self.chegou(
                    item,
                    c.id.clone(),
                    c.numero(),
                    t.via,
                )));
            }
        }
        if na_carencia {
            return Some(Passo::Espera);
        }
        if novos.is_empty() {
            return None;
        }
        let mut novos = novos;
        novos.sort_by_key(|c| {
            std::cmp::Reverse(c.numero().and_then(|n| n[1..].parse::<u64>().ok()))
        });
        let talvez = novos
            .iter()
            .take(3)
            .map(|c| Talvez {
                ticket_id: c.id.clone(),
                numero: c.numero(),
                titulo: c.title.clone(),
            })
            .collect();
        Some(self.perguntar(item, talvez))
    }

    fn perguntar(&self, item: &mut Item, talvez: Vec<Talvez>) -> Passo {
        item.conferir = Some(talvez);
        let _ = self.fila.gravar(item);
        Passo::Espera
    }

    /// Anota o recibo e só depois tira da fila, com o retrato junto.
    fn chegou(&self, i: &Item, ticket_id: String, numero: Option<String>, via: Via) -> Enviado {
        let e = self.anotar(&i.id, &i.pedido.texto, ticket_id, numero, via);
        self.fila.remover(&i.id);
        e
    }

    fn anotar(
        &self,
        id_local: &str,
        texto: &str,
        ticket_id: String,
        numero: Option<String>,
        via: Via,
    ) -> Enviado {
        let e = Enviado {
            id_local: id_local.into(),
            ticket_id,
            numero,
            texto: texto.into(),
            via,
            retorno: None,
        };
        let _ = self.registro.anotar(&e);
        e
    }

    /// "É este": a pessoa achou o pedido entre os chamados novos.
    pub fn e_este(&self, id: &str, ticket_id: &str) -> Result<(), String> {
        const SUMIU: &str = "Este pedido não está mais guardado.";
        let _trava = self
            .fila
            .travar(ESPERA_DA_TRAVA)
            .ok_or("Tente de novo daqui a pouco.")?;
        let item = self.fila.item(id).ok_or(SUMIU)?;
        let talvez = item.conferir.clone().unwrap_or_default();
        let c = talvez
            .iter()
            .find(|c| c.ticket_id == ticket_id)
            .ok_or(SUMIU)?;
        let via = item
            .tentativa
            .as_ref()
            .map_or(self.rota.principal().via(), |t| t.via);
        self.chegou(&item, c.ticket_id.clone(), c.numero.clone(), via);
        Ok(())
    }

    /// A pessoa disse que não chegou, ou quer tentar de novo o que foi recusado.
    pub fn mandar_de_novo(&self, id: &str) -> Resultado {
        let Some(_trava) = self.fila.travar(ESPERA_DA_TRAVA) else {
            return Resultado::Guardado {
                id_local: id.into(),
            };
        };
        if self.registro.por_local(id).is_none() && self.fila.devolver(id).is_err() {
            return Resultado::Recusado {
                mensagem: "Este pedido não está mais guardado.".into(),
            };
        }
        self.levar_um(id)
    }

    /// A pessoa desistiu do pedido. `false`: a fila está ocupada, ele continua lá.
    pub fn apagar(&self, id: &str) -> bool {
        let trava = self.fila.travar(ESPERA_DA_TRAVA);
        if trava.is_some() {
            self.fila.remover(id);
        }
        trava.is_some()
    }

    /// "Resolveu" ou "Ainda não". Só muda aqui depois que o Tenancy confirmar.
    pub fn responder(
        &self,
        ticket_id: &str,
        resolvido: bool,
        ate: Option<String>,
    ) -> Result<(), ErroEnvio> {
        let via = self
            .registro
            .ler()
            .iter()
            .find(|e| e.ticket_id == ticket_id)
            .map_or(self.rota.principal().via(), |e| e.via);
        let envio = self.rota.por(via).ok_or_else(|| {
            ErroEnvio::SemRede("este pedido saiu com outro acesso ao Tenancy".into())
        })?;
        envio.retorno(ticket_id, resolvido)?;
        let _ = self
            .registro
            .anotar_retorno(ticket_id, via, Retorno { resolvido, ate });
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use mockito::Matcher;
    use std::io::{Read, Write};

    fn pedido() -> Pedido {
        Pedido {
            texto: "A impressora não aparece.".into(),
            print: Some(b"PNG".to_vec()),
            dados_maquina: serde_json::json!({"versao":"1.0.3"}),
        }
    }

    #[test]
    fn pessoa_envia_multipart_com_print() {
        let mut s = mockito::Server::new();
        let m = s
            .mock("POST", "/os/tickets")
            .match_header("authorization", "Bearer nvos_u_x")
            .match_header(
                "content-type",
                Matcher::Regex("multipart/form-data; boundary=".into()),
            )
            .match_body(Matcher::AllOf(vec![
                Matcher::Regex("name=\"screenshot\"; filename=\"print.png\"".into()),
                Matcher::Regex("\"versao\":\"1.0.3\"".into()),
            ]))
            .with_status(201)
            .with_body(r#"{"ticketId":"t-9","number":128}"#)
            .create();
        let e = EnvioPessoa::novo(&s.url(), "nvos_u_x".into());
        assert_eq!(
            e.enviar(&pedido()).unwrap(),
            Criado {
                ticket_id: "t-9".into(),
                numero: Some("#128".into())
            }
        );
        m.assert();
    }

    #[test]
    fn so_o_identificador_do_chamado_confirma() {
        for corpo in [
            "",
            "{}",
            r#"{"ticketId":""}"#,
            r#"{"ticketId":null}"#,
            "<html>",
        ] {
            let mut s = mockito::Server::new();
            s.mock("POST", "/os/tickets")
                .with_status(200)
                .with_body(corpo)
                .create();
            assert!(
                matches!(
                    EnvioPessoa::novo(&s.url(), "t".into()).enviar(&pedido()),
                    Err(ErroEnvio::SemConfirmacao(_))
                ),
                "{corpo}"
            );
        }
    }

    #[test]
    fn servidor_fora_do_ar_nao_e_recusa() {
        for (codigo, recusa) in [
            (400, true),
            (401, true),
            (413, true),
            (429, false),
            (502, false),
            (503, false),
        ] {
            let mut s = mockito::Server::new();
            s.mock("POST", "/os/tickets").with_status(codigo).create();
            let r = EnvioPessoa::novo(&s.url(), "t".into()).enviar(&pedido());
            assert_eq!(
                matches!(r, Err(ErroEnvio::Recusado { .. })),
                recusa,
                "{codigo}"
            );
            assert_eq!(matches!(r, Err(ErroEnvio::SemRede(_))), !recusa, "{codigo}");
        }
    }

    /// A conexão de verdade cai depois que o servidor leu o pedido inteiro.
    #[test]
    fn conexao_que_cai_sem_resposta_e_sem_rede_e_nao_repete_sozinha() {
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", ouvinte.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut s, _) = ouvinte.accept().unwrap();
            let mut lido = Vec::new();
            let mut b = [0u8; 4096];
            while !lido.ends_with(b"--\r\n") {
                let n = s.read(&mut b).unwrap();
                lido.extend_from_slice(&b[..n]);
            }
            let _ = s.write_all(b"HTTP/1.1 201 Cre");
            drop(s);
            ouvinte.set_nonblocking(true).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            ouvinte.accept().is_ok()
        });
        let r = EnvioPessoa::novo(&url, "t".into()).enviar(&pedido());
        assert!(matches!(r, Err(ErroEnvio::SemRede(_))), "{r:?}");
        assert!(!t.join().unwrap(), "o cliente mandou outra vez sozinho");
    }

    #[test]
    fn titulo_cortado_ou_com_outra_pontuacao_e_o_mesmo_pedido() {
        let x = "A impressora da sala não imprime nada. Já desliguei.";
        assert!(mesmo_pedido("A impressora da sala não imprime…", x));
        assert!(mesmo_pedido(
            "Ajuda: a impressora da sala não imprime nada, já desliguei",
            x
        ));
        assert!(mesmo_pedido("Travou.", "travou"));
        assert!(!mesmo_pedido("Impressora", x));
        assert!(!mesmo_pedido("A internet da sala caiu", x));
        assert!(!mesmo_pedido("", x));
    }
}
