//! Trocar o papel de uma máquina que já está em uso: mostra o que muda, faz e sabe voltar.
//! O que a troca tira ou reescreve fica guardado em `GUARDADO`, com o conteúdo de antes.
//! Contas, arquivos das contas e nome da máquina não entram na troca.
use crate::acoes::{
    criar_usuario_dos_agentes, Ambiente, ErroHelper, DESTINO_SONO, DESTINO_SYSUSERS,
    DESTINO_TMPFILES, DESTINO_VOLTAR, FONTE_SONO, FONTE_SYSUSERS, FONTE_TMPFILES, SYSTEMCTL,
};
use novasce_core::contrato::Papel;
use novasce_core::sistema::CAMINHO_PAPEL;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;

/// O estado de antes da troca. Fora de /etc/plasmalogin.conf.d de propósito (ver abaixo).
pub const GUARDADO: &str = "/var/lib/novasce/troca-de-papel.json";
/// O plasmalogin lê TODO arquivo desta pasta, com qualquer final no nome: renomear para
/// `.desligado` não desliga nada, e a entrada automática volta (medido em máquina de verdade).
/// Por isso a troca procura em todos e o arquivo sai da pasta.
pub const PASTA_DO_LOGIN: &str = "/etc/plasmalogin.conf.d";
pub const CONFIG_DO_LOGIN: &str = "/etc/plasmalogin.conf";
pub const FONTE_SEM_TRANCA: &str = "/usr/share/novasce/autonoma/kscreenlockerrc";
/// Padrão da máquina para o bloqueio de tela do KDE. A escolha da própria conta vale mais.
pub const DESTINO_SEM_TRANCA: &str = "/etc/xdg/kscreenlockerrc";
const MARCA_SEM_TRANCA: &str = "# Novasce OS, papel autonoma";
const GUARDA_DA_SEDE: &str = "novasce-sede-guarda.service";
const COMANDO: &str = "sudo /usr/libexec/novasce/novasce-helper trocar-papel";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Arquivo {
    conteudo: String,
    modo: u32,
}

/// `None` em `arquivos`: o arquivo não existia antes da troca.
#[derive(Debug, Serialize, Deserialize)]
struct Guardado {
    de: Papel,
    arquivos: BTreeMap<String, Option<Arquivo>>,
}

#[derive(Debug)]
struct Mudanca {
    caminho: String,
    antes: Option<Arquivo>,
    depois: Option<Arquivo>,
}

/// O que a troca vai fazer, para mostrar antes. Só `fazer` muda a máquina.
#[derive(Debug)]
pub struct Plano {
    pub de: Papel,
    pub para: Papel,
    volta: bool,
    arquivos: Vec<Mudanca>,
    /// Uma frase por mudança, em português simples.
    pub linhas: Vec<String>,
}

impl Plano {
    pub fn nada_a_mudar(&self) -> bool {
        self.de == self.para && self.arquivos.is_empty()
    }

    /// Uma linha JSON, como as outras respostas do ajudante.
    pub fn evento(&self, feito: bool) -> Value {
        json!({
            "evento": "troca",
            "de": self.de.como_texto(),
            "para": self.para.como_texto(),
            "feito": feito,
            "mudancas": self.linhas,
        })
    }

    pub fn para_o_terminal(&self, feito: bool) -> String {
        if self.nada_a_mudar() {
            return format!(
                "Esta máquina já está no papel \"{}\". Nada a mudar.\n",
                self.para.nome_na_tela()
            );
        }
        let mut texto = format!(
            "Papel de agora: {}. Papel novo: {}.\n",
            self.de.nome_na_tela(),
            self.para.nome_na_tela()
        );
        for linha in &self.linhas {
            texto.push_str(&format!("  - {linha}\n"));
        }
        texto.push_str(&match (feito, self.volta) {
            (true, false) => {
                format!("Feito. Reinicie quando puder. Para voltar: {COMANDO} --voltar\n")
            }
            (true, true) => "Feito. Reinicie quando puder.\n".to_string(),
            (false, false) => {
                format!("Nada mudou ainda. Para fazer: {COMANDO} autonoma --fazer\n")
            }
            (false, true) => {
                format!("Nada mudou ainda. Para fazer: {COMANDO} --voltar --fazer\n")
            }
        });
        texto
    }
}

fn erro_de_arquivo(caminho: &str, fonte: std::io::Error) -> ErroHelper {
    ErroHelper::Arquivo {
        caminho: caminho.to_string(),
        fonte,
    }
}

