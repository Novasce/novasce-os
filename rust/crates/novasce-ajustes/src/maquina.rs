//! A conta da máquina que trabalha sozinha: o nome e o e-mail dela, quem cuida dela e de quem é cada
//! acesso que ela usa. Ler o nome não pede nada; mudar e conferir os acessos passam pelo ajudante, com a
//! senha de administrador. O levantamento está em `docs/conta-da-maquina.md`.
use crate::conta;
use crate::falha::{Falha, Sistema, Tipo};
use novasce_casa::ajudante::Ajudante;
use novasce_casa::nucleo::conta_da_maquina::{self, ContaDaMaquina, Fato, Qual, CAMINHO_DA_CONTA};
use novasce_casa::nucleo::{
    ler_papel, rodada_em_andamento, Maquina, Papel, CAMINHO_PAPEL, TRAVA_DOS_AGENTES,
};
use novasce_casa::sinal_local::ErroLocal;
use serde::Serialize;
use std::path::Path;

/// Só nesse papel a parte aparece.
pub fn trabalha_sozinha(raiz: &Path) -> bool {
    ler_papel(&em(raiz, CAMINHO_PAPEL)) == Some(Papel::Autonoma)
}

fn em(raiz: &Path, absoluto: &str) -> std::path::PathBuf {
    raiz.join(absoluto.trim_start_matches('/'))
}

