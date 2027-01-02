//! O sinal de minuto em minuto, na sede e na máquina que trabalha sozinha. É por ele que a casa sabe, em
//! uns dez minutos, que a máquina sumiu, e a que horas ela voltou. Ler `docs/sumiu-ou-travou.md`.
//!
//! Um pedido por vez, num fio só: o que atrasa não empilha, o minuto seguinte manda a foto de agora.
use crate::dia;
use novasce_core::config::{Config, ErroConfig, CONFIG_DA_IMAGEM, CONFIG_DA_MAQUINA};
use novasce_core::contrato::{Dia, EstadoDaSessao, SessaoNaFoto};
use novasce_core::sistema::{
    ler_papel, rodada_em_andamento, CAMINHO_PAPEL, SEM_COLETOR, TRAVA_DOS_AGENTES,
};
use novasce_core::tenancy::{ClienteTenancy, ErroTenancy};
use novasce_core::token::{GuardaDoToken, CAMINHO_DA_MAQUINA};
use novasce_core::{gravar, saude};
use novasce_internet::Vigia;
use std::cell::{Cell, RefCell};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Some quando a máquina reinicia. Não tem segredo: qualquer conta lê.
pub const ESTADO: &str = "/run/novasce-sinal-minuto/estado.json";

pub const MINUTO: Duration = Duration::from_secs(60);
/// A rede que pisca não vira um pedido por piscada.
const RESPIRO: Duration = Duration::from_secs(15);
/// Uma recusa que passou precisa caber nos dez minutos em que a casa dá a máquina por sumida.
const MAIOR_ESPERA: Duration = Duration::from_secs(5 * 60);
/// O máximo que se obedece ao `Retry-After`.
const MAIOR_PEDIDO: Duration = Duration::from_secs(60 * 60);
/// O Tenancy de antes do dia dela responde 404. De quanto em quanto tempo se confere se ele já mudou.
const DIA_DE_NOVO: Duration = Duration::from_secs(10 * 60);
/// O `novasce-internet` responde em milissegundos. Passou disto, ele congelou.
const PERGUNTA_DA_REDE: Duration = Duration::from_secs(5);

/// Como está o sinal. O texto que vem junto é o motivo, para o registro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Situacao {
    Mandando,
    SemRegistro,
    SemRede,
    SemResposta(String),
    Recusado(String),
    TokenRecusado,
    TokenIlegivel(String),
}

impl Situacao {
    fn nome(&self) -> &'static str {
        match self {
            Situacao::Mandando => "mandando",
            Situacao::SemRegistro => "sem-registro",
            Situacao::SemRede => "sem-rede",
            Situacao::SemResposta(_) => "sem-resposta",
            Situacao::Recusado(_) => "recusado",
            Situacao::TokenRecusado => "token-recusado",
            Situacao::TokenIlegivel(_) => "token-ilegivel",
        }
    }

    fn frase(&self) -> String {
        match self {
            Situacao::Mandando => "O Tenancy recebe o sinal de minuto em minuto.".into(),
            Situacao::SemRegistro => {
                "Máquina sem registro no Tenancy. O sinal começa quando ela for registrada.".into()
            }
            Situacao::SemRede => "Sem rede nenhuma. O sinal volta junto com a rede.".into(),
            Situacao::SemResposta(m) => {
                format!("O Tenancy não respondeu ({m}). Tento de novo a cada minuto.")
            }
            Situacao::Recusado(m) => {
                format!("O Tenancy recusou o sinal ({m}). Tento de novo cada vez mais devagar, até de 5 em 5 minutos.")
            }
            Situacao::TokenRecusado => "O token desta máquina não vale mais. Parei de mandar o sinal. Ele volta quando a máquina for registrada de novo: sudo novasce-sinal pair".into(),
            Situacao::TokenIlegivel(m) => format!("Não li o token da máquina: {m}"),
        }
    }
}

