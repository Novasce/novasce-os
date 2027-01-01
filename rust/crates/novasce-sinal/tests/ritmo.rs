//! O ritmo do sinal com um relógio de mentira e um Tenancy de mentira: horas de queda em milissegundos.
mod comum;
use comum::Tenancy;
use novasce_core::contrato::Foto;
use novasce_core::tenancy::{ClienteTenancy, ErroTenancy};
use novasce_sinal::minuto::{rodar, Casa, Situacao};
use std::cell::{Cell, RefCell};
use std::time::Duration;

/// Sem sinal por mais que isto, a casa dá a máquina por sumida.
const SUMIU: u64 = 10 * 60;

enum Acontece {
    Rede(bool),
    Responde(u16),
    Token(&'static str),
    /// Cada pedido passa a demorar tantos segundos.
    Demora(u64),
}
use Acontece::*;

struct Mundo<'a> {
    tenancy: &'a Tenancy,
    agora: Cell<u64>,
    ate: u64,
    rede: bool,
    token: &'static str,
    demora: u64,
    /// O que ainda vai acontecer, em ordem, com o segundo de cada um.
    roteiro: Vec<(u64, Acontece)>,
    /// O segundo de cada tentativa, e se ela chegou.
    tentativas: RefCell<Vec<(u64, bool)>>,
    registro: Vec<String>,
}

impl<'a> Mundo<'a> {
    fn novo(tenancy: &'a Tenancy, de: u64, ate: u64, roteiro: Vec<(u64, Acontece)>) -> Mundo<'a> {
        Mundo {
            tenancy,
            agora: Cell::new(de),
            ate,
            rede: true,
            token: "nvos_m_um",
            demora: 0,
            roteiro,
            tentativas: RefCell::default(),
            registro: vec![],
        }
    }
    fn rodar(mut self) -> Self {
        self.passar_para(self.agora.get());
        rodar(&mut self);
        self
    }
    /// Anda o relógio até `t`, ou até a rede voltar.
    fn passar_para(&mut self, t: u64) -> bool {
        while self.roteiro.first().is_some_and(|(quando, _)| *quando <= t) {
            let (quando, o_que) = self.roteiro.remove(0);
            self.agora.set(self.agora.get().max(quando));
            match o_que {
                Responde(s) => self.tenancy.passa_a_responder(s),
                Token(t) => self.token = t,
                Demora(s) => self.demora = s,
                Rede(ligada) => {
                    let voltou = ligada && !self.rede;
                    self.rede = ligada;
                    if voltou {
                        return true;
                    }
                }
            }
        }
        self.agora.set(self.agora.get().max(t));
        false
    }
    fn chegaram(&self) -> Vec<u64> {
        let t = self.tentativas.borrow();
        t.iter().filter(|(_, ok)| *ok).map(|(q, _)| *q).collect()
    }
    fn tentou(&self) -> Vec<u64> {
        self.tentativas.borrow().iter().map(|(q, _)| *q).collect()
    }
}

impl Casa for Mundo<'_> {
    fn agora(&self) -> Duration {
        Duration::from_secs(self.agora.get())
    }
    fn esperar(&mut self, quanto: Duration) -> bool {
        assert!(
            quanto <= Duration::from_secs(60),
            "o systemd acharia que travou"
        );
        assert!(!quanto.is_zero(), "laço apertado");
        self.passar_para(self.agora.get() + quanto.as_secs())
    }
    fn manda_aqui(&self) -> bool {
        self.agora.get() < self.ate
    }
    fn token(&self) -> Result<Option<String>, String> {
        Ok((!self.token.is_empty()).then(|| self.token.to_string()))
    }
    fn sem_rede(&self) -> bool {
        !self.rede
    }
    fn mandar(&self, token: &str) -> Result<(), ErroTenancy> {
        let foto = Foto {
            sessoes: vec![],
            memoria_usada_pct: None,
            carga: None,
            saude: Default::default(),
        };
        let r = ClienteTenancy::novo(&self.tenancy.api).enviar_foto(token, &foto);
        self.tentativas
            .borrow_mut()
            .push((self.agora.get(), r.is_ok()));
        self.agora.set(self.agora.get() + self.demora);
        r
    }
    fn anotar(&mut self, s: &Situacao, mudou: bool) {
        if mudou {
            let nome = format!("{s:?}");
            self.registro
                .push(nome.split('(').next().unwrap().to_string());
        }
    }
}

