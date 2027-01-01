//! Leituras do sistema para o sinal e para o Preparar. Cada função recebe o texto
//! que a ferramenta imprime; quem chama a ferramenta é o binário.
use crate::contrato::{Papel, Variante};
use serde::Deserialize;
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;

pub const CAMINHO_PAPEL: &str = "/etc/novasce/papel";
/// A máquina que ainda usa um coletor instalado à mão tem este arquivo, e o da imagem não manda em dobro.
pub const SEM_COLETOR: &str = "/etc/novasce/sem-coletor";
pub const CAMINHO_VARIANTE: &str = "/usr/share/novasce/variante";
pub const CAMINHO_OS_RELEASE: &str = "/usr/lib/os-release";
pub const TRAVA_DOS_AGENTES: &str = "/run/novasce-agentes/rodada.lock";

/// `IMAGE_VERSION` do os-release (AAAA.MM.DD.N).
pub fn versao_do_os_release(conteudo: &str) -> Option<String> {
    conteudo.lines().find_map(|linha| {
        linha
            .strip_prefix("IMAGE_VERSION=")
            .map(|v| v.trim().trim_matches('"').to_string())
            .filter(|v| !v.is_empty())
    })
}

pub fn versao_do_sistema() -> String {
    fs::read_to_string(CAMINHO_OS_RELEASE)
        .ok()
        .and_then(|texto| versao_do_os_release(&texto))
        .unwrap_or_else(|| "desconhecida".to_string())
}

#[derive(Deserialize)]
struct StatusDoRpmOstree {
    deployments: Vec<Implantacao>,
}

#[derive(Deserialize)]
struct Implantacao {
    #[serde(default)]
    staged: bool,
    version: Option<String>,
    checksum: Option<String>,
}

/// Versão já baixada esperando o próximo reinício (`rpm-ostree status --json`).
pub fn versao_preparada(json: &str) -> Result<Option<String>, serde_json::Error> {
    let status: StatusDoRpmOstree = serde_json::from_str(json)?;
    Ok(status.deployments.into_iter().find(|d| d.staged).map(|d| {
        d.version
            .or_else(|| d.checksum.map(|c| c.chars().take(12).collect()))
            .unwrap_or_else(|| "desconhecida".to_string())
    }))
}

#[derive(Deserialize)]
struct Lsblk {
    blockdevices: Vec<Dispositivo>,
}

#[derive(Deserialize)]
struct Dispositivo {
    #[serde(rename = "type")]
    tipo: String,
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
    #[serde(default)]
    children: Vec<Dispositivo>,
}

/// A raiz (`/sysroot` ou `/`) está dentro de um volume LUKS?
/// Entrada: `lsblk --json --tree -o NAME,TYPE,MOUNTPOINTS`.
pub fn disco_cifrado(json: &str) -> Result<bool, serde_json::Error> {
    let lsblk: Lsblk = serde_json::from_str(json)?;
    Ok(lsblk.blockdevices.iter().any(|d| raiz_cifrada(d, false)))
}

fn raiz_cifrada(dispositivo: &Dispositivo, acima_cifrado: bool) -> bool {
    let cifrado = acima_cifrado || dispositivo.tipo == "crypt";
    let e_raiz = dispositivo
        .mountpoints
        .iter()
        .flatten()
        .any(|m| m == "/" || m == "/sysroot");
    (e_raiz && cifrado)
        || dispositivo
            .children
            .iter()
            .any(|filho| raiz_cifrada(filho, cifrado))
}

/// Entrada: `mokutil --sb-state`.
pub fn secure_boot_ligado(saida: &str) -> bool {
    saida
        .lines()
        .any(|linha| linha.trim() == "SecureBoot enabled")
}

/// Nome da placa NVIDIA de vídeo, se houver. Entrada: `lspci -nn`.
pub fn placa_nvidia(lspci: &str) -> Option<String> {
    lspci.lines().find_map(|linha| {
        let de_video = linha.contains("[0300]") || linha.contains("[0302]");
        if !de_video || !linha.contains("[10de:") {
            return None;
        }
        let depois = linha.split_once("]: ")?.1;
        let descricao = depois.split(" [10de:").next()?.trim();
        if let (Some(inicio), true) = (descricao.rfind('['), descricao.ends_with(']')) {
            return Some(format!(
                "NVIDIA {}",
                &descricao[inicio + 1..descricao.len() - 1]
            ));
        }
        Some(descricao.replace("NVIDIA Corporation", "NVIDIA"))
    })
}

/// A placa NVIDIA de vídeo é antiga para o driver aberto da NVIDIA (o da versão `nvidia`)?
/// O driver aberto só aceita da Turing (2018, RTX 20 e GTX 16) em diante, que começa no id `10de:1e00`.
/// Kepler, Maxwell, Pascal e Volta (como a GT 640M do iMac de 2012) ficam na versão padrão, com o
/// nouveau do próprio Linux. Sem placa NVIDIA, `false`. Entrada: `lspci -nn`.
pub fn nvidia_antiga(lspci: &str) -> bool {
    lspci
        .lines()
        .filter(|linha| linha.contains("[0300]") || linha.contains("[0302]"))
        .find_map(|linha| {
            let id = linha.split_once("[10de:")?.1.get(..4)?;
            u16::from_str_radix(id, 16).ok()
        })
        .is_some_and(|id| id < 0x1e00)
}

