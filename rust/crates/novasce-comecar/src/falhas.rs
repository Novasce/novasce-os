//! O que deu errado, em uma frase para a tela. O texto cru do git, do npm e dos serviços não chega lá:
//! quem está no primeiro dia precisa saber o que houve, o que já está guardado e o que fazer.
use crate::github::ErroGithub;
use crate::ias::Ia;
use novasce_casa::nucleo::Espaco;
use novasce_casa::sinal_local::ErroLocal;

/// `tipo` diz à tela como tentar de novo: em "recusado" o código não serve mais e se pede outro;
/// nos outros o mesmo código continua valendo.
#[derive(Debug, Clone, PartialEq)]
pub struct Falha {
    pub tipo: &'static str,
    pub frase: String,
}

impl Falha {
    pub fn nova(tipo: &'static str, frase: impl Into<String>) -> Self {
        Falha {
            tipo,
            frase: frase.into(),
        }
    }
    pub fn sem_internet() -> Self {
        Falha::nova(
            "sem-internet",
            "Sem internet. Nada do que você já fez se perdeu.",
        )
    }
}

/// A saída de erro do curl, do npm, do git (em inglês, por `LC_ALL=C`) ou do ureq fala de rede?
pub fn foi_a_rede(erro: &str) -> bool {
    const SINAIS: [&str; 20] = [
        "could not resolve",
        "couldn't connect",
        "failed to connect",
        "unable to access",
        "connection timed out",
        "connection refused",
        "connection reset",
        "operation timed out",
        "network is unreachable",
        "early eof",
        "enotfound",
        "eai_again",
        "etimedout",
        "econnreset",
        "dns failed",
        "connection failed",
        "network error",
        "recv failure",
        "transfer closed",
        "unexpected disconnect",
    ];
    let e = erro.to_lowercase();
    // "unable to access '...': The requested URL returned error: 403" é recusa, não rede.
    !e.contains("returned error") && SINAIS.iter().any(|s| e.contains(s))
}

/// Entrar no Tenancy: pedir o código e esperar a aprovação.
pub fn da_entrada(e: &ErroLocal) -> Falha {
    match e {
        ErroLocal::SemRede(_) => Falha::sem_internet(),
        ErroLocal::SemServico(_) => Falha::nova(
            "sem-servico",
            "O serviço da máquina não respondeu. Tente de novo; se continuar, reinicie o computador.",
        ),
        ErroLocal::Recusado { codigo: 410, .. } => {
            Falha::nova("recusado", "O código venceu ou já foi usado. Peça outro.")
        }
        ErroLocal::Recusado { codigo: 403, .. } => Falha::nova(
            "recusado",
            "A entrada foi recusada no Tenancy. Nada foi conectado.",
        ),
        ErroLocal::Recusado { codigo: 412, .. } => Falha::nova(
            "sem-permissao",
            "Esta máquina ainda não foi registrada no Tenancy. Peça ajuda no ponto de interrogação.",
        ),
        ErroLocal::Recusado { codigo: 429, .. } => {
            Falha::nova("sem-servico", "Espere alguns segundos e tente de novo.")
        }
        ErroLocal::Recusado { .. } | ErroLocal::Formato(_) => Falha::nova(
            "sem-servico",
            "O Tenancy não respondeu como devia. Tente de novo em instantes.",
        ),
    }
}

/// Conectar o GitHub: pedir o código, esperar e ler o nome da conta.
pub fn do_github(e: &ErroGithub) -> Falha {
    match e {
        ErroGithub::SemClientId => Falha::nova(
            "sem-configuracao",
            "O GitHub ainda não foi ligado ao Novasce OS pela Novasce.",
        ),
        ErroGithub::SemRede(_) => Falha::sem_internet(),
        ErroGithub::Recusado { codigo: 401, .. } => Falha::nova(
            "recusado",
            "O GitHub não aceita mais a conexão deste computador. Conecte de novo.",
        ),
        ErroGithub::Recusado {
            codigo: 403 | 404, ..
        } => Falha::nova(
            "sem-permissao",
            "A sua conta do GitHub não tem acesso a isso. Peça ajuda e a Novasce libera.",
        ),
        ErroGithub::Recusado { codigo: 400, .. } => {
            Falha::nova("recusado", "O GitHub não aceitou este código. Peça outro.")
        }
        ErroGithub::Recusado { .. } => Falha::nova(
            "sem-servico",
            "O GitHub não respondeu como devia. Tente de novo em instantes.",
        ),
    }
}