/// O que a casa vê: (último sinal, quando deu por sumida, quando voltou).
fn quedas(sinais: &[u64]) -> Vec<(u64, u64, u64)> {
    sinais
        .windows(2)
        .filter(|j| j[1] - j[0] > SUMIU)
        .map(|j| (j[0], j[0] + SUMIU, j[1]))
        .collect()
}

const MIN: u64 = 60;

/// A luz cai: o programa morre no minuto 5 e a máquina liga no 16, ainda sem rede. Ninguém entra.
#[test]
fn a_luz_cai_fica_mais_de_dez_minutos_e_volta() {
    let t = Tenancy::novo();
    let antes = Mundo::novo(&t, 0, 5 * MIN, vec![]).rodar();
    let mut ligou = Mundo::novo(&t, 16 * MIN, 20 * MIN, vec![(16 * MIN + 40, Rede(true))]);
    ligou.rede = false;
    let depois = ligou.rodar();

    let mut sinais = antes.chegaram();
    assert_eq!(sinais, [0, 60, 120, 180, 240]);
    // No segundo em que há rede, e nem uma tentativa antes.
    assert_eq!(depois.tentou()[..2], [16 * MIN + 40, 17 * MIN + 40]);
    sinais.extend(depois.chegaram());
    assert_eq!(quedas(&sinais), [(4 * MIN, 14 * MIN, 16 * MIN + 40)]);
    assert_eq!(depois.registro, ["SemRede", "Mandando"]);
    assert_eq!(t.chegou().len(), sinais.len(), "nada em dobro");
}

/// A rede cai com a máquina ligada: ninguém bate à toa, e a volta acorda o sinal na hora.
#[test]
fn a_rede_cai_dez_minutos_e_volta() {
    let t = Tenancy::novo();
    let m = Mundo::novo(
        &t,
        0,
        20 * MIN,
        vec![(5 * MIN - 1, Rede(false)), (15 * MIN + 25, Rede(true))],
    )
    .rodar();
    let s = m.tentou();
    assert_eq!(s[..6], [0, 60, 120, 180, 240, 15 * MIN + 25]);
    assert_eq!(m.chegaram(), s);
    assert_eq!(
        quedas(&s),
        [(4 * MIN, 14 * MIN, 15 * MIN + 25)],
        "a casa sabe a hora do último sinal e a da volta"
    );
    assert_eq!(m.registro, ["Mandando", "SemRede", "Mandando"]);
}

#[test]
fn o_tenancy_fora_do_ar_ganha_uma_tentativa_por_minuto_e_uma_linha_no_registro() {
    let t = Tenancy::novo();
    let m = Mundo::novo(
        &t,
        0,
        60 * MIN,
        vec![(1, Responde(502)), (50 * MIN, Responde(204))],
    )
    .rodar();
    assert_eq!(m.tentou(), (0..60).map(|n| n * MIN).collect::<Vec<_>>());
    assert_eq!(m.registro, ["Mandando", "SemResposta", "Mandando"]);
}

