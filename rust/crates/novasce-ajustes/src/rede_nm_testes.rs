//! Um NetworkManager de mentira do outro lado de um socket, com os nomes e os tipos do de verdade.
use super::*;
use novasce_internet::Porque;
use std::cell::RefCell;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use zbus::fdo;

const CERTA: &str = "senha de teste 9";

#[derive(Clone, Default)]
struct Falsa {
    existe: bool,
    ssid: &'static str,
    donos: Vec<String>,
    psk: String,
    usada_em: u64,
    volatil: bool,
    /// Depois de um DeactivateConnection, o de verdade não reconecta mais neste perfil sozinho, até
    /// alguém o ativar de novo.
    bloqueada: bool,
}

/// O que o NetworkManager sabe. Perfil N tem o endereço /P/N e a ativação dele é /A/N.
#[derive(Default)]
struct Mundo {
    perfis: Vec<Falsa>,
    no_ar: usize,
    estado: u32,
    motivo: u32,
    conferencia: u32,
    wifi: bool,
    permissao: &'static str,
    /// Perfil que não volta, para o caso de a rede de antes também ter sumido.
    morto: usize,
    /// Perfil que fica tentando e não termina: o roteador está longe ou reiniciando.
    lento: usize,
    /// Quantas leituras ainda mostram "pede senha" (60, sem motivo) antes do resultado. O de verdade
    /// passa por aí por um instante mesmo com a senha certa.
    pisca: u32,
    gravacoes: Vec<(usize, u32)>,
}

type M = Arc<Mutex<Mundo>>;

const REDES: [(&str, u8, u32); 4] = [
    ("Casa", 70, 0x100),
    ("Escritório", 90, 0x100),
    ("Café", 40, 0),
    ("Empresa", 60, 0x200),
];

fn c(p: String) -> OwnedObjectPath {
    ObjectPath::try_from(p).unwrap().into()
}
fn numero(p: &ObjectPath<'_>) -> usize {
    p.as_str().rsplit('/').next().unwrap().parse().unwrap_or(0)
}

impl Mundo {
    fn subir(&mut self, n: usize) {
        self.no_ar = n;
        self.perfis[n].bloqueada = false;
        let aberta = REDES.iter().any(|r| r.0 == self.perfis[n].ssid && r.2 == 0);
        if n == self.morto {
            (self.no_ar, self.estado, self.motivo) = (0, 30, 53);
        } else if n == self.lento {
            (self.estado, self.motivo) = (50, 0);
        } else if aberta || self.perfis[n].psk == CERTA {
            (self.estado, self.motivo) = (100, 0);
        } else {
            (self.estado, self.motivo) = (60, 8);
        }
    }
    /// O que o de verdade faz sem ninguém pedir: sem rede, tenta as guardadas que não estão bloqueadas.
    fn reconectar_sozinho(&mut self) {
        let livre = |p: &Falsa| p.existe && !p.volatil && !p.bloqueada;
        if self.estado != 100 {
            if let Some(n) = (1..self.perfis.len()).find(|n| livre(&self.perfis[*n])) {
                self.subir(n);
            }
        }
    }
}

/// O serviço da casa que sabe desde quando falta internet.
struct DesdeQuando(M);
#[zbus::interface(name = "com.novasce.Internet")]
impl DesdeQuando {
    #[zbus(property)]
    fn estado(&self) -> String {
        if self.0.lock().unwrap().conferencia == 4 {
            r#"{"tem":true,"porque":null,"desde":null,"desdeQueLigou":false}"#.into()
        } else {
            r#"{"tem":false,"porque":"wifi-mudo","desde":1800000000,"desdeQueLigou":false}"#.into()
        }
    }
}