fn ler(amb: &Ambiente, caminho: &str) -> Result<Option<Arquivo>, ErroHelper> {
    let real = amb.caminho(caminho);
    let bytes = match fs::read(&real) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(erro_de_arquivo(caminho, e)),
    };
    let modo = fs::metadata(&real)
        .map_err(|e| erro_de_arquivo(caminho, e))?
        .permissions()
        .mode()
        & 0o777;
    Ok(Some(Arquivo {
        conteudo: String::from_utf8_lossy(&bytes).into_owned(),
        modo,
    }))
}

fn escrever(amb: &Ambiente, caminho: &str, arquivo: &Option<Arquivo>) -> Result<(), ErroHelper> {
    match arquivo {
        Some(a) => amb.gravar(caminho, a.conteudo.as_bytes(), a.modo),
        None => amb.remover(caminho),
    }
}

fn papel_atual(amb: &Ambiente) -> Result<Papel, ErroHelper> {
    let arquivo = ler(amb, CAMINHO_PAPEL)?.ok_or(ErroHelper::SemPapel)?;
    arquivo
        .conteudo
        .parse()
        .map_err(ErroHelper::PapelDesconhecido)
}

fn ler_guardado(amb: &Ambiente) -> Result<Option<Guardado>, ErroHelper> {
    ler(amb, GUARDADO)?
        .map(|a| serde_json::from_str(&a.conteudo).map_err(|e| erro_de_arquivo(GUARDADO, e.into())))
        .transpose()
}

/// Separa um arquivo do plasmalogin em (o resto, só a seção `[Autologin]`).
fn separar_entrada_automatica(conteudo: &str) -> (String, String) {
    let (mut resto, mut entrada) = (String::new(), String::new());
    let mut dentro = false;
    for linha in conteudo.lines() {
        let limpa = linha.trim();
        if limpa.starts_with('[') {
            dentro = limpa.eq_ignore_ascii_case("[Autologin]");
        }
        let destino = if dentro { &mut entrada } else { &mut resto };
        destino.push_str(linha);
        destino.push('\n');
    }
    (resto, entrada)
}

/// Alguém entra sozinho por esta seção? O `/etc/plasmalogin.conf` do pacote já vem com `[Autologin]` e o
/// `User=` comentado: sem conta escrita, não há entrada automática para tirar.
fn tem_conta(entrada: &str) -> bool {
    entrada.lines().any(|linha| {
        linha.split_once('=').is_some_and(|(chave, conta)| {
            // O KDE aceita marcas depois do nome, como em `User[$i]=ana`.
            let chave = chave.split('[').next().unwrap_or_default();
            chave.trim() == "User" && !conta.trim().is_empty()
        })
    })
}

