//! O NetworkManager pelo D-Bus, na sessão da pessoa.
//!
//! A senha vai só na mensagem do D-Bus: não passa por argumento de comando, log nem arquivo da
//! casa. A rede nova nasce só desta conta e volátil: se não conectar, o NetworkManager a esquece
//! sozinho. Se conectar, o novasce-sinal-local (root) confere o dono e grava a rede para a máquina,
//! o mesmo caminho do Wi-Fi conectado pelo ícone do KDE.
use crate::falha::{Falha, Tipo};
use crate::rede::{
    arrumar, id_de, internet, nome_de, Chave, EstadoRede, Internet, Rede, Seguranca, Troca, Wifi,
};
use novasce_casa::sinal_local::{PedidoLocal, RespostaLocal, Senha, SinalLocal};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use zbus::blocking::Connection;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

type Perfil = HashMap<String, HashMap<String, OwnedValue>>;
type Novo<'a> = HashMap<&'a str, HashMap<&'a str, Value<'a>>>;

const NM: &str = "org.freedesktop.NetworkManager";
const RAIZ: &str = "/org/freedesktop/NetworkManager";
const AJUSTES: &str = "/org/freedesktop/NetworkManager/Settings";
const APARELHO: &str = "org.freedesktop.NetworkManager.Device";
const SEM_FIO: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const PONTO: &str = "org.freedesktop.NetworkManager.AccessPoint";
const PERFIL: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const ATIVA: &str = "org.freedesktop.NetworkManager.Connection.Active";
const PROPRIEDADES: &str = "org.freedesktop.DBus.Properties";

const WIFI: &str = "802-11-wireless";
const CABO: &str = "802-3-ethernet";
const SEGURANCA: &str = "802-11-wireless-security";

// NMDeviceType, NMDeviceState, NMDeviceStateReason e NMActiveConnectionState.
const TIPO_CABO: u32 = 1;
const TIPO_WIFI: u32 = 2;
const APARELHO_FORA: u32 = 20;
const APARELHO_PEDE_SENHA: u32 = 60;
const APARELHO_NO_AR: u32 = 100;
const SEM_ENDERECO: [u32; 5] = [5, 6, 15, 16, 17];
const SEM_SENHA: u32 = 7;
const SENHA_ERRADA: u32 = 8;
const NAO_ACHOU: u32 = 53;
const ATIVA_NO_AR: u32 = 2;
const ATIVA_CAIU: u32 = 4;
/// Update2: grava em disco e deixa de ser volátil.
const GRAVAR: u32 = 0x1;

/// Quem grava a rede para a máquina: em uso, o novasce-sinal-local; no teste, um de mentira.
pub type Guardar<'a> = &'a dyn Fn(&str, &Senha) -> Result<(), String>;

/// Pede ao serviço da máquina, com mais uma tentativa se ele não responder.
pub fn guardar_na_maquina(uuid: &str, senha: &Senha) -> Result<(), String> {
    let pedido = PedidoLocal::Rede {
        uuid: uuid.into(),
        senha: senha.clone(),
    };
    let mut ultimo = String::new();
    for vez in 0..2 {
        if vez > 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        match SinalLocal::padrao().pedir(&pedido) {
            Ok(RespostaLocal::Ok { .. }) => return Ok(()),
            Ok(RespostaLocal::Erro {
                codigo: 503,
                mensagem,
            }) => ultimo = mensagem,
            Ok(RespostaLocal::Erro { mensagem, .. }) => return Err(mensagem),
            Ok(outra) => return Err(format!("{outra:?}")),
            Err(e) => ultimo = e.to_string(),
        }
    }
    Err(ultimo)
}

/// Quanto esperar por uma rede nova e pela volta da de antes.
#[derive(Clone, Copy)]
pub struct Espera {
    pub conectar: Duration,
    pub voltar: Duration,
    pub passo: Duration,
}

impl Default for Espera {
    fn default() -> Self {
        Espera {
            conectar: Duration::from_secs(45),
            voltar: Duration::from_secs(20),
            passo: Duration::from_millis(250),
        }
    }
}