struct Raiz(M);
#[zbus::interface(name = "org.freedesktop.NetworkManager")]
impl Raiz {
    #[zbus(property)]
    fn devices(&self) -> Vec<OwnedObjectPath> {
        vec![c("/D/1".into())]
    }
    #[zbus(property)]
    fn state(&self) -> u32 {
        70
    }
    #[zbus(property)]
    fn primary_connection_type(&self) -> String {
        if self.0.lock().unwrap().no_ar > 0 {
            WIFI.into()
        } else {
            String::new()
        }
    }
    #[zbus(property)]
    fn connectivity(&self) -> u32 {
        self.0.lock().unwrap().conferencia
    }
    #[zbus(property)]
    fn wireless_hardware_enabled(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn wireless_enabled(&self) -> bool {
        self.0.lock().unwrap().wifi
    }
    #[zbus(property)]
    fn set_wireless_enabled(&mut self, v: bool) {
        self.0.lock().unwrap().wifi = v;
    }
    fn get_permissions(&self) -> HashMap<String, String> {
        ["network-control", "settings.modify.own"]
            .map(|a| (format!("{NM}.{a}"), self.0.lock().unwrap().permissao.into()))
            .into()
    }
    fn activate_connection(
        &self,
        perfil: ObjectPath<'_>,
        _aparelho: ObjectPath<'_>,
        _ponto: ObjectPath<'_>,
    ) -> OwnedObjectPath {
        let n = numero(&perfil);
        self.0.lock().unwrap().subir(n);
        c(format!("/A/{n}"))
    }
    fn add_and_activate_connection2(
        &self,
        p: Perfil,
        _aparelho: ObjectPath<'_>,
        ponto: ObjectPath<'_>,
        opcoes: HashMap<String, OwnedValue>,
    ) -> (
        OwnedObjectPath,
        OwnedObjectPath,
        HashMap<String, OwnedValue>,
    ) {
        let mut m = self.0.lock().unwrap();
        let ler = |s: &str, k: &str| {
            p.get(s)
                .and_then(|s| s.get(k))
                .unwrap()
                .try_clone()
                .unwrap()
        };
        let ssid: Vec<u8> = ler(WIFI, "ssid").try_into().unwrap();
        let rede = REDES[numero(&ponto)];
        assert_eq!(ssid, rede.0.as_bytes());
        m.perfis.push(Falsa {
            existe: true,
            ssid: rede.0,
            donos: ler("connection", "permissions").try_into().unwrap(),
            psk: p
                .get(SEGURANCA)
                .and_then(|s| s.get("psk"))
                .map(|v| v.downcast_ref::<String>().unwrap())
                .unwrap_or_default(),
            usada_em: 0,
            volatil: opcoes["persist"].downcast_ref::<&str>().unwrap() == "volatile",
            bloqueada: false,
        });
        let n = m.perfis.len() - 1;
        m.subir(n);
        (c(format!("/P/{n}")), c(format!("/A/{n}")), HashMap::new())
    }
    fn deactivate_connection(&self, ativa: ObjectPath<'_>) -> fdo::Result<()> {
        let mut m = self.0.lock().unwrap();
        let n = numero(&ativa);
        if n == 0 || n != m.no_ar {
            return Err(fdo::Error::Failed("The connection was not active.".into()));
        }
        m.perfis[n].bloqueada = true;
        if m.perfis[n].volatil {
            m.perfis[n].existe = false;
        }
        (m.no_ar, m.estado, m.motivo) = (0, 30, 39);
        Ok(())
    }
}

struct Lista(M);
#[zbus::interface(name = "org.freedesktop.NetworkManager.Settings")]
impl Lista {
    fn list_connections(&self) -> Vec<OwnedObjectPath> {
        let m = self.0.lock().unwrap();
        (1..m.perfis.len())
            .filter(|n| m.perfis[*n].existe)
            .map(|n| c(format!("/P/{n}")))
            .collect()
    }
}

struct Guardado(M, usize);
#[zbus::interface(name = "org.freedesktop.NetworkManager.Settings.Connection")]
impl Guardado {
    fn get_settings(&self) -> fdo::Result<Perfil> {
        let m = self.0.lock().unwrap();
        let p = m
            .perfis
            .get(self.1)
            .filter(|p| p.existe)
            .ok_or_else(|| fdo::Error::UnknownObject("sumiu".into()))?;
        let v = |v: Value<'_>| OwnedValue::try_from(v).unwrap();
        Ok(HashMap::from([
            (
                "connection".to_string(),
                HashMap::from([
                    ("type".to_string(), v(WIFI.into())),
                    ("uuid".into(), v(format!("u-{}", self.1).into())),
                    ("timestamp".into(), v(p.usada_em.into())),
                    ("permissions".into(), v(p.donos.clone().into())),
                ]),
            ),
            (
                WIFI.to_string(),
                HashMap::from([("ssid".to_string(), v(p.ssid.as_bytes().to_vec().into()))]),
            ),
        ]))
    }
    fn get_secrets(&self, secao: String) -> Perfil {
        let psk = self.0.lock().unwrap().perfis[self.1].psk.clone();
        let psk = OwnedValue::try_from(Value::from(psk)).unwrap();
        HashMap::from([(secao, HashMap::from([("psk".to_string(), psk)]))])
    }
    fn update2(
        &self,
        novo: Perfil,
        marcas: u32,
        _extra: HashMap<String, OwnedValue>,
    ) -> HashMap<String, OwnedValue> {
        assert!(novo.is_empty());
        let mut m = self.0.lock().unwrap();
        m.gravacoes.push((self.1, marcas));
        m.perfis[self.1].volatil = false;
        HashMap::new()
    }
}

struct Ativa(M, usize);
#[zbus::interface(name = "org.freedesktop.NetworkManager.Connection.Active")]
impl Ativa {
    #[zbus(property)]
    fn state(&self) -> u32 {
        let mut m = self.0.lock().unwrap();
        if m.no_ar == self.1 && m.pisca > 0 {
            m.pisca -= 1;
            return 1;
        }
        match (m.no_ar == self.1, m.estado) {
            (true, 100) => 2,
            (true, _) => 1,
            _ => 4,
        }
    }
    #[zbus(property)]
    fn connection(&self) -> OwnedObjectPath {
        c(format!("/P/{}", self.1))
    }
}

struct Aparelho(M);
#[zbus::interface(name = "org.freedesktop.NetworkManager.Device")]
impl Aparelho {
    #[zbus(property)]
    fn device_type(&self) -> u32 {
        2
    }
    #[zbus(property)]
    fn state(&self) -> u32 {
        self.0.lock().unwrap().estado
    }
    #[zbus(property)]
    fn state_reason(&self) -> (u32, u32) {
        let m = self.0.lock().unwrap();
        if m.pisca > 0 {
            return (60, 0);
        }
        (m.estado, m.motivo)
    }
    #[zbus(property)]
    fn active_connection(&self) -> OwnedObjectPath {
        match self.0.lock().unwrap().no_ar {
            0 => c("/".into()),
            n => c(format!("/A/{n}")),
        }
    }
}

struct SemFio;
#[zbus::interface(name = "org.freedesktop.NetworkManager.Device.Wireless")]
impl SemFio {
    #[zbus(property)]
    fn access_points(&self) -> Vec<OwnedObjectPath> {
        // O último já saiu do ar: ler o que ele diz falha.
        (0..=REDES.len()).map(|n| c(format!("/R/{n}"))).collect()
    }
    fn request_scan(&self, _o: HashMap<String, OwnedValue>) -> fdo::Result<()> {
        Err(fdo::Error::Failed("procurou agora há pouco".into()))
    }
}

struct Roteador(usize);
#[zbus::interface(name = "org.freedesktop.NetworkManager.AccessPoint")]
impl Roteador {
    #[zbus(property)]
    fn ssid(&self) -> Vec<u8> {
        REDES[self.0].0.as_bytes().to_vec()
    }
    #[zbus(property)]
    fn strength(&self) -> u8 {
        REDES[self.0].1
    }
    #[zbus(property)]
    fn flags(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn wpa_flags(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn rsn_flags(&self) -> u32 {
        REDES[self.0].2
    }
}

/// Conectada em Casa, que é da máquina e fica no perfil 1.
fn mundo() -> M {
    let casa = Falsa {
        existe: true,
        ssid: "Casa",
        psk: CERTA.into(),
        usada_em: 1_800_000_000,
        ..Default::default()
    };
    Arc::new(Mutex::new(Mundo {
        perfis: vec![Falsa::default(), casa],
        no_ar: 1,
        estado: 100,
        conferencia: 4,
        wifi: true,
        permissao: "yes",
        ..Default::default()
    }))
}

fn ligar(m: &M) -> (Connection, Connection) {
    let (a, b) = UnixStream::pair().unwrap();
    let m = m.clone();
    let servidor = std::thread::spawn(move || {
        let mut s = zbus::blocking::connection::Builder::unix_stream(a)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(RAIZ, Raiz(m.clone()))
            .unwrap()
            .serve_at(novasce_internet::CAMINHO, DesdeQuando(m.clone()))
            .unwrap()
            .serve_at(AJUSTES, Lista(m.clone()))
            .unwrap()
            .serve_at("/D/1", Aparelho(m.clone()))
            .unwrap()
            .serve_at("/D/1", SemFio)
            .unwrap();
        for n in 1..5 {
            s = s
                .serve_at(format!("/P/{n}"), Guardado(m.clone(), n))
                .unwrap()
                .serve_at(format!("/A/{n}"), Ativa(m.clone(), n))
                .unwrap();
        }
        for n in 0..REDES.len() {
            s = s.serve_at(format!("/R/{n}"), Roteador(n)).unwrap();
        }
        s.build().unwrap()
    });
    let cliente = zbus::blocking::connection::Builder::unix_stream(b)
        .p2p()
        .build()
        .unwrap();
    (servidor.join().unwrap(), cliente)
}

const RAPIDA: Espera = Espera {
    conectar: Duration::from_millis(300),
    voltar: Duration::from_millis(300),
    passo: Duration::from_millis(5),
};

/// Roda `f` com o NetworkManager de mentira e um serviço da máquina que responde `maquina`.
/// Devolve o que o serviço da máquina recebeu.
fn com<R>(
    m: &M,
    maquina: Result<(), String>,
    f: impl FnOnce(&Redes<'_>) -> R,
) -> (R, Vec<(String, String)>) {
    let (_servidor, cliente) = ligar(m);
    let recebeu = RefCell::new(vec![]);
    let guardar = |uuid: &str, s: &Senha| {
        recebeu.borrow_mut().push((uuid.to_string(), s.0.clone()));
        maquina.clone()
    };
    let r = f(&Redes::em(cliente, "ana", true, &guardar, RAPIDA));
    (r, recebeu.into_inner())
}

fn id(nome: &str) -> String {
    id_de(nome.as_bytes())
}
fn senha(s: &str) -> Option<Senha> {
    Some(Senha(s.into()))
}

#[test]
fn a_lista_marca_a_conectada_e_o_que_cada_rede_pede() {
    let (e, _) = com(&mundo(), Ok(()), |r| r.ler().unwrap());
    assert!(e.internet.tem && e.wifi == Wifi::Ligado);
    assert!(e.pode_trocar && !e.so_da_conta && !e.cabo);
    assert!(!e.da_sala);
    let v: Vec<_> = e
        .redes
        .iter()
        .map(|r| (r.nome.as_str(), r.conectada, r.seguranca))
        .collect();
    assert_eq!(
        v,
        [
            ("Casa", true, Seguranca::Senha),
            ("Escritório", false, Seguranca::Senha),
            ("Empresa", false, Seguranca::Outra),
            ("Café", false, Seguranca::Aberta),
        ]
    );
}

#[test]
fn rede_nova_entra_e_passa_a_ser_da_maquina() {
    let m = mundo();
    let (t, recebeu) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), senha(CERTA).as_ref())
    });
    assert_eq!(
        t.unwrap(),
        Troca {
            nome: "Escritório".into(),
            da_maquina: true
        }
    );
    assert_eq!(recebeu, [("u-2".to_string(), CERTA.to_string())]);
    let m = m.lock().unwrap();
    assert_eq!(m.perfis[2].donos, ["user:ana:"]);
    // Só o serviço da máquina grava em disco: a tela não gravou nada.
    assert!(m.perfis[2].volatil && m.gravacoes.is_empty());
}

