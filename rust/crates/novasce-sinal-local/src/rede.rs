//! Passa para a máquina a rede Wi-Fi que uma conta conectou pelo ícone do KDE.
//!
//! Conta sem `wheel` não grava rede do sistema: o KDE guarda a rede só para ela, com a senha
//! na carteira, e a máquina fica sem rede até alguém entrar. Liberar o
//! `settings.modify.system` do NetworkManager resolveria, mas quem o mantém desaconselha:
//! rede do sistema pode apontar para arquivo que a conta não lê.
//!
//! Aqui o pedido é só o UUID e a senha. O dono sai do SO_PEERCRED e precisa ser o único dono
//! da rede; o perfil gravado nasce de novo, com nome, SSID, tipo de chave e senha. Nada mais
//! do que a conta escreveu passa: rede com ajuste à mão (IP fixo, DNS, certificado, proxy)
//! fica como está.
use std::collections::HashMap;
use zbus::zvariant::{OwnedValue, Value};

pub type Perfil = HashMap<String, HashMap<String, OwnedValue>>;

const NM: &str = "org.freedesktop.NetworkManager";
/// Update2: grava em disco (0x1) sem mexer na conexão que está no ar (0x40).
const GRAVAR_SEM_REAPLICAR: u32 = 0x1 | 0x40;

#[derive(Debug, PartialEq, Eq)]
pub enum Recusa {
    /// Já vale para a máquina toda.
    JaEDaMaquina,
    NaoEDaConta,
    /// Não é Wi-Fi com senha comum, ou tem ajuste feito à mão.
    ForaDoComum(&'static str),
    Senha,
}

impl Recusa {
    pub fn mensagem(&self) -> String {
        match self {
            Recusa::JaEDaMaquina => "A rede já é da máquina.".into(),
            Recusa::NaoEDaConta => "A rede não é desta conta.".into(),
            Recusa::ForaDoComum(porque) => format!("A rede fica só na conta: {porque}."),
            Recusa::Senha => "A senha não tem o formato de uma senha de Wi-Fi.".into(),
        }
    }
}

fn campo<'a>(p: &'a Perfil, secao: &str, chave: &str) -> Option<&'a OwnedValue> {
    p.get(secao)?.get(chave)
}

fn texto<'a>(p: &'a Perfil, secao: &str, chave: &str) -> &'a str {
    campo(p, secao, chave)
        .and_then(|v| v.downcast_ref::<&str>().ok())
        .unwrap_or_default()
}

/// Lista, texto, número ou mapa vazio (ou zero) é o mesmo que não ter o ajuste.
fn vazio(v: &Value<'_>) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        Value::Dict(d) => d.iter().next().is_none(),
        Value::Str(s) => s.is_empty(),
        Value::I32(n) => *n == 0,
        Value::U32(n) => *n == 0,
        Value::Bool(b) => !b,
        Value::Value(v) => vazio(v),
        _ => false,
    }
}

fn tem(p: &Perfil, secao: &str, chaves: &[&str]) -> bool {
    chaves
        .iter()
        .any(|c| campo(p, secao, c).is_some_and(|v| !vazio(v)))
}

fn senha_serve(chave: &str, senha: &str) -> bool {
    if chave == "sae" {
        return (1..=128).contains(&senha.len()) && !senha.chars().any(char::is_control);
    }
    let hexa = senha.len() == 64 && senha.chars().all(|c| c.is_ascii_hexdigit());
    hexa || ((8..=63).contains(&senha.len()) && senha.chars().all(|c| matches!(c, ' '..='~')))
}