/// Tudo o que o ritmo usa de fora. No teste, o relógio é de mentira.
pub trait Casa {
    /// Um relógio que só anda para a frente.
    fn agora(&self) -> Duration;
    /// `true`: a rede voltou no meio da espera, que acabou antes.
    fn esperar(&mut self, quanto: Duration) -> bool;
    /// O papel e o `sem-coletor` ainda pedem este serviço?
    fn manda_aqui(&self) -> bool;
    fn token(&self) -> Result<Option<String>, String>;
    fn sem_rede(&self) -> bool;
    fn mandar(&self, token: &str) -> Result<(), ErroTenancy>;
    /// Roda a cada volta. `mudou`: a situação é outra, e vale uma linha no registro.
    fn anotar(&mut self, situacao: &Situacao, mudou: bool);
}

/// Quando tentar de novo, e por quê.
#[derive(Default)]
struct Ritmo {
    proxima: Duration,
    ultima: Duration,
    recusas: u32,
    /// A API disse quanto esperar: nem a volta da rede adianta.
    pediu: bool,
    /// O token que o Tenancy não aceita mais. Com ele, nem se tenta.
    recusado: Option<String>,
}

impl Ritmo {
    /// Uma volta: manda a foto se for a hora. `None`: ainda não é, e nada mudou.
    fn volta(&mut self, casa: &impl Casa) -> Option<Situacao> {
        let token = match casa.token() {
            Ok(Some(token)) => token,
            Ok(None) => return Some(Situacao::SemRegistro),
            Err(m) => return Some(Situacao::TokenIlegivel(m)),
        };
        if let Some(recusado) = &self.recusado {
            if *recusado == token {
                return Some(Situacao::TokenRecusado);
            }
            // Registrada de novo: começa do zero, agora.
            *self = Ritmo::default();
        }
        let agora = casa.agora();
        if agora < self.proxima {
            return None;
        }
        if casa.sem_rede() {
            return Some(Situacao::SemRede);
        }
        self.ultima = agora;
        let feito = casa.mandar(&token);
        let mut espera = MINUTO;
        let pediu = match &feito {
            Err(ErroTenancy::Http { espere, .. }) => espere.unwrap_or_default().min(MAIOR_PEDIDO),
            _ => Duration::ZERO,
        };
        let situacao = match feito {
            Ok(()) => Situacao::Mandando,
            Err(ErroTenancy::NaoAutorizado) => {
                self.recusado = Some(token);
                Situacao::TokenRecusado
            }
            Err(e @ ErroTenancy::Rede(_)) => Situacao::SemResposta(e.to_string()),
            Err(e @ ErroTenancy::Http { status: 500.., .. }) => {
                Situacao::SemResposta(e.to_string())
            }
            // Recusa pode ser passageira (uma publicação do Tenancy no meio): 1, 2, 4 e daí de 5 em 5 minutos.
            Err(e) => {
                espera = (MINUTO * 2u32.pow(self.recusas.min(6))).min(MAIOR_ESPERA);
                self.recusas += 1;
                Situacao::Recusado(e.to_string())
            }
        };
        if !matches!(situacao, Situacao::Recusado(_)) {
            self.recusas = 0;
        }
        self.pediu = !pediu.is_zero();
        // Conta do começo do pedido, para o minuto não escorregar; o que passou da hora não se repõe.
        self.proxima = (self.ultima + espera.max(pediu)).max(casa.agora() + RESPIRO);
        Some(situacao)
    }

    /// A rede voltou: o que falhou por falta dela não espera o minuto inteiro.
    fn rede_voltou(&mut self, situacao: Option<&Situacao>) {
        if matches!(situacao, Some(Situacao::SemResposta(_))) && !self.pediu {
            self.proxima = self.proxima.min(self.ultima + RESPIRO);
        }
    }
}