pub struct Redes<'a> {
    con: Connection,
    conta: String,
    pode: bool,
    guardar: Guardar<'a>,
    espera: Espera,
}

fn falha_do_nm(e: zbus::Error) -> Falha {
    if let zbus::Error::MethodError(nome, _, _) = &e {
        let nome = nome.as_str();
        if nome.ends_with("PermissionDenied") || nome.ends_with("AccessDenied") {
            return sem_permissao();
        }
        if !nome.ends_with("ServiceUnknown") && !nome.ends_with("NoReply") {
            return Falha::nova(Tipo::NaoDeu, "O sistema não aceitou o pedido.");
        }
    }
    Falha::nova(Tipo::SemServico, "O serviço de rede não respondeu.")
}

fn sem_permissao() -> Falha {
    Falha::nova(Tipo::SemPermissao, "Esta conta não troca a rede por aqui.")
}

struct Placa {
    caminho: OwnedObjectPath,
    estado: u32,
}

struct Ponto {
    caminho: OwnedObjectPath,
    ssid: Vec<u8>,
    sinal: u8,
    chave: Chave,
}

struct Guardada {
    caminho: OwnedObjectPath,
    tipo: String,
    ssid: Vec<u8>,
    uuid: String,
    usada_em: u64,
    /// Só da conta que perguntou, e não da máquina.
    da_conta: bool,
}

/// Por que a rede não entrou, antes de virar frase.
#[derive(Debug, PartialEq)]
enum Queda {
    Senha,
    NaoAchou,
    SemEndereco,
    Demorou,
    Caiu,
}

impl Queda {
    fn frase(&self, nome: &str) -> String {
        match self {
            Queda::Senha => format!("A senha de {nome} não serviu."),
            Queda::NaoAchou => format!("{nome} não apareceu. Chegue mais perto do roteador."),
            Queda::SemEndereco => format!("{nome} aceitou a entrada, mas não deu um endereço."),
            Queda::Demorou => format!("{nome} demorou demais para responder."),
            Queda::Caiu => format!("{nome} não aceitou a conexão."),
        }
    }
    fn tipo(&self) -> Tipo {
        if *self == Queda::Senha {
            Tipo::Senha
        } else {
            Tipo::NaoDeu
        }
    }
}

impl<'a> Redes<'a> {
    /// `muda_a_rede` falso é a conta da Sala: ela vê a rede e não troca.
    pub fn nova(conta: &str, muda_a_rede: bool, guardar: Guardar<'a>) -> Result<Redes<'a>, Falha> {
        let con = Connection::system().map_err(falha_do_nm)?;
        Ok(Redes::em(
            con,
            conta,
            muda_a_rede,
            guardar,
            Espera::default(),
        ))
    }

    pub fn em(
        con: Connection,
        conta: &str,
        muda_a_rede: bool,
        guardar: Guardar<'a>,
        espera: Espera,
    ) -> Redes<'a> {
        Redes {
            con,
            conta: conta.into(),
            pode: muda_a_rede,
            guardar,
            espera,
        }
    }