fn secao<const N: usize>(campos: [(&str, Value<'_>); N]) -> HashMap<String, OwnedValue> {
    campos
        .into_iter()
        .filter_map(|(k, v)| Some((k.to_string(), v.try_into().ok()?)))
        .collect()
}

/// O perfil que a máquina passa a ter, ou o motivo de deixar a rede como está.
pub fn perfil_da_maquina(p: &Perfil, conta: &str, senha: &str) -> Result<Perfil, Recusa> {
    let donos: Vec<String> = campo(p, "connection", "permissions")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    match donos.as_slice() {
        [] => return Err(Recusa::JaEDaMaquina),
        [dono] if dono.trim_end_matches(':') == format!("user:{conta}") => {}
        _ => return Err(Recusa::NaoEDaConta),
    }
    if texto(p, "connection", "type") != "802-11-wireless" {
        return Err(Recusa::ForaDoComum("não é Wi-Fi"));
    }
    if !matches!(texto(p, "802-11-wireless", "mode"), "" | "infrastructure") {
        return Err(Recusa::ForaDoComum("não é uma rede de roteador"));
    }
    let chave = texto(p, "802-11-wireless-security", "key-mgmt");
    if !matches!(chave, "wpa-psk" | "sae") || p.contains_key("802-1x") {
        return Err(Recusa::ForaDoComum("não é WPA2 nem WPA3 com senha"));
    }
    let ip = |s| {
        !matches!(texto(p, s, "method"), "" | "auto")
            || tem(p, s, &["address-data", "addresses", "route-data", "routes"])
            || tem(p, s, &["dns-data", "dns", "dns-search", "gateway"])
    };
    if ip("ipv4")
        || ip("ipv6")
        || tem(p, "proxy", &["method", "pac-url", "pac-script"])
        || tem(
            p,
            "connection",
            &["secondaries", "zone", "master", "controller"],
        )
        || tem(
            p,
            "802-11-wireless",
            &["bssid", "mac-address", "band", "channel"],
        )
    {
        return Err(Recusa::ForaDoComum("tem ajuste feito à mão"));
    }
    if !senha_serve(chave, senha) {
        return Err(Recusa::Senha);
    }
    let ssid: Vec<u8> = campo(p, "802-11-wireless", "ssid")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    if ssid.is_empty() || ssid.len() > 32 {
        return Err(Recusa::ForaDoComum("está sem nome"));
    }
    let oculta = campo(p, "802-11-wireless", "hidden")
        .and_then(|v| v.downcast_ref::<bool>().ok())
        .unwrap_or(false);
    Ok(HashMap::from([
        (
            "connection".to_string(),
            secao([
                ("id", texto(p, "connection", "id").into()),
                ("uuid", texto(p, "connection", "uuid").into()),
                ("type", "802-11-wireless".into()),
            ]),
        ),
        (
            "802-11-wireless".to_string(),
            secao([
                ("ssid", ssid.into()),
                ("mode", "infrastructure".into()),
                ("hidden", oculta.into()),
                ("security", "802-11-wireless-security".into()),
            ]),
        ),
        (
            "802-11-wireless-security".to_string(),
            secao([
                ("key-mgmt", chave.into()),
                ("psk", senha.into()),
                ("psk-flags", 0u32.into()),
            ]),
        ),
        ("ipv4".to_string(), secao([("method", "auto".into())])),
        ("ipv6".to_string(), secao([("method", "auto".into())])),
    ]))
}

/// Lê a rede, monta o perfil da máquina e grava. O erro de fora vem em texto, sem a senha.
pub fn passar(conta: &str, uuid: &str, senha: &str) -> Result<Result<(), Recusa>, String> {
    let falhou = |e: zbus::Error| format!("o NetworkManager não respondeu: {e}");
    let con = zbus::blocking::Connection::system().map_err(falhou)?;
    let (rede,): (zbus::zvariant::OwnedObjectPath,) = con
        .call_method(
            Some(NM),
            "/org/freedesktop/NetworkManager/Settings",
            Some("org.freedesktop.NetworkManager.Settings"),
            "GetConnectionByUuid",
            &(uuid,),
        )
        .and_then(|m| m.body().deserialize())
        .map_err(falhou)?;
    let interface = Some("org.freedesktop.NetworkManager.Settings.Connection");
    let atual: Perfil = con
        .call_method(Some(NM), &rede, interface, "GetSettings", &())
        .and_then(|m| m.body().deserialize())
        .map_err(falhou)?;
    let novo = match perfil_da_maquina(&atual, conta, senha) {
        Ok(p) => p,
        Err(r) => return Ok(Err(r)),
    };
    let extra: HashMap<&str, Value<'_>> = HashMap::new();
    con.call_method(
        Some(NM),
        &rede,
        interface,
        "Update2",
        &(novo, GRAVAR_SEM_REAPLICAR, extra),
    )
    .map_err(falhou)?;
    Ok(Ok(()))
}

#[cfg(test)]
mod testes {
    use super::*;

    const SENHA: &str = "senha de teste 9";

    fn rede(conta: &str) -> Perfil {
        HashMap::from([
            (
                "connection".to_string(),
                secao([
                    ("id", "Casa".into()),
                    ("uuid", "u-1".into()),
                    ("type", "802-11-wireless".into()),
                    ("permissions", vec![format!("user:{conta}:")].into()),
                ]),
            ),
            (
                "802-11-wireless".to_string(),
                secao([("ssid", b"Casa".to_vec().into())]),
            ),
            (
                "802-11-wireless-security".to_string(),
                secao([("key-mgmt", "wpa-psk".into()), ("psk-flags", 1u32.into())]),
            ),
        ])
    }

    fn com(mut p: Perfil, secao_: &str, chave: &str, v: Value<'_>) -> Perfil {
        p.entry(secao_.into())
            .or_default()
            .insert(chave.into(), v.try_into().unwrap());
        p
    }

    #[test]
    fn a_rede_da_conta_vira_da_maquina_com_a_senha_no_sistema() {
        let n = perfil_da_maquina(&rede("ana"), "ana", SENHA).unwrap();
        assert!(campo(&n, "connection", "permissions").is_none());
        assert_eq!(texto(&n, "connection", "uuid"), "u-1");
        assert_eq!(texto(&n, "802-11-wireless-security", "psk"), SENHA);
        let marca = campo(&n, "802-11-wireless-security", "psk-flags").unwrap();
        assert_eq!(marca.downcast_ref::<u32>().unwrap(), 0);
    }

    #[test]
    fn so_o_dono_unico_passa() {
        let e = |p: &Perfil, c| perfil_da_maquina(p, c, SENHA).unwrap_err();
        assert_eq!(e(&rede("ana"), "bia"), Recusa::NaoEDaConta);
        assert_eq!(e(&rede("ana-maria"), "ana"), Recusa::NaoEDaConta);
        let dois = vec!["user:ana:".to_string(), "user:bia:".to_string()];
        let p = com(rede("ana"), "connection", "permissions", dois.into());
        assert_eq!(e(&p, "ana"), Recusa::NaoEDaConta);
        let p = com(
            rede("ana"),
            "connection",
            "permissions",
            Vec::<String>::new().into(),
        );
        assert_eq!(e(&p, "ana"), Recusa::JaEDaMaquina);
    }

    #[test]
    fn o_que_nao_e_wifi_comum_fica_na_conta() {
        for (s, c, v) in [
            ("connection", "type", Value::from("vpn")),
            ("802-11-wireless", "mode", "ap".into()),
            ("802-11-wireless-security", "key-mgmt", "wpa-eap".into()),
            ("802-1x", "ca-cert", b"file:///root/x\0".to_vec().into()),
            ("ipv4", "method", "manual".into()),
            ("ipv4", "dns-search", vec!["x.test".to_string()].into()),
            ("ipv6", "method", "shared".into()),
            ("proxy", "pac-url", "http://x.test/p".into()),
            ("connection", "secondaries", vec!["u-2".to_string()].into()),
        ] {
            let r = perfil_da_maquina(&com(rede("ana"), s, c, v), "ana", SENHA);
            assert!(matches!(r, Err(Recusa::ForaDoComum(_))), "{s}.{c}: {r:?}");
        }
    }

    #[test]
    fn ajuste_vazio_nao_conta_como_ajuste() {
        let p = com(rede("ana"), "ipv4", "method", "auto".into());
        let p = com(p, "ipv4", "dns-search", Vec::<String>::new().into());
        let p = com(p, "proxy", "method", 0i32.into());
        assert!(perfil_da_maquina(&p, "ana", SENHA).is_ok());
    }

    #[test]
    fn senha_fora_do_formato_e_recusada_e_nao_aparece_na_mensagem() {
        for s in ["", "curta", "com\nquebra de linha", &"x".repeat(65)] {
            let r = perfil_da_maquina(&rede("ana"), "ana", s).unwrap_err();
            assert_eq!(r, Recusa::Senha);
            assert!(s.is_empty() || !r.mensagem().contains(s));
        }
        assert!(senha_serve("wpa-psk", &"a1".repeat(32)));
        assert!(senha_serve("sae", "ção"));
    }
}
