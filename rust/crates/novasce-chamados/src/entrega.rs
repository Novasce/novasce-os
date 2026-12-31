//! O contrato do envio: um pedido só, nunca dois e nunca zero. Um Tenancy de mentira guarda o que
//! chegou, e cada teste derruba a rede ou o aplicativo num ponto diferente.
use crate::fila::Fila;
use crate::pedido::{Correio, Envio, ErroEnvio, Pedido, Resultado, Rota, Via};
use crate::registro::Registro;
use novasce_casa::chamado::{Criado, MeuChamado};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
enum Rede {
    Boa,
    Fora,
    /// A lista vem, e a rede cai antes de o pedido sair.
    CaiAntesDoPedido,
    /// O pedido entra no Tenancy, e a resposta se perde.
    PerdeAResposta,
    /// O aplicativo fecha antes de o pedido sair.
    FechaAntes,
    /// O aplicativo fecha depois que o pedido entrou.
    FechaDepois,
    RespondeEstranho,
    Recusa,
    SemListaEPerde,
}

struct Tenancy {
    rede: Mutex<Rede>,
    chamados: Mutex<Vec<MeuChamado>>,
    prints: Mutex<Vec<bool>>,
    retornos: Mutex<Vec<(String, bool)>>,
    titulo: Mutex<Option<&'static str>>,
    /// Chamados sem nada novo há mais de 30 dias: sem `since`, a API não os devolve.
    parados: Mutex<Vec<String>>,
}

impl Tenancy {
    fn entra(&self, titulo: &str) -> String {
        let mut l = self.chamados.lock().unwrap();
        let n = l.len() + 1;
        l.push(serde_json::from_value(serde_json::json!({"id": format!("t{n}"), "number": n, "title": titulo, "status": "BACKLOG", "replies": []})).unwrap());
        format!("t{n}")
    }
    fn quantos(&self) -> usize {
        self.chamados.lock().unwrap().len()
    }
}

struct Falso(Arc<Tenancy>, Via);

impl Envio for Falso {
    fn via(&self) -> Via {
        self.1
    }
    fn enviar(&self, p: &Pedido) -> Result<Criado, ErroEnvio> {
        let rede = *self.0.rede.lock().unwrap();
        let sem = || Err(ErroEnvio::SemRede("caiu".into()));
        if p.texto.starts_with("Quebra") {
            return sem();
        }
        match rede {
            Rede::Fora | Rede::CaiAntesDoPedido => return sem(),
            Rede::FechaAntes => panic!("fechou"),
            Rede::Recusa => {
                return Err(ErroEnvio::Recusado {
                    codigo: 400,
                    mensagem: "Falta o texto.".into(),
                })
            }
            _ => {}
        }
        // Devagar o bastante para dois processos se cruzarem.
        std::thread::sleep(std::time::Duration::from_millis(30));
        let titulo = self
            .0
            .titulo
            .lock()
            .unwrap()
            .unwrap_or(&p.texto)
            .to_string();
        let id = self.0.entra(&titulo);
        self.0.prints.lock().unwrap().push(p.print.is_some());
        match rede {
            Rede::PerdeAResposta | Rede::SemListaEPerde => sem(),
            Rede::FechaDepois => panic!("fechou"),
            Rede::RespondeEstranho => Err(ErroEnvio::SemConfirmacao("?".into())),
            _ => Ok(Criado {
                numero: Some(format!("#{}", &id[1..])),
                ticket_id: id,
            }),
        }
    }
    fn respostas(&self, since: Option<&str>) -> Result<Vec<MeuChamado>, ErroEnvio> {
        match *self.0.rede.lock().unwrap() {
            Rede::Fora => Err(ErroEnvio::SemRede("sem rede".into())),
            Rede::SemListaEPerde => Err(ErroEnvio::SemConfirmacao("lista ilegível".into())),
            _ => {
                let mut l = self.0.chamados.lock().unwrap().clone();
                // Os parados mudaram pela última vez em 01/11/2026.
                if since.is_none_or(|s| s > "2026-11-01T00:00:00Z") {
                    let parados = self.0.parados.lock().unwrap();
                    l.retain(|c| !parados.contains(&c.id));
                }
                Ok(l)
            }
        }
    }
    fn retorno(&self, id: &str, resolvido: bool) -> Result<(), ErroEnvio> {
        if *self.0.rede.lock().unwrap() == Rede::Fora {
            return Err(ErroEnvio::SemRede("sem rede".into()));
        }
        self.0.retornos.lock().unwrap().push((id.into(), resolvido));
        Ok(())
    }
}

/// A máquina: o disco fica, e cada `correio` é um processo novo.
struct Maquina {
    pasta: tempfile::TempDir,
    tenancy: Arc<Tenancy>,
}