    fn chamar<B, R>(
        &self,
        caminho: &str,
        interface: &str,
        metodo: &str,
        corpo: &B,
    ) -> Result<R, Falha>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        self.con
            .call_method(Some(NM), caminho, Some(interface), metodo, corpo)
            .and_then(|m| m.body().deserialize::<R>())
            .map_err(falha_do_nm)
    }

    fn ler_valor<T: TryFrom<OwnedValue>>(
        &self,
        caminho: &str,
        interface: &str,
        nome: &str,
    ) -> Result<T, Falha> {
        let v: OwnedValue = self.chamar(caminho, PROPRIEDADES, "Get", &(interface, nome))?;
        T::try_from(v).map_err(|_| Falha::nova(Tipo::SemServico, "A rede respondeu algo estranho."))
    }

    fn placas(&self, tipo: u32) -> Result<Vec<Placa>, Falha> {
        let todas: Vec<OwnedObjectPath> = self.ler_valor(RAIZ, NM, "Devices")?;
        Ok(todas
            .into_iter()
            .filter(|d| self.ler_valor(d, APARELHO, "DeviceType").ok() == Some(tipo))
            .map(|caminho| Placa {
                estado: self.ler_valor(&caminho, APARELHO, "State").unwrap_or(0),
                caminho,
            })
            .collect())
    }

    /// A placa em uso; sem nenhuma no ar, a primeira que o sistema cuida.
    fn placa_wifi(&self) -> Result<Option<Placa>, Falha> {
        let mut placas = self.placas(TIPO_WIFI)?;
        placas.sort_by_key(|p| std::cmp::Reverse(p.estado));
        Ok(placas.into_iter().next())
    }

    /// Roteador que sumiu entre a lista e a leitura fica de fora, sem derrubar as outras.
    fn pontos(&self, placa: &Placa) -> Result<Vec<Ponto>, Falha> {
        let todos: Vec<OwnedObjectPath> =
            self.ler_valor(&placa.caminho, SEM_FIO, "AccessPoints")?;
        Ok(todos
            .into_iter()
            .filter_map(|caminho| {
                let n = |nome| self.ler_valor::<u32>(&caminho, PONTO, nome).ok();
                Some(Ponto {
                    ssid: self.ler_valor(&caminho, PONTO, "Ssid").ok()?,
                    sinal: self.ler_valor(&caminho, PONTO, "Strength").ok()?,
                    chave: Chave::de(n("Flags")?, n("WpaFlags")?, n("RsnFlags")?),
                    caminho,
                })
            })
            .filter(|p| !p.ssid.is_empty() && p.ssid.iter().any(|b| *b != 0))
            .collect())
    }

    fn guardada(&self, caminho: OwnedObjectPath) -> Option<Guardada> {
        let p: Perfil = self.chamar(&caminho, PERFIL, "GetSettings", &()).ok()?;
        let campo = |secao: &str, chave: &str| {
            p.get(secao)
                .and_then(|s| s.get(chave))
                .and_then(|v| v.try_clone().ok())
        };
        let texto = |chave: &str| {
            campo("connection", chave)
                .and_then(|v| String::try_from(v).ok())
                .unwrap_or_default()
        };
        let donos: Vec<String> = campo("connection", "permissions")
            .and_then(|v| v.try_into().ok())
            .unwrap_or_default();
        Some(Guardada {
            tipo: texto("type"),
            uuid: texto("uuid"),
            ssid: campo(WIFI, "ssid")
                .and_then(|v| v.try_into().ok())
                .unwrap_or_default(),
            usada_em: campo("connection", "timestamp")
                .and_then(|v| v.try_into().ok())
                .unwrap_or(0),
            da_conta: matches!(donos.as_slice(), [d] if d.trim_end_matches(':') == format!("user:{}", self.conta)),
            caminho,
        })
    }

    fn guardadas(&self) -> Result<Vec<Guardada>, Falha> {
        let todas: Vec<OwnedObjectPath> = self.chamar(
            AJUSTES,
            "org.freedesktop.NetworkManager.Settings",
            "ListConnections",
            &(),
        )?;
        Ok(todas.into_iter().filter_map(|c| self.guardada(c)).collect())
    }

    /// O perfil no ar na placa, se houver.
    fn em_uso(&self, placa: &Placa) -> Option<Guardada> {
        let ativa: OwnedObjectPath = self
            .ler_valor(&placa.caminho, APARELHO, "ActiveConnection")
            .ok()?;
        if ativa.as_str() == "/" {
            return None;
        }
        self.guardada(self.ler_valor(&ativa, ATIVA, "Connection").ok()?)
    }

    fn deixa_trocar(&self) -> Result<bool, Falha> {
        if !self.pode {
            return Ok(false);
        }
        let p: HashMap<String, String> = self.chamar(RAIZ, NM, "GetPermissions", &())?;
        let sim = |acao: &str| p.get(&format!("{NM}.{acao}")).map(String::as_str) == Some("yes");
        Ok(sim("network-control") && sim("settings.modify.own"))
    }

    pub fn ler(&self) -> Result<EstadoRede, Falha> {
        let internet = internet(
            self.ler_valor(RAIZ, NM, "Connectivity")?,
            self.ler_valor(RAIZ, NM, "State")?,
        );
        let cabo = self
            .placas(TIPO_CABO)?
            .iter()
            .any(|p| p.estado == APARELHO_NO_AR);
        let placa = self.placa_wifi()?;
        let guardadas = self.guardadas()?;
        let no_ar = placa.as_ref().filter(|p| p.estado == APARELHO_NO_AR);
        let em_uso = no_ar.and_then(|p| self.em_uso(p));
        let wifi = match &placa {
            None => Wifi::SemPlaca,
            Some(_) if !self.ler_valor::<bool>(RAIZ, NM, "WirelessHardwareEnabled")? => {
                Wifi::Travado
            }
            Some(_) if !self.ler_valor::<bool>(RAIZ, NM, "WirelessEnabled")? => Wifi::Desligado,
            Some(p) if p.estado < APARELHO_FORA => Wifi::SemPlaca,
            Some(_) => Wifi::Ligado,
        };
        let ouvir = placa.as_ref().filter(|_| wifi == Wifi::Ligado);
        let redes = match ouvir {
            Some(p) => self
                .pontos(p)?
                .into_iter()
                .map(|a| Rede {
                    id: id_de(&a.ssid),
                    nome: nome_de(&a.ssid),
                    sinal: a.sinal.min(100),
                    seguranca: a.chave.seguranca(),
                    conectada: em_uso.as_ref().is_some_and(|g| g.ssid == a.ssid),
                    guardada: guardadas.iter().any(|g| g.ssid == a.ssid),
                })
                .collect(),
            None => vec![],
        };
        // O NetworkManager carimba o perfil quando ele sai do ar: a última carimbada diz desde
        // quando não há rede. Com alguma no ar, ele não sabe desde quando a internet falta.
        let sem_rede_desde = (internet == Internet::Nao && !cabo && no_ar.is_none())
            .then(|| {
                guardadas
                    .iter()
                    .filter(|g| [WIFI, CABO].contains(&g.tipo.as_str()))
                    .map(|g| g.usada_em as i64)
                    .max()
            })
            .flatten()
            .filter(|t| *t > 0);
        Ok(EstadoRede {
            internet,
            sem_rede_desde,
            cabo,
            wifi,
            redes: arrumar(redes),
            so_da_conta: em_uso.is_some_and(|g| g.da_conta),
            procurou_ha: ouvir.and_then(|p| {
                let em: i64 = self.ler_valor(&p.caminho, SEM_FIO, "LastScan").ok()?;
                u64::try_from(em).ok().map(ha_quantos_segundos)
            }),
            pode_trocar: self.deixa_trocar()?,
        })
    }

    pub fn procurar(&self) -> Result<(), Falha> {
        let Some(placa) = self.placa_wifi()? else {
            return Ok(());
        };
        let nada: HashMap<&str, Value<'_>> = HashMap::new();
        match self.chamar::<_, ()>(&placa.caminho, SEM_FIO, "RequestScan", &(nada,)) {
            // Procurou há poucos segundos: o NetworkManager recusa, e a lista já é nova.
            Err(f) if f.tipo == Tipo::NaoDeu => Ok(()),
            r => r,
        }
    }

    pub fn ligar_wifi(&self) -> Result<(), Falha> {
        if !self.pode {
            return Err(sem_permissao());
        }
        self.chamar(
            RAIZ,
            PROPRIEDADES,
            "Set",
            &(NM, "WirelessEnabled", Value::from(true)),
        )
    }

    fn ativar(
        &self,
        perfil: &OwnedObjectPath,
        placa: &Placa,
        ponto: ObjectPath<'_>,
    ) -> Result<OwnedObjectPath, Falha> {
        let corpo = (perfil, &placa.caminho, ponto);
        self.chamar(RAIZ, NM, "ActivateConnection", &corpo)
    }

    /// Cria a rede só desta conta e a põe no ar. Com senha, volátil até a máquina guardar.
    fn criar(
        &self,
        ponto: &Ponto,
        placa: &Placa,
        senha: Option<&Senha>,
    ) -> Result<(OwnedObjectPath, OwnedObjectPath), Falha> {
        let nome = nome_de(&ponto.ssid);
        let mut p: Novo<'_> = HashMap::from([
            (
                "connection",
                HashMap::from([
                    ("id", Value::from(nome.as_str())),
                    ("type", WIFI.into()),
                    ("permissions", vec![format!("user:{}:", self.conta)].into()),
                ]),
            ),
            (
                WIFI,
                HashMap::from([("ssid", Value::from(ponto.ssid.clone()))]),
            ),
        ]);
        if let Some(chave) = ponto.chave.no_perfil() {
            let mut s = HashMap::from([("key-mgmt", Value::from(chave))]);
            if let Some(senha) = senha {
                s.insert("psk", senha.0.as_str().into());
            }
            p.insert(SEGURANCA, s);
        }
        let onde = if senha.is_some() { "volatile" } else { "disk" };
        let opcoes = HashMap::from([("persist", Value::from(onde))]);
        let (perfil, ativa, _): (
            OwnedObjectPath,
            OwnedObjectPath,
            HashMap<String, OwnedValue>,
        ) = self.chamar(
            RAIZ,
            NM,
            "AddAndActivateConnection2",
            &(p, &placa.caminho, &ponto.caminho, opcoes),
        )?;
        Ok((perfil, ativa))
    }

    /// Espera a rede entrar. `senha_nova`: a senha foi junto, então se o sistema pede outra é
    /// porque a que veio não serve; na guardada, ele pode só estar esperando a carteira abrir.
    fn esperar(
        &self,
        ativa: &OwnedObjectPath,
        placa: &Placa,
        senha_nova: bool,
        prazo: Duration,
    ) -> Result<(), Queda> {
        let comeco = Instant::now();
        loop {
            let (estado, motivo): (u32, u32) = self
                .ler_valor::<OwnedValue>(&placa.caminho, APARELHO, "StateReason")
                .ok()
                .and_then(|v| <(u32, u32)>::try_from(v).ok())
                .unwrap_or((0, 0));
            // Ativação que o sistema já esqueceu é ativação que caiu.
            let da_ativa = self
                .ler_valor::<u32>(ativa, ATIVA, "State")
                .unwrap_or(ATIVA_CAIU);
            if da_ativa == ATIVA_NO_AR {
                return Ok(());
            }
            if estado == APARELHO_PEDE_SENHA && (senha_nova || motivo == SENHA_ERRADA) {
                return Err(Queda::Senha);
            }
            if da_ativa == ATIVA_CAIU {
                return Err(match motivo {
                    SEM_SENHA | SENHA_ERRADA => Queda::Senha,
                    NAO_ACHOU => Queda::NaoAchou,
                    m if SEM_ENDERECO.contains(&m) => Queda::SemEndereco,
                    _ => Queda::Caiu,
                });
            }
            if comeco.elapsed() > prazo {
                return Err(Queda::Demorou);
            }
            std::thread::sleep(self.espera.passo);
        }
    }

    /// Volta para a rede que estava no ar e diz como ficou.
    fn voltar(&self, antes: Option<&Guardada>, placa: &Placa) -> String {
        let Some(g) = antes else {
            return "Você continua sem Wi-Fi.".into();
        };
        let nome = nome_de(&g.ssid);
        let voltou = self
            .ativar(
                &g.caminho,
                placa,
                ObjectPath::from_static_str_unchecked("/"),
            )
            .map(|a| self.esperar(&a, placa, false, self.espera.voltar));
        match voltou {
            Ok(Ok(())) => format!("Você voltou para {nome}."),
            _ => format!("{nome} ainda não voltou: escolha de novo na lista."),
        }
    }

    pub fn trocar(&self, id: &str, senha: Option<&Senha>) -> Result<Troca, Falha> {
        if !self.deixa_trocar()? {
            return Err(sem_permissao());
        }
        let nao_achou = || Falha::nova(Tipo::NaoDeu, "Essa rede sumiu da lista. Procure de novo.");
        let placa = self.placa_wifi()?.ok_or_else(nao_achou)?;
        let ponto = self
            .pontos(&placa)?
            .into_iter()
            .filter(|p| id_de(&p.ssid) == id)
            .max_by_key(|p| p.sinal)
            .ok_or_else(nao_achou)?;
        let nome = nome_de(&ponto.ssid);
        let antes = self.em_uso(&placa);
        let guardada = self
            .guardadas()?
            .into_iter()
            .filter(|g| g.ssid == ponto.ssid)
            .max_by_key(|g| g.usada_em);

        let (perfil, ativa) = match (senha, guardada) {
            (None, Some(g)) => {
                let ativa = self.ativar(&g.caminho, &placa, ponto.caminho.as_ref())?;
                (g.caminho, ativa)
            }
            (senha, _) => {
                match ponto.chave.seguranca() {
                    Seguranca::Outra => {
                        return Err(Falha::nova(
                            Tipo::SemPermissao,
                            format!("{nome} pede um cadastro que só o painel completo faz."),
                        ))
                    }
                    Seguranca::Senha => ponto.chave.aceita(senha.map_or("", |s| &s.0))?,
                    Seguranca::Aberta => {}
                }
                self.criar(&ponto, &placa, senha)?
            }
        };
        let prazo = self.espera.conectar;
        if let Err(queda) = self.esperar(&ativa, &placa, senha.is_some(), prazo) {
            // Derruba o pedido: some junto a pergunta de senha que o KDE abriria por cima.
            let _ = self.chamar::<_, ()>(RAIZ, NM, "DeactivateConnection", &(&ativa,));
            let como_ficou = self.voltar(antes.as_ref(), &placa);
            return Err(Falha::nova(
                queda.tipo(),
                format!("{} {como_ficou}", queda.frase(&nome)),
            ));
        }
        let uso = self.guardada(perfil);
        let da_maquina = match (&uso, senha) {
            (Some(g), Some(s)) if g.da_conta => self.promover(g, s),
            (Some(g), _) => !g.da_conta,
            (None, _) => false,
        };
        Ok(Troca { nome, da_maquina })
    }

    /// Passa a rede para a máquina; se não der, ela fica guardada só nesta conta.
    fn promover(&self, g: &Guardada, senha: &Senha) -> bool {
        match (self.guardar)(&g.uuid, senha) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("novasce-ajustes: a rede ficou só na conta: {e}");
                let (vazio, extra) = (Perfil::new(), HashMap::<&str, Value<'_>>::new());
                let _ = self.chamar::<_, HashMap<String, OwnedValue>>(
                    &g.caminho,
                    PERFIL,
                    "Update2",
                    &(vazio, GRAVAR, extra),
                );
                false
            }
        }
    }

    /// Para a rede em uso que ficou só na conta. A senha vem do próprio NetworkManager.
    pub fn deixar_na_maquina(&self) -> Result<(), Falha> {
        let nao_deu = |porque: &str| Falha::nova(Tipo::NaoDeu, porque);
        let g = self
            .placa_wifi()?
            .and_then(|p| self.em_uso(&p))
            .ok_or_else(|| nao_deu("Nenhuma rede em uso para guardar."))?;
        if !g.da_conta {
            return Ok(());
        }
        let segredos: Perfil = self.chamar(&g.caminho, PERFIL, "GetSecrets", &(SEGURANCA,))?;
        let senha = segredos
            .get(SEGURANCA)
            .and_then(|s| s.get("psk"))
            .and_then(|v| v.downcast_ref::<String>().ok())
            .map(Senha)
            .ok_or_else(|| nao_deu("Rede sem senha fica só na sua conta."))?;
        (self.guardar)(&g.uuid, &senha)
            .map_err(|_| nao_deu("A máquina não guardou a rede. Ela continua só na sua conta."))
    }
}

/// O `LastScan` conta em milissegundos desde que a máquina ligou.
fn ha_quantos_segundos(em_ms: u64) -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` é um timespec válido e vive durante a chamada.
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
    (t.tv_sec as u64).saturating_sub(em_ms / 1000)
}

#[cfg(test)]
#[path = "rede_nm_testes.rs"]
mod testes;
