//! Em que pergunta a pessoa estava. Fechar, desligar ou faltar luz volta para a mesma.
//!
//! O arquivo só anota a pergunta. O que já foi feito se confere na própria máquina, porque a queda pode
//! ter vindo entre fazer e anotar. Nenhuma senha, código ou chave entra aqui.
use crate::maquina::{Fatos, NoTenancy};
use novasce_casa::arquivo_privado;
use novasce_core::contrato::Papel;
use novasce_helper::acoes::login_para;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Passo {
    #[default]
    Papel,
    Rede,
    Registro,
    Dono,
    Pronto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Registro {
    Aprovado,
    Depois,
}

/// De quem é a conta que está nascendo. Sem `id`, a pessoa foi digitada, e não escolhida na lista.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pessoa {
    pub id: Option<String>,
    pub nome: String,
    pub email: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Andamento {
    /// A primeira pergunta que ainda não foi respondida.
    pub passo: Passo,
    pub registro: Option<Registro>,
    pub pessoa: Option<Pessoa>,
    /// A máquina já estava pronta e alguém abriu o Preparar pelo menu: tudo se pergunta de novo.
    pub refazendo: bool,
}

/// De onde continuar, juntando o que foi anotado com o que a máquina diz.
pub fn retomar(guardado: Option<Andamento>, fatos: &Fatos) -> Andamento {
    let do_comeco = |refazendo| Andamento {
        refazendo,
        ..Andamento::default()
    };
    let Some(mut a) = guardado else {
        return do_comeco(fatos.preparada);
    };
    // Terminou, e a queda veio antes de apagar a anotação.
    if fatos.preparada && !a.refazendo && a.passo == Passo::Pronto {
        return do_comeco(true);
    }
    let Some(papel) = fatos.papel else {
        return do_comeco(a.refazendo);
    };
    if !a.refazendo {
        match (&fatos.no_tenancy, a.passo) {
            // Aprovada com a janela fechada: o ajudante guardou, e ninguém anotou.
            (NoTenancy::Sim(_), Passo::Registro) => a.registro = Some(Registro::Aprovado),
            (NoTenancy::Nao, Passo::Dono) if a.registro == Some(Registro::Aprovado) => {
                (a.passo, a.registro) = (Passo::Registro, None);
            }
            _ => {}
        }
    }
    if a.passo == Passo::Registro && a.registro.is_some() {
        a.passo = Passo::Dono;
    }
    if a.passo != Passo::Dono {
        return a;
    }
    if let (NoTenancy::Sim(Some(dono)), None, Papel::Notebook, false) =
        (&fatos.no_tenancy, &a.pessoa, papel, a.refazendo)
    {
        a.pessoa = Some(dono.clone());
    }
    if a.pessoa.as_ref().is_some_and(|p| fatos.tem_conta_de(p)) {
        a.pessoa = None;
        if papel == Papel::Notebook {
            a.passo = Passo::Pronto;
        }
    }
    a
}

impl Fatos {
    fn tem_conta_de(&self, p: &Pessoa) -> bool {
        login_para(&p.email).is_ok_and(|login| self.contas.contains(&login))
    }
}

/// O andamento em uso, sempre igual ao que está no disco.
pub struct Preparo {
    arquivo: PathBuf,
    atual: Mutex<Andamento>,
}

impl Preparo {
    pub fn em(arquivo: PathBuf) -> Preparo {
        Preparo {
            arquivo,
            atual: Mutex::default(),
        }
    }

    /// Lê o que ficou anotado. Só pergunta ao Tenancy quando a resposta muda a pergunta.
    pub fn comecar(&self, fatos: impl FnOnce(bool) -> Fatos) -> (Andamento, Fatos) {
        let guardado: Option<Andamento> = std::fs::read(&self.arquivo)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        let pergunta = guardado
            .as_ref()
            .is_some_and(|a| !a.refazendo && matches!(a.passo, Passo::Registro | Passo::Dono));
        let fatos = fatos(pergunta);
        let a = retomar(guardado, &fatos);
        *self.atual.lock().unwrap() = a.clone();
        (a, fatos)
    }

    pub fn avancar(&self, passo: Passo, registro: Option<Registro>) {
        self.mudar(|a| (a.passo, a.registro) = (passo, registro));
    }

    /// Antes de criar a conta, para a queda no meio saber de quem ela era. `None`: terminou, ou é outra.
    pub fn anotar_pessoa(&self, pessoa: Option<Pessoa>) {
        self.mudar(|a| a.pessoa = pessoa);
    }

    /// A máquina ficou pronta: não há mais para onde voltar.
    pub fn terminar(&self) {
        let _ = std::fs::remove_file(&self.arquivo);
    }

    fn mudar(&self, f: impl FnOnce(&mut Andamento)) {
        let mut a = self.atual.lock().unwrap();
        f(&mut a);
        let json = serde_json::to_vec(&*a).expect("o andamento sempre vira JSON");
        // Sem gravar, a pessoa segue: o pior que acontece é responder uma pergunta de novo.
        if let Err(e) = arquivo_privado::gravar(&self.arquivo, &json) {
            eprintln!("novasce-preparar: não anotou onde a pessoa está: {e}");
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ana() -> Pessoa {
        Pessoa {
            id: Some("u1".into()),
            nome: "Ana Exemplo".into(),
            email: "ana@exemplo.com".into(),
        }
    }

    fn fatos(papel: Option<Papel>) -> Fatos {
        Fatos {
            papel,
            preparada: false,
            no_tenancy: NoTenancy::NaoSei,
            contas: vec![],
        }
    }

    fn em(passo: Passo) -> Andamento {
        Andamento {
            passo,
            ..Andamento::default()
        }
    }

    /// Anota como a tela anota, "desliga" (só o arquivo sobra) e abre de novo.
    fn desligar_e_ligar(anotar: impl FnOnce(&Preparo), f: Fatos) -> Andamento {
        let d = tempfile::tempdir().unwrap();
        let arquivo = d.path().join("novasce/preparar.json");
        let antes = Preparo::em(arquivo.clone());
        antes.comecar(|_| fatos(None));
        anotar(&antes);
        drop(antes);
        Preparo::em(arquivo).comecar(|_| f).0
    }

    #[test]
    fn pergunta_1_volta_a_ela_mesmo_com_o_papel_ja_gravado() {
        // O ajudante grava o papel e depois liga o que é dele: a queda no meio pede para repetir.
        for papel in [None, Some(Papel::Autonoma)] {
            assert_eq!(desligar_e_ligar(|_| (), fatos(papel)), em(Passo::Papel));
        }
    }

    #[test]
    fn pergunta_2_volta_a_rede() {
        let a = desligar_e_ligar(
            |p| p.avancar(Passo::Rede, None),
            fatos(Some(Papel::Notebook)),
        );
        assert_eq!(a, em(Passo::Rede));
    }

    #[test]
    fn pergunta_3_volta_ao_codigo_e_nao_pede_de_novo_se_ja_foi_aprovada() {
        let no_codigo = |t: NoTenancy| {
            let mut f = fatos(Some(Papel::Notebook));
            f.no_tenancy = t;
            desligar_e_ligar(|p| p.avancar(Passo::Registro, None), f)
        };
        assert_eq!(no_codigo(NoTenancy::Nao), em(Passo::Registro));
        assert_eq!(no_codigo(NoTenancy::NaoSei), em(Passo::Registro));
        // A aprovação chegou com a janela fechada.
        let a = no_codigo(NoTenancy::Sim(None));
        assert_eq!(
            (a.passo, a.registro),
            (Passo::Dono, Some(Registro::Aprovado))
        );
    }

    #[test]
    fn pergunta_4_volta_a_ela_com_a_pessoa_que_ja_estava_escolhida() {
        let no_dono = |f: Fatos, pessoa: Option<Pessoa>| {
            desligar_e_ligar(
                |p| {
                    p.avancar(Passo::Dono, Some(Registro::Aprovado));
                    p.anotar_pessoa(pessoa);
                },
                f,
            )
        };
        let notebook = || fatos(Some(Papel::Notebook));
        assert_eq!(no_dono(notebook(), None).pessoa, None);
        // Antes de a conta nascer.
        let a = no_dono(notebook(), Some(ana()));
        assert_eq!((a.passo, a.pessoa), (Passo::Dono, Some(ana())));
        // O Tenancy já sabe de quem ela é e a conta não nasceu: só falta a senha.
        let mut f = notebook();
        f.no_tenancy = NoTenancy::Sim(Some(ana()));
        assert_eq!(no_dono(f.clone(), None).pessoa, Some(ana()));
        // A conta nasceu inteira e a queda veio antes de anotar: não se cria de novo.
        f.contas = vec!["ana".into()];
        assert_eq!(no_dono(f, Some(ana())).passo, Passo::Pronto);
        // Na TV e na que trabalha sozinha podem vir outras contas: fica na pergunta, sem ninguém preso.
        let mut f = fatos(Some(Papel::Sede));
        f.contas = vec!["ana".into()];
        let a = no_dono(f, Some(ana()));
        assert_eq!((a.passo, a.pessoa), (Passo::Dono, None));
    }

    #[test]
    fn tudo_pronto_volta_a_ele_ate_a_maquina_ser_marcada() {
        let pronto = |p: &Preparo| p.avancar(Passo::Pronto, Some(Registro::Depois));
        let mut f = fatos(Some(Papel::Sede));
        assert_eq!(desligar_e_ligar(pronto, f.clone()).passo, Passo::Pronto);
        f.preparada = true;
        assert_eq!(desligar_e_ligar(pronto, f).passo, Passo::Papel);
    }

    #[test]
    fn registro_que_o_tenancy_nao_reconhece_mais_volta_ao_codigo() {
        let mut f = fatos(Some(Papel::Notebook));
        f.no_tenancy = NoTenancy::Nao;
        let no_dono = |r| {
            let f = f.clone();
            desligar_e_ligar(move |p| p.avancar(Passo::Dono, Some(r)), f)
        };
        assert_eq!(no_dono(Registro::Aprovado), em(Passo::Registro));
        // Quem deixou para depois segue de onde estava.
        assert_eq!(no_dono(Registro::Depois).passo, Passo::Dono);
    }

    #[test]
    fn maquina_pronta_aberta_pelo_menu_pergunta_tudo_e_nao_usa_o_registro_antigo() {
        let mut f = fatos(Some(Papel::Notebook));
        f.preparada = true;
        f.no_tenancy = NoTenancy::Sim(Some(ana()));
        f.contas = vec!["ana".into()];
        let a = retomar(None, &f);
        assert!(a.refazendo && a.passo == Passo::Papel);
        for passo in [Passo::Registro, Passo::Dono, Passo::Pronto] {
            let guardado = Andamento {
                passo,
                refazendo: true,
                ..Andamento::default()
            };
            assert_eq!(retomar(Some(guardado.clone()), &f), guardado);
        }
    }

    #[test]
    fn sem_papel_no_disco_ou_com_o_arquivo_estragado_comeca_de_novo() {
        assert_eq!(
            retomar(Some(em(Passo::Dono)), &fatos(None)),
            em(Passo::Papel)
        );
        let d = tempfile::tempdir().unwrap();
        let arquivo = d.path().join("preparar.json");
        std::fs::write(&arquivo, "{\"passo\":").unwrap();
        let (a, _) = Preparo::em(arquivo).comecar(|_| fatos(None));
        assert_eq!(a, Andamento::default());
    }

    #[test]
    fn so_pergunta_ao_tenancy_quando_isso_muda_a_pergunta_e_o_arquivo_e_so_da_conta() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let arquivo = d.path().join("preparar.json");
        let p = Preparo::em(arquivo.clone());
        for (passo, pergunta) in [
            (Passo::Rede, false),
            (Passo::Registro, true),
            (Passo::Dono, true),
            (Passo::Pronto, false),
        ] {
            p.avancar(passo, None);
            p.comecar(|perguntou| {
                assert_eq!(perguntou, pergunta, "{passo:?}");
                fatos(Some(Papel::Sede))
            });
        }
        let modo = std::fs::metadata(&arquivo).unwrap().permissions().mode();
        assert_eq!(modo & 0o777, 0o600);
        p.terminar();
        assert!(!arquivo.exists());
    }
}
