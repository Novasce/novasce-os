//! As versões guardadas nesta máquina, e o registro da busca automática segurada depois de uma volta.
//! Quem muda é o `novasce-helper`; as telas só leem. Ler `docs/voltar-versao.md`.
use crate::contrato::Papel;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// No `/var`, que é um só para todas as versões: a de antes e a nova leem o mesmo registro.
pub const SEGURA: &str = "/var/lib/novasce-versao/segura.json";
/// Qual versão está com as contas e as senhas em dia. Também no `/var`, e não some quando a busca se solta.
pub const CONTAS: &str = "/var/lib/novasce-versao/contas.json";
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
    /// O que a distingue até de outra cópia da mesma versão.
    pub fn id(&self) -> String {
        self.pasta.to_string_lossy().into_owned()
    }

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
    /// O `id` de todas as que têm `/etc` próprio: a preparada só ganha o dela quando a máquina desliga.
    pub guardadas: Vec<String>,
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
        guardadas: todas
            .iter()
            .filter(|(_, d)| !d.staged && d.osname == atual.osname)
            .map(|(_, d)| d.guardada().id())
            .collect(),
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

/// Na Sala e na máquina que trabalha sozinha ninguém vê o lembrete: lá a busca se solta sozinha no prazo.
pub fn tem_prazo(papel: Option<Papel>) -> bool {
    papel.is_some_and(Papel::roda_agentes)
}

/// Quem entra na máquina: nem serviço, nem conta do sistema. Entrada: um `passwd`.
pub fn contas_de_gente(passwd: &str) -> Vec<String> {
    passwd
        .lines()
        .filter_map(|l| {
            let mut campos = l.split(':');
            let login = campos.next()?;
            let uid: u32 = campos.nth(1)?.parse().ok()?;
            (1000..=60_000).contains(&uid).then(|| login.to_string())
        })
        .collect()
}

/// Cada versão tem o seu `/etc`. Só a que está em dia leva as contas e as senhas para a outra: a que ligou
/// por fora dos Ajustes (`bootc rollback`, menu de ligar) está com as da última vez, e apagaria as novas.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Contas {
    /// O `id` da versão em dia, e o número dela para a tela.
    pub em_dia: String,
    pub versao: String,
    /// As que já ligaram: a que não está aqui nasceu de uma atualização, com as contas da que estava ligada.
    pub ligadas: Vec<String>,
    /// O resumo das contas de cada versão quando se soube dela pela última vez. Outro agora: alguém a usou
    /// sem ninguém anotar. É só um número, do qual não se volta às contas nem às senhas.
    pub resumos: BTreeMap<String, String>,
    /// As contas já foram para a outra, e vão de novo ao desligar.
    pub levou: Option<Levou>,
    /// Há na outra versão conta (ou senha, se a em dia é ela) que só existe lá: a busca a levaria embora.
    pub falta: bool,
    /// A ligada está em dia, e a outra teve conta ou senha mudada depois da última vez que as daqui foram.
    pub mudou_la: bool,
    /// Em que versão alguém mandou voltar a buscar: nela a busca não se segura de novo sozinha.
    pub soltou_em: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Levou {
    pub para: String,
    /// De que partida da máquina foi o pedido (`boot_id`).
    pub partida: String,
    /// O resumo das contas que foram.
    pub resumo: String,
}

impl Contas {
    pub fn ler(caminho: &Path) -> Option<Contas> {
        let c: Contas = serde_json::from_str(&std::fs::read_to_string(caminho).ok()?).ok()?;
        (!c.em_dia.is_empty()).then_some(c)
    }

    /// As contas em dia estão em outra versão guardada: qual.
    pub fn em_outra(&self, v: &Versoes) -> Option<&str> {
        (self.em_dia != v.atual.id() && v.guardadas.contains(&self.em_dia))
            .then_some(self.versao.as_str())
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
        // A preparada ainda não tem contas.
        assert_eq!(
            tres.guardadas,
            [tres.atual.id(), tres.outra.as_ref().unwrap().id()]
        );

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

    #[test]
    fn diz_que_versao_esta_com_as_contas_em_dia() {
        let v = lista(&[d("2026.11.28.1", ""), d("2026.11.21.1", LIGADA)]);
        let mut c = Contas {
            em_dia: v.outra.as_ref().unwrap().id(),
            versao: "2026.11.28.1".into(),
            ..Contas::default()
        };
        assert_eq!(c.em_outra(&v), Some("2026.11.28.1"));
        c.em_dia = v.atual.id();
        assert_eq!(c.em_outra(&v), None);
        // A que estava em dia não existe mais: não há o que proteger.
        c.em_dia = "sumiu".into();
        assert_eq!(c.em_outra(&v), None);

        let pasta = tempfile::tempdir().unwrap();
        let p = pasta.path().join("contas.json");
        std::fs::write(&p, serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(Contas::ler(&p), Some(c));
        std::fs::write(&p, "{}").unwrap();
        assert_eq!(Contas::ler(&p), None);
    }

    #[test]
    fn conta_de_gente_nao_e_a_do_sistema() {
        let p = "root:x:0:0::/root:/bin/bash\nana:x:1000:1000::/home/ana:/bin/bash\nnobody:x:65534:65534::/:/sbin/nologin\nlixo\n";
        assert_eq!(contas_de_gente(p), ["ana"]);
    }

    #[test]
    fn so_onde_ninguem_ve_o_lembrete_a_busca_tem_prazo() {
        assert!(tem_prazo(Some(Papel::Sede)) && tem_prazo(Some(Papel::Autonoma)));
        assert!(!tem_prazo(Some(Papel::Notebook)) && !tem_prazo(None));
    }
}