/// Manda até o papel mudar ou o `sem-coletor` aparecer. Quem decide se volta é a unidade.
pub fn rodar(casa: &mut impl Casa) {
    let mut ritmo = Ritmo::default();
    let mut ultima: Option<Situacao> = None;
    while casa.manda_aqui() {
        let nova = ritmo.volta(casa).or_else(|| ultima.clone());
        if let Some(s) = &nova {
            let mudou = ultima.as_ref().map(Situacao::nome) != Some(s.nome());
            casa.anotar(s, mudou);
        }
        ultima = nova;
        // Nunca mais de um minuto parado: é o que avisa o systemd de que não travou, e é o que percebe o
        // registro novo.
        let falta = ritmo.proxima.saturating_sub(casa.agora());
        let espera = if falta.is_zero() {
            MINUTO
        } else {
            falta.min(MINUTO)
        };
        if casa.esperar(espera) {
            ritmo.rede_voltou(ultima.as_ref());
        }
    }
}

/// Onde ficam os arquivos. A raiz só não é `/` no teste.
struct Onde(PathBuf);
impl Onde {
    fn de(&self, absoluto: &str) -> PathBuf {
        self.0.join(absoluto.trim_start_matches('/'))
    }
}

/// A máquina de verdade.
pub struct Maquina {
    onde: Onde,
    tenancy: String,
    guarda: GuardaDoToken,
    comecou: Instant,
    volta: Receiver<()>,
    /// A pergunta sobre a rede que ainda não teve resposta.
    pergunta: RefCell<Option<Receiver<bool>>>,
    desde: i64,
    ultima_foto: Cell<Option<i64>>,
    /// Como foi o último envio do dia, para o estado. Nada aqui muda a situação do sinal.
    dia: Cell<&'static str>,
    dia_de_novo: Cell<Duration>,
}

impl Maquina {
    pub fn nova(raiz: &Path) -> Result<Maquina, ErroConfig> {
        let onde = Onde(raiz.to_path_buf());
        let config = Config::carregar_de(&onde.de(CONFIG_DA_IMAGEM), &onde.de(CONFIG_DA_MAQUINA))?;
        let (avisa, volta) = channel();
        // Só acorda: o fio dele vive sozinho até o programa acabar.
        Vigia::nova(move || {
            let _ = avisa.send(());
        });
        Ok(Maquina {
            guarda: GuardaDoToken::em(onde.de(CAMINHO_DA_MAQUINA)),
            onde,
            tenancy: config.tenancy_api,
            comecou: Instant::now(),
            volta,
            pergunta: RefCell::default(),
            desde: 0,
            ultima_foto: Cell::new(None),
            dia: Cell::new("ainda-nao"),
            dia_de_novo: Cell::default(),
        })
    }

    /// As sessões que o sistema sabe contar sem olhar o trabalho de ninguém: a rodada dos agentes.
    fn sessoes(&self) -> Vec<SessaoNaFoto> {
        let rodando = rodada_em_andamento(&self.onde.de(TRAVA_DOS_AGENTES));
        rodando
            .then_some(SessaoNaFoto {
                id: "agentes",
                titulo: "Agentes",
                estado: EstadoDaSessao::Trabalhando,
            })
            .into_iter()
            .collect()
    }

    /// O dia dela vai logo depois da foto. Se não for, o sinal segue igual: é por ele que a casa sabe que a
    /// máquina está de pé.
    fn mandar_o_dia(&self, tenancy: &ClienteTenancy, token: &str) {
        let agora = self.comecou.elapsed();
        if agora < self.dia_de_novo.get() {
            return;
        }
        let caderno = dia::caderno_em(&self.onde.0);
        let sessoes = dia::ler(&caderno, segundos_de_1970(), &dia::este_boot());
        let como = match tenancy.enviar_dia(token, &Dia { sessoes }) {
            Ok(()) => "mandando",
            Err(ErroTenancy::SemModulo) => "tenancy-sem-a-pagina",
            Err(ErroTenancy::Rede(_) | ErroTenancy::Http { status: 500.., .. }) => "sem-resposta",
            Err(_) => "recusado",
        };
        if matches!(como, "tenancy-sem-a-pagina" | "recusado") {
            self.dia_de_novo.set(agora + DIA_DE_NOVO);
        }
        if self.dia.replace(como) != como {
            println!("O dia dela: {como}.");
        }
    }
}

