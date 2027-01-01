//! A saúde da máquina para a foto de minuto em minuto, lida de `/proc` e `/sys` sem rodar programa nenhum.
//! O que não der para ler fica `None`: sensor que falta não derruba a foto.
use crate::contrato::{Foto, Pressao, Saude, SessaoNaFoto};
use std::fs;
use std::path::Path;

/// Acima disto o Tenancy recusa a foto inteira, e não só o campo.
const CARGA_MAXIMA: f64 = 1000.0;

/// A foto de agora. `disco` é uma pasta do disco em que se trabalha.
pub fn foto(disco: &Path, sessoes: Vec<SessaoNaFoto>) -> Foto {
    let memoria = memoria(&ler("/proc/meminfo"));
    let livre = disco_livre(disco);
    Foto {
        sessoes,
        memoria_usada_pct: usada_pct(memoria.total, memoria.disponivel),
        carga: carga(&ler("/proc/loadavg")),
        saude: Saude {
            nucleos: nucleos(),
            mem_total_mb: memoria.total,
            mem_disponivel_mb: memoria.disponivel,
            swap_total_mb: memoria.reserva,
            swap_usado_mb: memoria.reserva_usada,
            zram: reserva_e_zram(&ler("/proc/swaps")),
            pressao: pressao(
                &ler("/proc/pressure/cpu"),
                &ler("/proc/pressure/memory"),
                &ler("/proc/pressure/io"),
            ),
            temp_cpu: temperatura(
                Path::new("/sys/class/hwmon"),
                &["coretemp", "k10temp", "zenpower"],
                &["Package id 0", "Tdie", "Tctl"],
            ),
            // A NVIDIA não publica a temperatura aqui: só pelo programa dela, que precisa da placa.
            temp_gpu: temperatura(
                Path::new("/sys/class/hwmon"),
                &["amdgpu", "nouveau", "radeon"],
                &["edge", ""],
            ),
            disco_livre_pct: livre.map(|(pct, _)| pct),
            disco_livre_gb: livre.map(|(_, gb)| gb),
        },
    }
}

fn ler(caminho: &str) -> String {
    fs::read_to_string(caminho).unwrap_or_default()
}

#[derive(Debug, Default, PartialEq)]
struct Memoria {
    total: Option<u64>,
    disponivel: Option<u64>,
    reserva: Option<u64>,
    reserva_usada: Option<u64>,
}

/// Em MB. Entrada: `/proc/meminfo`.
fn memoria(meminfo: &str) -> Memoria {
    let mb = |campo: &str| {
        meminfo.lines().find_map(|l| {
            let kb: u64 = l
                .strip_prefix(campo)?
                .strip_prefix(':')?
                .trim()
                .strip_suffix("kB")?
                .trim()
                .parse()
                .ok()?;
            Some(kb / 1024)
        })
    };
    let reserva = mb("SwapTotal");
    Memoria {
        total: mb("MemTotal"),
        disponivel: mb("MemAvailable"),
        reserva,
        reserva_usada: reserva
            .zip(mb("SwapFree"))
            .map(|(total, livre)| total.saturating_sub(livre)),
    }
}

fn usada_pct(total: Option<u64>, disponivel: Option<u64>) -> Option<u8> {
    let (total, disponivel) = (total.filter(|t| *t > 0)?, disponivel?);
    Some((100 * total.saturating_sub(disponivel) / total) as u8)
}

/// A carga do último minuto. Entrada: `/proc/loadavg`.
fn carga(loadavg: &str) -> Option<f64> {
    let c: f64 = loadavg.split_whitespace().next()?.parse().ok()?;
    (0.0..=CARGA_MAXIMA).contains(&c).then_some(c)
}

/// `None`: não há reserva. Entrada: `/proc/swaps`.
fn reserva_e_zram(swaps: &str) -> Option<bool> {
    let mut linhas = swaps.lines().skip(1).peekable();
    linhas.peek()?;
    Some(linhas.any(|l| l.starts_with("/dev/zram")))
}

/// Entrada: os três arquivos de `/proc/pressure`. Kernel sem eles: `None`.
fn pressao(cpu: &str, memoria: &str, io: &str) -> Option<Pressao> {
    let media = |texto: &str| -> Option<f64> {
        texto
            .lines()
            .find_map(|l| l.strip_prefix("some "))?
            .split_whitespace()
            .find_map(|p| p.strip_prefix("avg60="))?
            .parse()
            .ok()
    };
    let p = Pressao {
        cpu: media(cpu),
        memoria: media(memoria),
        io: media(io),
    };
    (p.cpu.is_some() || p.memoria.is_some() || p.io.is_some()).then_some(p)
}

/// O primeiro sensor de um dos `chips`, na ordem dos `rotulos`. Rótulo vazio: o primeiro número do chip.
fn temperatura(hwmon: &Path, chips: &[&str], rotulos: &[&str]) -> Option<f64> {
    let pasta = fs::read_dir(hwmon)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            fs::read_to_string(p.join("name")).is_ok_and(|nome| chips.contains(&nome.trim()))
        })?;
    let sensores: Vec<(String, f64)> = (1..=32)
        .filter_map(|n| {
            let milesimos: f64 = fs::read_to_string(pasta.join(format!("temp{n}_input")))
                .ok()?
                .trim()
                .parse()
                .ok()?;
            let rotulo = fs::read_to_string(pasta.join(format!("temp{n}_label")));
            Some((
                rotulo.unwrap_or_default().trim().to_string(),
                milesimos / 1000.0,
            ))
        })
        .collect();
    rotulos.iter().find_map(|r| {
        sensores
            .iter()
            .find(|(rotulo, _)| r.is_empty() || rotulo == r)
            .map(|(_, graus)| *graus)
    })
}

