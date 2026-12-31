//! A Loja: os aplicativos escolhidos pela casa, instalados e abertos só na conta da pessoa.
//! O que está em curso mora aqui, e não na tela: fechar a janela no meio não para nem esconde uma instalação.
use crate::abrir;
use crate::config_casa::{ConfigCasa, SecaoLoja};
use crate::flatpak::{self, Motivo};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Estado {
    Disponivel,
    Instalando,
    Instalado,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Aplicativo {
    pub id: String,
    pub estado: Estado,
    /// Por que a última tentativa parou.
    pub motivo: Option<Motivo>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Visao {
    pub rede: bool,
    pub aplicativos: Vec<Aplicativo>,
}

/// O que a Loja pede à máquina.
pub trait Maquina: Send + Sync {
    /// Um nome por linha, da máquina e da conta.
    fn instalados(&self) -> String;
    fn rede(&self) -> bool;
    fn instalar(&self, id: &str) -> Result<(), String>;
    fn abrir(&self, id: &str) -> Result<(), String>;
}

pub struct EstaMaquina;

impl Maquina for EstaMaquina {
    fn instalados(&self) -> String {
        flatpak::listar()
    }
    fn rede(&self) -> bool {
        let dito = Command::new("nmcli")
            .args(["-t", "-f", "CONNECTIVITY", "general"])
            .output()
            .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
            .unwrap_or_default();
        tem_rede(&dito)
    }
    fn instalar(&self, id: &str) -> Result<(), String> {
        flatpak::instalar(id)
    }
    fn abrir(&self, id: &str) -> Result<(), String> {
        abrir::rodar_solto(&["flatpak", "run", id])
    }
}

/// Na dúvida (sem o NetworkManager, ou com a conferência dele desligada), há rede: quem decide é a instalação.
fn tem_rede(conectividade: &str) -> bool {
    !matches!(conectividade.trim(), "none" | "limited" | "portal")
}

enum EmCurso {
    Instalando,
    Parou(Motivo),
}

pub struct Loja {
    secao: SecaoLoja,
    maquina: Box<dyn Maquina>,
    em_curso: Mutex<HashMap<String, EmCurso>>,
    /// Uma instalação por vez: a segunda espera a primeira.
    vez: Mutex<()>,
}

impl Loja {
    pub fn da_imagem() -> Loja {
        Loja::nova(ConfigCasa::da_imagem().loja, Box::new(EstaMaquina))
    }

    pub fn nova(secao: SecaoLoja, maquina: Box<dyn Maquina>) -> Loja {
        Loja {
            secao,
            maquina,
            em_curso: Mutex::default(),
            vez: Mutex::default(),
        }
    }

    /// O nome que vai ao comando é o da lista da imagem, nunca o que chegou.
    fn escolhido(&self, id: &str) -> Result<&str, String> {
        self.secao
            .aplicativos
            .iter()
            .find(|a| *a == id)
            .map(String::as_str)
            .ok_or_else(|| "Este aplicativo não está entre os escolhidos pela casa.".into())
    }

    fn instalado(&self, id: &str) -> bool {
        self.maquina.instalados().lines().any(|l| l.trim() == id)
    }

    pub fn visao(&self) -> Visao {
        // O curso primeiro: quem acaba entre uma leitura e outra já aparece na lista de instalados.
        let curso: HashMap<String, Option<Motivo>> = self
            .em_curso
            .lock()
            .unwrap()
            .iter()
            .map(|(id, c)| match c {
                EmCurso::Instalando => (id.clone(), None),
                EmCurso::Parou(m) => (id.clone(), Some(*m)),
            })
            .collect();
        let presentes = self.maquina.instalados();
        let aplicativos = self
            .secao
            .aplicativos
            .iter()
            .map(|id| {
                let (estado, motivo) = if presentes.lines().any(|l| l.trim() == id) {
                    (Estado::Instalado, None)
                } else {
                    match curso.get(id) {
                        Some(None) => (Estado::Instalando, None),
                        Some(motivo) => (Estado::Disponivel, *motivo),
                        None => (Estado::Disponivel, None),
                    }
                };
                Aplicativo {
                    id: id.clone(),
                    estado,
                    motivo,
                }
            })
            .collect();
        Visao {
            rede: self.maquina.rede(),
            aplicativos,
        }
    }

    /// Reserva o lugar, para a tela já mostrar "Instalando". `false`: já estava em curso, não há o que fazer.
    pub fn comecar(&self, id: &str) -> Result<bool, String> {
        let id = self.escolhido(id)?;
        let mut curso = self.em_curso.lock().unwrap();
        if matches!(curso.get(id), Some(EmCurso::Instalando)) {
            return Ok(false);
        }
        curso.insert(id.into(), EmCurso::Instalando);
        Ok(true)
    }

    /// Instala de fato, e só volta no fim. Depois do `comecar`.
    pub fn terminar(&self, id: &str) {
        let Ok(id) = self.escolhido(id) else { return };
        let _vez = self.vez.lock().unwrap_or_else(|e| e.into_inner());
        // Já instalado por outro caminho não é erro: vira "Abrir".
        let parou = if self.instalado(id) {
            None
        } else {
            match self.maquina.instalar(id) {
                _ if self.instalado(id) => None,
                Ok(()) => Some(Motivo::Outro),
                Err(dito) => Some(match flatpak::motivo(&dito) {
                    Motivo::Outro if !self.maquina.rede() => Motivo::Rede,
                    m => m,
                }),
            }
        };
        let mut curso = self.em_curso.lock().unwrap();
        match parou {
            Some(m) => curso.insert(id.into(), EmCurso::Parou(m)),
            None => curso.remove(id),
        };
    }

    pub fn instalando(&self) -> bool {
        self.em_curso
            .lock()
            .unwrap()
            .values()
            .any(|c| matches!(c, EmCurso::Instalando))
    }

    pub fn abrir(&self, id: &str) -> Result<(), String> {
        let id = self.escolhido(id)?;
        if !self.instalado(id) {
            return Err("Este aplicativo não está mais neste computador.".into());
        }
        self.maquina.abrir(id)
    }

    /// A loja completa do sistema, para o que não está entre os escolhidos.
    pub fn abrir_completa(&self) -> Result<(), String> {
        let casa = std::env::var("HOME").unwrap_or_default();
        let pastas = [
            PathBuf::from("/usr/share/applications"),
            PathBuf::from("/var/lib/flatpak/exports/share/applications"),
            Path::new(&casa).join(".local/share/flatpak/exports/share/applications"),
        ];
        let arquivo = achar(&self.secao.completa, &pastas).ok_or("nenhuma loja instalada")?;
        abrir::rodar_solto(&["kioclient", "exec", &arquivo.to_string_lossy()])
    }
}

fn achar(ids: &[String], pastas: &[PathBuf]) -> Option<PathBuf> {
    ids.iter()
        .flat_map(|id| pastas.iter().map(move |p| p.join(format!("{id}.desktop"))))
        .find(|a| a.exists())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::Arc;

    const ZOOM: &str = "us.zoom.Zoom";

    #[derive(Default)]
    struct Falsa {
        presentes: Mutex<Vec<String>>,
        feito: Mutex<Vec<String>>,
        falha: Option<&'static str>,
        sem_rede: bool,
    }
    struct Emprestada(Arc<Falsa>);
    impl Maquina for Emprestada {
        fn instalados(&self) -> String {
            self.0.presentes.lock().unwrap().join("\n")
        }
        fn rede(&self) -> bool {
            !self.0.sem_rede
        }
        fn instalar(&self, id: &str) -> Result<(), String> {
            self.0.feito.lock().unwrap().push(format!("instalar {id}"));
            if let Some(f) = self.0.falha {
                return Err(f.into());
            }
            self.0.presentes.lock().unwrap().push(id.into());
            Ok(())
        }
        fn abrir(&self, id: &str) -> Result<(), String> {
            self.0.feito.lock().unwrap().push(format!("abrir {id}"));
            Ok(())
        }
    }

    fn loja(f: Falsa) -> (Loja, Arc<Falsa>) {
        let f = Arc::new(f);
        let secao = SecaoLoja {
            aplicativos: vec![ZOOM.into(), "com.bitwarden.desktop".into()],
            completa: vec![],
        };
        (Loja::nova(secao, Box::new(Emprestada(f.clone()))), f)
    }
    fn zoom(l: &Loja) -> (Estado, Option<Motivo>) {
        let a = l.visao().aplicativos.remove(0);
        assert_eq!(a.id, ZOOM);
        (a.estado, a.motivo)
    }

    #[test]
    fn instalar_e_abrir_em_dois_toques() {
        let (l, f) = loja(Falsa::default());
        assert_eq!(zoom(&l), (Estado::Disponivel, None));
        assert_eq!(l.comecar(ZOOM), Ok(true));
        assert_eq!(zoom(&l), (Estado::Instalando, None));
        assert!(l.instalando());
        assert_eq!(
            l.comecar(ZOOM),
            Ok(false),
            "o segundo toque não instala de novo"
        );
        l.terminar(ZOOM);
        assert_eq!(zoom(&l), (Estado::Instalado, None));
        assert!(!l.instalando());
        l.abrir(ZOOM).unwrap();
        assert_eq!(
            *f.feito.lock().unwrap(),
            ["instalar us.zoom.Zoom", "abrir us.zoom.Zoom"]
        );
    }

    #[test]
    fn nome_de_fora_nunca_chega_ao_comando() {
        let (l, f) = loja(Falsa::default());
        for id in [
            "org.outro.App",
            "us.zoom.Zoom ",
            "us.zoom.Zoom; id",
            "--system",
            "",
        ] {
            assert!(l.comecar(id).is_err(), "{id}");
            l.terminar(id);
            assert!(l.abrir(id).is_err(), "{id}");
        }
        assert!(f.feito.lock().unwrap().is_empty());
        assert!(!l.instalando());
    }

    #[test]
    fn ja_instalado_vira_abrir_sem_instalar_de_novo() {
        let (l, f) = loja(Falsa::default());
        l.comecar(ZOOM).unwrap();
        f.presentes.lock().unwrap().push(ZOOM.into());
        l.terminar(ZOOM);
        assert_eq!(zoom(&l), (Estado::Instalado, None));
        assert!(f.feito.lock().unwrap().is_empty());
    }

    #[test]
    fn cada_falha_diz_o_motivo_e_deixa_tentar_de_novo() {
        for (falha, sem_rede, motivo) in [
            (
                "error: Not enough disk space to complete this operation",
                false,
                Motivo::Espaco,
            ),
            (
                "error: While fetching https://x: [6] Couldn't resolve host name",
                false,
                Motivo::Rede,
            ),
            (
                "error: No remote refs found for 'flathub'",
                true,
                Motivo::Rede,
            ),
            ("error: outra coisa", false, Motivo::Outro),
        ] {
            let (l, _) = loja(Falsa {
                falha: Some(falha),
                sem_rede,
                ..Falsa::default()
            });
            l.comecar(ZOOM).unwrap();
            l.terminar(ZOOM);
            assert_eq!(zoom(&l), (Estado::Disponivel, Some(motivo)), "{falha}");
            assert_eq!(l.visao().rede, !sem_rede);
            assert_eq!(l.comecar(ZOOM), Ok(true));
            assert_eq!(zoom(&l), (Estado::Instalando, None));
        }
    }

    #[test]
    fn abrir_o_que_saiu_da_maquina_nao_finge_que_abriu() {
        let (l, f) = loja(Falsa::default());
        assert!(l.abrir(ZOOM).is_err());
        assert!(f.feito.lock().unwrap().is_empty());
    }

    #[test]
    fn rede_so_falta_quando_a_maquina_diz() {
        for (dito, tem) in [
            ("full\n", true),
            ("unknown\n", true),
            ("", true),
            ("none\n", false),
            ("limited\n", false),
            ("portal\n", false),
        ] {
            assert_eq!(tem_rede(dito), tem, "{dito}");
        }
    }

    #[test]
    fn a_loja_completa_e_a_primeira_que_existir() {
        let t = tempfile::tempdir().unwrap();
        let pastas = [t.path().join("a"), t.path().join("b")];
        let ids = [
            "io.github.kolunmi.Bazaar".to_string(),
            "org.kde.discover".to_string(),
        ];
        assert_eq!(achar(&ids, &pastas), None);
        for p in &pastas {
            std::fs::create_dir(p).unwrap();
        }
        let discover = pastas[0].join("org.kde.discover.desktop");
        std::fs::write(&discover, "").unwrap();
        assert_eq!(achar(&ids, &pastas), Some(discover));
        let bazaar = pastas[1].join("io.github.kolunmi.Bazaar.desktop");
        std::fs::write(&bazaar, "").unwrap();
        assert_eq!(achar(&ids, &pastas), Some(bazaar));
    }

    #[test]
    fn a_lista_da_imagem_so_tem_nome_valido() {
        let texto = include_str!("../../../../system_files/usr/share/novasce/apps.toml");
        let s = ConfigCasa::de_textos(&[texto]).unwrap().loja;
        assert!(s.aplicativos.iter().any(|a| a == ZOOM));
        assert!(s
            .aplicativos
            .iter()
            .chain(&s.completa)
            .all(|a| flatpak::id_valido(a)));
        assert!(!s.completa.is_empty());
    }
}
