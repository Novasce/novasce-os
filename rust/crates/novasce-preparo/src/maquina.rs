//! O que a própria máquina diz: o papel, se já ficou pronta, se o Tenancy a conhece e as contas dela.
//! Tudo se lê sem administrador.
use crate::andamento::Pessoa;
use novasce_casa::sinal_local::{ErroLocal, SinalLocal};
use novasce_core::contrato::Papel;
use novasce_core::sistema::{ler_papel, CAMINHO_PAPEL};
use novasce_helper::acoes::{CAMINHO_CONTA_NASCENDO, CAMINHO_PREPARADO, LOGIN_SEDE};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoTenancy {
    /// Registrada, com o dono quando já tem.
    Sim(Option<Pessoa>),
    Nao,
    /// O serviço da máquina não respondeu, ou ninguém perguntou.
    NaoSei,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fatos {
    pub papel: Option<Papel>,
    pub preparada: bool,
    pub no_tenancy: NoTenancy,
    /// Os logins das pessoas, sem quem está preparando.
    pub contas: Vec<String>,
}

pub fn ler(raiz: &Path, quem_prepara: &str, no_tenancy: NoTenancy) -> Fatos {
    let caminho = |absoluto: &str| raiz.join(absoluto.trim_start_matches('/'));
    let texto = |c: &str| std::fs::read_to_string(caminho(c)).unwrap_or_default();
    let nascendo = texto(CAMINHO_CONTA_NASCENDO);
    Fatos {
        papel: ler_papel(&caminho(CAMINHO_PAPEL)),
        preparada: caminho(CAMINHO_PREPARADO).exists(),
        no_tenancy,
        contas: pessoas(&texto("/etc/passwd"))
            .into_iter()
            .filter(|l| l != quem_prepara && l != nascendo.trim())
            .collect(),
    }
}

/// Quem entra pela tela: conta comum, com um shell de verdade.
fn pessoas(passwd: &str) -> Vec<String> {
    passwd
        .lines()
        .filter_map(|linha| {
            let c: Vec<&str> = linha.split(':').collect();
            let comum = (1000..=60000).contains(&c.get(2)?.parse::<u32>().ok()?);
            let entra = !["nologin", "false"].contains(&c.get(6)?.rsplit('/').next()?);
            (comum && entra && c[0] != LOGIN_SEDE).then(|| c[0].to_string())
        })
        .collect()
}

/// Pelo serviço da máquina, que tem o token: aqui ele não passa, e não pede senha de administrador.
pub fn no_tenancy(servico: &SinalLocal) -> NoTenancy {
    match servico.maquina() {
        Ok(m) => NoTenancy::Sim(m.owner.map(|p| Pessoa {
            id: Some(p.id),
            nome: p.name,
            email: p.email,
        })),
        // 412: sem registro. 401: o registro foi desfeito no Tenancy.
        Err(ErroLocal::Recusado {
            codigo: 412 | 401, ..
        }) => NoTenancy::Nao,
        // Só quem tem o token chega a tentar a rede ou a ouvir outra recusa.
        Err(ErroLocal::SemRede(_) | ErroLocal::Recusado { .. }) => NoTenancy::Sim(None),
        Err(ErroLocal::SemServico(_) | ErroLocal::Formato(_)) => NoTenancy::NaoSei,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    #[test]
    fn as_contas_sao_as_das_pessoas_que_ja_terminaram_de_nascer() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("etc/novasce")).unwrap();
        let gravar = |c: &str, t: &str| std::fs::write(d.path().join(c), t).unwrap();
        gravar(
            "etc/passwd",
            "root:x:0:0::/root:/bin/bash\nadmin:x:1000:1000::/home/admin:/bin/bash\n\
             ana:x:1001:1001:Ana Exemplo:/home/ana:/bin/bash\nbia:x:1002:1002::/home/bia:/bin/bash\n\
             sede:x:1003:1003:Sede:/home/sede:/usr/sbin/nologin\nnobody:x:65534:65534::/:/usr/sbin/nologin\n",
        );
        gravar("etc/novasce/conta-nascendo", "bia");
        gravar("etc/novasce/papel", "autonoma\n");
        let f = ler(d.path(), "admin", NoTenancy::NaoSei);
        assert_eq!(f.contas, ["ana"]);
        assert_eq!((f.papel, f.preparada), (Some(Papel::Autonoma), false));
        gravar("etc/novasce/preparado", "ok\n");
        assert!(ler(d.path(), "admin", NoTenancy::NaoSei).preparada);
    }

    #[test]
    fn a_resposta_do_servico_da_maquina_diz_se_ela_esta_registrada() {
        let ana = Pessoa {
            id: Some("u1".into()),
            nome: "Ana Exemplo".into(),
            email: "ana@exemplo.com".into(),
        };
        for (resposta, esperado) in [
            (
                r#"{"r":"ok","dados":{"id":"m1","name":"Notebook","role":"notebook","owner":null,"patrimonyCode":null}}"#,
                NoTenancy::Sim(None),
            ),
            (
                r#"{"r":"ok","dados":{"id":"m1","name":"Notebook","role":"notebook","owner":{"id":"u1","name":"Ana Exemplo","firstName":"Ana","email":"ana@exemplo.com","isNew":true},"patrimonyCode":null}}"#,
                NoTenancy::Sim(Some(ana)),
            ),
            (
                r#"{"r":"erro","codigo":412,"mensagem":"sem registro"}"#,
                NoTenancy::Nao,
            ),
            (
                r#"{"r":"erro","codigo":401,"mensagem":"revogada"}"#,
                NoTenancy::Nao,
            ),
            (
                r#"{"r":"erro","codigo":0,"mensagem":"sem rede"}"#,
                NoTenancy::Sim(None),
            ),
        ] {
            let d = tempfile::tempdir().unwrap();
            let caminho = d.path().join("s.sock");
            let ouvinte = UnixListener::bind(&caminho).unwrap();
            let t = std::thread::spawn(move || {
                let (s, _) = ouvinte.accept().unwrap();
                BufReader::new(&s).read_line(&mut String::new()).unwrap();
                (&s).write_all(format!("{resposta}\n").as_bytes()).unwrap();
            });
            assert_eq!(no_tenancy(&SinalLocal::em(caminho)), esperado);
            t.join().unwrap();
        }
        let nenhum = SinalLocal::em("/nao/existe.sock".into());
        assert_eq!(no_tenancy(&nenhum), NoTenancy::NaoSei);
    }
}