/// Sobrou alguma configuração, ou só comentário e linha vazia?
fn tem_configuracao(conteudo: &str) -> bool {
    conteudo
        .lines()
        .map(str::trim)
        .any(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
}

/// Todo arquivo que o plasmalogin lê, com qualquer final no nome.
fn arquivos_do_login(amb: &Ambiente) -> Result<Vec<String>, ErroHelper> {
    let mut caminhos = vec![CONFIG_DO_LOGIN.to_string()];
    match fs::read_dir(amb.caminho(PASTA_DO_LOGIN)) {
        Ok(itens) => {
            for item in itens {
                let item = item.map_err(|e| erro_de_arquivo(PASTA_DO_LOGIN, e))?;
                if item.path().is_file() {
                    caminhos.push(format!(
                        "{PASTA_DO_LOGIN}/{}",
                        item.file_name().to_string_lossy()
                    ));
                }
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(erro_de_arquivo(PASTA_DO_LOGIN, e)),
    }
    caminhos.sort();
    Ok(caminhos)
}

/// O que falta para a máquina trabalhar sozinha, com a frase de cada mudança. Lido do disco:
/// o que já está no lugar não aparece, e por isso repetir dá no mesmo.
fn mudancas_da_autonoma(amb: &Ambiente) -> Result<Vec<(Mudanca, String)>, ErroHelper> {
    let mut mudancas = Vec::new();
    for caminho in arquivos_do_login(amb)? {
        let Some(antes) = ler(amb, &caminho)? else {
            continue;
        };
        let (resto, entrada) = separar_entrada_automatica(&antes.conteudo);
        if !tem_conta(&entrada) {
            continue;
        }
        let depois = tem_configuracao(&resto).then_some(Arquivo {
            conteudo: resto,
            modo: antes.modo,
        });
        let frase = format!("Nenhuma conta entra sozinha: a entrada automática sai de {caminho}.");
        let mudanca = Mudanca {
            caminho,
            antes: Some(antes),
            depois,
        };
        mudancas.push((mudanca, frase));
    }
    if let Some(antes) = ler(amb, DESTINO_VOLTAR)? {
        let mudanca = Mudanca {
            caminho: DESTINO_VOLTAR.to_string(),
            antes: Some(antes),
            depois: None,
        };
        mudancas.push((
            mudanca,
            "O Voltar à Sede sai do menu das contas.".to_string(),
        ));
    }
    for (fonte, destino, frase) in [
        (
            FONTE_SONO,
            DESTINO_SONO,
            "A máquina fica ligada: não suspende nem hiberna.",
        ),
        (
            FONTE_SEM_TRANCA,
            DESTINO_SEM_TRANCA,
            "A tela não tranca mais sozinha por falta de uso. Trancar à mão continua valendo.",
        ),
        (
            FONTE_SYSUSERS,
            DESTINO_SYSUSERS,
            "Nasce o usuário dos agentes, que ninguém usa para entrar.",
        ),
        (
            FONTE_TMPFILES,
            DESTINO_TMPFILES,
            "Nasce a pasta dos agentes.",
        ),
    ] {
        let conteudo = ler(amb, fonte)?
            .ok_or_else(|| erro_de_arquivo(fonte, ErrorKind::NotFound.into()))?
            .conteudo;
        let antes = ler(amb, destino)?;
        if antes.as_ref().is_some_and(|a| a.conteudo == conteudo) {
            continue;
        }
        let mudanca = Mudanca {
            caminho: destino.to_string(),
            antes,
            depois: Some(Arquivo {
                conteudo,
                modo: 0o644,
            }),
        };
        mudancas.push((mudanca, frase.to_string()));
    }
    Ok(mudancas)
}

/// Os arquivos do papel, sem guardar o que havia: é o caminho do Preparar.
pub(crate) fn aplicar_autonoma(amb: &Ambiente) -> Result<(), ErroHelper> {
    for (m, _) in mudancas_da_autonoma(amb)? {
        escrever(amb, &m.caminho, &m.depois)?;
    }
    Ok(())
}

/// Tira o arquivo da tela que não tranca, só se for o da casa.
pub(crate) fn devolver_a_tranca(amb: &Ambiente) -> Result<(), ErroHelper> {
    match ler(amb, DESTINO_SEM_TRANCA)? {
        Some(a) if a.conteudo.starts_with(MARCA_SEM_TRANCA) => amb.remover(DESTINO_SEM_TRANCA),
        _ => Ok(()),
    }
}

/// O que muda para a máquina trabalhar sozinha. Não muda nada.
pub fn planejar(amb: &Ambiente, para: Papel) -> Result<Plano, ErroHelper> {
    let de = papel_atual(amb)?;
    if para != Papel::Autonoma {
        return Err(ErroHelper::TrocaSoParaAutonoma);
    }
    let (arquivos, mut linhas): (Vec<_>, Vec<_>) = mudancas_da_autonoma(amb)?.into_iter().unzip();
    if de == Papel::Sede {
        linhas.push("A Sala não abre mais. A que estiver aberta fecha quando reiniciar.".into());
        linhas.push("A guarda da TV e a tranca de 5 minutos param agora.".into());
    }
    if de != para {
        linhas.push("Os agentes já preparados rodam ao ligar, sem ninguém entrar.".into());
        linhas.push("Contas, arquivos e nome da máquina ficam como estão.".into());
    }
    Ok(Plano {
        de,
        para,
        volta: false,
        arquivos,
        linhas,
    })
}

/// O que muda para a máquina voltar ao papel de antes da troca. Não muda nada.
pub fn planejar_volta(amb: &Ambiente) -> Result<Plano, ErroHelper> {
    let de = papel_atual(amb)?;
    let Some(guardado) = ler_guardado(amb)? else {
        // Já voltou: voltar de novo dá no mesmo. Quem nasceu autônoma não tem papel de antes.
        if de == Papel::Autonoma {
            return Err(ErroHelper::SemVolta);
        }
        return Ok(Plano {
            de,
            para: de,
            volta: true,
            arquivos: Vec::new(),
            linhas: Vec::new(),
        });
    };
    let mut arquivos = Vec::new();
    let mut linhas = Vec::new();
    for (caminho, original) in guardado.arquivos {
        let antes = ler(amb, &caminho)?;
        let depois = devolver(&caminho, antes.as_ref(), original);
        if antes == depois {
            continue;
        }
        linhas.push(match depois {
            Some(_) => format!("Volta como era: {caminho}."),
            None => format!("Sai: {caminho}."),
        });
        arquivos.push(Mudanca {
            caminho,
            antes,
            depois,
        });
    }
    if de != guardado.de {
        linhas.push(
            match guardado.de {
                Papel::Sede => {
                    "Depois de reiniciar, vale o papel Sede de novo. A Sala, a guarda da TV e a tranca voltam se estavam ligadas antes da troca."
                }
                _ => "A máquina volta a dormir e a trancar sozinha, e os agentes param.",
            }
            .into(),
        );
        linhas.push("Contas, arquivos e nome da máquina ficam como estão.".into());
    }
    Ok(Plano {
        de,
        para: guardado.de,
        volta: true,
        arquivos,
        linhas,
    })
}

/// O conteúdo que volta. No arquivo do login que ficou só sem a entrada automática, volta a
/// seção, e o que alguém mudou no resto desde então continua.
fn devolver(caminho: &str, agora: Option<&Arquivo>, original: Option<Arquivo>) -> Option<Arquivo> {
    let do_login = caminho == CONFIG_DO_LOGIN || caminho.starts_with(PASTA_DO_LOGIN);
    match (agora, original) {
        (Some(agora), Some(original)) if do_login => {
            let (resto, _) = separar_entrada_automatica(&agora.conteudo);
            let (resto_original, entrada) = separar_entrada_automatica(&original.conteudo);
            Some(if resto == resto_original {
                original
            } else {
                Arquivo {
                    conteudo: resto + &entrada,
                    modo: agora.modo,
                }
            })
        }
        (_, original) => original,
    }
}

/// Faz o plano. A ordem deixa repetir depois de uma queda no meio: primeiro guarda o que havia,
/// depois os arquivos, e o papel por último.
pub fn fazer(amb: &Ambiente, plano: &Plano) -> Result<(), ErroHelper> {
    if plano.nada_a_mudar() {
        return Ok(());
    }
    if !plano.volta {
        guardar(amb, plano)?;
    }
    for m in &plano.arquivos {
        escrever(amb, &m.caminho, &m.depois)?;
    }
    // Na volta não: o usuário já nasceu na ida, e os arquivos dele podem ter saído junto com ela.
    if plano.para.roda_agentes() && !plano.volta {
        criar_usuario_dos_agentes(amb)?;
    }
    amb.gravar(
        CAMINHO_PAPEL,
        format!("{}\n", plano.para.como_texto()).as_bytes(),
        0o644,
    )?;
    if plano.volta {
        // A guarda da sede volta no próximo boot: ligada agora, ela reiniciaria a tela de login.
        amb.remover(GUARDADO)
    } else {
        // Se o systemctl falhar, a guarda sai sozinha: ela lê o papel de novo a cada volta.
        let _ = amb.rodar(SYSTEMCTL, &["stop", GUARDA_DA_SEDE]);
        Ok(())
    }
}

/// Guarda o que havia, sem escrever por cima do que uma troca interrompida já guardou.
fn guardar(amb: &Ambiente, plano: &Plano) -> Result<(), ErroHelper> {
    let mut guardado = match ler_guardado(amb)? {
        Some(guardado) => guardado,
        // Nasceu autônoma: não há papel de antes para guardar.
        None if plano.de == Papel::Autonoma => return Ok(()),
        None => Guardado {
            de: plano.de,
            arquivos: BTreeMap::new(),
        },
    };
    for m in &plano.arquivos {
        guardado
            .arquivos
            .entry(m.caminho.clone())
            .or_insert_with(|| m.antes.clone());
    }
    let texto = serde_json::to_string_pretty(&guardado).expect("Guardado sempre vira JSON");
    amb.gravar(GUARDADO, texto.as_bytes(), 0o600)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::acoes::testes::{ler as texto_de, raiz_com_a_imagem, Falso};
    use crate::acoes::{
        definir_papel, preparar_sede, Executor, DESTINO_AUTOLOGIN, SYSUSERS, TMPFILES, USERADD,
        USERDEL,
    };
    use std::path::Path;

    const AUTOLOGIN: &str = "# da casa\n[Autologin]\nUser=sede\nSession=plasma.desktop\n";
    const QR: &str = "[Greeter]\nWallpaperPlugin=org.kde.image\n";

    /// O arquivo de verdade da imagem no lugar do conteúdo de mentira.
    fn por(raiz: &Path, absoluto: &str, conteudo: &str) {
        let caminho = raiz.join(absoluto.trim_start_matches('/'));
        fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        fs::write(caminho, conteudo).unwrap();
    }

    fn existe(raiz: &Path, absoluto: &str) -> bool {
        raiz.join(absoluto.trim_start_matches('/')).exists()
    }

    /// Todo arquivo da máquina (menos a imagem, que não muda), com a permissão e o conteúdo. Atalho
    /// conta como atalho: é assim que o systemd guarda um serviço desligado à mão.
    fn retrato(raiz: &Path) -> BTreeMap<String, String> {
        fn entrar(pasta: &Path, raiz: &Path, tudo: &mut BTreeMap<String, String>) {
            for item in fs::read_dir(pasta).unwrap() {
                let caminho = item.unwrap().path();
                let nome = caminho.strip_prefix(raiz).unwrap().display().to_string();
                if let Ok(alvo) = fs::read_link(&caminho) {
                    tudo.insert(nome, format!("atalho para {}", alvo.display()));
                } else if caminho.is_dir() {
                    entrar(&caminho, raiz, tudo);
                } else {
                    let modo = fs::metadata(&caminho).unwrap().permissions().mode() & 0o777;
                    let texto = fs::read_to_string(&caminho).unwrap();
                    tudo.insert(nome, format!("{modo:o} {texto}"));
                }
            }
        }
        let mut tudo = BTreeMap::new();
        entrar(raiz, raiz, &mut tudo);
        tudo.retain(|nome, _| !nome.starts_with("usr/share"));
        tudo
    }

    /// A entrada automática que o plasmalogin faria: ele junta TODO arquivo da pasta, com
    /// qualquer final no nome, e o `/etc/plasmalogin.conf`.
    fn quem_entra_sozinho(raiz: &Path) -> Option<String> {
        let mut arquivos = vec![raiz.join("etc/plasmalogin.conf")];
        if let Ok(itens) = fs::read_dir(raiz.join("etc/plasmalogin.conf.d")) {
            arquivos.extend(itens.map(|i| i.unwrap().path()));
        }
        arquivos
            .iter()
            .filter_map(|a| fs::read_to_string(a).ok())
            .find_map(|texto| {
                let (_, entrada) = separar_entrada_automatica(&texto);
                entrada
                    .lines()
                    .find_map(|l| l.strip_prefix("User=").map(str::to_string))
            })
    }

    struct Maquina {
        raiz: tempfile::TempDir,
        falso: Falso,
    }

    /// O falso de sempre, mas com o sysusers e o tmpfiles de verdade nisto: sem o arquivo, falham.
    impl Executor for Maquina {
        fn rodar(&self, programa: &str, args: &[&str]) -> Result<String, ErroHelper> {
            let arquivo = args.last().unwrap_or(&"");
            if [SYSUSERS, TMPFILES].contains(&programa) && !existe(self.pasta(), arquivo) {
                return Err(ErroHelper::Comando {
                    programa: programa.into(),
                    detalhe: format!("{arquivo} não existe"),
                });
            }
            self.falso.rodar(programa, args)
        }
        fn rodar_com_entrada(&self, p: &str, a: &[&str], e: &str) -> Result<String, ErroHelper> {
            self.falso.rodar_com_entrada(p, a, e)
        }
    }

    impl Maquina {
        fn nova() -> Self {
            let raiz = raiz_com_a_imagem();
            por(raiz.path(), crate::acoes::FONTE_AUTOLOGIN, AUTOLOGIN);
            por(
                raiz.path(),
                FONTE_SEM_TRANCA,
                include_str!("../../../../system_files/usr/share/novasce/autonoma/kscreenlockerrc"),
            );
            Self {
                raiz,
                falso: Falso::com(&["ana"]),
            }
        }
        fn sede() -> Self {
            let m = Self::nova();
            definir_papel(&m.amb(), Papel::Sede).unwrap();
            preparar_sede(&m.amb()).unwrap();
            por(m.pasta(), "/etc/plasmalogin.conf.d/90-novasce-qr.conf", QR);
            por(m.pasta(), "/home/ana/trabalho.txt", "da Ana");
            m.falso.chamadas.borrow_mut().clear();
            m
        }
        fn pasta(&self) -> &Path {
            self.raiz.path()
        }
        fn amb(&self) -> Ambiente<'_> {
            Ambiente {
                raiz: self.pasta().to_path_buf(),
                executor: self,
            }
        }
        fn ir(&self) -> Plano {
            let plano = planejar(&self.amb(), Papel::Autonoma).unwrap();
            fazer(&self.amb(), &plano).unwrap();
            plano
        }
        fn voltar(&self) -> Plano {
            let plano = planejar_volta(&self.amb()).unwrap();
            fazer(&self.amb(), &plano).unwrap();
            plano
        }
    }

    #[test]
    fn mostrar_o_plano_nao_muda_nada() {
        let m = Maquina::sede();
        let antes = retrato(m.pasta());
        let plano = planejar(&m.amb(), Papel::Autonoma).unwrap();
        assert_eq!(retrato(m.pasta()), antes);
        assert!(m.falso.chamadas.borrow().is_empty());
        let texto = plano.para_o_terminal(false);
        assert!(texto.starts_with("Papel de agora: Sede. Papel novo: Trabalha sozinha.\n"));
        assert!(texto.contains(DESTINO_AUTOLOGIN));
        assert!(texto.contains("Nada mudou ainda."));
        assert_eq!(plano.evento(false)["feito"], false);
    }

    #[test]
    fn da_sede_para_autonoma_desliga_a_tv_e_mantem_contas_e_arquivos() {
        let m = Maquina::sede();
        assert_eq!(quem_entra_sozinho(m.pasta()).as_deref(), Some("sede"));
        m.ir();
        assert_eq!(texto_de(m.pasta(), CAMINHO_PAPEL), "autonoma\n");
        assert_eq!(quem_entra_sozinho(m.pasta()), None);
        assert!(!existe(m.pasta(), DESTINO_VOLTAR));
        assert!(existe(m.pasta(), DESTINO_SONO));
        assert!(existe(m.pasta(), DESTINO_SYSUSERS));
        assert!(texto_de(m.pasta(), DESTINO_SEM_TRANCA).contains("Autolock=false"));
        assert!(m
            .falso
            .chamou(&format!("{SYSTEMCTL} stop {GUARDA_DA_SEDE}")));
        // O fundo do login com o QR não tem entrada automática: fica.
        assert_eq!(
            texto_de(m.pasta(), "/etc/plasmalogin.conf.d/90-novasce-qr.conf"),
            QR
        );
        // As contas e o que é delas ficam, e o nome da máquina também.
        assert_eq!(texto_de(m.pasta(), "/home/ana/trabalho.txt"), "da Ana");
        assert!(existe(m.pasta(), "/home/sede/.config/powerdevilrc"));
        let chamadas = m.falso.chamadas.borrow();
        assert!(!chamadas.iter().any(|c| {
            c.starts_with(USERDEL) || c.starts_with(USERADD) || c.contains("hostname")
        }));
    }

    /// A armadilha medida em máquina de verdade: `.desligado` na mesma pasta continua ligado.
    #[test]
    fn renomear_na_pasta_do_login_nao_desliga_e_a_troca_tira_da_pasta() {
        let m = Maquina::sede();
        let conf = m.pasta().join("etc/plasmalogin.conf.d");
        fs::rename(
            conf.join("50-novasce-sede.conf"),
            conf.join("50-novasce-sede.conf.desligado"),
        )
        .unwrap();
        por(
            m.pasta(),
            "/etc/plasmalogin.conf.d/copia~",
            "[Autologin]\nUser=ana\n",
        );
        assert!(quem_entra_sozinho(m.pasta()).is_some());
        m.ir();
        assert_eq!(quem_entra_sozinho(m.pasta()), None);
        let sobrou: Vec<_> = fs::read_dir(&conf)
            .unwrap()
            .map(|i| i.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(sobrou, ["90-novasce-qr.conf"]);
        // O que foi guardado para a volta mora fora da pasta que o plasmalogin lê.
        assert!(!GUARDADO.starts_with(PASTA_DO_LOGIN));
        assert!(texto_de(m.pasta(), GUARDADO).contains("50-novasce-sede.conf.desligado"));
    }

    #[test]
    fn arquivo_do_login_com_outras_coisas_so_perde_a_entrada_automatica() {
        let m = Maquina::sede();
        por(
            m.pasta(),
            CONFIG_DO_LOGIN,
            "[Autologin]\nUser=ana\n\n[Users]\nMaximumUid=60000\n",
        );
        m.ir();
        assert_eq!(quem_entra_sozinho(m.pasta()), None);
        assert_eq!(
            texto_de(m.pasta(), CONFIG_DO_LOGIN),
            "[Users]\nMaximumUid=60000\n"
        );
        // Alguém mexe no resto do arquivo: a volta devolve a seção e respeita a mudança.
        por(m.pasta(), CONFIG_DO_LOGIN, "[Users]\nMaximumUid=1234\n");
        m.voltar();
        assert_eq!(
            texto_de(m.pasta(), CONFIG_DO_LOGIN),
            "[Users]\nMaximumUid=1234\n[Autologin]\nUser=ana\n\n"
        );
    }

    #[test]
    fn fazer_duas_vezes_da_no_mesmo() {
        let m = Maquina::sede();
        m.ir();
        let depois = retrato(m.pasta());
        m.falso.chamadas.borrow_mut().clear();
        let segunda = m.ir();
        assert!(segunda.nada_a_mudar());
        assert!(segunda.para_o_terminal(true).contains("Nada a mudar"));
        assert_eq!(retrato(m.pasta()), depois);
        assert!(m.falso.chamadas.borrow().is_empty());
    }

    #[test]
    fn voltar_deixa_a_sede_igual_a_antes_e_repetir_da_no_mesmo() {
        let m = Maquina::sede();
        let antes = retrato(m.pasta());
        m.ir();
        assert_eq!(m.voltar().para, Papel::Sede);
        assert_eq!(retrato(m.pasta()), antes);
        assert!(m.voltar().nada_a_mudar());
        assert_eq!(retrato(m.pasta()), antes);
    }

    /// O caso de uma sede em uso: a entrada automática já tirada à mão, a Sala, a tranca e a guarda
    /// desligadas à mão, e sem os arquivos dos agentes.
    #[test]
    fn sede_ja_desligada_a_mao_vai_e_volta_igual_a_antes() {
        let do_pacote = "[Autologin]\n# Username for autologin session\n#User=\n\n[Users]\n";
        for sobra in [None, Some("[Autologin]\n#User=sede\nSession=plasma\n")] {
            let m = Maquina::sede();
            por(m.pasta(), CONFIG_DO_LOGIN, do_pacote);
            m.amb().remover(DESTINO_AUTOLOGIN).unwrap();
            if let Some(texto) = sobra {
                por(m.pasta(), DESTINO_AUTOLOGIN, texto);
            }
            m.amb().remover(DESTINO_SYSUSERS).unwrap();
            m.amb().remover(DESTINO_TMPFILES).unwrap();
            for unidade in [
                "system/novasce-sede-guarda.service",
                "user/novasce-sede.service",
                "user/novasce-tranca.service",
            ] {
                let atalho = m.pasta().join("etc/systemd").join(unidade);
                fs::create_dir_all(atalho.parent().unwrap()).unwrap();
                std::os::unix::fs::symlink("/dev/null", atalho).unwrap();
            }
            let antes = retrato(m.pasta());
            assert_eq!(quem_entra_sozinho(m.pasta()), None);

            let ida = m.ir();
            assert!(!ida.linhas.iter().any(|l| l.contains("entra sozinha:")));
            assert_eq!(texto_de(m.pasta(), CAMINHO_PAPEL), "autonoma\n");
            assert_eq!(texto_de(m.pasta(), CONFIG_DO_LOGIN), do_pacote);
            assert!(existe(m.pasta(), DESTINO_SYSUSERS));

            // O que alguém desligou à mão segue desligado, então a frase não promete que volta.
            let volta = m.voltar();
            assert_eq!(volta.para, Papel::Sede);
            assert!(volta
                .linhas
                .iter()
                .any(|l| l.contains("voltam se estavam ligadas antes da troca")));
            assert_eq!(retrato(m.pasta()), antes);
            assert!(m.voltar().nada_a_mudar());
        }
    }

    #[test]
    fn so_conta_escrita_e_entrada_automatica() {
        for sim in ["User=ana", " User = ana", "Session=x\nUser[$i]=ana"] {
            assert!(tem_conta(sim), "{sim}");
        }
        for nao in ["", "User=", "User= ", "#User=ana", "Session=x", "UserX=ana"] {
            assert!(!tem_conta(nao), "{nao}");
        }
    }

    #[test]
    fn notebook_vira_autonoma_e_volta_a_dormir() {
        let m = Maquina::nova();
        definir_papel(&m.amb(), Papel::Notebook).unwrap();
        let antes = retrato(m.pasta());
        m.ir();
        assert!(existe(m.pasta(), DESTINO_SONO));
        assert!(m.falso.chamou(&format!("{SYSUSERS} {DESTINO_SYSUSERS}")));
        assert!(m
            .falso
            .chamou(&format!("{TMPFILES} --create {DESTINO_TMPFILES}")));
        assert_eq!(m.voltar().para, Papel::Notebook);
        assert_eq!(retrato(m.pasta()), antes);
    }

    #[test]
    fn queda_no_meio_da_troca_nao_perde_o_que_havia() {
        let m = Maquina::sede();
        let antes = retrato(m.pasta());
        // Caiu depois de guardar e de tirar o primeiro arquivo, com o papel ainda sede.
        let plano = planejar(&m.amb(), Papel::Autonoma).unwrap();
        guardar(&m.amb(), &plano).unwrap();
        escrever(
            &m.amb(),
            &plano.arquivos[0].caminho,
            &plano.arquivos[0].depois,
        )
        .unwrap();
        m.ir();
        assert_eq!(quem_entra_sozinho(m.pasta()), None);
        m.voltar();
        assert_eq!(retrato(m.pasta()), antes);
    }

    #[test]
    fn entrada_automatica_que_aparece_depois_sai_na_troca_seguinte() {
        let m = Maquina::sede();
        m.ir();
        por(m.pasta(), DESTINO_AUTOLOGIN, AUTOLOGIN);
        assert!(!m.ir().nada_a_mudar());
        assert_eq!(quem_entra_sozinho(m.pasta()), None);
    }

    #[test]
    fn pelo_preparar_a_autonoma_nasce_pronta_e_sem_volta() {
        let m = Maquina::nova();
        definir_papel(&m.amb(), Papel::Autonoma).unwrap();
        assert_eq!(texto_de(m.pasta(), CAMINHO_PAPEL), "autonoma\n");
        assert!(existe(m.pasta(), DESTINO_SONO));
        assert!(existe(m.pasta(), DESTINO_SEM_TRANCA));
        assert!(m.falso.chamou(&format!("{SYSUSERS} {DESTINO_SYSUSERS}")));
        assert!(planejar(&m.amb(), Papel::Autonoma).unwrap().nada_a_mudar());
        assert!(matches!(
            planejar_volta(&m.amb()),
            Err(ErroHelper::SemVolta)
        ));
    }

    #[test]
    fn escolher_o_papel_no_preparar_apaga_a_volta_e_devolve_a_tranca() {
        let m = Maquina::sede();
        m.ir();
        definir_papel(&m.amb(), Papel::Notebook).unwrap();
        assert!(!existe(m.pasta(), GUARDADO));
        assert!(!existe(m.pasta(), DESTINO_SEM_TRANCA));
        assert!(!existe(m.pasta(), DESTINO_SONO));
    }

    #[test]
    fn a_tranca_que_alguem_escreveu_a_mao_fica() {
        let m = Maquina::nova();
        por(m.pasta(), DESTINO_SEM_TRANCA, "[Daemon]\nTimeout=20\n");
        definir_papel(&m.amb(), Papel::Notebook).unwrap();
        assert!(existe(m.pasta(), DESTINO_SEM_TRANCA));
        m.ir();
        m.voltar();
        assert_eq!(
            texto_de(m.pasta(), DESTINO_SEM_TRANCA),
            "[Daemon]\nTimeout=20\n"
        );
    }

    #[test]
    fn sem_papel_papel_estranho_e_destino_errado_param_antes_de_tudo() {
        let m = Maquina::nova();
        let erro = planejar(&m.amb(), Papel::Autonoma).unwrap_err();
        assert!(matches!(erro, ErroHelper::SemPapel));
        por(m.pasta(), CAMINHO_PAPEL, "servidor\n");
        let erro = planejar(&m.amb(), Papel::Autonoma).unwrap_err();
        assert!(erro
            .to_string()
            .contains("Não conheço o papel \"servidor\""));
        por(m.pasta(), CAMINHO_PAPEL, "sede\n");
        for destino in [Papel::Sede, Papel::Notebook] {
            assert!(matches!(
                planejar(&m.amb(), destino),
                Err(ErroHelper::TrocaSoParaAutonoma)
            ));
        }
        assert!(m.falso.chamadas.borrow().is_empty());
    }

    #[test]
    fn os_textos_nao_tem_travessao_nem_ponto_do_meio() {
        let m = Maquina::sede();
        let ida = planejar(&m.amb(), Papel::Autonoma).unwrap();
        m.ir();
        let volta = planejar_volta(&m.amb()).unwrap();
        for plano in [ida, volta] {
            for feito in [false, true] {
                let texto = plano.para_o_terminal(feito);
                assert!(!texto.contains('\u{2014}') && !texto.contains('\u{b7}'));
            }
        }
    }
}
