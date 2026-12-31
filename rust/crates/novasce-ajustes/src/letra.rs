//! O tamanho da letra vale para o sistema inteiro, inclusive o navegador e os aplicativos do
//! Flatpak: é a escala de cada tela, que o KWin aplica na hora e guarda para depois de reiniciar.
//! A escala que a tela tinha fica anotada, para o Normal voltar exatamente a ela.
use crate::falha::{Falha, Sistema, Tipo};
use novasce_casa::caminhos::Caminhos;
use novasce_casa::json_atomico;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Nivel {
    #[default]
    Normal,
    Maior,
    BemMaior,
}

impl Nivel {
    pub fn fator(self) -> f64 {
        match self {
            Nivel::Normal => 1.0,
            Nivel::Maior => 1.12,
            Nivel::BemMaior => 1.25,
        }
    }
}

/// O que a casa anota: a última escolha e a escala que cada tela tinha antes dela.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Anotado {
    pub nivel: Nivel,
    pub bases: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoLetra {
    pub nivel: Nivel,
    pub telas: usize,
    /// Telas ligadas depois da escolha, que ainda estão no tamanho delas.
    pub atrasadas: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct Tela {
    nome: String,
    escala: f64,
    pos: (i64, i64),
    /// Em pontos da tela, já girada.
    pontos: (i64, i64),
}

impl Tela {
    fn tamanho(&self, escala: f64) -> (i64, i64) {
        let l = |p: i64| (p as f64 / escala).round() as i64;
        (l(self.pontos.0), l(self.pontos.1))
    }
}

/// O KWin guarda a escala em 1/120: a diferença de arredondamento é menor que isto.
const FOLGA: f64 = 0.006;
const ESCALA_MAXIMA: f64 = 3.0;

fn alvo(base: f64, nivel: Nivel) -> f64 {
    if nivel == Nivel::Normal {
        return base;
    }
    ((base * nivel.fator()).min(ESCALA_MAXIMA) * 120.0).round() / 120.0
}

fn igual(a: f64, b: f64) -> bool {
    (a - b).abs() < FOLGA
}

/// As telas em uso. Tela que só repete outra acompanha a outra e fica de fora.
fn telas(json: &str) -> Result<Vec<Tela>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let lista = v
        .get("outputs")
        .and_then(Value::as_array)
        .ok_or("sem a lista de telas")?;
    let sim = |t: &Value, c: &str| t.get(c).and_then(Value::as_bool).unwrap_or(false);
    let n = |t: &Value, c: &str| t.pointer(c).and_then(Value::as_i64).unwrap_or(0);
    Ok(lista
        .iter()
        .filter(|t| sim(t, "enabled") && sim(t, "connected") && n(t, "/replicationSource") == 0)
        .filter_map(|t| {
            Some(Tela {
                nome: t.get("name")?.as_str()?.to_string(),
                escala: t.get("scale")?.as_f64().filter(|e| *e > 0.0)?,
                pos: (n(t, "/pos/x"), n(t, "/pos/y")),
                pontos: (n(t, "/size/width"), n(t, "/size/height")),
            })
        })
        .collect())
}

fn acompanha(t: &Tela, a: &Anotado) -> bool {
    a.bases
        .get(&t.nome)
        .is_some_and(|b| igual(t.escala, alvo(*b, a.nivel)))
}

fn estado(telas: &[Tela], a: &Anotado) -> EstadoLetra {
    let certas = telas.iter().filter(|t| acompanha(t, a)).count();
    // Quem mudou a escala pelo painel do KDE manda: aquele tamanho passa a ser o Normal.
    let nivel = if certas > 0 { a.nivel } else { Nivel::Normal };
    EstadoLetra {
        nivel,
        telas: telas.len(),
        atrasadas: if nivel == Nivel::Normal {
            0
        } else {
            telas.len() - certas
        },
    }
}

