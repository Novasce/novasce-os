//! O Meu dia abre sozinho na primeira entrada do dia. O Novasce OS só abre a tela; o Meu dia é do Tenancy.
use chrono::{NaiveDate, NaiveDateTime, Timelike};
use novasce_casa::caminhos::Caminhos;
use novasce_casa::nucleo::Papel;
use novasce_casa::{json_atomico, preferencias};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const AVISO_FORA: &str = "Ajuda: o Tenancy não respondeu. O Meu dia espera ele voltar.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EstadoManha {
    pub ultimo_dia: Option<String>,
}

pub fn dia_de_trabalho(agora: NaiveDateTime) -> NaiveDate {
    if agora.hour() < 5 {
        agora.date().pred_opt().unwrap_or(agora.date())
    } else {
        agora.date()
    }
}

/// Até quanto tempo depois de a pessoa chegar a janela ainda abre sozinha. O Wi-Fi leva uns segundos para
/// ligar; depois disso ela já está trabalhando, e uma janela no meio atrapalha: vira um aviso com botão.
pub const CHEGADA: Duration = Duration::from_secs(10 * 60);
/// Depois disso, só a próxima chegada ou a volta da internet tentam de novo.
pub const DESISTE: Duration = Duration::from_secs(2 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resultado {
    /// Abriu, ofereceu, ou não é para abrir hoje: não há o que tentar.
    Feito,
    /// Não há rede nenhuma: nem se tentou. A volta dela é um sinal.
    SemRede,
    /// O Tenancy não respondeu.
    Fora,
}

/// O que a manhã pede ao computador.
pub trait Mesa {
    /// Há uma pessoa nesta conta? A da Sala não é de ninguém, e a máquina que trabalha sozinha também não.
    fn tem_pessoa(&self) -> bool;
    fn sem_rede(&self) -> bool;
    fn responde(&self) -> bool;
    fn abrir(&self) -> Result<(), String>;
    fn oferecer(&self) -> Result<(), String>;
}

/// Na máquina que trabalha sozinha quem entra está de passagem, para cuidar dela.
pub fn tem_pessoa(conta_sede: bool, papel: Option<Papel>) -> bool {
    !conta_sede && papel != Some(Papel::Autonoma)
}

/// Uma tentativa. Abre no máximo uma vez por dia: o dia se anota antes de abrir, e sem onde anotar nada
/// abre, para a janela não voltar a cada vez que a tela destranca.
pub fn tentar(
    c: &Caminhos,
    m: &dyn Mesa,
    agora: NaiveDateTime,
    desde_que_chegou: Duration,
) -> Resultado {
    if !m.tem_pessoa() || !preferencias::ler(c).manha {
        return Resultado::Feito;
    }
    let antes: EstadoManha = json_atomico::ler(&caminho(c));
    let hoje = dia_de_trabalho(agora).to_string();
    if antes.ultimo_dia.as_ref() == Some(&hoje) {
        return Resultado::Feito;
    }
    if m.sem_rede() {
        return Resultado::SemRede;
    }
    if !m.responde() {
        return Resultado::Fora;
    }
    let marca = EstadoManha {
        ultimo_dia: Some(hoje),
    };
    if let Err(e) = json_atomico::gravar(&caminho(c), &marca) {
        eprintln!("novasce-barra: o Meu dia não abriu, porque o dia não se anota: {e}");
        return Resultado::Feito;
    }
    let feito = if desde_que_chegou < CHEGADA {
        m.abrir()
    } else {
        m.oferecer()
    };
    if let Err(e) = feito {
        eprintln!("novasce-barra: o Meu dia não abriu: {e}");
        // Nada apareceu: a próxima chegada tenta de novo.
        let _ = json_atomico::gravar(&caminho(c), &antes);
    }
    Resultado::Feito
}

/// Quanto esperar até a próxima tentativa. `None`: só um sinal (a chegada ou a volta da internet) tenta de novo.
pub fn proxima(ultimo: Resultado, desde_que_chegou: Duration) -> Option<Duration> {
    match ultimo {
        Resultado::Fora if desde_que_chegou < CHEGADA => Some(Duration::from_secs(60)),
        Resultado::Fora if desde_que_chegou < DESISTE => Some(Duration::from_secs(300)),
        _ => None,
    }
}

pub fn tenancy_responde(web: &str) -> bool {
    let url = novasce_casa::abrir::juntar(web, "/meu-dia");
    match ureq::get(&url).timeout(Duration::from_secs(5)).call() {
        Ok(_) => true,
        // Sem a página ou com o Tenancy quebrado, a janela abriria num erro.
        Err(ureq::Error::Status(codigo, _)) => codigo < 500 && codigo != 404,
        Err(_) => false,
    }
}

pub fn caminho(c: &Caminhos) -> std::path::PathBuf {
    c.estado_novasce().join("manha.json")
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::io::{Read, Write};

    fn d(s: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn o_dia_vira_as_cinco() {
        assert_eq!(
            dia_de_trabalho(d("2026-10-23 04:59")),
            NaiveDate::from_ymd_opt(2026, 10, 22).unwrap()
        );
        assert_eq!(
            dia_de_trabalho(d("2026-10-23 08:41")),
            NaiveDate::from_ymd_opt(2026, 10, 23).unwrap()
        );
    }

    /// Um computador de mentira, com a pasta da pessoa de verdade.
    struct Falsa {
        papel: Option<Papel>,
        conta_sede: bool,
        sem_rede: Cell<bool>,
        responde: Cell<bool>,
        abre: Cell<bool>,
        feito: RefCell<Vec<&'static str>>,
    }
    impl Default for Falsa {
        fn default() -> Self {
            Falsa {
                papel: Some(Papel::Notebook),
                conta_sede: false,
                sem_rede: Cell::new(false),
                responde: Cell::new(true),
                abre: Cell::new(true),
                feito: RefCell::default(),
            }
        }
    }
    impl Mesa for Falsa {
        fn tem_pessoa(&self) -> bool {
            tem_pessoa(self.conta_sede, self.papel)
        }
        fn sem_rede(&self) -> bool {
            self.sem_rede.get()
        }
        fn responde(&self) -> bool {
            self.feito.borrow_mut().push("perguntou");
            self.responde.get()
        }
        fn abrir(&self) -> Result<(), String> {
            self.feito.borrow_mut().push("abriu");
            self.abre.get().then_some(()).ok_or("sem flatpak".into())
        }
        fn oferecer(&self) -> Result<(), String> {
            self.feito.borrow_mut().push("ofereceu");
            Ok(())
        }
    }
    impl Falsa {
        fn tirar(&self) -> Vec<&'static str> {
            self.feito.take()
        }
    }
    const LOGO: Duration = Duration::from_secs(5);
    fn casa() -> (tempfile::TempDir, Caminhos) {
        let t = tempfile::tempdir().unwrap();
        let c = Caminhos::em(t.path());
        (t, c)
    }

    #[test]
    fn abre_uma_vez_por_dia_na_primeira_entrada() {
        let (_t, c) = casa();
        let m = Falsa::default();
        assert_eq!(
            tentar(&c, &m, d("2026-10-23 08:00"), LOGO),
            Resultado::Feito
        );
        assert_eq!(m.tirar(), ["perguntou", "abriu"]);
        // Destrancar, sair e entrar de novo, e a madrugada do mesmo dia de trabalho: nem pergunta.
        for hora in ["2026-10-23 08:01", "2026-10-23 14:00", "2026-10-24 01:30"] {
            assert_eq!(tentar(&c, &m, d(hora), LOGO), Resultado::Feito);
            assert!(m.tirar().is_empty(), "{hora}");
        }
        tentar(&c, &m, d("2026-10-24 07:50"), LOGO);
        assert_eq!(m.tirar(), ["perguntou", "abriu"], "no dia seguinte abre");
    }

    #[test]
    fn nao_abre_em_quem_desligou() {
        let (_t, c) = casa();
        let m = Falsa::default();
        preferencias::gravar(
            &c,
            &preferencias::Preferencias {
                manha: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            tentar(&c, &m, d("2026-10-23 08:00"), LOGO),
            Resultado::Feito
        );
        assert!(m.tirar().is_empty(), "nem usa a rede");
        // Ligou de novo no mesmo dia: abre na próxima chegada, como os Ajustes dizem.
        preferencias::gravar(
            &c,
            &preferencias::Preferencias {
                manha: true,
                ..Default::default()
            },
        )
        .unwrap();
        tentar(&c, &m, d("2026-10-23 13:00"), LOGO);
        assert_eq!(m.tirar(), ["perguntou", "abriu"]);
    }

    #[test]
    fn sem_rede_nada_abre_e_a_volta_nao_atrapalha_quem_ja_trabalha() {
        let (_t, c) = casa();
        let m = Falsa::default();
        m.sem_rede.set(true);
        let as_oito = d("2026-10-23 08:00");
        assert_eq!(tentar(&c, &m, as_oito, LOGO), Resultado::SemRede);
        assert!(m.tirar().is_empty(), "sem rede nenhuma, nem pergunta");
        assert_eq!(
            proxima(Resultado::SemRede, LOGO),
            None,
            "e não fica tentando"
        );
        // Há rede e o Tenancy não responde: nenhuma janela.
        m.sem_rede.set(false);
        m.responde.set(false);
        assert_eq!(tentar(&c, &m, as_oito, LOGO), Resultado::Fora);
        assert_eq!(m.tirar(), ["perguntou"]);
        m.responde.set(true);
        // O Wi-Fi ligou logo depois de entrar: abre.
        let (_t2, outra) = casa();
        tentar(&outra, &m, as_oito, Duration::from_secs(40));
        assert_eq!(m.tirar(), ["perguntou", "abriu"]);
        // A internet só voltou às onze: um aviso com botão, uma vez, e nenhuma janela.
        for _ in 0..2 {
            tentar(&c, &m, d("2026-10-23 11:00"), Duration::from_secs(3 * 3600));
        }
        assert_eq!(m.tirar(), ["perguntou", "ofereceu"]);
    }

    #[test]
    fn na_maquina_que_trabalha_sozinha_e_na_sala_nunca_abre() {
        for (papel, conta_sede) in [
            (Some(Papel::Autonoma), false),
            (Some(Papel::Sede), true),
            (Some(Papel::Autonoma), true),
        ] {
            let (_t, c) = casa();
            let m = Falsa {
                papel,
                conta_sede,
                ..Falsa::default()
            };
            assert_eq!(
                tentar(&c, &m, d("2026-10-23 08:00"), LOGO),
                Resultado::Feito
            );
            assert!(m.tirar().is_empty(), "{papel:?} {conta_sede}");
            assert!(!caminho(&c).exists());
        }
        // A conta de uma pessoa na máquina da sede é dela.
        assert!(tem_pessoa(false, Some(Papel::Sede)));
    }

    #[test]
    fn se_nada_apareceu_a_proxima_chegada_tenta_e_sem_onde_anotar_nada_abre() {
        let (_t, c) = casa();
        let m = Falsa::default();
        m.abre.set(false);
        tentar(&c, &m, d("2026-10-23 08:00"), LOGO);
        m.abre.set(true);
        tentar(&c, &m, d("2026-10-23 09:00"), LOGO);
        assert_eq!(m.tirar(), ["perguntou", "abriu", "perguntou", "abriu"]);
        // Um arquivo no lugar da pasta: não há onde anotar o dia.
        let (_t2, cheia) = casa();
        let pasta = cheia.estado_novasce();
        std::fs::create_dir_all(pasta.parent().unwrap()).unwrap();
        std::fs::write(&pasta, "").unwrap();
        tentar(&cheia, &m, d("2026-10-23 08:00"), LOGO);
        assert_eq!(m.tirar(), ["perguntou"], "senão abriria a cada destrancar");
    }

    #[test]
    fn o_ritmo_aperta_na_chegada_e_desiste_em_duas_horas() {
        let (um, cinco) = (Duration::from_secs(60), Duration::from_secs(300));
        assert_eq!(proxima(Resultado::Fora, LOGO), Some(um));
        assert_eq!(proxima(Resultado::Fora, CHEGADA), Some(cinco));
        assert_eq!(proxima(Resultado::Fora, DESISTE), None);
        assert_eq!(proxima(Resultado::Feito, LOGO), None);
    }

    /// Um servidor de verdade nesta máquina: página quebrada ou porta fechada não conta como resposta.
    #[test]
    fn so_conta_como_resposta_o_que_abre_uma_pagina() {
        for (linha, abre) in [
            ("200 OK", true),
            ("401 Unauthorized", true),
            ("404 Not Found", false),
            ("502 Bad Gateway", false),
        ] {
            let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let web = format!("http://{}", porta.local_addr().unwrap());
            let fio = std::thread::spawn(move || {
                let (mut s, _) = porta.accept().unwrap();
                let mut pedido = [0u8; 1024];
                let n = s.read(&mut pedido).unwrap();
                write!(
                    s,
                    "HTTP/1.1 {linha}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                String::from_utf8_lossy(&pedido[..n]).into_owned()
            });
            assert_eq!(tenancy_responde(&web), abre, "{linha}");
            assert!(fio.join().unwrap().starts_with("GET /meu-dia "));
        }
        assert!(!tenancy_responde("http://127.0.0.1:9"));
    }
}
