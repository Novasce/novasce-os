//! Quem está usando, se administra a máquina e se o Meu dia abre ao chegar.
use crate::falha::{Falha, Sistema, Tipo};
use novasce_casa::nucleo::{ler_papel, Papel, CAMINHO_PAPEL};
use novasce_casa::{caminhos::Caminhos, preferencias};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoConta {
    pub nome: String,
    pub usuario: String,
    pub administra: bool,
    /// A conta da Sala não é de ninguém: não tem Meu dia nem muda a rede.
    pub da_sala: bool,
    pub meu_dia: bool,
    /// "Perguntar à IA pela busca". `None`: nesta conta não existe, e a tela não fala nisso.
    pub pergunta_ia: Option<bool>,
}

/// Só existe na busca da cara nova, numa conta de pessoa. Quem confere de novo, a cada pergunta, é o `tarefas.py` da busca.
fn tem_pergunta(raiz: &Path, c: &Caminhos, usuario: &str, conta_da_sala: &str) -> bool {
    let papel = ler_papel(&raiz.join(CAMINHO_PAPEL.trim_start_matches('/')));
    matches!(papel, Some(Papel::Sede | Papel::Notebook))
        && ![conta_da_sala, "sede", "agentes"].contains(&usuario)
        && c.estado_novasce().join("cara/antes/guardado.json").exists()
}

/// O nome do cadastro da conta; sem ele, o de entrar.
fn nome_do_cadastro(passwd: &str, usuario: &str) -> String {
    let nome = passwd
        .trim()
        .split(':')
        .nth(4)
        .and_then(|g| g.split(',').next())
        .unwrap_or_default()
        .trim();
    if nome.is_empty() { usuario } else { nome }.to_string()
}

/// Administra a máquina quem está no `wheel`.
pub fn administra(s: &dyn Sistema, usuario: &str) -> Result<bool, String> {
    let grupos = s.rodar(&["id", "-nG", usuario])?;
    Ok(grupos.split_whitespace().any(|g| g == "wheel"))
}

pub fn ler(
    s: &dyn Sistema,
    c: &Caminhos,
    usuario: &str,
    conta_da_sala: &str,
    raiz: &Path,
) -> Result<EstadoConta, Falha> {
    let falhou = |_| {
        Falha::nova(
            Tipo::SemServico,
            "O sistema não disse de quem é esta conta. Nada mudou nela. Tente de novo.",
        )
    };
    let administra = administra(s, usuario).map_err(falhou)?;
    let cadastro = s.rodar(&["getent", "passwd", usuario]).map_err(falhou)?;
    let p = preferencias::ler(c);
    Ok(EstadoConta {
        nome: nome_do_cadastro(&cadastro, usuario),
        usuario: usuario.into(),
        administra,
        da_sala: usuario == conta_da_sala,
        meu_dia: p.manha,
        pergunta_ia: tem_pergunta(raiz, c, usuario, conta_da_sala).then_some(p.pergunta_ia),
    })
}

/// A mesma preferência que o Começar grava e que a barra lê a cada chegada.
pub fn meu_dia(c: &Caminhos, ligado: bool) -> Result<(), Falha> {
    guardar(c, |p| p.manha = ligado)
}

/// Por pessoa, e desligado de fábrica. Vale na próxima vez que a busca abrir.
pub fn pergunta_ia(c: &Caminhos, ligado: bool) -> Result<(), Falha> {
    guardar(c, |p| p.pergunta_ia = ligado)
}

fn guardar(c: &Caminhos, muda: impl FnOnce(&mut preferencias::Preferencias)) -> Result<(), Falha> {
    let mut p = preferencias::ler(c);
    muda(&mut p);
    preferencias::gravar(c, &p).map_err(|_| {
        Falha::nova(
            Tipo::NaoDeu,
            "A escolha não foi guardada. Ficou como estava.",
        )
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::falha::falso::Falso;

    fn sistema(grupos: &'static str) -> Falso {
        Falso::novo(move |a| match a[0] {
            "id" => Ok(grupos.into()),
            _ => Ok("ana:x:1001:1001:Ana Exemplo,,,:/home/ana:/bin/bash\n".into()),
        })
    }

    #[test]
    fn diz_o_nome_e_se_administra() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        let e = ler(
            &sistema("ana wheel\n"),
            &c,
            "ana",
            "sede",
            Path::new("/nao-existe"),
        )
        .unwrap();
        assert_eq!((e.nome.as_str(), e.administra), ("Ana Exemplo", true));
        assert!(e.meu_dia && !e.da_sala);
        // Grupo com nome parecido não administra.
        assert!(
            !ler(
                &sistema("ana wheelhouse\n"),
                &c,
                "ana",
                "sede",
                Path::new("/nao-existe")
            )
            .unwrap()
            .administra
        );
        assert_eq!(
            nome_do_cadastro("ana:x:1:1::/home/ana:/bin/bash", "ana"),
            "ana"
        );
        assert!(
            ler(
                &sistema("sede"),
                &c,
                "sede",
                "sede",
                Path::new("/nao-existe")
            )
            .unwrap()
            .da_sala
        );
    }

    #[test]
    fn meu_dia_liga_e_desliga_onde_a_barra_le() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        meu_dia(&c, false).unwrap();
        assert!(!preferencias::ler(&c).manha);
        meu_dia(&c, true).unwrap();
        assert!(preferencias::ler(&c).manha);
    }

    #[test]
    fn a_pergunta_a_ia_vem_desligada_e_so_existe_para_pessoa_com_a_cara_nova() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        let papel = |p: &str| {
            std::fs::create_dir_all(d.path().join("etc/novasce")).unwrap();
            std::fs::write(d.path().join("etc/novasce/papel"), p).unwrap();
        };
        let ve = |usuario: &str| {
            ler(&sistema(""), &c, usuario, "tv", d.path())
                .unwrap()
                .pergunta_ia
        };
        papel("notebook\n");
        assert_eq!(ve("ana"), None, "sem a cara nova");
        let cara = c.estado_novasce().join("cara/antes");
        std::fs::create_dir_all(&cara).unwrap();
        std::fs::write(cara.join("guardado.json"), "{}").unwrap();
        assert_eq!(ve("ana"), Some(false));
        pergunta_ia(&c, true).unwrap();
        assert_eq!(ve("ana"), Some(true));
        assert!(preferencias::ler(&c).manha, "o Meu dia não muda junto");
        for outra in ["tv", "sede", "agentes"] {
            assert_eq!(ve(outra), None, "{outra}");
        }
        papel("autonoma\n");
        assert_eq!(ve("ana"), None, "na que trabalha sozinha");
    }

    #[test]
    fn sem_onde_gravar_diz_que_ficou_como_estava() {
        let d = tempfile::tempdir().unwrap();
        let c = Caminhos::em(d.path());
        // Um arquivo no lugar da pasta de configuração.
        std::fs::create_dir_all(&c.casa).unwrap();
        std::fs::write(&c.config, "").unwrap();
        assert!(meu_dia(&c, false)
            .unwrap_err()
            .mensagem
            .contains("Ficou como estava"));
    }
}