/// Onde cada tela fica depois da troca: quem encostava em outra continua encostada, sem buraco
/// por onde o ponteiro não passa.
fn lugares(telas: &[Tela], escalas: &[f64]) -> Vec<(i64, i64)> {
    let antes: Vec<_> = telas.iter().map(|t| t.tamanho(t.escala)).collect();
    let depois: Vec<_> = telas
        .iter()
        .zip(escalas)
        .map(|(t, e)| t.tamanho(*e))
        .collect();
    let mut novo: Vec<(i64, i64)> = telas.iter().map(|t| t.pos).collect();
    // `eixo` lê x ou y do par; o outro eixo diz se as duas telas estão lado a lado.
    let eixo = |p: (i64, i64), horizontal: bool| if horizontal { p.0 } else { p.1 };
    for horizontal in [true, false] {
        let mut ordem: Vec<usize> = (0..telas.len()).collect();
        ordem.sort_by_key(|i| eixo(telas[*i].pos, horizontal));
        for &i in &ordem {
            let comeco = eixo(telas[i].pos, horizontal);
            let vizinha = ordem.iter().copied().find(|&j| {
                let (a, b) = (
                    eixo(telas[i].pos, !horizontal),
                    eixo(telas[j].pos, !horizontal),
                );
                j != i
                    && (eixo(telas[j].pos, horizontal) + eixo(antes[j], horizontal) - comeco).abs()
                        <= 1
                    && a < b + eixo(antes[j], !horizontal)
                    && b < a + eixo(antes[i], !horizontal)
            });
            let lugar = match vizinha {
                Some(j) => eixo(novo[j], horizontal) + eixo(depois[j], horizontal),
                None => (comeco as f64 * telas[i].escala / escalas[i]).round() as i64,
            };
            if horizontal {
                novo[i].0 = lugar;
            } else {
                novo[i].1 = lugar;
            }
        }
    }
    novo
}

fn argumentos(telas: &[Tela], escalas: &[f64], lugares: &[(i64, i64)]) -> Vec<String> {
    let mut v = vec!["kscreen-doctor".to_string()];
    for ((t, e), (x, y)) in telas.iter().zip(escalas).zip(lugares) {
        v.push(format!("output.{}.scale.{e:.6}", t.nome));
        v.push(format!("output.{}.position.{x},{y}", t.nome));
    }
    v
}

pub struct Letra<'a> {
    pub sistema: &'a dyn Sistema,
    pub anotado: PathBuf,
}