/// Criar o brain: no GitHub primeiro, depois a cópia neste computador (código 0).
pub fn do_brain(e: &ErroGithub) -> Falha {
    match e {
        ErroGithub::Recusado {
            codigo: 0,
            mensagem,
        } if foi_a_rede(mensagem) => Falha::nova(
            "sem-internet",
            "A internet caiu antes de o brain chegar a este computador. O que já foi feito está guardado.",
        ),
        ErroGithub::Recusado {
            codigo: 0,
            mensagem,
        } if mensagem == crate::brain::PASTA_OCUPADA => Falha::nova(
            "recusado",
            "Já existe uma pasta Brain neste computador. Mude o nome dela e tente de novo.",
        ),
        ErroGithub::Recusado { codigo: 0, .. } => Falha::nova(
            "recusado",
            "O seu brain está no GitHub, mas não chegou a este computador. Tente de novo.",
        ),
        ErroGithub::Recusado { codigo: 403 | 404, .. } => Falha::nova(
            "sem-permissao",
            "O GitHub não deixou criar o brain nesta conta. Peça ajuda e a Novasce libera.",
        ),
        outro => do_github(outro),
    }
}

/// `sem_internet`: o que o sistema diz. O instalador que cai no meio nem sempre fala de rede.
pub fn da_instalacao(ia: Ia, erro: &str, sem_internet: bool) -> Falha {
    let nome = ia.nome_na_tela();
    if sem_internet || foi_a_rede(erro) {
        Falha::nova(
            "sem-internet",
            format!("A internet caiu e o {nome} não terminou de instalar. Nada do que você fez se perdeu."),
        )
    } else {
        Falha::nova(
            "recusado",
            format!("O {nome} não terminou de instalar. Tente de novo."),
        )
    }
}

/// "o Studio", "o Studio e o Food".
fn com_artigo(nomes: &[String]) -> String {
    let itens: Vec<String> = nomes.iter().map(|n| format!("o {n}")).collect();
    match itens.split_last() {
        Some((ultimo, [])) => ultimo.clone(),
        Some((ultimo, resto)) => format!("{} e {ultimo}", resto.join(", ")),
        None => String::new(),
    }
}

