//! As partes da janela e o nome de cada uma na abertura: `novasce-ajustes rede`.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Parte {
    #[default]
    Rede,
    Som,
    Letra,
    Conta,
    /// Só na máquina que trabalha sozinha.
    Maquina,
    Atualizacao,
    Completos,
}

impl Parte {
    pub fn de_nome(nome: &str) -> Option<Parte> {
        let nome = nome
            .trim_start_matches('-')
            .to_lowercase()
            .replace('ç', "c")
            .replace('ã', "a");
        Some(match nome.as_str() {
            "rede" => Parte::Rede,
            "som" => Parte::Som,
            "letra" => Parte::Letra,
            "conta" => Parte::Conta,
            "maquina" | "máquina" => Parte::Maquina,
            "atualizacao" => Parte::Atualizacao,
            "completos" => Parte::Completos,
            _ => return None,
        })
    }

    /// A página do KDE que faz o mesmo assunto por inteiro. `None` abre o painel na entrada.
    pub fn no_kde(self) -> Option<&'static str> {
        match self {
            Parte::Rede => Some("kcm_networkmanagement"),
            Parte::Som => Some("kcm_pulseaudio"),
            Parte::Letra => Some("kcm_kscreen"),
            Parte::Conta => Some("kcm_users"),
            Parte::Maquina | Parte::Atualizacao | Parte::Completos => None,
        }
    }
}

/// A parte pedida na abertura. Sem nome, ou com um nome desconhecido, `None`: quem chama escolhe
/// (janela nova começa na Rede; janela já aberta fica onde está).
pub fn da_abertura(args: &[String]) -> Option<Parte> {
    args.iter().skip(1).find_map(|a| Parte::de_nome(a))
}

pub fn args_completos(parte: Parte) -> Vec<&'static str> {
    let mut v = vec!["systemsettings"];
    v.extend(parte.no_kde());
    v
}

/// Onde o KDE troca o atalho de falar, a mesma página do sinal de falar.
pub const ARGS_ATALHO: [&str; 2] = ["systemsettings", "kcm_keys"];

#[cfg(test)]
mod testes {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn abre_na_parte_pedida() {
        assert_eq!(
            da_abertura(&a(&["novasce-ajustes", "rede"])),
            Some(Parte::Rede)
        );
        for nome in ["atualizacao", "Atualização", "--atualizacao"] {
            assert_eq!(da_abertura(&a(&["x", nome])), Some(Parte::Atualizacao));
        }
        assert_eq!(da_abertura(&a(&["x"])), None);
        assert_eq!(da_abertura(&a(&["x", "outra"])), None);
        // O nome do programa não conta, nem quando é o de uma parte.
        assert_eq!(da_abertura(&a(&["som"])), None);
    }

    #[test]
    fn cada_parte_sabe_a_pagina_do_kde() {
        assert_eq!(
            args_completos(Parte::Som),
            ["systemsettings", "kcm_pulseaudio"]
        );
        assert_eq!(args_completos(Parte::Completos), ["systemsettings"]);
    }
}
