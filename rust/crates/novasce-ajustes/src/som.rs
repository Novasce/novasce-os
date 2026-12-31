//! Volume, saída e microfone pelo `pactl`, que fala com o PipeWire. O que se muda aqui vale na
//! hora, e o WirePlumber guarda a escolha para depois de reiniciar.
use crate::falha::{Falha, Sistema, Tipo};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Aparelho {
    pub id: String,
    pub nome: String,
    pub em_uso: bool,
    /// Falso quando o conector existe e não há nada ligado nele.
    pub ligado: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoSom {
    pub volume: u32,
    pub mudo: bool,
    pub microfone_mudo: bool,
    pub saidas: Vec<Aparelho>,
    pub microfones: Vec<Aparelho>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Saida,
    Microfone,
}

impl Lado {
    fn listar(self) -> &'static str {
        match self {
            Lado::Saida => "sinks",
            Lado::Microfone => "sources",
        }
    }
    fn padrao(self) -> &'static str {
        match self {
            Lado::Saida => "default_sink_name",
            Lado::Microfone => "default_source_name",
        }
    }
    fn trocar(self) -> &'static str {
        match self {
            Lado::Saida => "set-default-sink",
            Lado::Microfone => "set-default-source",
        }
    }
    fn calar(self) -> [&'static str; 2] {
        match self {
            Lado::Saida => ["set-sink-mute", "@DEFAULT_SINK@"],
            Lado::Microfone => ["set-source-mute", "@DEFAULT_SOURCE@"],
        }
    }
}

fn texto<'a>(v: &'a Value, chave: &str) -> &'a str {
    v.get(chave).and_then(Value::as_str).unwrap_or_default()
}

/// O que o som da própria saída devolve não é microfone; a saída de mentira que o servidor cria
/// quando não há nenhuma não é saída.
fn de_verdade(v: &Value) -> bool {
    let nome = texto(v, "name");
    !nome.is_empty()
        && nome != "auto_null"
        && !nome.ends_with(".monitor")
        && v.pointer("/properties/device.class")
            .and_then(Value::as_str)
            != Some("monitor")
}

fn ligado(v: &Value) -> bool {
    let ativa = texto(v, "active_port");
    v.get("ports")
        .and_then(Value::as_array)
        .and_then(|p| p.iter().find(|p| texto(p, "name") == ativa))
        .is_none_or(|p| texto(p, "availability") != "not available")
}

fn aparelhos(lista: &Value, em_uso: &str) -> Vec<Aparelho> {
    lista
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| de_verdade(v))
        .map(|v| {
            let nome = texto(v, "description");
            let id = texto(v, "name");
            Aparelho {
                id: id.into(),
                nome: if nome.is_empty() { id } else { nome }.into(),
                em_uso: id == em_uso,
                ligado: ligado(v),
            }
        })
        .collect()
}

/// O canal mais alto, em porcento.
fn volume(v: &Value) -> u32 {
    v.get("volume")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|m| m.values())
        .filter_map(|c| texto(c, "value_percent").trim_end_matches('%').parse().ok())
        .max()
        .unwrap_or(0)
}

pub fn montar(info: &Value, saidas: &Value, fontes: &Value) -> EstadoSom {
    let padrao = |lado: Lado| texto(info, lado.padrao());
    let atual = |lista: &Value, nome: &str| {
        lista
            .as_array()
            .and_then(|l| l.iter().find(|v| texto(v, "name") == nome))
            .cloned()
            .unwrap_or_default()
    };
    let calado = |v: &Value| v.get("mute").and_then(Value::as_bool).unwrap_or(false);
    let saida = atual(saidas, padrao(Lado::Saida));
    EstadoSom {
        volume: volume(&saida),
        mudo: calado(&saida),
        microfone_mudo: calado(&atual(fontes, padrao(Lado::Microfone))),
        saidas: aparelhos(saidas, padrao(Lado::Saida)),
        microfones: aparelhos(fontes, padrao(Lado::Microfone)),
    }
}

fn json(s: &dyn Sistema, args: &[&str]) -> Result<Value, Falha> {
    let argv = [&["pactl", "-f", "json"], args].concat();
    s.rodar(&argv)
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        .map_err(|_| {
            Falha::nova(
                Tipo::SemServico,
                "O som do computador não respondeu. O volume ficou como estava. Tente de novo.",
            )
        })
}

pub fn ler(s: &dyn Sistema) -> Result<EstadoSom, Falha> {
    Ok(montar(
        &json(s, &["info"])?,
        &json(s, &["list", Lado::Saida.listar()])?,
        &json(s, &["list", Lado::Microfone.listar()])?,
    ))
}

pub fn mudar_volume(s: &dyn Sistema, valor: u32) -> Result<(), Falha> {
    let valor = format!("{}%", valor.min(100));
    s.rodar(&["pactl", "set-sink-volume", "@DEFAULT_SINK@", &valor])
        .map(|_| ())
        .map_err(|_| Falha::nova(Tipo::NaoDeu, "O volume não mudou. Ele ficou como estava."))
}

pub fn calar(s: &dyn Sistema, lado: Lado, mudo: bool) -> Result<(), Falha> {
    let [comando, alvo] = lado.calar();
    s.rodar(&["pactl", comando, alvo, if mudo { "1" } else { "0" }])
        .map(|_| ())
        .map_err(|_| Falha::nova(Tipo::NaoDeu, "O som não mudou. Ele ficou como estava."))
}

