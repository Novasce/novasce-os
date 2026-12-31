//! Quem pergunta: a barra, a nuvem e as janelas. Nada aqui usa a rede, só o barramento da máquina.
use crate::servico::{ler_propriedade, PROPRIEDADES};
use crate::{Estado, CAMINHO, NOME};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator};

const NM: &str = "org.freedesktop.NetworkManager";
const RAIZ_NM: &str = "/org/freedesktop/NetworkManager";

/// O estado de agora. `None`: o serviço não respondeu.
pub fn ler() -> Option<Estado> {
    ler_em(&Connection::system().ok()?)
}

pub fn ler_em(con: &Connection) -> Option<Estado> {
    let texto: String = ler_propriedade(con, NOME, CAMINHO, NOME, "Estado")?;
    serde_json::from_str(&texto).ok()
}

/// Chama `f` com o estado de agora e a cada mudança. Não volta: se o barramento cair, liga de novo.
pub fn ouvir(mut f: impl FnMut(Option<Estado>)) {
    loop {
        if let Ok(con) = Connection::system() {
            let _ = ouvir_em(&con, &mut f);
        }
        f(None);
        std::thread::sleep(Duration::from_secs(30));
    }
}

/// Volta só quando a conexão cai.
pub fn ouvir_em(con: &Connection, f: &mut impl FnMut(Option<Estado>)) -> zbus::Result<()> {
    let sinais = sinais_de(con, NOME, CAMINHO)?;
    let mut ultimo = ler_em(con);
    f(ultimo.clone());
    while esperar(&sinais) {
        let e = ler_em(con);
        if e != ultimo {
            f(e.clone());
            ultimo = e;
        }
    }
    Ok(())
}

/// Espera um sinal. Vários de uma vez valem por um: quem chama lê o estado de agora. `false`: a
/// conexão caiu.
pub(crate) fn esperar(sinais: &Receiver<()>) -> bool {
    let veio = sinais.recv().is_ok();
    while sinais.try_recv().is_ok() {}
    veio
}

/// Os sinais de um serviço, mais o de ele aparecer ou sumir do barramento. Um fio só para recebê-los:
/// perguntar no mesmo fio que recebe trava os dois quando a rede pisca muito e a fila enche.
pub(crate) fn sinais_de(con: &Connection, nome: &str, caminho: &str) -> zbus::Result<Receiver<()>> {
    let dono = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .arg(0, nome)?
        .build();
    zbus::blocking::fdo::DBusProxy::new(con)?.add_match_rule(dono)?;
    let mudou = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(nome)?
        .path(caminho)?
        .interface(PROPRIEDADES)?
        .member("PropertiesChanged")?
        .build();
    zbus::blocking::fdo::DBusProxy::new(con)?.add_match_rule(mudou)?;
    let mensagens = MessageIterator::from(con);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for m in mensagens {
            let Ok(m) = m else { break };
            // As respostas às nossas perguntas também passam por aqui: só sinal conta.
            if m.message_type() == zbus::message::Type::Signal && tx.send(()).is_err() {
                break;
            }
        }
    });
    Ok(rx)
}

/// Algo falhou por causa da rede: pede ao sistema que confira agora, em vez de esperar a vez dele
/// (uns 5 minutos). É uma vez por falha: quem avisa da volta continua sendo o sistema.
pub fn conferir() {
    std::thread::spawn(|| {
        let _ = Connection::system()
            .and_then(|con| con.call_method(Some(NM), RAIZ_NM, Some(NM), "CheckConnectivity", &()));
    });
}