/// O que já estava guardado, se estava.
pub fn guardada(raiz: &Path) -> Option<ContaDaMaquina> {
    conta_da_maquina::ler(&em(raiz, CAMINHO_DA_CONTA))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EstadoMaquina {
    pub nome: Option<String>,
    pub email: Option<String>,
    /// O hostname: é a máquina, e não muda com o nome.
    pub numero: String,
    /// Quem está usando pode mudar.
    pub administra: bool,
}

pub fn ler(
    s: &dyn Sistema,
    raiz: &Path,
    usuario: &str,
    numero: String,
) -> Result<EstadoMaquina, Falha> {
    let administra = conta::administra(s, usuario).map_err(|_| {
        Falha::nova(
            Tipo::SemServico,
            "O sistema não disse se esta conta administra a máquina. Nada mudou. Tente de novo.",
        )
    })?;
    let (nome, email) = match guardada(raiz) {
        Some(c) => (Some(c.nome), c.email),
        None => (None, None),
    };
    Ok(EstadoMaquina {
        nome,
        email,
        numero,
        administra,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tipo", rename_all = "kebab-case")]
pub enum Cuida {
    Pessoa {
        nome: String,
        /// Só para saber de quem é cada acesso: não vai para a tela.
        #[serde(skip)]
        email: String,
    },
    Ninguem,
    SemRegistro,
    SemRede,
    NaoSei,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuemCuida {
    pub cuida: Cuida,
    /// O nome dela no Tenancy, que só muda lá.
    pub no_tenancy: Option<String>,
}

/// O que o Tenancy diz, pela rota que o aplicativo já usa (`/os/machine`, no serviço da máquina).
pub fn quem_cuida(resposta: Result<Maquina, ErroLocal>) -> QuemCuida {
    let (cuida, no_tenancy) = match resposta {
        Ok(m) => {
            let cuida = m.owner.map_or(Cuida::Ninguem, |p| Cuida::Pessoa {
                nome: p.name,
                email: p.email,
            });
            (cuida, Some(m.name))
        }
        // 412: sem registro. 401: o registro foi desfeito no Tenancy.
        Err(ErroLocal::Recusado {
            codigo: 412 | 401, ..
        }) => (Cuida::SemRegistro, None),
        Err(ErroLocal::SemRede(_)) => (Cuida::SemRede, None),
        Err(_) => (Cuida::NaoSei, None),
    };
    QuemCuida { cuida, no_tenancy }
}

fn nao_deu(mensagem: impl Into<String>) -> Falha {
    Falha::nova(Tipo::NaoDeu, mensagem)
}

/// O nome ficou guardado, e isto foi o que houve com o autor do git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardada {
    /// A máquina virou a autora (sem e-mail, o autor fica como estava).
    pub autor: bool,
    /// O git não aceitou: a frase diz por quê e o que fazer.
    pub aviso: Option<String>,
}

const NAO_MUDOU: &str = "O nome ficou guardado, mas o autor do git não mudou.";

/// Como `guardar`, para quem já está nos Ajustes: o que falta é uma falha, com o mesmo botão para repetir.
pub fn gravar(ajudante: &Ajudante, nome: &str, email: &str) -> Result<bool, Falha> {
    let g = guardar(ajudante, nome, email)?;
    g.aviso.map_or(Ok(g.autor), |aviso| Err(nao_deu(aviso)))
}

/// Guarda o nome e o e-mail. Confere antes, para um erro de digitação não pedir a senha à toa; o ajudante
/// confere de novo. O git que não grava não desfaz o resto, nem impede de seguir.
pub fn guardar(ajudante: &Ajudante, nome: &str, email: &str) -> Result<Guardada, Falha> {
    let c = ContaDaMaquina::nova(nome, email).map_err(|e| nao_deu(e.to_string()))?;
    let mut args = vec!["conta-da-maquina", "gravar", "--nome", &c.nome];
    if let Some(email) = c.email.as_deref() {
        args.extend(["--email", email]);
    }
    let resposta = ajudante
        .pedir(&args, None, "conta-da-maquina")
        .map_err(nao_deu)?;
    let git = resposta["git"].as_str();
    Ok(Guardada {
        autor: git == Some("mudou"),
        aviso: match git {
            Some("mudou" | "sem-email") => None,
            Some("preso") => Some(format!("{NAO_MUDOU} O git dos agentes está no meio de outra gravação, ou parou nela. Guarde de novo em Ajustes, A máquina, depois de reiniciar.")),
            _ => Some(format!("{NAO_MUDOU} Guarde de novo em Ajustes, A máquina.")),
        },
    })
}

/// Os agentes estão numa rodada agora? Tirar um acesso no meio dela pode pará-la.
pub fn rodada(raiz: &Path) -> bool {
    rodada_em_andamento(&em(raiz, TRAVA_DOS_AGENTES))
}

/// Os acessos como estão agora. Pede a senha de administrador: a pasta dos agentes é fechada.
pub fn conferir(ajudante: &Ajudante) -> Result<Vec<Fato>, Falha> {
    pedir_acessos(ajudante, &["conta-da-maquina", "acessos"])
}

/// Tira um acesso só desta máquina e devolve como ficaram todos.
pub fn tirar(ajudante: &Ajudante, qual: Qual) -> Result<Vec<Fato>, Falha> {
    let id = serde_json::to_value(qual).expect("o acesso sempre tem nome");
    let id = id.as_str().unwrap_or_default();
    pedir_acessos(ajudante, &["conta-da-maquina", "tirar", id])
}

fn pedir_acessos(ajudante: &Ajudante, args: &[&str]) -> Result<Vec<Fato>, Falha> {
    let mut resposta = ajudante.pedir(args, None, "acessos").map_err(nao_deu)?;
    serde_json::from_value(resposta["acessos"].take())
        .map_err(|_| nao_deu("O ajudante respondeu outra coisa. Tente de novo."))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum De {
    Maquina,
    Pessoa,
    NaoSei,
    /// Não há nada guardado.
    Ninguem,
}

/// Uma linha da lista.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Acesso {
    pub qual: Qual,
    pub de: De,
    /// Com que e-mail entrou, quando a ferramenta diz: quem administra reconhece.
    pub conta: Option<String>,
    /// Dá para tirar por aqui.
    pub sai: bool,
    /// Há uma página certa para cortar lá fora.
    pub abre: bool,
}

/// De quem é cada acesso. Só se afirma o que dá para provar; o resto é "não sei". Sem saber quem cuida da
/// máquina, o e-mail guardado como o dela pode ser o de uma pessoa, e não prova nada.
pub fn montar(fatos: &[Fato], email_dela: Option<&str>, cuida: &Cuida) -> Vec<Acesso> {
    let igual = |a: &str, b: Option<&str>| b.is_some_and(|b| a.eq_ignore_ascii_case(b));
    let da_pessoa = match cuida {
        Cuida::Pessoa { email, .. } => Some(email.as_str()),
        _ => None,
    };
    fatos
        .iter()
        .map(|f| {
            let conta = f.conta.as_deref();
            let de = match f.tem {
                Some(false) => De::Ninguem,
                None => De::NaoSei,
                Some(true) if f.da_maquina => De::Maquina,
                // Antes da máquina: quem pôs o próprio e-mail nela não vira dono nenhum por isso.
                Some(true) if conta.is_some_and(|c| igual(c, da_pessoa)) => De::Pessoa,
                Some(true)
                    if da_pessoa.is_some() && conta.is_some_and(|c| igual(c, email_dela)) =>
                {
                    De::Maquina
                }
                Some(true) => De::NaoSei,
            };
            Acesso {
                qual: f.qual,
                de,
                conta: f.conta.clone(),
                sai: f.tem == Some(true) && f.qual.sai_por_aqui(),
                abre: f.tem != Some(false) && pagina(f, "").is_some(),
            }
        })
        .collect()
}

/// A página onde cada acesso se corta lá fora. `None`: não há uma.
pub fn pagina(f: &Fato, tenancy_web: &str) -> Option<String> {
    Some(match f.qual {
        Qual::Registro => format!("{tenancy_web}/maquinas"),
        Qual::GithubBrain | Qual::GithubAgentes => {
            format!(
                "https://github.com/{}/settings/keys",
                f.repositorio.as_deref()?
            )
        }
        Qual::Claude => "https://claude.ai/settings".into(),
        Qual::Codex => "https://chatgpt.com/#settings/Security".into(),
        Qual::Email => "https://myaccount.google.com/apppasswords".into(),
        Qual::Drive => "https://myaccount.google.com/connections".into(),
        Qual::Tailscale => "https://login.tailscale.com/admin/machines".into(),
        Qual::Git | Qual::Bitwarden => return None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::falha::falso::Falso;
    use serde_json::json;

    fn raiz(papel: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("etc/novasce")).unwrap();
        std::fs::write(d.path().join("etc/novasce/papel"), papel).unwrap();
        d
    }

    fn fato(qual: Qual, tem: Option<bool>, conta: Option<&str>) -> Fato {
        Fato {
            qual,
            tem,
            conta: conta.map(Into::into),
            da_maquina: false,
            repositorio: None,
        }
    }

    fn maquina(dono: serde_json::Value) -> Maquina {
        serde_json::from_value(json!({
            "id": "m1", "name": "novasce-autonoma-3f2a", "role": "sede", "owner": dono, "patrimonyCode": null
        }))
        .unwrap()
    }

    #[test]
    fn so_a_que_trabalha_sozinha_tem_esta_parte() {
        assert!(trabalha_sozinha(raiz("autonoma\n").path()));
        for papel in ["sede\n", "notebook\n", ""] {
            assert!(!trabalha_sozinha(raiz(papel).path()), "{papel:?}");
        }
    }

    #[test]
    fn le_o_que_esta_guardado_e_quem_pode_mudar() {
        let d = raiz("autonoma\n");
        let s = |grupos: &'static str| Falso::novo(move |_| Ok(grupos.into()));
        let numero = || "novasce-autonoma-3f2a".to_string();
        let e = ler(&s("ana wheel"), d.path(), "ana", numero()).unwrap();
        assert_eq!((e.nome, e.email, e.administra), (None, None, true));
        std::fs::write(
            d.path().join("etc/novasce/conta-da-maquina.json"),
            r#"{"nome":"Oficina","email":"maquina@exemplo.com"}"#,
        )
        .unwrap();
        let e = ler(&s("ana"), d.path(), "ana", numero()).unwrap();
        assert_eq!(e.nome.as_deref(), Some("Oficina"));
        assert_eq!(e.email.as_deref(), Some("maquina@exemplo.com"));
        assert!(!e.administra);
        let quebrado = Falso::novo(|_| Err("x".into()));
        assert!(ler(&quebrado, d.path(), "ana", numero()).is_err());
    }

    #[test]
    fn quem_cuida_vem_do_tenancy_e_o_email_nao_vai_para_a_tela() {
        let ana = json!({"id": "u1", "name": "Ana Exemplo", "firstName": "Ana", "email": "ana@exemplo.com", "isNew": false});
        let q = serde_json::to_value(quem_cuida(Ok(maquina(ana)))).unwrap();
        assert_eq!(
            q,
            json!({"cuida": {"tipo": "pessoa", "nome": "Ana Exemplo"}, "noTenancy": "novasce-autonoma-3f2a"})
        );
        assert_eq!(quem_cuida(Ok(maquina(json!(null)))).cuida, Cuida::Ninguem);
        let recusa = |codigo| ErroLocal::Recusado {
            codigo,
            mensagem: String::new(),
        };
        for (erro, esperado) in [
            (recusa(412), Cuida::SemRegistro),
            (recusa(401), Cuida::SemRegistro),
            (recusa(500), Cuida::NaoSei),
            (ErroLocal::SemRede(String::new()), Cuida::SemRede),
            (ErroLocal::SemServico(String::new()), Cuida::NaoSei),
        ] {
            assert_eq!(quem_cuida(Err(erro)).cuida, esperado);
        }
    }

    #[test]
    fn so_afirma_de_quem_e_quando_da_para_provar() {
        let ana = Cuida::Pessoa {
            nome: "Ana Exemplo".into(),
            email: "Ana@exemplo.com".into(),
        };
        let dela = Some("maquina@exemplo.com");
        let de = |f: Fato, dela, cuida: &Cuida| montar(&[f], dela, cuida)[0].de;
        let claude = |conta| fato(Qual::Claude, Some(true), conta);
        assert_eq!(de(claude(Some("ana@exemplo.com")), dela, &ana), De::Pessoa);
        assert_eq!(
            de(claude(Some("MAQUINA@exemplo.com")), dela, &ana),
            De::Maquina
        );
        assert_eq!(de(claude(Some("bia@exemplo.com")), dela, &ana), De::NaoSei);
        assert_eq!(de(claude(None), dela, &ana), De::NaoSei);
        // Sem saber quem cuida, o e-mail guardado como o dela pode ser o de uma pessoa: nada se afirma.
        for cuida in [
            Cuida::SemRede,
            Cuida::NaoSei,
            Cuida::SemRegistro,
            Cuida::Ninguem,
        ] {
            for email in ["ana@exemplo.com", "maquina@exemplo.com"] {
                assert_eq!(de(claude(Some(email)), dela, &cuida), De::NaoSei);
            }
        }
        // Quem pôs o próprio e-mail na máquina continua sendo a pessoa.
        assert_eq!(
            de(
                claude(Some("ana@exemplo.com")),
                Some("ana@exemplo.com"),
                &ana
            ),
            De::Pessoa
        );
        assert_eq!(de(fato(Qual::Codex, None, None), dela, &ana), De::NaoSei);
        assert_eq!(
            de(fato(Qual::Codex, Some(false), None), dela, &ana),
            De::Ninguem
        );
        let registro = Fato {
            da_maquina: true,
            ..fato(Qual::Registro, Some(true), None)
        };
        assert_eq!(de(registro, None, &Cuida::NaoSei), De::Maquina);
    }

    #[test]
    fn cada_acesso_sai_por_aqui_abre_la_fora_ou_so_se_explica() {
        let linhas = |tem| {
            let fatos: Vec<Fato> = Qual::TODOS
                .into_iter()
                .map(|q| Fato {
                    repositorio: Some("exemplo/brain".into()),
                    ..fato(q, tem, None)
                })
                .collect();
            montar(&fatos, None, &Cuida::Ninguem)
        };
        for a in linhas(Some(true)) {
            assert_eq!(a.sai, a.qual.sai_por_aqui());
            assert_eq!(
                a.abre,
                !matches!(a.qual, Qual::Git | Qual::Bitwarden),
                "{a:?}"
            );
        }
        assert!(linhas(Some(false)).iter().all(|a| !a.sai && !a.abre));
        // Sem saber se existe, não há o que tirar; a página lá fora continua servindo.
        assert!(linhas(None).iter().all(|a| !a.sai));
        // Sem o repositório, o endereço seria outro: não abre nada.
        let chave = fato(Qual::GithubBrain, Some(true), None);
        assert!(!montar(&[chave], None, &Cuida::Ninguem)[0].abre);
    }

    fn ajudante(script: &str) -> Ajudante {
        Ajudante::em(["/bin/sh", "-c", script, "ajudante"])
    }

    #[test]
    fn gravar_passa_cada_valor_inteiro_e_conta_o_que_houve_com_o_git() {
        let d = tempfile::tempdir().unwrap();
        let visto = d.path().join("visto");
        let script = |git: &str| {
            format!(
                "printf '%s|' \"$@\" >{}; echo '{{\"evento\":\"conta-da-maquina\",\"git\":\"{git}\"}}'",
                visto.display()
            )
        };
        let a = ajudante(&script("mudou"));
        assert_eq!(gravar(&a, " Oficina 2 ", "maquina@exemplo.com"), Ok(true));
        assert_eq!(
            std::fs::read_to_string(&visto).unwrap(),
            "conta-da-maquina|gravar|--nome|Oficina 2|--email|maquina@exemplo.com|"
        );
        assert_eq!(
            gravar(&ajudante(&script("sem-email")), "Oficina", ""),
            Ok(false)
        );
        assert!(!std::fs::read_to_string(&visto).unwrap().contains("--email"));
        // O nome ficou: no Preparar segue, com o aviso; nos Ajustes a frase diz o que falta.
        for (git, diz) in [
            ("nao-mudou", "Guarde de novo"),
            ("preso", "depois de reiniciar"),
        ] {
            let a = ajudante(&script(git));
            let g = guardar(&a, "Oficina", "a@exemplo.com").unwrap();
            let aviso = g.aviso.unwrap();
            assert!(!g.autor && aviso.starts_with("O nome ficou guardado") && aviso.contains(diz));
            assert!(!aviso.contains(['\u{2014}', '\u{00b7}']));
            let falha = gravar(&a, "Oficina", "a@exemplo.com").unwrap_err();
            assert_eq!(falha.mensagem, aviso);
        }
    }

    #[test]
    fn valor_errado_nem_chega_a_pedir_a_senha() {
        let d = tempfile::tempdir().unwrap();
        let visto = d.path().join("visto");
        let a = ajudante(&format!("touch {}", visto.display()));
        for (nome, email) in [("$(id)", ""), ("--fazer", ""), ("Oficina", "a@b"), ("", "")] {
            assert!(gravar(&a, nome, email).is_err());
        }
        assert!(!visto.exists());
    }

    #[test]
    fn conferir_e_tirar_trazem_a_lista_e_a_falha_traz_a_frase() {
        let a = ajudante(
            "[ \"$*\" = 'conta-da-maquina tirar github-brain' ] && exit 1; echo '{\"evento\":\"acessos\",\"acessos\":[{\"qual\":\"claude\",\"tem\":true,\"conta\":null,\"da_maquina\":false,\"repositorio\":null}]}'",
        );
        assert_eq!(
            conferir(&a).unwrap(),
            [fato(Qual::Claude, Some(true), None)]
        );
        assert_eq!(tirar(&a, Qual::Claude).unwrap().len(), 1);
        assert!(tirar(&a, Qual::GithubBrain).is_err());
        let recusou = conferir(&ajudante("exit 126")).unwrap_err();
        assert!(recusou.mensagem.contains("senha de administrador"));
        assert!(conferir(&ajudante("echo '{\"evento\":\"acessos\"}'")).is_err());
    }
}