#[test]
fn senha_errada_volta_para_a_rede_de_antes_e_nao_deixa_rastro() {
    let m = mundo();
    let errada = "outra coisa 123";
    let (f, recebeu) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), senha(errada).as_ref())
            .unwrap_err()
    });
    assert_eq!(f.tipo, Tipo::Senha);
    assert_eq!(
        f.mensagem,
        "A senha de Escritório não serviu. Você voltou para Casa."
    );
    assert!(recebeu.is_empty());
    let m = m.lock().unwrap();
    assert_eq!((m.no_ar, m.estado), (1, 100));
    assert!(!m.perfis[2].existe);
}

#[test]
fn quando_a_de_antes_tambem_sumiu_a_tela_diz() {
    let m = mundo();
    m.lock().unwrap().morto = 1;
    let (f, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), senha("errada mesmo").as_ref())
            .unwrap_err()
    });
    assert!(f
        .mensagem
        .ends_with("Casa ainda não voltou: escolha de novo na lista."));
}

#[test]
fn sem_o_servico_da_maquina_a_rede_fica_guardada_na_conta() {
    let m = mundo();
    let (t, _) = com(&m, Err("parado".into()), |r| {
        r.trocar(&id("Escritório"), senha(CERTA).as_ref()).unwrap()
    });
    assert!(!t.da_maquina);
    assert_eq!(m.lock().unwrap().gravacoes, [(2, GRAVAR)]);
    // E depois dá para passar para a máquina, sem digitar a senha de novo.
    let (r, recebeu) = com(&m, Ok(()), |r| {
        assert!(r.ler().unwrap().so_da_conta);
        r.deixar_na_maquina()
    });
    r.unwrap();
    assert_eq!(recebeu, [("u-2".to_string(), CERTA.to_string())]);
}

