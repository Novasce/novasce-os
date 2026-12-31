//! Meus pedidos: junta o que espera nesta máquina, o recibo do que já chegou e as respostas.
use crate::fila::{Item, Talvez};
use crate::pedido::{Correio, Envio, Via};
use crate::registro::Enviado;
use novasce_casa::chamado::MeuChamado;
use novasce_casa::nucleo::TipoResposta;
use serde::Serialize;

/// Os estados do chamado na API: BACKLOG, FAZENDO, REVIEW e FEITO.
const FEITO: &str = "FEITO";
/// Sem data, a API só devolve o que mudou em 30 dias, e o pedido respondido antes disso voltaria a
/// "Chegou". Esta é anterior ao primeiro chamado do Novasce OS.
const DESDE_O_COMECO: &str = "2026-01-01T00:00:00Z";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Estado {
    Chegou,
    EsperaRede,
    Respondido,
    Resolvido,
    Reaberto,
    /// Saiu, a resposta se perdeu e só a pessoa sabe se já chegou.
    Conferir,
    Recusado,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resposta {
    pub texto: String,
    /// Solução dada antes de a pessoa dizer "Ainda não".
    pub ja_tentada: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meu {
    /// Na fila é o identificador local; depois que chegou, o do chamado.
    pub id: String,
    pub numero: Option<String>,
    pub texto: String,
    pub estado: Estado,
    pub respostas: Vec<Resposta>,
    /// Mostra "Isso resolveu?".
    pub perguntar: bool,
    /// A Novasce fez uma pergunta: a resposta é escrita no Tenancy.
    pub pergunta_aberta: bool,
    /// O `createdAt` da última resposta mostrada. Volta junto com "Resolveu" e "Ainda não".
    pub ate: Option<String>,
    pub talvez: Vec<Talvez>,
    pub motivo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meus {
    pub pedidos: Vec<Meu>,
    /// `false`: sem internet, a lista é a última que chegou.
    pub em_dia: bool,
}

fn da_fila(i: &Item) -> Meu {
    let estado = match (&i.recusa, &i.conferir) {
        (Some(_), _) => Estado::Recusado,
        (_, Some(_)) => Estado::Conferir,
        _ => Estado::EsperaRede,
    };
    Meu {
        id: i.id.clone(),
        numero: None,
        texto: i.pedido.texto.clone(),
        estado,
        respostas: vec![],
        perguntar: false,
        pergunta_aberta: false,
        ate: None,
        talvez: i.conferir.clone().unwrap_or_default(),
        motivo: i.recusa.clone().filter(|m| !m.is_empty()),
    }
}

fn que_chegou(ticket_id: &str, c: Option<&MeuChamado>, e: Option<&Enviado>) -> Meu {
    let mut replies: Vec<_> = c.map(|c| c.replies.iter().collect()).unwrap_or_default();
    replies.sort_by(|a: &&_, b: &&_| a.created_at.cmp(&b.created_at));
    let retorno = e.and_then(|e| e.retorno.as_ref());
    let vista =
        |quando: &str| retorno.is_some_and(|r| r.ate.as_deref().is_some_and(|ate| quando <= ate));
    let fechado_la = c.is_some_and(|c| c.status == FEITO);
    // Andamento não pede nada: quem manda no estado é a última solução ou pergunta.
    let ultima = replies
        .iter()
        .rev()
        .find(|r| r.tipo != TipoResposta::Andamento);
    let nova = ultima.filter(|r| !vista(&r.created_at));
    let estado = match (nova, retorno) {
        _ if fechado_la => Estado::Resolvido,
        (Some(_), _) => Estado::Respondido,
        (None, Some(r)) if r.resolvido => Estado::Resolvido,
        (None, Some(_)) => Estado::Reaberto,
        (None, None) => Estado::Chegou,
    };
    let respondido = estado == Estado::Respondido;
    let texto = e
        .map(|e| e.texto.clone())
        .filter(|t| !t.is_empty())
        .or_else(|| c.map(|c| c.title.clone()))
        .unwrap_or_default();
    Meu {
        id: ticket_id.into(),
        numero: c
            .and_then(MeuChamado::numero)
            .or_else(|| e.and_then(|e| e.numero.clone())),
        texto,
        estado,
        respostas: replies
            .iter()
            .map(|r| Resposta {
                texto: r.body.clone(),
                ja_tentada: r.tipo == TipoResposta::Solucao
                    && vista(&r.created_at)
                    && retorno.is_some_and(|x| !x.resolvido),
            })
            .collect(),
        perguntar: respondido && nova.is_some_and(|r| r.tipo == TipoResposta::Solucao),
        pergunta_aberta: respondido && nova.is_some_and(|r| r.tipo == TipoResposta::Pergunta),
        ate: replies.last().map(|r| r.created_at.clone()),
        talvez: vec![],
        motivo: None,
    }
}

/// O que ainda não chegou vem primeiro; depois, do chamado mais novo para o mais velho.
pub fn juntar(
    fila: &[Item],
    enviados: &[Enviado],
    da_pessoa: &[MeuChamado],
    da_maquina: &[MeuChamado],
    principal: Via,
) -> Vec<Meu> {
    // Com a trava solta, um pedido pode estar nos dois lugares por um instante.
    let mut saida: Vec<Meu> = fila
        .iter()
        .filter(|i| !enviados.iter().any(|e| e.id_local == i.id))
        .map(da_fila)
        .collect();
    let mut chegaram: Vec<Meu> = enviados
        .iter()
        .map(|e| {
            let lista = match e.via {
                Via::Pessoa => da_pessoa,
                Via::Maquina => da_maquina,
            };
            let c = lista.iter().find(|c| c.id == e.ticket_id);
            que_chegou(&e.ticket_id, c, Some(e))
        })
        .collect();
    // A máquina é de todos: dos chamados dela, só aparecem os que saíram desta conta.
    chegaram.extend(
        da_pessoa
            .iter()
            .filter(|_| principal == Via::Pessoa)
            .filter(|c| !enviados.iter().any(|e| e.ticket_id == c.id))
            .map(|c| que_chegou(&c.id, Some(c), None)),
    );
    let numero = |m: &Meu| {
        m.numero
            .as_deref()
            .and_then(|n| n.trim_start_matches('#').parse::<u64>().ok())
    };
    chegaram.sort_by_key(|m| std::cmp::Reverse(numero(m)));
    saida.append(&mut chegaram);
    saida
}

impl Correio<'_> {
    fn atualizar(&self, envio: &dyn Envio) -> bool {
        match envio.respostas(Some(DESDE_O_COMECO)) {
            Ok(l) => {
                self.registro.guardar_respostas(envio.via(), &l);
                true
            }
            Err(_) => false,
        }
    }

    /// `buscar: false` lê só o que está na máquina, para a lista aparecer na hora.
    pub fn meus(&self, buscar: bool) -> Meus {
        let mut em_dia = buscar && self.atualizar(self.rota.principal());
        let enviados = self.registro.ler();
        let principal = self.rota.principal().via();
        if buscar && principal != Via::Maquina && enviados.iter().any(|e| e.via == Via::Maquina) {
            em_dia &= self
                .rota
                .por(Via::Maquina)
                .is_some_and(|e| self.atualizar(e));
        }
        let mut fila = self.fila.itens();
        fila.extend(self.fila.itens_recusados());
        Meus {
            pedidos: juntar(
                &fila,
                &enviados,
                &self.registro.respostas_guardadas(Via::Pessoa),
                &self.registro.respostas_guardadas(Via::Maquina),
                principal,
            ),
            em_dia,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::registro::Retorno;

    const UM: &str = "2026-12-30T10:00:00Z";
    const DOIS: &str = "2026-12-30T11:00:00Z";
    const TRES: &str = "2026-12-30T12:00:00Z";

    fn chamado(status: &str, respostas: &[(&str, &str)]) -> MeuChamado {
        let r: Vec<_> = respostas
            .iter()
            .enumerate()
            .map(|(i, (tipo, quando))| {
                serde_json::json!({"id": format!("r{i}"), "type": tipo, "body": format!("Resposta {i}"), "createdAt": quando})
            })
            .collect();
        serde_json::from_value(serde_json::json!({"id": "t1", "number": 128, "title": "Impressora", "status": status, "replies": r})).unwrap()
    }

    fn recibo(retorno: Option<Retorno>) -> Enviado {
        Enviado {
            id_local: "a1".into(),
            ticket_id: "t1".into(),
            numero: Some("#128".into()),
            texto: "A impressora parou.".into(),
            via: Via::Pessoa,
            retorno,
        }
    }

    fn ver(c: MeuChamado, r: Option<Retorno>) -> Meu {
        juntar(&[], &[recibo(r)], &[c], &[], Via::Pessoa).remove(0)
    }

    fn disse(resolvido: bool, ate: &str) -> Option<Retorno> {
        Some(Retorno {
            resolvido,
            ate: Some(ate.into()),
        })
    }

    #[test]
    fn os_estados_do_pedido_que_chegou() {
        let c = |r: &[(&str, &str)]| chamado("REVIEW", r);
        assert_eq!(ver(c(&[]), None).estado, Estado::Chegou);
        // Andamento aparece, mas não pede nada.
        let m = ver(c(&[("ANDAMENTO", UM)]), None);
        assert_eq!(
            (m.estado, m.perguntar, m.respostas.len()),
            (Estado::Chegou, false, 1)
        );
        let m = ver(c(&[("ANDAMENTO", UM), ("SOLUCAO", DOIS)]), None);
        assert_eq!((m.estado, m.perguntar), (Estado::Respondido, true));
        assert_eq!(m.ate.as_deref(), Some(DOIS));
        let m = ver(c(&[("PERGUNTA", UM)]), None);
        assert_eq!(
            (m.estado, m.perguntar, m.pergunta_aberta),
            (Estado::Respondido, false, true)
        );
        assert_eq!(
            ver(c(&[("SOLUCAO", UM)]), disse(true, UM)).estado,
            Estado::Resolvido
        );
        assert_eq!(
            ver(chamado("FEITO", &[("SOLUCAO", UM)]), None).estado,
            Estado::Resolvido
        );
        // Fechado pela casa: a tela não pergunta mais "Isso resolveu?".
        assert!(!ver(chamado("FEITO", &[("SOLUCAO", UM)]), None).perguntar);
        for aberto in ["BACKLOG", "FAZENDO", "REVIEW"] {
            let m = ver(chamado(aberto, &[("SOLUCAO", UM)]), None);
            assert_eq!((m.estado, m.perguntar), (Estado::Respondido, true));
        }
    }

    #[test]
    fn ainda_nao_reabre_com_o_que_ja_foi_tentado_e_solucao_nova_pergunta_de_novo() {
        let m = ver(chamado("BACKLOG", &[("SOLUCAO", UM)]), disse(false, UM));
        assert_eq!((m.estado, m.perguntar), (Estado::Reaberto, false));
        assert!(m.respostas[0].ja_tentada);
        // Andamento depois de reabrir não muda o estado.
        let m = ver(
            chamado("BACKLOG", &[("SOLUCAO", UM), ("ANDAMENTO", DOIS)]),
            disse(false, UM),
        );
        assert_eq!(m.estado, Estado::Reaberto);
        let m = ver(
            chamado("REVIEW", &[("SOLUCAO", UM), ("SOLUCAO", TRES)]),
            disse(false, UM),
        );
        assert_eq!((m.estado, m.perguntar), (Estado::Respondido, true));
        assert_eq!(
            m.respostas.iter().map(|r| r.ja_tentada).collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[test]
    fn da_maquina_so_aparece_o_que_saiu_desta_conta() {
        let mut outro = chamado("REVIEW", &[]);
        outro.id = "t2".into();
        let r = Enviado {
            via: Via::Maquina,
            ..recibo(None)
        };
        let lista = [chamado("REVIEW", &[("SOLUCAO", UM)]), outro];
        let m = juntar(&[], &[r], &[], &lista, Via::Maquina);
        assert_eq!(m.len(), 1);
        assert_eq!(
            (m[0].id.as_str(), m[0].texto.as_str()),
            ("t1", "A impressora parou.")
        );
        // Da pessoa, aparecem também os que ela abriu em outro lugar.
        assert_eq!(juntar(&[], &[], &lista, &[], Via::Pessoa).len(), 2);
    }
}