impl<'a> Letra<'a> {
    pub fn da_pessoa(sistema: &'a dyn Sistema, c: &Caminhos) -> Letra<'a> {
        Letra {
            sistema,
            anotado: c.estado_novasce().join("letra.json"),
        }
    }

    fn telas(&self) -> Result<Vec<Tela>, Falha> {
        self.sistema
            .rodar(&["kscreen-doctor", "-j"])
            .and_then(|t| telas(&t))
            .map_err(|_| {
                Falha::nova(
                    Tipo::SemServico,
                    "A tela não disse que tamanho está usando. A letra não mudou. Tente de novo.",
                )
            })
    }

    pub fn ler(&self) -> Result<EstadoLetra, Falha> {
        Ok(estado(&self.telas()?, &json_atomico::ler(&self.anotado)))
    }

    fn aplicar(
        &self,
        telas: &[Tela],
        escalas: &[f64],
        lugares: &[(i64, i64)],
    ) -> Result<(), String> {
        let args = argumentos(telas, escalas, lugares);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.sistema.rodar(&refs).map(|_| ())
    }

    /// Muda todas as telas e confere. Se alguma não mudou, todas voltam ao que estavam.
    pub fn mudar(&self, nivel: Nivel) -> Result<EstadoLetra, Falha> {
        let telas = self.telas()?;
        if telas.is_empty() {
            return Err(Falha::nova(
                Tipo::NaoDeu,
                "Nenhuma tela respondeu, e a letra não mudou.",
            ));
        }
        let antes: Anotado = json_atomico::ler(&self.anotado);
        let mut novo = Anotado {
            nivel,
            bases: antes.bases.clone(),
        };
        for t in &telas {
            if !acompanha(t, &antes) {
                novo.bases.insert(t.nome.clone(), t.escala);
            }
        }
        let escalas: Vec<f64> = telas
            .iter()
            .map(|t| alvo(novo.bases[&t.nome], nivel))
            .collect();
        let falhou = |porque: &str| {
            Falha::nova(
                Tipo::NaoDeu,
                format!("A letra não mudou: {porque}. Ficou como estava."),
            )
        };
        // Primeiro a anotação: sem saber a escala de antes, não haveria como voltar ao Normal.
        json_atomico::gravar(&self.anotado, &novo)
            .map_err(|_| falhou("não deu para guardar o tamanho de antes"))?;
        let pediu = self.aplicar(&telas, &escalas, &lugares(&telas, &escalas));
        let agora = self.telas().unwrap_or_default();
        let pegou = |t: &Tela, e: f64| agora.iter().any(|a| a.nome == t.nome && igual(a.escala, e));
        if pediu.is_ok() && telas.iter().zip(&escalas).all(|(t, e)| pegou(t, *e)) {
            return Ok(estado(&agora, &novo));
        }
        let (escalas, lugares): (Vec<f64>, Vec<_>) =
            telas.iter().map(|t| (t.escala, t.pos)).unzip();
        let _ = self.aplicar(&telas, &escalas, &lugares);
        let _ = json_atomico::gravar(&self.anotado, &antes);
        Err(falhou("a tela não aceitou o tamanho"))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::falha::falso::Falso;
    use serde_json::json;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    fn tela(nome: &str, escala: f64, pos: (i64, i64), pontos: (i64, i64)) -> Value {
        json!({"name": nome, "enabled": true, "connected": true, "scale": escala,
               "pos": {"x": pos.0, "y": pos.1}, "size": {"width": pontos.0, "height": pontos.1}})
    }

    type Mesa = Rc<RefCell<Vec<Value>>>;

    /// Um KWin de mentira: aplica escala e lugar, arredondando a escala em 1/120 como o de verdade.
    fn mesa(telas: Vec<Value>) -> (Falso, Mesa, Rc<Cell<bool>>) {
        let m: Mesa = Rc::new(RefCell::new(telas));
        let aceita = Rc::new(Cell::new(true));
        let (dentro, ok) = (m.clone(), aceita.clone());
        let f = Falso::novo(move |a| {
            if a == ["kscreen-doctor", "-j"] {
                return Ok(json!({"outputs": *dentro.borrow()}).to_string());
            }
            for pedido in &a[1..] {
                let p: Vec<&str> = pedido.splitn(4, '.').collect();
                for t in dentro.borrow_mut().iter_mut().filter(|t| t["name"] == p[1]) {
                    match p[2] {
                        "scale" if ok.get() => {
                            t["scale"] =
                                json!((p[3].parse::<f64>().unwrap() * 120.0).round() / 120.0)
                        }
                        "position" => {
                            let (x, y) = p[3].split_once(',').unwrap();
                            t["pos"] = json!({"x": x.parse::<i64>().unwrap(), "y": y.parse::<i64>().unwrap()});
                        }
                        _ => {}
                    }
                }
            }
            Ok(String::new())
        });
        (f, m, aceita)
    }

    fn escalas(m: &Mesa) -> Vec<f64> {
        m.borrow()
            .iter()
            .map(|t| (t["scale"].as_f64().unwrap() * 100.0).round() / 100.0)
            .collect()
    }

    #[test]
    fn vai_e_volta_ao_tamanho_exato_que_a_tela_tinha() {
        let d = tempfile::tempdir().unwrap();
        let (s, m, _) = mesa(vec![tela("eDP-1", 1.5, (0, 0), (2880, 1800))]);
        let l = Letra {
            sistema: &s,
            anotado: d.path().join("n/letra.json"),
        };
        assert_eq!(l.ler().unwrap().nivel, Nivel::Normal);
        assert_eq!(l.mudar(Nivel::BemMaior).unwrap().nivel, Nivel::BemMaior);
        assert_eq!(escalas(&m), [1.88]);
        // De um nível para o outro parte da escala de antes, não da já aumentada.
        l.mudar(Nivel::Maior).unwrap();
        assert_eq!(escalas(&m), [1.68]);
        assert_eq!(l.ler().unwrap().nivel, Nivel::Maior);
        l.mudar(Nivel::Normal).unwrap();
        assert_eq!(m.borrow()[0]["scale"], json!(1.5));
    }

    #[test]
    fn duas_telas_continuam_encostadas() {
        let d = tempfile::tempdir().unwrap();
        let (s, m, _) = mesa(vec![
            tela("DP-1", 1.0, (0, 0), (1920, 1080)),
            tela("DP-2", 1.0, (1920, 0), (1920, 1080)),
            tela("DP-3", 1.0, (0, 1080), (1920, 1080)),
        ]);
        let l = Letra {
            sistema: &s,
            anotado: d.path().join("letra.json"),
        };
        l.mudar(Nivel::BemMaior).unwrap();
        let lugar = |i: usize| m.borrow()[i]["pos"].clone();
        assert_eq!(lugar(0), json!({"x": 0, "y": 0}));
        assert_eq!(lugar(1), json!({"x": 1536, "y": 0}));
        assert_eq!(lugar(2), json!({"x": 0, "y": 864}));
        l.mudar(Nivel::Normal).unwrap();
        assert_eq!(lugar(1), json!({"x": 1920, "y": 0}));
        assert_eq!(lugar(2), json!({"x": 0, "y": 1080}));
    }

    #[test]
    fn tela_que_nao_aceita_volta_tudo_e_diz() {
        let d = tempfile::tempdir().unwrap();
        let (s, m, aceita) = mesa(vec![
            tela("DP-1", 1.0, (0, 0), (1920, 1080)),
            tela("DP-2", 1.0, (1920, 0), (1920, 1080)),
        ]);
        let l = Letra {
            sistema: &s,
            anotado: d.path().join("letra.json"),
        };
        let antes = m.borrow().clone();
        aceita.set(false);
        let f = l.mudar(Nivel::Maior).unwrap_err();
        assert!(f.mensagem.contains("Ficou como estava"));
        assert_eq!(*m.borrow(), antes);
        assert_eq!(l.ler().unwrap().nivel, Nivel::Normal);
    }

    #[test]
    fn tela_nova_fica_atrasada_e_quem_mexeu_no_kde_manda() {
        let d = tempfile::tempdir().unwrap();
        let (s, m, _) = mesa(vec![tela("eDP-1", 1.0, (0, 0), (1920, 1080))]);
        let l = Letra {
            sistema: &s,
            anotado: d.path().join("letra.json"),
        };
        l.mudar(Nivel::Maior).unwrap();
        m.borrow_mut()
            .push(tela("HDMI-A-1", 1.0, (1719, 0), (1920, 1080)));
        let e = l.ler().unwrap();
        assert_eq!((e.nivel, e.telas, e.atrasadas), (Nivel::Maior, 2, 1));
        assert_eq!(l.mudar(Nivel::Maior).unwrap().atrasadas, 0);
        assert_eq!(escalas(&m), [1.12, 1.12]);

        for t in m.borrow_mut().iter_mut() {
            t["scale"] = json!(1.5);
        }
        assert_eq!(l.ler().unwrap().nivel, Nivel::Normal);
        l.mudar(Nivel::Maior).unwrap();
        l.mudar(Nivel::Normal).unwrap();
        assert_eq!(escalas(&m), [1.5, 1.5]);
    }

    #[test]
    fn tela_desligada_ou_espelhada_fica_de_fora() {
        let mut fora = tela("DP-9", 1.0, (0, 0), (1, 1));
        fora["enabled"] = json!(false);
        let mut espelho = tela("DP-8", 1.0, (0, 0), (1, 1));
        espelho["replicationSource"] = json!(1);
        assert!(telas(&json!({"outputs": [fora, espelho]}).to_string())
            .unwrap()
            .is_empty());
        let s = Falso::novo(|_| Err("sem tela".into()));
        let l = Letra {
            sistema: &s,
            anotado: "/nao/existe".into(),
        };
        assert_eq!(l.ler().unwrap_err().tipo, Tipo::SemServico);
    }
}