const TEXTO: &str = "A impressora da sala não imprime nada.";

fn pedido() -> Pedido {
    Pedido {
        texto: TEXTO.into(),
        print: Some(b"PNG".to_vec()),
        dados_maquina: serde_json::json!({"versao": "1"}),
    }
}

impl Maquina {
    fn com(rede: Rede) -> Maquina {
        let m = Maquina {
            pasta: tempfile::tempdir().unwrap(),
            tenancy: Arc::new(Tenancy {
                rede: Mutex::new(rede),
                chamados: Mutex::default(),
                prints: Mutex::default(),
                retornos: Mutex::default(),
                titulo: Mutex::default(),
                parados: Mutex::default(),
            }),
        };
        m.tenancy.entra("Um chamado antigo, de outro dia");
        m
    }
    fn rede(&self, r: Rede) {
        *self.tenancy.rede.lock().unwrap() = r;
    }
    fn fila(&self) -> Fila {
        Fila::em(self.pasta.path().join("chamados/fila"))
    }
    fn registro(&self) -> Registro {
        Registro::em(self.pasta.path().join("chamados"))
    }
    fn com_correio<T>(&self, agora: u64, via: Via, f: impl FnOnce(&Correio) -> T) -> T {
        let rota = Rota::nova(Box::new(Falso(self.tenancy.clone(), via)), None);
        f(&Correio {
            rota: &rota,
            fila: &self.fila(),
            registro: &self.registro(),
            agora: &|| agora,
        })
    }
    fn manda(&self) -> Resultado {
        self.com_correio(1000, Via::Pessoa, |c| c.enviar_ou_guardar(&pedido()))
    }
    fn barra(&self, agora: u64) -> usize {
        self.com_correio(agora, Via::Pessoa, |c| c.esvaziar_fila().len())
    }
    fn novos(&self) -> usize {
        self.tenancy.quantos() - 1
    }
    fn retratos_no_disco(&self) -> usize {
        fn conta(p: &std::path::Path) -> usize {
            std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| match e.path() {
                    p if p.is_dir() => conta(&p),
                    p => usize::from(p.extension().is_some_and(|x| x == "png")),
                })
                .sum()
        }
        conta(self.pasta.path())
    }
    fn acabou_com_um_so(&self) {
        assert_eq!(self.novos(), 1);
        assert!(self.fila().itens().is_empty());
        assert_eq!(self.retratos_no_disco(), 0, "o retrato ficou na máquina");
        assert_eq!(self.registro().ler().len(), 1);
        // Mais voltas da barra não mandam outro.
        self.rede(Rede::Boa);
        assert_eq!(self.barra(90_000), 0);
        assert_eq!(self.novos(), 1);
    }
}

#[test]
fn com_rede_chega_uma_vez_e_o_retrato_some() {
    let m = Maquina::com(Rede::Boa);
    let Resultado::Enviado(e) = m.manda() else {
        panic!("não chegou")
    };
    assert_eq!(e.numero.as_deref(), Some("#2"));
    assert_eq!(*m.tenancy.prints.lock().unwrap(), [true]);
    m.acabou_com_um_so();
}

#[test]
fn sem_rede_guarda_e_sai_sozinho_quando_ela_volta() {
    for rede in [Rede::Fora, Rede::CaiAntesDoPedido] {
        let m = Maquina::com(rede);
        assert!(matches!(m.manda(), Resultado::Guardado { .. }));
        assert_eq!((m.novos(), m.retratos_no_disco()), (0, 1));
        m.rede(Rede::Fora);
        assert_eq!(m.barra(5000), 0);
        m.rede(Rede::Boa);
        assert_eq!(m.barra(6000), 1);
        assert_eq!(*m.tenancy.prints.lock().unwrap(), [true]);
        m.acabou_com_um_so();
    }
}

#[test]
fn resposta_perdida_acha_o_que_ja_chegou_em_vez_de_mandar_outro() {
    for rede in [Rede::PerdeAResposta, Rede::RespondeEstranho] {
        let m = Maquina::com(rede);
        // Sem a confirmação, a tela não diz que chegou.
        assert!(matches!(m.manda(), Resultado::Guardado { .. }));
        assert_eq!(m.novos(), 1);
        m.rede(Rede::Boa);
        assert_eq!(m.barra(1001), 1);
        m.acabou_com_um_so();
    }
}

