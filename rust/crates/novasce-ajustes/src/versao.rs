//! Voltar à versão de antes, e dela para a nova: o que a tela diz e a ordem dos pedidos. Quem decide se
//! pode é o `novasce-helper`, como administrador. Ler `docs/voltar-versao.md`.
use crate::falha::{Falha, Sistema, Tipo};
use novasce_casa::nucleo::versao::{
    contas_de_gente, Contas, Guardada, Lado, Segura, Versoes, SERVICO,
};
use novasce_casa::{caminhos::Caminhos, sistema::args_reiniciar};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const CARA: &str = "usr/bin/novasce-cara";
/// Calado por mais que isto, o serviço da nuvem não está de pé (`docs/nuvem.md`).
const NUVEM_CALADA: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Situacao {
    /// Só há a versão em uso.
    Nenhuma,
    /// Há uma versão de antes guardada.
    Antes,
    /// A máquina está na versão de antes, e a nova continua guardada.
    Nova,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volta {
    pub situacao: Situacao,
    /// O número da outra versão guardada.
    pub outra: Option<String>,
    /// Ela já foi pedida e entra no próximo reinício.
    pub pedida: bool,
    /// Há quantos dias a busca por versão nova está segurada.
    pub segurada: Option<i64>,
    pub lembrar: bool,
    /// A busca volta sozinha no 14º dia: na Sala e na que trabalha sozinha ninguém veria o lembrete.
    pub prazo: bool,
    /// As contas e as senhas em dia estão na outra versão: o que houve e o que vale.
    pub contas: Option<String>,
    pub administra: bool,
    /// O que muda junto, para dizer antes do segundo toque.
    pub avisos: Vec<String>,
}

/// O que está anotado no `/var` sobre a última troca, e o que se sabe desta conta e desta máquina.
#[derive(Default)]
pub struct Anotado {
    pub segura: Option<Segura>,
    pub contas: Option<Contas>,
    /// Este papel tem prazo (`tem_prazo`).
    pub prazo: bool,
    pub administra: bool,
}

/// `raiz` é a do disco: `/` na máquina.
pub fn montar(v: &Versoes, a: &Anotado, agora: i64, raiz: &Path) -> Volta {
    let situacao = match v.lado() {
        Some(Lado::Antes) => Situacao::Antes,
        Some(Lado::Nova) => Situacao::Nova,
        Some(Lado::Igual) | None => Situacao::Nenhuma,
    };
    let s = a.segura.as_ref().filter(|s| s.vale_em(v));
    let em_dia = a.contas.as_ref().and_then(|c| c.em_outra(v));
    let outra = v.outra.as_ref().filter(|_| situacao != Situacao::Nenhuma);
    let mut avisos = vec![];
    let mut so_la = vec![];
    if let (None, Some(o)) = (em_dia, outra) {
        let gente = |raiz: &Path| {
            contas_de_gente(&std::fs::read_to_string(raiz.join("etc/passwd")).unwrap_or_default())
        };
        let daqui = gente(raiz);
        so_la = gente(&raiz.join(o.pasta.strip_prefix("/").unwrap_or(&o.pasta)));
        so_la.retain(|c| !daqui.contains(c));
        // O segundo toque leva as contas daqui por cima das de lá: o que se perde se diz antes.
        let mudou = a.contas.as_ref().is_some_and(|c| c.mudou_la);
        let com = if mudou {
            ", com a senha trocada lá"
        } else {
            ""
        };
        match so_la.as_slice() {
            [] if mudou => avisos.push("Senha trocada nela volta a ser a daqui.".into()),
            [] => {}
            [uma] => avisos.push(format!("A conta {uma} só existe nela, e sai{com}.")),
            varias => avisos.push(format!(
                "{} contas só existem nela, e saem{com}.",
                varias.len()
            )),
        }
    }
    let parada = a.segura.as_ref().is_some_and(|s| s.antes == o_nome(outra));
    if situacao == Situacao::Antes && v.pedida && parada {
        avisos.push("Até reiniciar, a busca por versão nova fica parada.".into());
    }
    let soltou = a.contas.as_ref().and_then(|c| c.soltou_em.clone()) == Some(v.atual.id());
    if situacao == Situacao::Nova && v.pedida && s.is_none() && !soltou {
        avisos.push("Deixar como está também segura a busca.".into());
    }
    if let (Situacao::Antes, Some(o)) = (situacao, outra) {
        let tem = |caminho: &str| {
            let pasta = o.pasta.strip_prefix("/").unwrap_or(&o.pasta);
            raiz.join(pasta).join(caminho).exists()
        };
        if let Some(p) = &v.preparada {
            avisos.push(format!("A {}, que esperava para entrar, sai.", p.nome()));
        }
        if !tem(CARA) {
            avisos.push("Ela não tem a cara nova: a mesa volta à de antes.".into());
        }
        if !tem(SERVICO) {
            avisos.push("Ela não tem esta tela: a busca volta em 14 dias.".into());
        } else if a.prazo && em_dia.is_none() {
            avisos.push("A busca por versão nova volta em 14 dias.".into());
        }
    }
    Volta {
        situacao,
        outra: outra.map(|o| o.nome()),
        pedida: v.pedida && situacao != Situacao::Nenhuma,
        segurada: s.map(|s| s.dias(agora)),
        lembrar: s.is_some_and(|s| s.hora_de_lembrar(agora)),
        prazo: a.prazo && !a.contas.as_ref().is_some_and(|c| c.falta),
        contas: em_dia
            .map(|versao| format!("Ela ligou sem trazer as contas e as senhas. Valem as da {versao}, e nada daqui vai por cima delas."))
            .or_else(|| so_la.first().filter(|_| a.contas.as_ref().is_some_and(|c| c.falta)).map(|_| {
                format!("Há conta que só existe na {}. Por isso a busca por versão nova espera alguém decidir.", o_nome(outra))
            })),
        administra: a.administra,
        avisos,
    }
}

fn o_nome(v: Option<&Guardada>) -> String {
    v.map(Guardada::nome).unwrap_or_default()
}

pub fn administra(s: &dyn Sistema, usuario: &str) -> bool {
    s.rodar(&["id", "-nG", usuario])
        .is_ok_and(|g| g.split_whitespace().any(|g| g == "wheel"))
}

/// O que esta conta perderia ou deixaria no meio. O que é das outras contas vem de quem chama.
pub fn aberto_na_conta(s: &dyn Sistema, c: &Caminhos, usuario: &str) -> Vec<String> {
    let mut l = vec![];
    if subindo(&c.estado_novasce().join("sincronizar.json")) {
        l.push("Um arquivo seu está subindo para a nuvem. Espere ele terminar.".into());
    }
    let ias = s
        .rodar(&["pgrep", "-l", "-x", "-u", usuario, "claude|codex|gemini"])
        .unwrap_or_default();
    if let Some(ia) = ias.lines().find_map(|l| l.split_whitespace().nth(1)) {
        let nome = ia[..1].to_uppercase() + &ia[1..];
        l.push(format!(
            "O {nome} está aberto num terminal. Feche quando ele terminar."
        ));
    }
    l
}

fn subindo(arquivo: &Path) -> bool {
    let recente = std::fs::metadata(arquivo)
        .and_then(|m| m.modified())
        .is_ok_and(|m| m.elapsed().is_ok_and(|d| d < NUVEM_CALADA));
    let estado: Value = std::fs::read_to_string(arquivo)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    recente
        && ["brain", "documentos"]
            .iter()
            .any(|p| estado[p]["estado"] == "subindo")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pedido {
    Voltar,
    Ir,
}

/// O ajudante de verdade (pkexec) ou o do teste: recebe o nome da ação e devolve o evento.
pub type Ajudante<'a> = &'a dyn Fn(&str) -> Result<Value, String>;

/// O segundo toque. Se a máquina não aceitar reiniciar, o pedido se desfaz: nada fica armado sem a pessoa saber.
pub fn trocar(
    s: &dyn Sistema,
    ajudante: Ajudante,
    pedido: Pedido,
    aberto: &[String],
) -> Result<(), Falha> {
    let nao = |m: String| Falha::nova(Tipo::NaoDeu, m);
    if let Some(a) = aberto.first() {
        return Err(nao(format!("{a} Nada mudou.")));
    }
    let acao = match pedido {
        Pedido::Voltar => "voltar",
        Pedido::Ir => "ir",
    };
    let feito = ajudante(acao).map_err(nao)?;
    let mesa = feito["mesaAberta"] == true;
    // A mesa aberta é desta sessão, e só ela a devolve. Leva alguns segundos e a tela pisca.
    let tirou = !mesa || s.rodar_sem_pressa(&["novasce-cara", "desligar"]).is_ok();
    if tirou && s.rodar(&args_reiniciar()).is_ok() {
        return Ok(());
    }
    let voltou = ajudante("deixar").is_ok();
    if mesa && tirou {
        let _ = s.rodar_sem_pressa(&["novasce-cara", "ligar"]);
    }
    Err(nao(match (tirou, voltou) {
        (_, false) => "O computador não reiniciou, e a troca de versão continua pedida: ela entra no próximo reinício. Para desistir, toque em Deixar como está.",
        (false, _) => "A cara nova da mesa não desligou, e a outra versão não a tem. Nada mudou.",
        (true, _) => "O computador não aceitou reiniciar agora. Nada mudou.",
    }
    .into()))
}

/// Chama o `novasce-helper` como administrador. A senha quem pede é o sistema, numa janela dele.
pub fn ajudante(acao: &str) -> Result<Value, String> {
    pedir(
        &[
            "/usr/bin/pkexec",
            "/usr/libexec/novasce/novasce-helper",
            "versao",
        ],
        acao,
    )
}

fn pedir(comando: &[&str], acao: &str) -> Result<Value, String> {
    let saida = Command::new(comando[0])
        .args(&comando[1..])
        .arg(acao)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "O ajudante da máquina não abriu. Nada mudou.")?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    let eventos: Vec<Value> = texto
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    if let Some(e) = eventos.iter().find(|e| e["evento"] == "erro") {
        return Err(e["mensagem"].as_str().unwrap_or_default().to_string());
    }
    match (saida.status.code(), eventos.into_iter().find(|e| e["evento"] == "versao")) {
        (Some(0), Some(e)) => Ok(e),
        (Some(126 | 127), _) => Err(
            "A senha de administrador não foi aceita, ou o pedido foi cancelado. Nada mudou.".into(),
        ),
        _ => Err("O ajudante da máquina parou sem dizer o motivo. Olhe aqui a versão antes de tentar de novo.".into()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::falha::falso::Falso;
    use novasce_casa::nucleo::versao;
    use serde_json::json;
    use std::cell::RefCell;

    const ANTES: &str = r#"{"osname":"d","checksum":"a","version":"2026.11.21.1"}"#;
    const NOVA: &str = r#"{"osname":"d","checksum":"n","version":"2026.11.28.1"}"#;
    const PREPARADA: &str =
        r#"{"osname":"d","checksum":"p","version":"2026.12.5.1","staged":true}"#;

    fn lista(itens: &[&str], ligada: &str) -> Versoes {
        let itens: Vec<String> = itens
            .iter()
            .map(|i| {
                if *i == ligada {
                    i.replace('}', r#","booted":true}"#)
                } else {
                    i.to_string()
                }
            })
            .collect();
        versao::ler(&format!(r#"{{"deployments":[{}]}}"#, itens.join(","))).unwrap()
    }

    /// Um disco em que a versão de antes tem, ou não, as peças da casa.
    fn disco(pecas: &[&str]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for p in pecas {
            let p = d.path().join("sysroot/ostree/deploy/d/deploy/a.0").join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        d
    }

    #[test]
    fn cada_caso_da_lista_vira_uma_situacao() {
        let d = disco(&[CARA, SERVICO]);
        let ver = |itens: &[&str], ligada| {
            montar(&lista(itens, ligada), &Anotado::default(), 0, d.path())
        };
        let so = ver(&[NOVA], NOVA);
        assert_eq!(
            (so.situacao, so.outra, so.pedida),
            (Situacao::Nenhuma, None, false)
        );
        let duas = ver(&[NOVA, ANTES], NOVA);
        assert_eq!(duas.situacao, Situacao::Antes);
        assert_eq!(duas.outra.as_deref(), Some("2026.11.21.1"));
        assert!(duas.avisos.is_empty() && !duas.pedida);
        let tres = ver(&[PREPARADA, NOVA, ANTES], NOVA);
        assert_eq!(
            tres.avisos,
            ["A 2026.12.5.1, que esperava para entrar, sai."]
        );
        assert!(ver(&[ANTES, NOVA], NOVA).pedida);
        let de_volta = ver(&[ANTES, NOVA], ANTES);
        assert_eq!(
            (de_volta.situacao, de_volta.pedida),
            (Situacao::Nova, false)
        );
        // A mesma versão guardada duas vezes não é "a de antes".
        let gemea = NOVA.replace("\"n\"", "\"m\"");
        assert_eq!(ver(&[NOVA, &gemea], NOVA).situacao, Situacao::Nenhuma);
    }

    #[test]
    fn versao_sem_a_cara_nova_e_sem_esta_tela_avisa_antes() {
        let v = lista(&[NOVA, ANTES], NOVA);
        let l = montar(&v, &Anotado::default(), 0, disco(&[]).path()).avisos;
        assert!(
            l[0].contains("cara nova") && l[1].contains("14 dias"),
            "{l:?}"
        );
        for a in l {
            assert!(!a.contains(['\u{2014}', '\u{00b7}']), "{a}");
        }
    }

    #[test]
    fn segurada_so_na_versao_de_antes_e_lembra_depois_de_14_dias() {
        let s = Segura {
            antes: "2026.11.21.1".into(),
            nova: "2026.11.28.1".into(),
            desde: 0,
        };
        let d = disco(&[]);
        let a = Anotado {
            segura: Some(s),
            ..Anotado::default()
        };
        let ver = |ligada, dias: i64| {
            let v = montar(&lista(&[ANTES, NOVA], ligada), &a, dias * 86_400, d.path());
            (v.segurada, v.lembrar)
        };
        assert_eq!(ver(ANTES, 13), (Some(13), false));
        assert_eq!(ver(ANTES, 14), (Some(14), true));
        assert_eq!(ver(NOVA, 14), (None, false));
    }

    #[test]
    fn ligada_por_fora_diz_o_que_houve_e_que_contas_valem() {
        let d = disco(&[CARA, SERVICO]);
        let v = lista(&[NOVA, ANTES], ANTES);
        let mut c = Contas {
            em_dia: v.outra.as_ref().unwrap().id(),
            versao: "2026.11.28.1".into(),
            falta: true,
            ..Contas::default()
        };
        let ver = |c: &Contas| {
            let a = Anotado {
                contas: Some(c.clone()),
                prazo: true,
                ..Anotado::default()
            };
            montar(&v, &a, 0, d.path())
        };
        let volta = ver(&c);
        let frase = volta.contas.unwrap();
        assert!(
            frase.contains("sem trazer as contas") && frase.contains("Valem as da 2026.11.28.1")
        );
        assert!(!frase.contains(['\u{2014}', '\u{00b7}']));
        // Com conta que só existe lá, a busca não se solta sozinha: ela levaria a outra versão embora.
        assert!(!volta.prazo);
        // Veio do menu de ligar: a tela avisa antes que desistir da nova também segura a busca.
        assert_eq!(volta.avisos.len(), 1);
        assert!(volta.avisos[0].contains("também segura a busca"));
        c.soltou_em = Some(v.atual.id());
        assert!(ver(&c).avisos.is_empty());
        c.em_dia = v.atual.id();
        c.falta = false;
        assert_eq!((ver(&c).contas, ver(&c).prazo), (None, true));
    }

    #[test]
    fn conta_que_so_existe_na_outra_aparece_antes_do_segundo_toque() {
        let d = disco(&[CARA, SERVICO]);
        let conta = |login: &str| format!("{login}:x:1000:1000::/home/{login}:/bin/bash\n");
        let la = d.path().join("sysroot/ostree/deploy/d/deploy/a.0/etc");
        std::fs::create_dir_all(&la).unwrap();
        std::fs::create_dir_all(d.path().join("etc")).unwrap();
        std::fs::write(la.join("passwd"), conta("ana") + &conta("cris")).unwrap();
        std::fs::write(d.path().join("etc/passwd"), conta("ana")).unwrap();
        let v = montar(
            &lista(&[NOVA, ANTES], NOVA),
            &Anotado::default(),
            0,
            d.path(),
        );
        assert_eq!(v.avisos, ["A conta cris só existe nela, e sai."]);
        // Com a senha trocada lá, o aviso diz, e a frase de cima conta por que a busca espera.
        let a = |falta| Anotado {
            contas: Some(Contas {
                em_dia: "a daqui".into(),
                mudou_la: true,
                falta,
                ..Contas::default()
            }),
            ..Anotado::default()
        };
        let duas = lista(&[NOVA, ANTES], NOVA);
        let v = montar(&duas, &a(true), 0, d.path());
        assert_eq!(
            v.avisos,
            ["A conta cris só existe nela, e sai, com a senha trocada lá."]
        );
        assert!(v.contas.unwrap().contains("só existe na 2026.11.21.1"));
        std::fs::write(d.path().join("etc/passwd"), conta("ana") + &conta("cris")).unwrap();
        let v = montar(&duas, &a(false), 0, d.path());
        assert_eq!(v.avisos, ["Senha trocada nela volta a ser a daqui."]);
        assert_eq!(v.contas, None);
        std::fs::write(d.path().join("etc/passwd"), conta("ana")).unwrap();
        // Na Sala e na que trabalha sozinha, o prazo se diz antes.
        let a = Anotado {
            prazo: true,
            ..Anotado::default()
        };
        let v = montar(&lista(&[NOVA, ANTES], NOVA), &a, 0, d.path());
        assert!(v.avisos[1].contains("14 dias"));
    }

    #[test]
    fn com_a_volta_pedida_diz_que_a_busca_esta_parada() {
        let a = Anotado {
            segura: Some(Segura {
                antes: "2026.11.21.1".into(),
                nova: "2026.11.28.1".into(),
                desde: 0,
            }),
            ..Anotado::default()
        };
        let d = disco(&[CARA, SERVICO]);
        let v = montar(&lista(&[ANTES, NOVA], NOVA), &a, 0, d.path());
        assert!(v.pedida && v.segurada.is_none());
        assert_eq!(
            v.avisos,
            ["Até reiniciar, a busca por versão nova fica parada."]
        );
    }

    #[test]
    fn diz_o_que_esta_aberto_nesta_conta() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        let nada = Falso::novo(|_| Err("nenhum".into()));
        assert!(aberto_na_conta(&nada, &c, "ana").is_empty());
        let p = c.estado_novasce().join("sincronizar.json");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            &p,
            r#"{"brain":{"estado":"salvo"},"documentos":{"estado":"subindo"}}"#,
        )
        .unwrap();
        let ia = Falso::novo(|_| Ok("812 claude\n".into()));
        let l = aberto_na_conta(&ia, &c, "ana");
        assert!(
            l[0].contains("subindo") && l[1].starts_with("O Claude está aberto"),
            "{l:?}"
        );
        // O serviço que caiu no meio não prende a pessoa para sempre.
        let velho = std::time::SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(velho)
            .unwrap();
        assert!(aberto_na_conta(&nada, &c, "ana").is_empty());
    }

    /// Roda a troca e devolve o resultado e tudo o que foi pedido, em ordem.
    fn rodar(
        mesa: bool,
        falha: &'static str,
        aberto: &[String],
    ) -> (Result<(), Falha>, Vec<String>) {
        let tudo = std::rc::Rc::new(RefCell::new(vec![]));
        let anota = tudo.clone();
        let s = Falso::novo(move |a| {
            let a = a.join(" ");
            anota
                .borrow_mut()
                .push(a.split(' ').next_back().unwrap().to_string());
            if !falha.is_empty() && a.ends_with(falha) {
                Err("não".into())
            } else {
                Ok(String::new())
            }
        });
        let ajudante = |acao: &str| {
            tudo.borrow_mut().push(format!("ajudante {acao}"));
            if acao == falha {
                Err("O sistema não aceitou o pedido.".to_string())
            } else {
                Ok(json!({"mesaAberta": mesa}))
            }
        };
        let r = trocar(&s, &ajudante, Pedido::Voltar, aberto);
        let tudo = tudo.borrow().clone();
        (r, tudo)
    }

    #[test]
    fn pede_ao_ajudante_e_so_entao_reinicia() {
        let (r, tudo) = rodar(false, "", &[]);
        assert!(r.is_ok());
        assert_eq!(tudo, ["ajudante voltar", "logoutAndReboot"]);
        assert_eq!(
            rodar(true, "", &[]).1,
            ["ajudante voltar", "desligar", "logoutAndReboot"]
        );
    }

    #[test]
    fn com_algo_aberto_nem_chama_o_ajudante() {
        let (r, tudo) = rodar(false, "", &["A conta de bia está aberta.".into()]);
        assert_eq!(
            r.unwrap_err().mensagem,
            "A conta de bia está aberta. Nada mudou."
        );
        assert!(tudo.is_empty());
    }

    #[test]
    fn ajudante_que_recusa_nao_reinicia() {
        let (r, tudo) = rodar(false, "voltar", &[]);
        assert_eq!(r.unwrap_err().mensagem, "O sistema não aceitou o pedido.");
        assert_eq!(tudo, ["ajudante voltar"]);
    }

    #[test]
    fn se_nao_reinicia_o_pedido_se_desfaz_e_a_mesa_volta() {
        let (r, tudo) = rodar(true, "logoutAndReboot", &[]);
        assert!(r.unwrap_err().mensagem.ends_with("Nada mudou."));
        assert_eq!(
            tudo,
            [
                "ajudante voltar",
                "desligar",
                "logoutAndReboot",
                "ajudante deixar",
                "ligar"
            ]
        );
        let (r, tudo) = rodar(true, "desligar", &[]);
        assert!(r.unwrap_err().mensagem.contains("cara nova"));
        assert_eq!(tudo, ["ajudante voltar", "desligar", "ajudante deixar"]);
    }

    #[test]
    fn a_resposta_do_ajudante() {
        let sh = |script: &str| pedir(&["/bin/sh", "-c", script, "x"], "voltar");
        assert_eq!(
            sh(r#"echo "{\"evento\":\"versao\",\"acao\":\"$1\"}""#).unwrap()["acao"],
            "voltar"
        );
        assert_eq!(
            sh(r#"echo '{"evento":"erro","mensagem":"Faltou espaço."}'; exit 1"#).unwrap_err(),
            "Faltou espaço."
        );
        assert!(sh("exit 126")
            .unwrap_err()
            .contains("senha de administrador"));
        assert!(sh("exit 3").unwrap_err().contains("sem dizer o motivo"));
    }
}