#[test]
fn rede_guardada_troca_sem_pedir_senha() {
    let m = mundo();
    m.lock().unwrap().perfis.push(Falsa {
        existe: true,
        ssid: "Escritório",
        psk: CERTA.into(),
        ..Default::default()
    });
    let (t, recebeu) = com(&m, Ok(()), |r| r.trocar(&id("Escritório"), None).unwrap());
    assert!(t.da_maquina && recebeu.is_empty());
    assert_eq!(m.lock().unwrap().no_ar, 2);
}

#[test]
fn o_que_nao_da_para_pedir_nao_derruba_a_rede() {
    let m = mundo();
    let casos = [
        ("Escritório", None, Tipo::Senha),
        ("Escritório", senha("curta"), Tipo::Senha),
        ("Empresa", senha(CERTA), Tipo::SemPermissao),
        ("Sumiu", senha(CERTA), Tipo::NaoDeu),
    ];
    for (nome, s, tipo) in casos {
        let (f, _) = com(&m, Ok(()), |r| r.trocar(&id(nome), s.as_ref()).unwrap_err());
        assert_eq!(f.tipo, tipo, "{nome}");
        assert_eq!(m.lock().unwrap().no_ar, 1);
    }
}

#[test]
fn rede_aberta_entra_e_fica_na_conta() {
    let m = mundo();
    let (t, recebeu) = com(&m, Ok(()), |r| r.trocar(&id("Café"), None).unwrap());
    assert!(!t.da_maquina && recebeu.is_empty());
    assert!(!m.lock().unwrap().perfis[2].volatil);
}