fn maiuscula(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|p| p.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Diz todos os espaços que não vieram, e por quê. Os que vieram não se pedem de novo.
pub fn dos_espacos(
    espacos: &[Espaco],
    resultados: &[(String, Result<(), String>)],
) -> Option<Falha> {
    let erros: Vec<(&String, &String)> = resultados
        .iter()
        .filter_map(|(slug, r)| r.as_ref().err().map(|m| (slug, m)))
        .collect();
    if erros.is_empty() {
        return None;
    }
    let nomes: Vec<String> = erros
        .iter()
        .map(|(slug, _)| {
            espacos
                .iter()
                .find(|e| &e.slug == *slug)
                .map_or_else(|| slug.to_string(), |e| e.name.clone())
        })
        .collect();
    let quais = com_artigo(&nomes);
    if erros.iter().any(|(_, m)| foi_a_rede(m)) {
        return Some(Falha::nova(
            "sem-internet",
            format!("A internet caiu antes de trazer {quais}. O que já veio está guardado."),
        ));
    }
    let sem_acesso = erros.iter().all(|(_, m)| {
        let m = m.to_lowercase();
        ["not found", "403", "401", "authentication failed", "denied"]
            .iter()
            .any(|s| m.contains(s))
    });
    let quais = maiuscula(&quais);
    let varios = nomes.len() > 1;
    let veio = if varios { "vieram" } else { "veio" };
    Some(if sem_acesso {
        let a_ele = if varios { "a eles" } else { "a ele" };
        Falha::nova(
            "sem-permissao",
            format!("{quais} não {veio}: a sua conta do GitHub ainda não tem acesso {a_ele}. Peça ajuda e a Novasce libera."),
        )
    } else {
        Falha::nova("recusado", format!("{quais} não {veio}. Tente de novo."))
    })
}

pub fn do_kit(erro: &str) -> Falha {
    if foi_a_rede(erro) {
        Falha::nova(
            "sem-internet",
            "A internet caiu antes de trazer o kit. Os espaços já estão aqui.",
        )
    } else {
        Falha::nova(
            "recusado",
            "O kit não veio, mas os espaços já estão aqui. Tente de novo.",
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn recusado(codigo: u16, mensagem: &str) -> ErroGithub {
        ErroGithub::Recusado {
            codigo,
            mensagem: mensagem.into(),
        }
    }

    #[test]
    fn reconhece_a_rede_em_cada_ferramenta() {
        for e in [
            "curl: (6) Could not resolve host: claude.ai",
            "npm error code ENOTFOUND",
            "fatal: unable to access 'https://github.com/x/y.git/': Could not resolve host: github.com",
            "https://t/kit: Dns Failed: resolve dns name",
        ] {
            assert!(foi_a_rede(e), "{e}");
        }
        for e in [
            "npm error code EACCES",
            "remote: Repository not found.",
            "fatal: unable to access 'https://github.com/x/y.git/': The requested URL returned error: 403",
        ] {
            assert!(!foi_a_rede(e), "{e}");
        }
    }

    #[test]
    fn entrada_sem_rede_vencida_e_recusada() {
        let r = |codigo| ErroLocal::Recusado {
            codigo,
            mensagem: "cru do servidor".into(),
        };
        assert_eq!(
            da_entrada(&ErroLocal::SemRede("x".into())).tipo,
            "sem-internet"
        );
        // vencido e recusado: só outro código resolve
        assert_eq!(da_entrada(&r(410)).tipo, "recusado");
        assert!(da_entrada(&r(410)).frase.contains("venceu"));
        assert!(da_entrada(&r(403)).frase.contains("recusada no Tenancy"));
        // falha do serviço: o mesmo código continua valendo
        for codigo in [429, 500, 502] {
            assert_eq!(da_entrada(&r(codigo)).tipo, "sem-servico");
        }
        for codigo in [403, 404, 410, 412, 429, 500] {
            assert!(!da_entrada(&r(codigo)).frase.contains("cru do servidor"));
        }
    }

    #[test]
    fn brain_diz_o_que_ja_esta_guardado() {
        let rede = do_brain(&recusado(
            0,
            "fatal: unable to access: Could not resolve host",
        ));
        assert_eq!(rede.tipo, "sem-internet");
        assert!(rede.frase.contains("está guardado"));
        assert!(do_brain(&recusado(0, "fatal: early exit"))
            .frase
            .contains("está no GitHub"));
        assert!(do_brain(&recusado(0, crate::brain::PASTA_OCUPADA))
            .frase
            .contains("pasta Brain"));
        assert_eq!(do_brain(&recusado(404, "{}")).tipo, "sem-permissao");
        assert!(do_brain(&recusado(401, "{}"))
            .frase
            .contains("Conecte de novo"));
        assert!(!do_brain(&recusado(500, "<html>")).frase.contains('<'));
    }

    #[test]
    fn instalacao_que_nao_terminou() {
        let f = da_instalacao(Ia::Chatgpt, "npm error code EACCES\nnpm error /x", false);
        assert_eq!(f.frase, "O Codex não terminou de instalar. Tente de novo.");
        let f = da_instalacao(Ia::Claude, "curl: (28) Operation timed out", false);
        assert_eq!(f.tipo, "sem-internet");
        let f = da_instalacao(Ia::Claude, "Installation failed", true);
        assert_eq!(f.tipo, "sem-internet");
    }

    #[test]
    fn espacos_dizem_todos_os_que_faltaram() {
        let lista: Vec<Espaco> = serde_json::from_str(r#"[{"slug":"studio","name":"Studio","repo":"x/studio","member":true},{"slug":"food","name":"Food","repo":"x/food","member":true}]"#).unwrap();
        let sem = || Err("remote: Repository not found.".to_string());
        assert_eq!(dos_espacos(&lista, &[("studio".into(), Ok(()))]), None);
        let um = dos_espacos(&lista, &[("studio".into(), Ok(())), ("food".into(), sem())]).unwrap();
        assert_eq!(um.tipo, "sem-permissao");
        assert!(um.frase.starts_with("O Food não veio:"));
        let dois = dos_espacos(&lista, &[("studio".into(), sem()), ("food".into(), sem())]);
        assert!(dois
            .unwrap()
            .frase
            .starts_with("O Studio e o Food não vieram:"));
        let rede = dos_espacos(
            &lista,
            &[("food".into(), Err("Could not resolve host".into()))],
        )
        .unwrap();
        assert_eq!(rede.tipo, "sem-internet");
        let outro = dos_espacos(&lista, &[("food".into(), Err("No space left".into()))]).unwrap();
        assert_eq!(outro.frase, "O Food não veio. Tente de novo.");
    }

    #[test]
    fn nenhuma_frase_tem_travessao_nem_ponto_do_meio() {
        let frases = [
            da_entrada(&ErroLocal::SemServico("x".into())).frase,
            do_github(&ErroGithub::SemClientId).frase,
            do_kit("x").frase,
            do_kit("Dns Failed").frase,
        ];
        for f in frases {
            assert!(!f.contains(['\u{2014}', '\u{b7}']), "{f}");
        }
    }
}