#[test]
fn aplicativo_fechado_no_meio_nao_perde_nem_repete() {
    for (rede, ja_entrou) in [(Rede::FechaAntes, 0), (Rede::FechaDepois, 1)] {
        let m = Maquina::com(rede);
        assert!(catch_unwind(AssertUnwindSafe(|| m.manda())).is_err());
        assert_eq!(m.novos(), ja_entrou);
        m.rede(Rede::Boa);
        // Logo depois, o Tenancy ainda pode estar gravando: se não achou, espera um minuto.
        assert_eq!(m.barra(1030), ja_entrou);
        assert_eq!(m.barra(1061), 1 - ja_entrou);
        m.acabou_com_um_so();
    }
}

#[test]
fn a_barra_e_a_ajuda_ao_mesmo_tempo_mandam_um_so() {
    let m = Maquina::com(Rede::Fora);
    m.manda();
    m.rede(Rede::Boa);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| m.barra(6000));
        }
    });
    let id = m.registro().ler()[0].id_local.clone();
    assert!(matches!(
        m.com_correio(6000, Via::Pessoa, |c| c.tentar(&id)),
        Resultado::Enviado(_)
    ));
    m.acabou_com_um_so();
}

#[test]
fn dois_pedidos_com_o_mesmo_texto_sao_dois() {
    let m = Maquina::com(Rede::Boa);
    m.manda();
    m.rede(Rede::PerdeAResposta);
    m.manda();
    m.rede(Rede::Boa);
    assert_eq!(m.barra(2000), 1);
    let tickets: Vec<_> = m
        .registro()
        .ler()
        .into_iter()
        .map(|e| e.ticket_id)
        .collect();
    assert_eq!(
        (m.novos(), tickets),
        (2, vec!["t2".to_string(), "t3".to_string()])
    );
}

#[test]
fn chamado_novo_com_outro_titulo_quem_diz_e_a_pessoa() {
    let duvida = || {
        let m = Maquina::com(Rede::PerdeAResposta);
        *m.tenancy.titulo.lock().unwrap() = Some("Impressora");
        m.manda();
        m.rede(Rede::Boa);
        assert_eq!(m.barra(5000), 0);
        // Fica parado, sem mandar outro, até ela responder.
        assert_eq!((m.barra(9000), m.novos()), (0, 1));
        assert!(!m.fila().tem_pendentes());
        let i = m.fila().itens().remove(0);
        assert_eq!(i.conferir.as_ref().unwrap()[0].titulo, "Impressora");
        (m, i.id)
    };
    let (m, id) = duvida();
    m.com_correio(9001, Via::Pessoa, |c| c.e_este(&id, "t2"))
        .unwrap();
    m.acabou_com_um_so();
    let (m, id) = duvida();
    assert!(matches!(
        m.com_correio(9001, Via::Pessoa, |c| c.mandar_de_novo(&id)),
        Resultado::Enviado(_)
    ));
    assert_eq!((m.novos(), m.retratos_no_disco()), (2, 0));
}

#[test]
fn sem_a_lista_o_pedido_sai_e_na_duvida_pergunta() {
    let m = Maquina::com(Rede::SemListaEPerde);
    assert!(matches!(m.manda(), Resultado::Guardado { .. }));
    assert_eq!((m.barra(1030), m.novos()), (0, 1));
    assert!(m.fila().tem_pendentes());
    assert_eq!((m.barra(5000), m.novos()), (0, 1));
    assert_eq!(m.fila().itens()[0].conferir, Some(vec![]));
}

#[test]
fn recusado_na_tela_volta_para_a_pessoa_e_na_barra_fica_a_vista() {
    let m = Maquina::com(Rede::Recusa);
    assert_eq!(
        m.manda(),
        Resultado::Recusado {
            mensagem: "Falta o texto.".into()
        }
    );
    assert_eq!(m.retratos_no_disco(), 0);
    m.rede(Rede::Fora);
    m.manda();
    m.rede(Rede::Recusa);
    assert_eq!(m.barra(5000), 0);
    assert!(m.fila().itens().is_empty());
    let r = m.fila().itens_recusados().remove(0);
    assert_eq!(r.recusa.as_deref(), Some("Falta o texto."));
    m.rede(Rede::Boa);
    assert!(matches!(
        m.com_correio(5001, Via::Pessoa, |c| c.mandar_de_novo(&r.id)),
        Resultado::Enviado(_)
    ));
    assert!(m.fila().itens_recusados().is_empty());
    m.acabou_com_um_so();
}

#[test]
fn saiu_pela_pessoa_que_nao_esta_mais_aqui_espera_ela_voltar() {
    let m = Maquina::com(Rede::PerdeAResposta);
    m.manda();
    m.rede(Rede::Boa);
    let pela_maquina = m.com_correio(5000, Via::Maquina, |c| c.esvaziar_fila().len());
    assert_eq!((pela_maquina, m.novos()), (0, 1));
    assert_eq!(m.barra(6000), 1);
    m.acabou_com_um_so();
}