pub fn ler_papel(caminho: &Path) -> Option<Papel> {
    fs::read_to_string(caminho).ok()?.parse().ok()
}

pub fn ler_variante(caminho: &Path) -> Variante {
    match fs::read_to_string(caminho)
        .map(|t| t.trim().to_string())
        .as_deref()
    {
        Ok("nvidia") => Variante::Nvidia,
        _ => Variante::Padrao,
    }
}

/// Os agentes estão fora de uma rodada? O executor segura a trava com `flock`
/// enquanto roda (Tarefa 14). Sem arquivo de trava, não há rodada.
pub fn agentes_ociosos(trava: &Path) -> bool {
    let Ok(arquivo) = File::open(trava) else {
        return true;
    };
    let fd = arquivo.as_raw_fd();
    // SAFETY: fd vem de um File aberto que vive até o fim da função.
    let pegou = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) } == 0;
    if pegou {
        // SAFETY: mesmo fd, ainda aberto.
        unsafe { libc::flock(fd, libc::LOCK_UN) };
    }
    pegou
}

/// Há uma rodada dos agentes agora? Lê a lista de travas do sistema, sem pegar a trava: quem olha de minuto
/// em minuto com `agentes_ociosos` poderia segurá-la bem na hora de uma rodada começar, e ela não rodaria.
pub fn rodada_em_andamento(trava: &Path) -> bool {
    let (Ok(meta), Ok(travas)) = (fs::metadata(trava), fs::read_to_string("/proc/locks")) else {
        return false;
    };
    // `/proc/locks` escreve o disco como maior:menor em hexadecimal, e o número do arquivo em decimal.
    let d = meta.dev();
    let (maior, menor) = (
        ((d >> 8) & 0xfff) | ((d >> 32) & !0xfff),
        (d & 0xff) | ((d >> 12) & !0xff),
    );
    trava_segurada(&travas, &format!("{maior:02x}:{menor:02x}:{}", meta.ino()))
}

/// Entrada: `/proc/locks`. Quem só espera a vez (`->`) não segura nada.
fn trava_segurada(travas: &str, arquivo: &str) -> bool {
    travas.lines().any(|l| {
        let campos: Vec<&str> = l.split_whitespace().collect();
        campos.get(1) == Some(&"FLOCK") && campos.get(5) == Some(&arquivo)
    })
}