#[test]
fn conta_sem_permissao_ve_e_nao_troca() {
    let m = mundo();
    m.lock().unwrap().permissao = "auth";
    let (f, _) = com(&m, Ok(()), |r| {
        assert!(!r.ler().unwrap().pode_trocar);
        r.trocar(&id("Café"), None).unwrap_err()
    });
    assert_eq!(f.tipo, Tipo::SemPermissao);
}

#[test]
fn sem_rede_diz_desde_quando_e_desligado_liga() {
    let m = mundo();
    {
        let mut m = m.lock().unwrap();
        (m.no_ar, m.estado, m.conferencia, m.wifi) = (0, 20, 1, false);
    }
    let (_, _) = com(&m, Ok(()), |r| {
        let e = r.ler().unwrap();
        assert_eq!(e.wifi, Wifi::Desligado);
        assert_eq!(e.internet.porque, Some(Porque::WifiDesligado));
        assert_eq!(e.internet.desde, Some(1_800_000_000));
        assert!(e.redes.is_empty());
        r.ligar_wifi().unwrap();
        r.procurar().unwrap();
        assert_eq!(r.ler().unwrap().redes.len(), 4);
    });
}

/// Casa no ar e Escritório guardada no perfil 2, com a senha certa.
fn com_escritorio_guardada() -> M {
    let m = mundo();
    m.lock().unwrap().perfis.push(Falsa {
        existe: true,
        ssid: "Escritório",
        psk: CERTA.into(),
        ..Default::default()
    });
    m
}

