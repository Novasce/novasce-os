//! A versão de agora, a que está pronta e a de antes, pela mesma leitura do aviso da barra.
use crate::falha::{Falha, Sistema, Tipo};
use crate::versao::Volta;
use novasce_casa::sistema::{args_reiniciar, dias_desde, versao_pronta, StatusOstree};
use novasce_casa::versoes::{procurar, NotaDeVersao, NotasVersao, TipoDeNota, CUSTO_PADRAO};
use serde::Serialize;

/// A busca é semanal. Passado o dobro disso sem novidade, a tela avisa que pode ter parado.
const DIAS_ATE_ESTRANHAR: i64 = 15;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pronta {
    pub versao: String,
    pub importante: bool,
    pub muda: String,
    pub custo: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoAtualizacao {
    pub atual: Option<String>,
    pub dias: Option<i64>,
    pub antiga: bool,
    pub pronta: Option<Pronta>,
    pub volta: Volta,
}

fn pronta(versao: String, nota: Option<&NotaDeVersao>) -> Pronta {
    Pronta {
        importante: nota.is_some_and(|n| n.tipo == TipoDeNota::Importante),
        muda: nota.map_or("Correções e melhorias.", |n| &n.linha).into(),
        custo: nota.map_or(CUSTO_PADRAO, |n| &n.custo).into(),
        versao,
    }
}

/// `notas` só é chamada quando há versão pronta: sem ela, a tela não espera a internet.
pub fn montar(
    s: &StatusOstree,
    volta: Volta,
    agora: i64,
    notas: impl FnOnce() -> NotasVersao,
) -> EstadoAtualizacao {
    let espera = versao_pronta(s);
    let dias = s
        .atual
        .as_ref()
        .filter(|a| a.timestamp > 0)
        .map(|a| dias_desde(a.timestamp, agora));
    EstadoAtualizacao {
        atual: s.atual.as_ref().and_then(|a| a.versao.clone()),
        dias,
        // Segurada, a busca está parada de propósito: a tela diz isso, e não que ela quebrou.
        antiga: volta.segurada.is_none()
            && espera.is_none()
            && dias.is_some_and(|d| d >= DIAS_ATE_ESTRANHAR),
        pronta: espera.map(|v| {
            let n = notas();
            let nota = procurar(&n, &v);
            pronta(v.clone(), nota)
        }),
        volta,
    }
}

/// O mesmo pedido do aviso da barra: o KDE fecha a sessão com calma e reinicia. `impede` é o que
/// alguém perderia agora (agentes numa rodada, outra conta aberta): com ele, nada é pedido.
pub fn reiniciar(s: &dyn Sistema, impede: Option<String>) -> Result<(), Falha> {
    if let Some(motivo) = impede {
        return Err(Falha::nova(Tipo::NaoDeu, motivo));
    }
    s.rodar(&args_reiniciar()).map(|_| ()).map_err(|_| {
        Falha::nova(
            Tipo::NaoDeu,
            "O computador não aceitou reiniciar agora. Nada mudou: tente pelo menu do sistema.",
        )
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::falha::falso::Falso;
    use novasce_casa::sistema::ler_status_ostree;
    use novasce_casa::versoes::ler_notas;

    const DIA: i64 = 86_400;

    fn volta(segurada: Option<i64>) -> Volta {
        Volta {
            situacao: crate::versao::Situacao::Nenhuma,
            outra: None,
            pedida: false,
            segurada,
            lembrar: false,
            prazo: false,
            contas: None,
            administra: false,
            avisos: vec![],
        }
    }

    fn status(json: &str) -> StatusOstree {
        ler_status_ostree(json).unwrap()
    }

    #[test]
    fn mostra_a_pronta_com_a_nota() {
        let s = status(
            r#"{"deployments":[{"staged":true,"version":"2026.10.30.1","timestamp":9},{"booted":true,"version":"2026.10.23.1","timestamp":86400},{"version":"2026.10.16.1","timestamp":2}]}"#,
        );
        let notas = || {
            ler_notas(r#"[{"versao":"2026.10.30.1","tipo":"importante","linha":"Acha a impressora sozinho.","custo":"Reiniciar leva 2 minutos."}]"#).unwrap()
        };
        let e = montar(&s, volta(None), DIA * 40, notas);
        assert_eq!(e.atual.as_deref(), Some("2026.10.23.1"));
        let p = e.pronta.unwrap();
        assert!(p.importante);
        assert_eq!(p.muda, "Acha a impressora sozinho.");
        // Com uma pronta, a de agora não está parada no tempo.
        assert!(!e.antiga);
    }

    #[test]
    fn sem_pronta_nao_procura_nota_e_estranha_versao_velha() {
        let s = status(
            r#"{"deployments":[{"booted":true,"version":"2026.10.23.1","timestamp":86400}]}"#,
        );
        let nunca = || -> NotasVersao { panic!("não precisa da internet") };
        assert!(!montar(&s, volta(None), DIA * 8, nunca).antiga);
        let e = montar(&s, volta(None), DIA * 16, nunca);
        assert!(e.antiga && e.pronta.is_none());
        assert_eq!(e.dias, Some(15));
        // Segurada de propósito não é busca quebrada.
        assert!(!montar(&s, volta(Some(15)), DIA * 16, nunca).antiga);
    }

    #[test]
    fn versao_sem_nota_diz_correcoes_e_melhorias() {
        let p = pronta("1".into(), None);
        assert_eq!(p.muda, "Correções e melhorias.");
        assert_eq!(p.custo, CUSTO_PADRAO);
    }

    #[test]
    fn reiniciar_que_o_sistema_recusa_diz_que_nada_mudou() {
        let s = Falso::novo(|_| Err("não".into()));
        assert!(reiniciar(&s, None)
            .unwrap_err()
            .mensagem
            .contains("Nada mudou"));
        assert!(s.pedidos.borrow()[0].ends_with("logoutAndReboot"));
    }

    #[test]
    fn com_alguem_no_meio_do_trabalho_nao_reinicia_e_diz_por_que() {
        let s = Falso::novo(|_| Ok(String::new()));
        let f = reiniciar(&s, Some("A conta de luan está aberta por trás.".into())).unwrap_err();
        assert_eq!(f.mensagem, "A conta de luan está aberta por trás.");
        assert!(s.pedidos.borrow().is_empty());
        reiniciar(&s, None).unwrap();
        assert_eq!(s.pedidos.borrow().len(), 1);
    }
}