impl Casa for Maquina {
    fn agora(&self) -> Duration {
        self.comecou.elapsed()
    }

    fn esperar(&mut self, quanto: Duration) -> bool {
        let voltou = match self.volta.recv_timeout(quanto) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            // Ninguém mais avisa da volta: sobra o relógio. Sem isto, a espera viraria um laço apertado.
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(quanto);
                false
            }
        };
        while self.volta.try_recv().is_ok() {}
        voltou
    }

    fn manda_aqui(&self) -> bool {
        ler_papel(&self.onde.de(CAMINHO_PAPEL)).is_some_and(|p| p.roda_agentes())
            && !self.onde.de(SEM_COLETOR).exists()
    }

    fn token(&self) -> Result<Option<String>, String> {
        self.guarda
            .ler()
            .map(|m| m.map(|m| m.machine_token))
            .map_err(|e| e.to_string())
    }

    fn sem_rede(&self) -> bool {
        // Pergunta na hora, e não ao vigia: ele guarda a última resposta, e se o novasce-internet morresse
        // sem rede este serviço ficaria calado para sempre. Sem resposta, ou sem ela a tempo, tenta.
        let mut pergunta = self.pergunta.borrow_mut();
        // A que ficou sem resposta ainda pode estar esperando: uma por vez, senão sobraria um fio por minuto.
        let espera = pergunta.take().unwrap_or_else(|| {
            let (tx, rx) = channel();
            std::thread::spawn(move || tx.send(novasce_internet::sem_rede()));
            rx
        });
        match espera.recv_timeout(PERGUNTA_DA_REDE) {
            Ok(sem) => sem,
            Err(RecvTimeoutError::Timeout) => {
                *pergunta = Some(espera);
                false
            }
            Err(RecvTimeoutError::Disconnected) => false,
        }
    }

    /// Cliente novo a cada minuto: a conexão guardada já teria caído do outro lado.
    fn mandar(&self, token: &str) -> Result<(), ErroTenancy> {
        let foto = saude::foto(&self.onde.de("/var/lib/novasce"), self.sessoes());
        let tenancy = ClienteTenancy::com_hora(&self.tenancy);
        tenancy.enviar_foto(token, &foto)?;
        self.ultima_foto.set(Some(segundos_de_1970()));
        self.mandar_o_dia(&tenancy, token);
        Ok(())
    }

    fn anotar(&mut self, situacao: &Situacao, mudou: bool) {
        if mudou {
            self.desde = segundos_de_1970();
            println!("{}", situacao.frase());
        }
        let estado = serde_json::json!({
            "situacao": situacao.nome(),
            "desde": self.desde,
            "ultimaFoto": self.ultima_foto.get(),
            "dia": self.dia.get(),
        });
        // Sem o arquivo, o registro do sistema ainda diz; o sinal não para por isso.
        let _ = gravar::de_uma_vez(
            &self.onde.de(ESTADO),
            format!("{estado}\n").as_bytes(),
            0o644,
        );
        // Numa linha só: o motivo vem do outro lado, e cada linha aqui é uma ordem ao systemd.
        let frase = situacao.frase().replace('\n', " ");
        avisar_o_systemd(&format!("WATCHDOG=1\nSTATUS={frase}"));
    }
}

pub fn segundos_de_1970() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Conta ao systemd que o serviço está vivo. Parou de contar, ele religa (`WatchdogSec`).
pub fn avisar_o_systemd(texto: &str) {
    let Some(porta) = std::env::var_os("NOTIFY_SOCKET") else {
        return;
    };
    if let Ok(s) = UnixDatagram::unbound() {
        let _ = s.send_to(texto.as_bytes(), Path::new(&porta));
    }
}