#[test]
fn token_recusado_para_ate_a_maquina_ser_registrada_de_novo() {
    let t = Tenancy::novo();
    let m = Mundo::novo(
        &t,
        0,
        24 * 60 * MIN,
        vec![
            (90, Responde(401)),
            // A rede que cai e volta não faz tentar de novo com o mesmo token.
            (60 * MIN, Rede(false)),
            (61 * MIN, Rede(true)),
            (600 * MIN + 30, Responde(204)),
            (600 * MIN + 30, Token("nvos_m_dois")),
            (602 * MIN, Token("")),
        ],
    )
    .rodar();
    assert_eq!(m.tentou()[..3], [0, 60, 120], "uma recusa, e só");
    let volta = m.tentou()[3];
    assert!(
        (600 * MIN + 30..=601 * MIN + 30).contains(&volta),
        "{volta}"
    );
    assert_eq!(t.chegou()[3].token, "Bearer nvos_m_dois");
    assert_eq!(
        m.registro,
        ["Mandando", "TokenRecusado", "Mandando", "SemRegistro"]
    );
}

/// 404 ou 429 por alguns minutos é uma publicação do Tenancy, ou ele cheio: a máquina não pode passar por
/// sumida por causa disso.
#[test]
fn recusa_passageira_nao_vira_sumico_e_a_que_fica_espaca_ate_cinco_minutos() {
    let t = Tenancy::novo();
    for recusa in [404, 429, 403] {
        for dura in 2..=8 {
            t.passa_a_responder(204);
            let roteiro = vec![(1, Responde(recusa)), (dura * MIN - 1, Responde(204))];
            let m = Mundo::novo(&t, 0, 60 * MIN, roteiro).rodar();
            assert_eq!(quedas(&m.chegaram()), [], "{recusa} por {dura} minutos");
        }
    }

    t.passa_a_responder(403);
    let longa = Mundo::novo(&t, 0, 24 * 60 * MIN, vec![]).rodar();
    let s = longa.tentou();
    assert_eq!(s[..6], [0, MIN, 3 * MIN, 7 * MIN, 12 * MIN, 17 * MIN]);
    assert!(s.windows(2).all(|j| j[1] - j[0] <= 5 * MIN));
    assert!(s.len() < 24 * 60 / 5 + 5, "{}", s.len());
    assert_eq!(longa.registro, ["Recusado"]);
}

/// A API pode pedir mais do que o teto (`Retry-After`), e quem manda é ela. Menos que o nosso passo, não.
#[test]
fn espera_o_que_a_api_pedir() {
    let t = Tenancy::novo();
    for recusa in [429, 503] {
        t.passa_a_responder(recusa);
        t.pede_espera(8 * MIN);
        let m = Mundo::novo(&t, 0, 30 * MIN, vec![]).rodar();
        assert_eq!(m.tentou(), [0, 8 * MIN, 16 * MIN, 24 * MIN], "{recusa}");
        t.pede_espera(3);
        let m = Mundo::novo(&t, 0, 2 * MIN, vec![]).rodar();
        assert_eq!(m.tentou(), [0, MIN], "{recusa}");
        // Um pedido sem pé nem cabeça não cala a máquina para sempre.
        t.pede_espera(u64::MAX);
        let m = Mundo::novo(&t, 0, 90 * MIN, vec![]).rodar();
        assert_eq!(m.tentou(), [0, 60 * MIN], "{recusa}");
    }
}

#[test]
fn pedido_que_demora_nao_empilha() {
    let t = Tenancy::novo();
    let m = Mundo::novo(
        &t,
        0,
        10 * MIN,
        vec![(30, Demora(90)), (5 * MIN, Demora(0))],
    )
    .rodar();
    let s = m.tentou();
    // Um acaba, respira, e só então sai o outro; o minuto perdido não se repõe depois.
    assert_eq!(s[..5], [0, 60, 165, 270, 375]);
    assert!(s[4..].windows(2).all(|j| j[1] - j[0] == MIN), "{s:?}");
}

#[test]
fn rede_que_pisca_nao_vira_um_pedido_por_piscada() {
    let t = Tenancy::novo();
    t.passa_a_responder(503);
    let pisca = (0..300).map(|n| (n * 2, Rede(n % 2 == 1))).collect();
    let m = Mundo::novo(&t, 0, 10 * MIN, pisca).rodar();
    assert!(!m.tentou().is_empty());
    assert!(m.tentou().windows(2).all(|j| j[1] - j[0] >= 15));
}