pub fn nome_da_maquina() -> String {
    ["/etc/hostname", "/proc/sys/kernel/hostname"]
        .iter()
        .find_map(|caminho| {
            fs::read_to_string(caminho)
                .ok()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
        })
        .unwrap_or_else(|| "novasce".to_string())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::os::unix::io::AsRawFd;

    const OS_RELEASE: &str = "NAME=\"Novasce OS\"\nID=aurora\nIMAGE_VERSION=\"2026.10.24.1\"\n";

    const RPM_OSTREE: &str = r#"{"deployments":[
      {"id":"a","booted":true,"staged":false,"version":"2026.10.24.1","checksum":"aaaa1111bbbb2222"},
      {"id":"b","booted":false,"staged":true,"version":"2026.10.31.1","checksum":"cccc3333dddd4444"}
    ],"transaction":null}"#;

    const LSBLK_CIFRADO: &str = r#"{"blockdevices":[{"name":"nvme0n1","type":"disk","mountpoints":[null],"children":[
      {"name":"nvme0n1p1","type":"part","mountpoints":["/boot/efi"]},
      {"name":"nvme0n1p2","type":"part","mountpoints":["/boot"]},
      {"name":"nvme0n1p3","type":"part","mountpoints":[null],"children":[
        {"name":"luks-1b2c","type":"crypt","mountpoints":["/var/home","/var","/sysroot","/etc"]}]}]}]}"#;

    const LSBLK_ABERTO: &str = r#"{"blockdevices":[{"name":"sda","type":"disk","mountpoints":[null],"children":[
      {"name":"sda1","type":"part","mountpoints":["/boot/efi"]},
      {"name":"sda3","type":"part","mountpoints":["/var/home","/var","/sysroot","/etc"]}]}]}"#;

    const LSPCI: &str = "\
00:02.0 VGA compatible controller [0300]: Intel Corporation CometLake-S GT2 [UHD Graphics 630] [8086:3e92] (rev 05)
01:00.0 VGA compatible controller [0300]: NVIDIA Corporation TU106 [GeForce RTX 2060] [10de:1f08] (rev a1)
01:00.1 Audio device [0403]: NVIDIA Corporation TU106 High Definition Audio Controller [10de:10f9] (rev a1)
";

    #[test]
    fn le_a_versao_do_os_release() {
        assert_eq!(
            versao_do_os_release(OS_RELEASE).as_deref(),
            Some("2026.10.24.1")
        );
        assert_eq!(versao_do_os_release("NAME=x\n"), None);
    }

    #[test]
    fn versao_preparada_e_a_do_deployment_staged() {
        assert_eq!(
            versao_preparada(RPM_OSTREE).unwrap().as_deref(),
            Some("2026.10.31.1")
        );
    }

    #[test]
    fn sem_staged_nao_ha_versao_preparada() {
        let so_booted =
            r#"{"deployments":[{"booted":true,"staged":false,"version":"2026.10.24.1"}]}"#;
        assert_eq!(versao_preparada(so_booted).unwrap(), None);
    }

    #[test]
    fn staged_sem_versao_usa_o_checksum() {
        let sem_versao = r#"{"deployments":[{"staged":true,"checksum":"cccc3333dddd4444eeee"}]}"#;
        assert_eq!(
            versao_preparada(sem_versao).unwrap().as_deref(),
            Some("cccc3333dddd")
        );
    }

    #[test]
    fn disco_cifrado_quando_a_raiz_esta_dentro_do_luks() {
        assert!(disco_cifrado(LSBLK_CIFRADO).unwrap());
        assert!(!disco_cifrado(LSBLK_ABERTO).unwrap());
    }

    #[test]
    fn secure_boot_pelo_mokutil() {
        assert!(secure_boot_ligado("SecureBoot enabled\n"));
        assert!(!secure_boot_ligado("SecureBoot disabled\n"));
        assert!(!secure_boot_ligado(
            "EFI variables are not supported on this system\n"
        ));
    }

    #[test]
    fn placa_nvidia_com_o_nome_de_mercado() {
        assert_eq!(
            placa_nvidia(LSPCI).as_deref(),
            Some("NVIDIA GeForce RTX 2060")
        );
        assert_eq!(placa_nvidia(LSPCI.lines().next().unwrap()), None);
    }

    #[test]
    fn nvidia_antiga_fica_na_versao_padrao() {
        let imac_2012 = "01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GK107M [GeForce GT 640M] [10de:0fd8] (rev a1)\n";
        assert_eq!(
            placa_nvidia(imac_2012).as_deref(),
            Some("NVIDIA GeForce GT 640M")
        );
        assert!(nvidia_antiga(imac_2012));
        assert!(!nvidia_antiga(LSPCI));
        assert!(!nvidia_antiga(LSPCI.lines().next().unwrap()));
        let ampere = "01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GA106 [GeForce RTX 3060] [10de:2503] (rev a1)\n";
        assert!(!nvidia_antiga(ampere));
    }

    #[test]
    fn papel_e_variante_dos_arquivos() {
        let pasta = tempfile::tempdir().unwrap();
        let papel = pasta.path().join("papel");
        let variante = pasta.path().join("variante");
        assert_eq!(ler_papel(&papel), None);
        std::fs::write(&papel, "sede\n").unwrap();
        std::fs::write(&variante, "nvidia\n").unwrap();
        assert_eq!(ler_papel(&papel), Some(Papel::Sede));
        assert_eq!(ler_variante(&variante), Variante::Nvidia);
        assert_eq!(ler_variante(&pasta.path().join("nada")), Variante::Padrao);
    }

    #[test]
    fn trava_presa_quer_dizer_rodada_em_andamento() {
        let trava = tempfile::NamedTempFile::new().unwrap();
        assert!(agentes_ociosos(trava.path()));
        let segurando = std::fs::File::open(trava.path()).unwrap();
        assert_eq!(
            unsafe { libc::flock(segurando.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
            0
        );
        assert!(!agentes_ociosos(trava.path()));
        drop(segurando);
        assert!(agentes_ociosos(trava.path()));
    }

    #[test]
    fn a_rodada_se_ve_na_lista_de_travas() {
        let travas = "1: POSIX  ADVISORY  WRITE 10 00:19:77 0 EOF\n2: FLOCK  ADVISORY  WRITE 11 00:19:78 0 EOF\n2: -> FLOCK  ADVISORY  WRITE 12 00:19:79 0 EOF\n";
        assert!(trava_segurada(travas, "00:19:78"));
        assert!(!trava_segurada(travas, "00:19:77"), "não é flock");
        assert!(!trava_segurada(travas, "00:19:79"), "só espera a vez");
    }

    /// Com uma trava de verdade, na memória, como a da rodada em `/run`.
    #[cfg(target_os = "linux")]
    #[test]
    fn olhar_a_rodada_nao_pega_a_trava() {
        let trava = tempfile::NamedTempFile::new_in("/dev/shm").unwrap();
        assert!(!rodada_em_andamento(trava.path()));
        let segurando = std::fs::File::open(trava.path()).unwrap();
        // SAFETY: fd de um File aberto que vive até o fim do teste.
        let pegou = unsafe { libc::flock(segurando.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_eq!(pegou, 0);
        assert!(rodada_em_andamento(trava.path()));
        drop(segurando);
        assert!(!rodada_em_andamento(trava.path()));
        assert!(!rodada_em_andamento(Path::new("/nao/existe/rodada.lock")));
    }

    #[test]
    fn sem_trava_nao_ha_rodada() {
        assert!(agentes_ociosos(Path::new("/nao/existe/rodada.lock")));
    }
}
