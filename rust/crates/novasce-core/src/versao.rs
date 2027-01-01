//! As versões guardadas nesta máquina, e o registro da busca automática segurada depois de uma volta.
//! Quem muda é o `novasce-helper`; as telas só leem. Ler `docs/voltar-versao.md`.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// No `/var`, que é um só para todas as versões: a de antes e a nova leem o mesmo registro.
pub const SEGURA: &str = "/var/lib/novasce-versao/segura.json";
/// Existe só na versão que tem esta tela. É por ela que se sabe o que a versão de antes entende.
pub const SERVICO: &str = "usr/lib/systemd/system/novasce-versao.service";
/// A partir daqui a tela e o aviso lembram que a máquina está sem atualização do sistema.
pub const DIAS_ATE_LEMBRAR: i64 = 14;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardada {
    pub versao: Option<String>,
    quando: i64,
    /// Onde ela mora, a partir da raiz do disco.
    pub pasta: PathBuf,
}

impl Guardada {
    /// O número da versão; sem ele, o nome da pasta, que também só serve a ela.
    pub fn nome(&self) -> String {
        self.versao.clone().unwrap_or_else(|| {
            let pasta = self.pasta.file_name().unwrap_or_default();
            pasta.to_string_lossy().chars().take(12).collect()
        })
    }
}

/// As três que interessam, na mesma conta do bootc (`status.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versoes {
    pub atual: Guardada,
    /// Para onde o `bootc rollback` leva: a primeira da lista que não é a ligada nem a preparada.
    pub outra: Option<Guardada>,
    pub preparada: Option<Guardada>,
    /// A outra já está na frente: ela entra no próximo reinício. Pedir de novo desfaz.
    pub pedida: bool,
}

#[derive(Deserialize)]
struct Status {
    deployments: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    booted: bool,
    #[serde(default)]
    staged: bool,
    #[serde(default)]
    osname: String,
    #[serde(default)]
    checksum: String,
    #[serde(default)]
    serial: i64,
    version: Option<String>,
    #[serde(default)]
    timestamp: i64,
}

impl Item {
    fn guardada(&self) -> Guardada {
        Guardada {
            versao: self.version.clone().filter(|v| !v.is_empty()),
            quando: self.timestamp,
            pasta: Path::new("/sysroot/ostree/deploy")
                .join(&self.osname)
                .join("deploy")
                .join(format!("{}.{}", self.checksum, self.serial)),
        }
    }
}

/// Entrada: `rpm-ostree status --json`.
pub fn ler(json: &str) -> Result<Versoes, String> {
    let status: Status = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let ligada = status
        .deployments
        .iter()
        .position(|d| d.booted)
        .ok_or("nenhuma versão ligada")?;
    let atual = &status.deployments[ligada];
    let mesmas = |d: &&(usize, &Item)| d.1.osname == atual.osname && !d.1.booted;
    let todas: Vec<(usize, &Item)> = status.deployments.iter().enumerate().collect();
    let outra = todas.iter().filter(mesmas).find(|(_, d)| !d.staged);
    Ok(Versoes {
        atual: atual.guardada(),
        outra: outra.map(|(_, d)| d.guardada()),
        preparada: todas
            .iter()
            .filter(mesmas)
            .find(|(_, d)| d.staged)
            .map(|(_, d)| d.guardada()),
        pedida: outra.is_some_and(|(lugar, _)| *lugar < ligada),
    })
}

fn partes(versao: &str) -> Option<Vec<u32>> {
    versao.split('.').map(|p| p.parse().ok()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Antes,
    Nova,
    /// A mesma versão guardada duas vezes (um ajuste do sistema cria outra cópia): ir para ela não muda nada.
    Igual,
}

impl Versoes {
    /// A outra é a de antes ou a nova? Pelo número; sem ele, pela data em que foi montada.
    pub fn lado(&self) -> Option<Lado> {
        let outra = self.outra.as_ref()?;
        let ordem = match (&outra.versao, &self.atual.versao) {
            (Some(a), Some(b)) if a == b => std::cmp::Ordering::Equal,
            (Some(a), Some(b)) => match (partes(a), partes(b)) {
                (Some(a), Some(b)) => a.cmp(&b),
                _ => outra.quando.cmp(&self.atual.quando),
            },
            _ => outra.quando.cmp(&self.atual.quando),
        };
        Some(match ordem {
            std::cmp::Ordering::Less => Lado::Antes,
            std::cmp::Ordering::Equal => Lado::Igual,
            std::cmp::Ordering::Greater => Lado::Nova,
        })
    }
}

/// A busca por versão nova do sistema está parada porque alguém voltou de versão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segura {
    /// A versão em que a máquina fica.
    pub antes: String,
    /// A versão de que a pessoa saiu.
    pub nova: String,
    pub desde: i64,
}