/// Todos os processadores ligados, e não só os que este programa pode usar.
fn nucleos() -> Option<u32> {
    // SAFETY: sysconf só lê um número do sistema.
    let n = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
    u32::try_from(n).ok().filter(|n| *n > 0)
}

/// O espaço livre do disco da pasta, em % e em GB, contado como o `df`: o que é só do root não conta.
fn disco_livre(pasta: &Path) -> Option<(u8, f64)> {
    use std::os::unix::ffi::OsStrExt;
    let caminho = std::ffi::CString::new(pasta.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs é só números, e zero vale em todos.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: o caminho termina em zero e `s` vive até o fim da função.
    if unsafe { libc::statvfs(caminho.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let livre = s.f_bavail as f64;
    let usado = s.f_blocks as f64 - s.f_bfree as f64;
    let total = usado + livre;
    (total > 0.0).then(|| {
        let gb = livre * s.f_frsize as f64 / 1e9;
        (
            (100.0 * livre / total).floor() as u8,
            (gb * 10.0).round() / 10.0,
        )
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    const MEMINFO: &str = "MemTotal:       32768000 kB\nMemFree:         1024000 kB\nMemAvailable:   19456000 kB\nSwapTotal:       8388604 kB\nSwapFree:        8286204 kB\n";

    #[test]
    fn a_memoria_sai_do_meminfo_em_mb() {
        let m = memoria(MEMINFO);
        assert_eq!(
            m,
            Memoria {
                total: Some(32000),
                disponivel: Some(19000),
                reserva: Some(8191),
                reserva_usada: Some(100),
            }
        );
        assert_eq!(usada_pct(m.total, m.disponivel), Some(40));
    }

    #[test]
    fn o_que_falta_fica_sem_numero() {
        assert_eq!(memoria(""), Memoria::default());
        assert_eq!(usada_pct(None, Some(1)), None);
        assert_eq!(usada_pct(Some(0), Some(0)), None);
        assert_eq!(carga(""), None);
        assert_eq!(pressao("", "", ""), None);
        assert_eq!(disco_livre(Path::new("/nao/existe")), None);
        assert_eq!(temperatura(Path::new("/nao/existe"), &["x"], &[""]), None);
    }

    #[test]
    fn carga_que_o_tenancy_recusaria_nao_vai() {
        assert_eq!(carga("0.52 0.40 0.30 2/900 12345\n"), Some(0.52));
        assert_eq!(carga("1000.01 900 800 2/900 1\n"), None);
    }

    #[test]
    fn a_reserva_comprimida_se_distingue_do_disco() {
        let titulo = "Filename\tType\tSize\tUsed\tPriority\n";
        assert_eq!(reserva_e_zram(titulo), None);
        assert_eq!(
            reserva_e_zram(&format!("{titulo}/dev/zram0 partition 8388604 0 100\n")),
            Some(true)
        );
        assert_eq!(
            reserva_e_zram(&format!("{titulo}/dev/sda3 partition 8388604 0 -2\n")),
            Some(false)
        );
    }

    #[test]
    fn a_pressao_e_a_do_ultimo_minuto() {
        let cpu = "some avg10=9.00 avg60=1.25 avg300=0.50 total=1\nfull avg10=0.00 avg60=7.00 avg300=0.00 total=0\n";
        assert_eq!(
            pressao(cpu, "", "some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n"),
            Some(Pressao {
                cpu: Some(1.25),
                memoria: None,
                io: Some(0.0),
            })
        );
    }

    #[test]
    fn a_temperatura_e_a_do_processador_inteiro() {
        let d = tempfile::tempdir().unwrap();
        let por = |chip: &str, arquivo: &str, texto: &str| {
            let p = d.path().join(chip);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join(arquivo), texto).unwrap();
        };
        por("hwmon0", "name", "nvme\n");
        por("hwmon0", "temp1_input", "90000\n");
        por("hwmon1", "name", "coretemp\n");
        por("hwmon1", "temp1_label", "Core 0\n");
        por("hwmon1", "temp1_input", "61000\n");
        por("hwmon1", "temp2_label", "Package id 0\n");
        por("hwmon1", "temp2_input", "47500\n");
        por("hwmon2", "name", "nouveau\n");
        por("hwmon2", "temp1_input", "52000\n");
        assert_eq!(
            temperatura(d.path(), &["coretemp"], &["Package id 0", "Tctl"]),
            Some(47.5)
        );
        assert_eq!(
            temperatura(d.path(), &["nouveau"], &["edge", ""]),
            Some(52.0)
        );
        assert_eq!(temperatura(d.path(), &["amdgpu"], &["edge", ""]), None);
    }

    #[test]
    fn o_disco_livre_cabe_na_faixa() {
        let (pct, gb) = disco_livre(Path::new("/")).unwrap();
        assert!(pct <= 100 && gb >= 0.0);
    }
}
