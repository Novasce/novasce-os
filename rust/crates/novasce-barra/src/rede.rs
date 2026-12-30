//! Acha a rede Wi-Fi que esta conta conectou só para ela e pede à máquina para guardá-la.
//! Quem confere e grava é o novasce-sinal-local (root); aqui só se lê a senha, que a
//! carteira da própria conta entrega.
use novasce_casa::sinal_local::{ErroLocal, PedidoLocal, RespostaLocal, Senha, SinalLocal};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

type Perfil = HashMap<String, HashMap<String, OwnedValue>>;

const NM: &str = "org.freedesktop.NetworkManager";
const REDE: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const SEGURANCA: &str = "802-11-wireless-security";
/// A conexão no ar (NM_ACTIVE_CONNECTION_STATE_ACTIVATED).
const NO_AR: u32 = 2;
const VOLTA: Duration = Duration::from_secs(20);

fn propriedade<T: TryFrom<OwnedValue>>(
    con: &Connection,
    caminho: &str,
    interface: &str,
    nome: &str,
) -> Option<T> {
    let v: OwnedValue = con
        .call_method(
            Some(NM),
            caminho,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(interface, nome),
        )
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    T::try_from(v).ok()
}

/// Rede com dono e com a senha guardada por quem está logado (`psk-flags` 1).
fn so_da_conta(p: &Perfil) -> bool {
    let donos: Vec<String> = p
        .get("connection")
        .and_then(|s| s.get("permissions"))
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    let na_carteira = p
        .get(SEGURANCA)
        .and_then(|s| s.get("psk-flags"))
        .and_then(|v| v.downcast_ref::<u32>().ok())
        == Some(1);
    !donos.is_empty() && na_carteira
}

/// UUID e caminho das redes Wi-Fi no ar que ainda são só desta conta.
fn pendentes(con: &Connection) -> Vec<(String, OwnedObjectPath)> {
    let ativas: Vec<OwnedObjectPath> = propriedade(
        con,
        "/org/freedesktop/NetworkManager",
        NM,
        "ActiveConnections",
    )
    .unwrap_or_default();
    let interface = "org.freedesktop.NetworkManager.Connection.Active";
    ativas
        .iter()
        .filter_map(|a| {
            let tipo: String = propriedade(con, a, interface, "Type")?;
            let estado: u32 = propriedade(con, a, interface, "State")?;
            if tipo != "802-11-wireless" || estado != NO_AR {
                return None;
            }
            let uuid: String = propriedade(con, a, interface, "Uuid")?;
            let rede: OwnedObjectPath = propriedade(con, a, interface, "Connection")?;
            let perfil: Perfil = con
                .call_method(Some(NM), &rede, Some(REDE), "GetSettings", &())
                .ok()?
                .body()
                .deserialize()
                .ok()?;
            so_da_conta(&perfil).then_some((uuid, rede))
        })
        .collect()
}

fn senha(con: &Connection, rede: &OwnedObjectPath) -> Option<Senha> {
    let segredos: Perfil = con
        .call_method(Some(NM), rede, Some(REDE), "GetSecrets", &(SEGURANCA,))
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    let psk = segredos.get(SEGURANCA)?.get("psk")?;
    Some(Senha(psk.downcast_ref::<String>().ok()?))
}

/// Uma passada. `vistas` guarda as que já tiveram resposta, para não perguntar de novo.
pub fn passada(con: &Connection, porta: &SinalLocal, vistas: &mut HashSet<String>) {
    for (uuid, rede) in pendentes(con) {
        if vistas.contains(&uuid) {
            continue;
        }
        let Some(senha) = senha(con, &rede) else {
            continue; // carteira fechada: tenta na próxima volta
        };
        let pedido = PedidoLocal::Rede {
            uuid: uuid.clone(),
            senha,
        };
        match porta.pedir(&pedido) {
            Ok(RespostaLocal::Ok { .. }) => eprintln!("rede {uuid}: agora é da máquina"),
            Ok(RespostaLocal::Erro { codigo: 503, .. }) | Err(ErroLocal::SemServico(_)) => continue,
            Ok(RespostaLocal::Erro { mensagem, .. }) => eprintln!("rede {uuid}: {mensagem}"),
            outra => eprintln!("rede {uuid}: {outra:?}"),
        }
        vistas.insert(uuid);
    }
}

pub fn vigiar() {
    let mut vistas = HashSet::new();
    let porta = SinalLocal::padrao();
    loop {
        if let Ok(con) = Connection::system() {
            passada(&con, &porta, &mut vistas);
        }
        std::thread::sleep(VOLTA);
    }
}