impl Segura {
    pub fn ler(caminho: &Path) -> Option<Segura> {
        serde_json::from_str(&std::fs::read_to_string(caminho).ok()?).ok()
    }

    /// Só vale na versão para onde se voltou: em qualquer outra, alguém já decidiu.
    pub fn vale_em(&self, v: &Versoes) -> bool {
        self.antes == v.atual.nome()
    }

    pub fn dias(&self, agora: i64) -> i64 {
        (agora - self.desde).max(0) / 86_400
    }

    pub fn hora_de_lembrar(&self, agora: i64) -> bool {
        self.dias(agora) >= DIAS_ATE_LEMBRAR
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn d(versao: &str, extra: &str) -> String {
        format!(
            r#"{{"osname":"default","checksum":"c{versao}","serial":0,"version":"{versao}","timestamp":1{extra}}}"#
        )
    }
    fn lista(itens: &[String]) -> Versoes {
        ler(&format!(r#"{{"deployments":[{}]}}"#, itens.join(","))).unwrap()
    }
    const LIGADA: &str = r#","booted":true"#;
    const PREPARADA: &str = r#","staged":true"#;

    #[test]
    fn os_quatro_casos_da_lista() {
        let so = lista(&[d("2026.11.28.1", LIGADA)]);
        assert_eq!(
            (so.outra.is_none(), so.pedida, so.lado()),
            (true, false, None)
        );

        let duas = lista(&[d("2026.11.28.1", LIGADA), d("2026.11.21.1", "")]);
        assert_eq!(duas.outra.as_ref().unwrap().nome(), "2026.11.21.1");
        assert_eq!((duas.pedida, duas.lado()), (false, Some(Lado::Antes)));
        assert_eq!(
            duas.outra.unwrap().pasta,
            Path::new("/sysroot/ostree/deploy/default/deploy/c2026.11.21.1.0")
        );

        let tres = lista(&[
            d("2026.12.5.1", PREPARADA),
            d("2026.11.28.1", LIGADA),
            d("2026.11.21.1", ""),
        ]);
        assert_eq!(tres.preparada.as_ref().unwrap().nome(), "2026.12.5.1");
        assert_eq!(tres.outra.as_ref().unwrap().nome(), "2026.11.21.1");
        assert!(!tres.pedida);

        let pedida = lista(&[d("2026.11.21.1", ""), d("2026.11.28.1", LIGADA)]);
        assert_eq!((pedida.pedida, pedida.lado()), (true, Some(Lado::Antes)));
    }

    #[test]
    fn depois_de_voltar_a_outra_e_a_nova_e_dez_vem_depois_de_nove() {
        let v = lista(&[d("2026.11.28.9", LIGADA), d("2026.11.28.10", "")]);
        assert_eq!(v.lado(), Some(Lado::Nova));
        let igual = lista(&[d("2026.11.28.9", LIGADA), d("2026.11.28.9", "")]);
        assert_eq!(igual.lado(), Some(Lado::Igual));
    }

    #[test]
    fn sem_numero_vale_a_data_e_o_nome_e_o_da_pasta() {
        let v = ler(r#"{"deployments":[
            {"booted":true,"osname":"o","checksum":"aaaabbbbccccdddd","serial":1,"timestamp":50},
            {"osname":"o","checksum":"eeee","serial":0,"timestamp":20},
            {"osname":"outro","checksum":"ffff","serial":0,"timestamp":90}]}"#)
        .unwrap();
        assert_eq!(v.lado(), Some(Lado::Antes));
        assert_eq!(v.atual.nome(), "aaaabbbbcccc");
        assert_eq!(v.outra.unwrap().nome(), "eeee.0");
    }

    #[test]
    fn sem_versao_ligada_ou_sem_json_e_erro() {
        assert!(ler(r#"{"deployments":[]}"#).is_err());
        assert!(ler("lixo").is_err());
    }

    #[test]
    fn o_registro_so_vale_na_versao_de_antes_e_lembra_no_14o_dia() {
        let s = Segura {
            antes: "2026.11.21.1".into(),
            nova: "2026.11.28.1".into(),
            desde: 1000,
        };
        assert!(s.vale_em(&lista(&[d("2026.11.21.1", LIGADA)])));
        assert!(!s.vale_em(&lista(&[d("2026.11.28.1", LIGADA)])));
        assert!(!s.hora_de_lembrar(1000 + 14 * 86_400 - 1));
        assert!(s.hora_de_lembrar(1000 + 14 * 86_400));
        assert_eq!(s.dias(0), 0);
    }

    #[test]
    fn registro_ausente_ou_quebrado_nao_segura_a_tela() {
        let pasta = tempfile::tempdir().unwrap();
        let p = pasta.path().join("segura.json");
        assert_eq!(Segura::ler(&p), None);
        std::fs::write(&p, "{").unwrap();
        assert_eq!(Segura::ler(&p), None);
    }
}
