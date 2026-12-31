//! O que a nuvem diz na barra e no Começar.
use crate::brain::{ErroBrain, ResumoBrain};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Situacao {
    Salvo,
    Subindo,
    Problema,
    #[default]
    Desligado,
}

/// Por que não está salvo. A frase fica em `mensagem`; isto é para a janela decidir sem ler a frase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motivo {
    SemRede,
    Senha,
    Outro,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub estado: Situacao,
    pub quando: Option<String>,
    pub progresso: Option<u8>,
    pub mensagem: Option<String>,
    #[serde(default)]
    pub motivo: Option<Motivo>,
    /// A última vez que deu certo, mesmo que agora não dê.
    #[serde(default)]
    pub ultima: Option<String>,
    /// Desde quando o problema de agora dura.
    #[serde(default)]
    pub desde: Option<String>,
    /// O que ficou só neste computador por parecer ter senha.
    #[serde(default)]
    pub retidos: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EstadoSync {
    pub brain: Item,
    pub documentos: Item,
    /// Notas do brain com mais de uma versão, esperando a pessoa.
    #[serde(default)]
    pub duas_versoes: usize,
    /// Quando o serviço gravou isto.
    #[serde(default)]
    pub visto: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cor {
    Verde,
    Laranja,
    Neutra,
}

pub fn problema(motivo: Motivo, m: impl Into<String>) -> Item {
    Item {
        estado: Situacao::Problema,
        mensagem: Some(m.into()),
        motivo: Some(motivo),
        ..Item::default()
    }
}

/// O GitHub ou o Drive não responderam, mas a internet está de pé: a culpa não é dela.
pub fn quem_nao_respondeu(item: Item, tem_internet: Option<bool>, quem: &str, o_que: &str) -> Item {
    if item.motivo != Some(Motivo::SemRede) || tem_internet != Some(true) {
        return item;
    }
    problema(
        Motivo::Outro,
        format!("{quem} não respondeu. {o_que} neste computador, e a próxima tentativa é sozinha."),
    )
}

/// O item novo lembra do anterior: a última vez que deu certo e desde quando não dá.
pub fn com_memoria(antes: &Item, mut novo: Item, agora: &str) -> Item {
    match novo.estado {
        Situacao::Salvo => novo.ultima = Some(agora.into()),
        Situacao::Desligado => {}
        _ => {
            novo.ultima = antes.ultima.clone().or_else(|| {
                antes
                    .quando
                    .clone()
                    .filter(|_| antes.estado == Situacao::Salvo)
            })
        }
    }
    if novo.estado == Situacao::Problema {
        let continua = antes.estado == Situacao::Problema && antes.motivo == novo.motivo;
        novo.desde = antes
            .desde
            .clone()
            .filter(|_| continua)
            .or_else(|| Some(agora.into()));
    }
    novo
}

pub fn do_resumo_brain(r: &ResumoBrain, agora: &str) -> Item {
    match &r.erro {
        Some(ErroBrain::SemBrain) => {
            return Item {
                mensagem: Some("O brain ainda não foi criado. Abra o Começar.".into()),
                ..Item::default()
            }
        }
        Some(ErroBrain::SemRede) => return problema(
            Motivo::SemRede,
            "Sem internet. As notas estão salvas neste computador e sobem quando a conexão voltar.",
        ),
        Some(ErroBrain::Varredura(_)) => {
            return problema(
                Motivo::Outro,
                "A varredura de segredo não rodou. Nada foi enviado.",
            )
        }
        Some(ErroBrain::Recusado) => {
            return problema(
                Motivo::Outro,
                "O GitHub não aceitou a conta deste computador. As notas estão salvas aqui. Conecte de novo no Começar.",
            )
        }
        Some(ErroBrain::Ocupado) => {
            return problema(
                Motivo::Outro,
                "Outro programa está mexendo no brain. As notas estão salvas aqui e sobem quando ele terminar.",
            )
        }
        Some(ErroBrain::Git(m)) => {
            return problema(
                Motivo::Outro,
                format!(
                    "O brain não subiu. Nada foi apagado. {}",
                    m.lines().next().unwrap_or("")
                ),
            )
        }
        None => {}
    }
    if let [a, resto @ ..] = r.retidos.as_slice() {
        let frase = if resto.is_empty() {
            format!(
                "{} parece ter uma senha e ficou só neste computador.",
                a.arquivo
            )
        } else {
            format!(
                "{} e mais {} arquivos parecem ter senha e ficaram só neste computador.",
                a.arquivo,
                resto.len()
            )
        };
        return Item {
            retidos: r.retidos.iter().map(|a| a.arquivo.clone()).collect(),
            ..problema(Motivo::Senha, frase)
        };
    }
    let mensagem = r.copias.first().map(|c| {
        format!("Uma nota mudou em dois lugares. Nada foi apagado: a sua versão ficou em {c}.")
    });
    Item {
        estado: Situacao::Salvo,
        quando: Some(agora.into()),
        mensagem,
        ..Item::default()
    }
}

pub fn cor(e: &EstadoSync) -> Cor {
    let itens = [&e.brain, &e.documentos];
    if e.duas_versoes > 0 || itens.iter().any(|i| i.estado == Situacao::Problema) {
        Cor::Laranja
    } else if itens.iter().all(|i| i.estado == Situacao::Desligado) {
        Cor::Neutra
    } else {
        Cor::Verde
    }
}

pub fn ha_quanto(quando: &str, agora: chrono::DateTime<chrono::Utc>) -> String {
    let Ok(q) = quando.parse::<chrono::DateTime<chrono::Utc>>() else {
        return String::new();
    };
    let min = (agora - q).num_minutes().max(0);
    match min {
        0 => "agora".into(),
        1..=59 => format!("há {min} min"),
        _ => format!("há {} h", min / 60),
    }
}

pub fn frase_duas_versoes(n: usize) -> String {
    if n == 1 {
        "Uma nota do Brain tem duas versões. Ela espera você, sem pressa.".into()
    } else {
        format!("{n} notas do Brain têm duas versões. Elas esperam você, sem pressa.")
    }
}

pub fn dica(e: &EstadoSync, agora: chrono::DateTime<chrono::Utc>) -> String {
    if let Some(m) = [&e.brain, &e.documentos]
        .iter()
        .find(|i| i.estado == Situacao::Problema)
        .and_then(|i| i.mensagem.clone())
    {
        return format!("Nuvem: {m}");
    }
    if e.duas_versoes > 0 {
        return format!("Nuvem: {}", frase_duas_versoes(e.duas_versoes));
    }
    if e.documentos.estado == Situacao::Subindo {
        return match e.documentos.progresso {
            Some(p) => format!("Nuvem: subindo os Documentos ({p}%)"),
            None => "Nuvem: subindo os Documentos".into(),
        };
    }
    let salvo = |i: &Item| {
        (i.estado == Situacao::Salvo)
            .then(|| i.quando.clone())
            .flatten()
    };
    match (salvo(&e.documentos), salvo(&e.brain)) {
        (Some(d), Some(b)) => format!(
            "Nuvem: Documentos e brain salvos {}",
            ha_quanto(d.max(b).as_str(), agora)
        ),
        (Some(d), None) => format!("Nuvem: Documentos salvos {}", ha_quanto(&d, agora)),
        (None, Some(b)) => format!("Nuvem: brain salvo {}", ha_quanto(&b, agora)),
        (None, None) => "Nuvem: ainda não conectada. Abra o Começar para ligar.".into(),
    }
}

pub fn caminho(c: &novasce_casa::caminhos::Caminhos) -> std::path::PathBuf {
    c.estado_novasce().join("sincronizar.json")
}

fn vivo(c: &novasce_casa::caminhos::Caminhos) -> std::path::PathBuf {
    c.estado_novasce().join("sincronizar.vivo")
}

/// O serviço segura este arquivo enquanto está de pé. Se ele cair, até por falta de luz, o arquivo
/// se solta sozinho: a janela sabe que ninguém está cuidando, sem adivinhar pela hora.
pub fn segurar_vivo(c: &novasce_casa::caminhos::Caminhos) -> std::io::Result<std::fs::File> {
    std::fs::create_dir_all(c.estado_novasce())?;
    let f = std::fs::File::create(vivo(c))?;
    f.lock()?;
    // A hora do arquivo é a hora em que este serviço abriu.
    f.set_modified(std::time::SystemTime::now())?;
    Ok(f)
}

/// Desde quando o serviço está de pé; nada se ele não está.
pub fn vivo_desde(c: &novasce_casa::caminhos::Caminhos) -> Option<chrono::DateTime<chrono::Utc>> {
    let f = std::fs::File::open(vivo(c)).ok()?;
    matches!(f.try_lock_shared(), Err(std::fs::TryLockError::WouldBlock))
        .then(|| f.metadata().and_then(|m| m.modified()).ok())?
        .map(Into::into)
}

/// O nome deste computador como vai no commit e na cópia: "notebook-da-ana".
pub fn nome_desta_maquina() -> String {
    use novasce_casa::sistema::nome_para_arquivo;
    novasce_casa::sinal_local::SinalLocal::padrao()
        .maquina()
        .map(|m| nome_para_arquivo(&m.name))
        .unwrap_or_else(|_| {
            nome_para_arquivo(
                &std::fs::read_to_string("/etc/hostname").unwrap_or_else(|_| "computador".into()),
            )
        })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::brain::{Achado, ErroBrain, ResumoBrain};

    fn agora() -> chrono::DateTime<chrono::Utc> {
        "2026-10-23T14:21:00Z".parse().unwrap()
    }

    #[test]
    fn resumo_do_brain_vira_item() {
        let ok = do_resumo_brain(
            &ResumoBrain {
                enviou: true,
                ..Default::default()
            },
            "2026-10-23T14:20:00Z",
        );
        assert_eq!(ok.estado, Situacao::Salvo);
        let senha = do_resumo_brain(
            &ResumoBrain {
                retidos: vec![Achado {
                    arquivo: "notas/x.md".into(),
                    regra: "r".into(),
                }],
                ..Default::default()
            },
            "t",
        );
        assert_eq!(senha.estado, Situacao::Problema);
        assert_eq!(
            senha.mensagem.as_deref(),
            Some("notas/x.md parece ter uma senha e ficou só neste computador.")
        );
        let rede = do_resumo_brain(
            &ResumoBrain {
                erro: Some(ErroBrain::SemRede),
                ..Default::default()
            },
            "t",
        );
        assert_eq!(rede.mensagem.as_deref(), Some("Sem internet. As notas estão salvas neste computador e sobem quando a conexão voltar."));
    }

    #[test]
    fn so_culpa_a_internet_quando_ela_falta() {
        let caiu = problema(Motivo::SemRede, "Sem internet. As notas sobem depois.");
        let troca =
            |i: &Item, tem| quem_nao_respondeu(i.clone(), tem, "O GitHub", "As notas estão");
        assert_eq!(troca(&caiu, Some(false)), caiu);
        assert_eq!(troca(&caiu, None), caiu);
        let github = troca(&caiu, Some(true));
        assert_eq!(
            github.mensagem.as_deref(),
            Some("O GitHub não respondeu. As notas estão neste computador, e a próxima tentativa é sozinha.")
        );
        // A janela da nuvem decide pelo motivo: ela também não pode dizer "Sem internet".
        assert_eq!(github.motivo, Some(Motivo::Outro));
        let outro = problema(
            Motivo::Outro,
            "A varredura de segredo não rodou. Nada foi enviado.",
        );
        assert_eq!(troca(&outro, Some(true)), outro);
    }

    #[test]
    fn cor_e_dica_da_barra() {
        let salvo = Item {
            estado: Situacao::Salvo,
            quando: Some("2026-10-23T14:20:00Z".into()),
            ..Item::default()
        };
        let e = EstadoSync {
            brain: salvo.clone(),
            documentos: salvo.clone(),
            ..Default::default()
        };
        assert_eq!(cor(&e), Cor::Verde);
        assert_eq!(
            dica(&e, agora()),
            "Nuvem: Documentos e brain salvos há 1 min"
        );
        let p = EstadoSync {
            brain: salvo.clone(),
            documentos: problema(Motivo::SemRede, "Sem internet."),
            ..Default::default()
        };
        assert_eq!(cor(&p), Cor::Laranja);
        assert_eq!(dica(&p, agora()), "Nuvem: Sem internet.");
        assert_eq!(cor(&EstadoSync::default()), Cor::Neutra);
        assert_eq!(
            dica(&EstadoSync::default(), agora()),
            "Nuvem: ainda não conectada. Abra o Começar para ligar."
        );
        let subindo = EstadoSync {
            brain: salvo,
            documentos: Item {
                estado: Situacao::Subindo,
                progresso: Some(62),
                ..Item::default()
            },
            ..Default::default()
        };
        assert_eq!(
            dica(&subindo, agora()),
            "Nuvem: subindo os Documentos (62%)"
        );
    }

    #[test]
    fn duas_versoes_acendem_o_sinal_e_dizem_que_nao_ha_pressa() {
        let salvo = Item {
            estado: Situacao::Salvo,
            quando: Some("2026-10-23T14:20:00Z".into()),
            ..Item::default()
        };
        let e = EstadoSync {
            brain: salvo.clone(),
            documentos: salvo,
            duas_versoes: 1,
            visto: None,
        };
        assert_eq!(cor(&e), Cor::Laranja);
        assert_eq!(
            dica(&e, agora()),
            "Nuvem: Uma nota do Brain tem duas versões. Ela espera você, sem pressa."
        );
    }

    #[test]
    fn a_queda_tem_hora_de_comeco_e_a_ultima_copia_nao_se_perde() {
        let salvo = com_memoria(
            &Item::default(),
            do_resumo_brain(&ResumoBrain::default(), "t1"),
            "t1",
        );
        assert_eq!(salvo.ultima.as_deref(), Some("t1"));
        let sem = |antes: &Item, agora: &str| {
            let r = ResumoBrain {
                erro: Some(ErroBrain::SemRede),
                ..Default::default()
            };
            com_memoria(antes, do_resumo_brain(&r, agora), agora)
        };
        let caiu = sem(&salvo, "t2");
        let segue = sem(&caiu, "t3");
        assert_eq!(segue.desde.as_deref(), Some("t2"));
        assert_eq!(segue.ultima.as_deref(), Some("t1"));
        let voltou = com_memoria(&segue, do_resumo_brain(&ResumoBrain::default(), "t4"), "t4");
        assert_eq!((voltou.desde, voltou.ultima), (None, Some("t4".into())));
    }

    #[test]
    fn estado_gravado_pela_versao_anterior_ainda_se_le() {
        let velho = r#"{"brain":{"estado":"salvo","quando":"t","progresso":null,"mensagem":null},"documentos":{"estado":"desligado","quando":null,"progresso":null,"mensagem":null}}"#;
        let e: EstadoSync = serde_json::from_str(velho).unwrap();
        assert_eq!(e.brain.estado, Situacao::Salvo);
        assert_eq!((e.duas_versoes, e.visto), (0, None));
    }

    #[test]
    fn so_esta_vivo_enquanto_o_servico_segura() {
        let d = tempfile::tempdir().unwrap();
        let c = novasce_casa::caminhos::Caminhos::em(d.path());
        assert_eq!(vivo_desde(&c), None);
        let f = segurar_vivo(&c).unwrap();
        assert!(vivo_desde(&c).is_some());
        drop(f);
        assert_eq!(vivo_desde(&c), None);
    }
}