#[test]
fn resolveu_e_ainda_nao_so_mudam_quando_o_tenancy_confirma() {
    let m = Maquina::com(Rede::Boa);
    m.manda();
    let responde = |sim| {
        m.com_correio(2000, Via::Pessoa, |c| {
            c.responder("t2", sim, Some("2026-12-30T10:00:00Z".into()))
        })
    };
    m.rede(Rede::Fora);
    assert!(responde(false).is_err());
    assert_eq!(m.registro().ler()[0].retorno, None);
    m.rede(Rede::Boa);
    responde(false).unwrap();
    assert_eq!(
        *m.tenancy.retornos.lock().unwrap(),
        [("t2".to_string(), false)]
    );
    assert!(!m.registro().ler()[0].retorno.as_ref().unwrap().resolvido);
}

#[test]
fn meus_pedidos_sem_rede_mostra_a_ultima_lista_e_o_que_espera() {
    use crate::meus::Estado;
    let m = Maquina::com(Rede::Boa);
    m.manda();
    let ver = |agora| m.com_correio(agora, Via::Pessoa, |c| c.meus(true));
    assert!(ver(2000).em_dia);
    m.rede(Rede::Fora);
    m.manda();
    let v = ver(3000);
    assert!(!v.em_dia);
    let estados: Vec<_> = v.pedidos.iter().map(|p| p.estado).collect();
    assert_eq!(
        estados,
        [Estado::EsperaRede, Estado::Chegou, Estado::Chegou]
    );
    assert_eq!(v.pedidos[1].texto, TEXTO);
    let na_hora = m.com_correio(3000, Via::Pessoa, |c| c.meus(false));
    assert_eq!(na_hora, v);
}

#[test]
fn o_guardado_so_a_conta_le_e_nome_estranho_nao_apaga_a_fila() {
    use std::os::unix::fs::PermissionsExt;
    let m = Maquina::com(Rede::Fora);
    m.manda();
    let id = m.fila().itens()[0].id.clone();
    for f in ["pedido.json", "print.png"] {
        let p = m.pasta.path().join("chamados/fila").join(&id).join(f);
        assert_eq!(
            std::fs::metadata(p).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    for estranho in ["", ".", "..", "../fila"] {
        m.fila().remover(estranho);
    }
    assert_eq!(m.fila().itens().len(), 1);
}

#[test]
fn pedido_guardado_pela_versao_anterior_tambem_sai() {
    let m = Maquina::com(Rede::Boa);
    let dir = m
        .pasta
        .path()
        .join("chamados/fila/00000000000000000000000000000001");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("pedido.json"),
        r#"{"texto":"Travou tudo de novo aqui.","dados_maquina":{"app":"x"}}"#,
    )
    .unwrap();
    std::fs::write(dir.join("print.png"), "PNG").unwrap();
    assert_eq!(m.barra(5000), 1);
    m.acabou_com_um_so();
}

#[test]
fn pedido_que_o_servidor_nunca_aceita_nao_segura_os_outros() {
    let m = Maquina::com(Rede::Fora);
    let quebra = Pedido {
        texto: "Quebra o servidor.".into(),
        ..pedido()
    };
    m.com_correio(1000, Via::Pessoa, |c| c.enviar_ou_guardar(&quebra));
    m.manda();
    m.rede(Rede::Boa);
    assert_eq!((m.barra(5000), m.novos()), (1, 1));
    assert_eq!(m.fila().itens()[0].pedido.texto, "Quebra o servidor.");
}

#[test]
fn pedido_respondido_ha_mais_de_30_dias_nao_volta_a_chegou() {
    use crate::meus::Estado;
    let m = Maquina::com(Rede::Boa);
    m.manda();
    m.tenancy.chamados.lock().unwrap()[1] = serde_json::from_value(serde_json::json!({
        "id": "t2", "number": 2, "title": TEXTO, "status": "REVIEW",
        "replies": [{"id": "r1", "type": "SOLUCAO", "body": "Troque o cabo.", "createdAt": "2026-11-01T00:00:00Z"}],
    }))
    .unwrap();
    m.tenancy.parados.lock().unwrap().push("t2".into());
    for via in [Via::Pessoa, Via::Maquina] {
        m.registro()
            .anotar(&crate::registro::Enviado {
                via,
                ..m.registro().ler().remove(0)
            })
            .unwrap();
        let meus = m.com_correio(2000, via, |c| c.meus(true));
        let p = meus.pedidos.iter().find(|p| p.id == "t2").unwrap();
        assert_eq!((p.estado, p.respostas.len()), (Estado::Respondido, 1));
    }
}