/// Troca o aparelho e confere. Se o sistema não aceitou, volta para o de antes.
pub fn trocar(s: &dyn Sistema, lado: Lado, id: &str) -> Result<(), Falha> {
    let em_uso = |s: &dyn Sistema| -> Result<String, Falha> {
        Ok(texto(&json(s, &["info"])?, lado.padrao()).to_string())
    };
    let antes = em_uso(s)?;
    let pediu = s.rodar(&["pactl", lado.trocar(), id]);
    if pediu.is_ok() && em_uso(s)? == id {
        return Ok(());
    }
    if !antes.is_empty() {
        let _ = s.rodar(&["pactl", lado.trocar(), &antes]);
    }
    let o_que = match lado {
        Lado::Saida => "A saída não trocou",
        Lado::Microfone => "O microfone não trocou",
    };
    Err(Falha::nova(
        Tipo::NaoDeu,
        format!("{o_que}: o aparelho pode ter sido desligado. Ficou o de antes."),
    ))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::falha::falso::Falso;
    use serde_json::json;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn saidas() -> Value {
        json!([
            {"name": "caixa", "description": "Caixa de som", "mute": false,
             "volume": {"front-left": {"value_percent": "40%"}, "front-right": {"value_percent": "45%"}},
             "active_port": "a", "ports": [{"name": "a", "availability": "availability unknown"}]},
            {"name": "tv", "description": "TV", "mute": true, "volume": {},
             "active_port": "hdmi", "ports": [{"name": "hdmi", "availability": "not available"}]},
            {"name": "auto_null", "description": "Dummy Output"}
        ])
    }
    fn fontes() -> Value {
        json!([
            {"name": "caixa.monitor", "description": "Monitor of Caixa"},
            {"name": "eco", "description": "Eco", "properties": {"device.class": "monitor"}},
            {"name": "mic", "description": "Microfone interno", "mute": true, "ports": []}
        ])
    }

    /// Um servidor de som de mentira. Com `aceita` falso, finge que trocou e não troca.
    fn servidor(aceita: bool) -> (Falso, Rc<RefCell<String>>) {
        let uso = Rc::new(RefCell::new("caixa".to_string()));
        let dentro = uso.clone();
        let f = Falso::novo(move |a| match a {
            ["pactl", "-f", "json", "info"] => Ok(
                json!({"default_sink_name": *dentro.borrow(), "default_source_name": "mic"})
                    .to_string(),
            ),
            ["pactl", "-f", "json", "list", "sinks"] => Ok(saidas().to_string()),
            ["pactl", "-f", "json", "list", "sources"] => Ok(fontes().to_string()),
            ["pactl", "set-default-sink", id] => {
                if aceita || *id == "caixa" {
                    *dentro.borrow_mut() = id.to_string();
                }
                Ok(String::new())
            }
            _ => Ok(String::new()),
        });
        (f, uso)
    }

    #[test]
    fn mostra_so_aparelho_de_verdade_e_o_canal_mais_alto() {
        let e = ler(&servidor(true).0).unwrap();
        assert_eq!((e.volume, e.mudo, e.microfone_mudo), (45, false, true));
        let nomes: Vec<_> = e.saidas.iter().map(|a| a.nome.as_str()).collect();
        assert_eq!(nomes, ["Caixa de som", "TV"]);
        assert!(e.saidas[0].em_uso && e.saidas[0].ligado);
        assert!(!e.saidas[1].em_uso && !e.saidas[1].ligado);
        assert_eq!(e.microfones.len(), 1);
        assert!(e.microfones[0].em_uso && e.microfones[0].ligado);
    }

    #[test]
    fn troca_a_saida_e_confere() {
        let (s, uso) = servidor(true);
        trocar(&s, Lado::Saida, "tv").unwrap();
        assert_eq!(*uso.borrow(), "tv");
    }

    #[test]
    fn troca_que_nao_pega_volta_para_a_de_antes_e_diz() {
        let (s, uso) = servidor(false);
        let f = trocar(&s, Lado::Saida, "tv").unwrap_err();
        assert!(f.mensagem.contains("Ficou o de antes"));
        assert_eq!(*uso.borrow(), "caixa");
        assert_eq!(
            s.pedidos.borrow().last().unwrap(),
            "pactl set-default-sink caixa"
        );
    }

    #[test]
    fn volume_nao_passa_de_cem() {
        let (s, _) = servidor(true);
        mudar_volume(&s, 250).unwrap();
        calar(&s, Lado::Microfone, true).unwrap();
        assert_eq!(
            *s.pedidos.borrow(),
            [
                "pactl set-sink-volume @DEFAULT_SINK@ 100%",
                "pactl set-source-mute @DEFAULT_SOURCE@ 1"
            ]
        );
    }

    #[test]
    fn sem_servidor_de_som_e_falha_de_servico() {
        let s = Falso::novo(|_| Err("Connection refused".into()));
        assert_eq!(ler(&s).unwrap_err().tipo, Tipo::SemServico);
        let lixo = Falso::novo(|_| Ok("nada".into()));
        assert_eq!(ler(&lixo).unwrap_err().tipo, Tipo::SemServico);
    }
}