#[test]
fn guardada_que_demora_continua_reconectando_sozinha() {
    // Sem nenhuma rede no ar: é a máquina que ficaria fora do ar até alguém tocar.
    let m = com_escritorio_guardada();
    {
        let mut m = m.lock().unwrap();
        (m.no_ar, m.estado, m.lento) = (0, 30, 2);
        m.perfis[1].existe = false;
    }
    let (f, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), None).unwrap_err()
    });
    assert_eq!(f.tipo, Tipo::NaoDeu);
    {
        let mut m = m.lock().unwrap();
        assert!(!m.perfis[2].bloqueada, "ela não reconectaria mais sozinha");
        m.lento = 0;
        m.reconectar_sozinho();
        assert_eq!((m.no_ar, m.estado), (2, 100));
    }
    // Com a de antes no ar, a máquina volta para ela, e a outra também não fica bloqueada.
    let m = com_escritorio_guardada();
    m.lock().unwrap().lento = 2;
    let (f, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), None).unwrap_err()
    });
    assert!(f.mensagem.ends_with("Você voltou para Casa."));
    let m = m.lock().unwrap();
    assert_eq!((m.no_ar, m.estado), (1, 100));
    assert!(!m.perfis[1].bloqueada && !m.perfis[2].bloqueada);
}

#[test]
fn senha_digitada_que_nao_entra_e_desativada_e_some() {
    let m = mundo();
    m.lock().unwrap().lento = 2;
    let (f, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), senha(CERTA).as_ref())
            .unwrap_err()
    });
    assert_eq!(f.tipo, Tipo::NaoDeu);
    let m = m.lock().unwrap();
    assert!(!m.perfis[2].existe && !m.perfis[1].bloqueada);
    assert_eq!(m.no_ar, 1);
}

#[test]
fn guardada_com_a_senha_trocada_e_desativada_para_o_kde_nao_perguntar_por_cima() {
    let m = com_escritorio_guardada();
    m.lock().unwrap().perfis[2].psk = "a de antes".into();
    let (f, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), None).unwrap_err()
    });
    assert_eq!(f.tipo, Tipo::Senha);
    let m = m.lock().unwrap();
    assert!(m.perfis[2].bloqueada && m.perfis[2].existe);
    assert_eq!((m.no_ar, m.estado), (1, 100));
}

#[test]
fn passar_por_pede_senha_num_instante_nao_e_senha_errada() {
    let m = mundo();
    m.lock().unwrap().pisca = 1;
    let (t, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), senha(CERTA).as_ref())
    });
    assert_eq!(t.unwrap().nome, "Escritório");
    assert_eq!(m.lock().unwrap().no_ar, 2);
}

#[test]
fn pedir_senha_em_duas_leituras_seguidas_e_senha_errada_so_para_a_digitada() {
    let m = mundo();
    m.lock().unwrap().pisca = 2;
    let (f, _) = com(&m, Ok(()), |r| {
        r.trocar(&id("Escritório"), senha("errada mesmo").as_ref())
            .unwrap_err()
    });
    assert_eq!(f.tipo, Tipo::Senha);
    // A guardada pode estar só esperando a carteira abrir: ela espera, e entra.
    let m = com_escritorio_guardada();
    m.lock().unwrap().pisca = 5;
    let (t, _) = com(&m, Ok(()), |r| r.trocar(&id("Escritório"), None));
    assert_eq!(t.unwrap().nome, "Escritório");
}
