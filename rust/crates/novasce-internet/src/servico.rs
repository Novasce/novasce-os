//! O serviço da máquina: ouve o NetworkManager, guarda a hora da queda e conta a quem perguntar.
use crate::cliente::sinais_de;
use crate::{porque, seguinte, Estado, Leitura, CAMINHO, NOME};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

const NM: &str = "org.freedesktop.NetworkManager";
const RAIZ_NM: &str = "/org/freedesktop/NetworkManager";
pub(crate) const PROPRIEDADES: &str = "org.freedesktop.DBus.Properties";
/// Em `/run`: some quando a máquina reinicia, e é assim que se sabe que ela acabou de ligar.
pub const GUARDADO: &str = "/run/novasce-internet/estado.json";

pub(crate) fn ler_propriedade<T: TryFrom<OwnedValue>>(
    con: &Connection,
    quem: &str,
    caminho: &str,
    interface: &str,
    nome: &str,
) -> Option<T> {
    let v: OwnedValue = con
        .call_method(
            Some(quem),
            caminho,
            Some(PROPRIEDADES),
            "Get",
            &(interface, nome),
        )
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    T::try_from(v).ok()
}

/// `None`: o NetworkManager não está de pé, e aí não se sabe nada.
pub fn ler_do_sistema(con: &Connection) -> Option<Leitura> {
    let m = con
        .call_method(Some(NM), RAIZ_NM, Some(PROPRIEDADES), "GetAll", &(NM,))
        .ok()?;
    let mut p: HashMap<String, OwnedValue> = m.body().deserialize().ok()?;
    Some(Leitura {
        conferencia: p.remove("Connectivity")?.try_into().ok()?,
        estado: p.remove("State")?.try_into().ok()?,
        principal: p.remove("PrimaryConnectionType")?.try_into().ok()?,
        wifi: p.remove("WirelessEnabled")?.try_into().ok()?
            && p.remove("WirelessHardwareEnabled")?.try_into().ok()?,
    })
}

struct Casa(Arc<Mutex<String>>);
#[zbus::interface(name = "com.novasce.Internet")]
impl Casa {
    /// O `Estado` inteiro em JSON: motivo e hora mudam juntos, num sinal só.
    #[zbus(property)]
    fn estado(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}

fn agora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Quando a máquina ligou, pela linha `btime` do `/proc/stat`.
pub fn quando_ligou(stat: &str) -> Option<i64> {
    stat.lines()
        .find_map(|l| l.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()
}

fn gravar(arquivo: &Path, texto: &str) -> std::io::Result<()> {
    let novo = arquivo.with_extension("novo");
    std::fs::write(&novo, texto)?;
    std::fs::rename(novo, arquivo)
}

/// Volta só quando a conexão com o barramento cai.
pub fn servir(con: &Connection, arquivo: &Path, ligou: i64) -> zbus::Result<()> {
    let mut antes: Option<Estado> = std::fs::read_to_string(arquivo)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let texto = Arc::new(Mutex::new(String::new()));
    con.object_server().at(CAMINHO, Casa(texto.clone()))?;
    let mut com_nome = false;
    let mut anotar = |leitura: Leitura, quando: Option<i64>| -> zbus::Result<()> {
        let novo = seguinte(antes.as_ref(), porque(&leitura), quando, ligou);
        if com_nome && antes.as_ref() == Some(&novo) {
            return Ok(());
        }
        let json = serde_json::to_string(&novo).unwrap_or_default();
        if let Err(e) = gravar(arquivo, &json) {
            eprintln!("novasce-internet: a hora não foi guardada: {e}");
        }
        *texto.lock().unwrap() = json.clone();
        antes = Some(novo);
        if !com_nome {
            // O nome só entra com o estado pronto: quem perguntar nunca recebe um vazio.
            con.request_name(NOME)?;
            com_nome = true;
        }
        // Também na primeira vez: a mesa que abriu antes do serviço só ouve, não pergunta de novo.
        con.emit_signal(
            None::<&str>,
            CAMINHO,
            PROPRIEDADES,
            "PropertiesChanged",
            &(
                NOME,
                HashMap::from([("Estado", Value::from(json))]),
                Vec::<String>::new(),
            ),
        )
    };
    let sinais = sinais_de(con, NM, RAIZ_NM)?;
    if let Some(l) = ler_do_sistema(con) {
        // Se caiu enquanto o serviço estava parado, a hora não se sabe.
        anotar(l, None)?;
    }
    for m in sinais {
        if m?.message_type() != zbus::message::Type::Signal {
            continue;
        }
        if let Some(l) = ler_do_sistema(con) {
            anotar(l, Some(agora()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_hora_de_ligar_sai_do_nucleo() {
        assert_eq!(
            quando_ligou("cpu  1 2\nbtime 1800000000\nprocesses 3\n"),
            Some(1_800_000_000)
        );
        assert_eq!(quando_ligou("cpu 1\n"), None);
    }
}
