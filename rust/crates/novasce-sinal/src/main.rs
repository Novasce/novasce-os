//! novasce-sinal: o serviço da máquina. Manda o sinal do dia ao Tenancy, registra
//! a máquina pelo terminal e responde as URLs da casa para os atalhos e a Sala. Na sede e na
//! máquina que trabalha sozinha, manda também o sinal de minuto em minuto (`minuto.rs`).
use clap::{Parser, Subcommand};
use novasce_core::config::Config;
use novasce_core::contrato::{Papel, PedidoDeRegistro, Sinal};
use novasce_core::registro::{self, formatar_codigo, ErroDoRegistro, Espera, FimDoRegistro};
use novasce_core::sistema::{
    agentes_ociosos, disco_cifrado, ler_papel, ler_variante, nome_da_maquina, secure_boot_ligado,
    versao_do_sistema, versao_preparada, CAMINHO_PAPEL, CAMINHO_VARIANTE, TRAVA_DOS_AGENTES,
};
use novasce_core::tenancy::{responde, ClienteTenancy, ErroTenancy};
use novasce_core::token::GuardaDoToken;
use novasce_sinal::{dia, minuto, pedidos};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

/// Sinal da máquina Novasce para o Tenancy.
#[derive(Parser)]
#[command(name = "novasce-sinal", version)]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Envia o sinal do dia: versão, atualização pronta, disco, Secure Boot e agentes.
    Heartbeat,
    /// Manda o sinal de minuto em minuto, sem parar. É o serviço novasce-sinal-minuto.
    Minuto {
        /// Só para o teste: outra pasta no lugar de `/`.
        #[arg(long, hide = true, default_value = "/")]
        raiz: PathBuf,
    },
    /// Anota uma sessão no dia dela: começou, parou esperando um sim, terminou ou caiu. Lê um JSON da entrada padrão,
    /// para o título não aparecer na lista de processos. Ver docs/o-dia-dela.md.
    Dia {
        /// Só para o teste: outra pasta no lugar de `/`.
        #[arg(long, hide = true, default_value = "/")]
        raiz: PathBuf,
    },
    /// Traz a fila do Tenancy para uma pasta que só a conta dos agentes lê. Não abre sessão nenhuma. Ver docs/pedir-algo-a-ela.md.
    Pedidos {
        /// Só para o teste: outra pasta no lugar de `/`.
        #[arg(long, hide = true, default_value = "/")]
        raiz: PathBuf,
    },
    /// Registra esta máquina no Tenancy pelo terminal (precisa de sudo).
    Pair,
    /// Imprime uma URL da casa: tenancy, material, sala, claude, chatgpt, gemini ou whatsapp.
    Url { nome: String },
    /// Sai com 0 se a Sala responde e com 1 se não.
    SalaPronta,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match &cli.comando {
        Comando::Minuto { raiz } => return de_minuto_em_minuto(raiz),
        Comando::Dia { raiz } => return anotar_no_dia(raiz),
        Comando::Pedidos { raiz } => return trazer_os_pedidos(raiz),
        _ => {}
    }
    let config = match Config::carregar() {
        Ok(config) => config,
        Err(erro) => {
            eprintln!("{erro}");
            return ExitCode::from(2);
        }
    };
    match cli.comando {
        Comando::Url { nome } => match config.url(&nome) {
            Some(url) => {
                println!("{url}");
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("Não conheço a URL {nome}.");
                ExitCode::from(2)
            }
        },
        Comando::SalaPronta => {
            if responde(&config.sala_url, Duration::from_secs(5)) {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Comando::Heartbeat => heartbeat(&config),
        Comando::Pair => pair(&config),
        Comando::Minuto { .. } | Comando::Dia { .. } | Comando::Pedidos { .. } => {
            unreachable!("já saiu lá em cima")
        }
    }
}

fn de_minuto_em_minuto(raiz: &Path) -> ExitCode {
    match minuto::Maquina::nova(raiz) {
        Ok(mut maquina) => {
            minuto::avisar_o_systemd("READY=1");
            minuto::rodar(&mut maquina);
            println!(
                "Esta máquina não manda o sinal de minuto em minuto. Quem decide é o papel e o /etc/novasce/sem-coletor."
            );
            ExitCode::SUCCESS
        }
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::from(2)
        }
    }
}

/// Uma sessão por vez, da conta que chamou. Na máquina de uma pessoa não anota nada e sai bem: quem chama não
/// precisa saber o papel.
fn anotar_no_dia(raiz: &Path) -> ExitCode {
    let papel = raiz.join(CAMINHO_PAPEL.trim_start_matches('/'));
    if !ler_papel(&papel).is_some_and(Papel::roda_agentes) {
        println!("Esta máquina não conta o dia dela: só a sede e a que trabalha sozinha contam.");
        return ExitCode::SUCCESS;
    }
    let mut texto = String::new();
    let lido = std::io::stdin().take(64 * 1024).read_to_string(&mut texto);
    let aviso = lido
        .map_err(|e| e.to_string())
        .and_then(|_| serde_json::from_str::<dia::Aviso>(&texto).map_err(|e| e.to_string()));
    let feito = aviso
        .map_err(|e| format!("Não entendi o que veio pela entrada padrão: {e}"))
        .and_then(|a| {
            // SAFETY: geteuid não tem efeito colateral.
            let conta = unsafe { libc::geteuid() };
            let agora = minuto::segundos_de_1970();
            dia::anotar(&dia::caderno_em(raiz), conta, a, agora, &dia::este_boot())
        });
    match feito {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::from(1)
        }
    }
}

/// Diz só quantos e como: o texto de um pedido nunca vai para o registro.
fn trazer_os_pedidos(raiz: &Path) -> ExitCode {
    match pedidos::trazer(raiz, minuto::segundos_de_1970()) {
        Ok(Some(mudou)) => println!("{mudou}"),
        Ok(None) => {}
        Err(erro) => {
            eprintln!("{erro}");
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

fn heartbeat(config: &Config) -> ExitCode {
    let maquina = match GuardaDoToken::padrao().ler() {
        Ok(Some(maquina)) => maquina,
        Ok(None) => {
            println!("Máquina sem registro no Tenancy. Nada a enviar.");
            return ExitCode::SUCCESS;
        }
        Err(erro) => {
            eprintln!("{erro}");
            return ExitCode::from(1);
        }
    };
    let sinal = coletar_sinal();
    match ClienteTenancy::novo(&config.tenancy_api).enviar_sinal(&maquina.machine_token, &sinal) {
        Ok(()) => {
            println!(
                "Sinal enviado: versão {}, preparada {}, disco cifrado {}, Secure Boot {}.",
                sinal.os_version,
                sinal.staged_version.as_deref().unwrap_or("nenhuma"),
                sinal.disk_encrypted,
                sinal.secure_boot
            );
            ExitCode::SUCCESS
        }
        Err(ErroTenancy::SemModulo) => {
            println!("O Tenancy ainda não recebe o sinal. Fica para o próximo.");
            ExitCode::SUCCESS
        }
        Err(ErroTenancy::NaoAutorizado) => {
            eprintln!("O token desta máquina não vale mais. Registre de novo com sudo novasce-sinal pair.");
            ExitCode::from(1)
        }
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::from(1)
        }
    }
}

fn coletar_sinal() -> Sinal {
    let preparada = saida("/usr/bin/rpm-ostree", &["status", "--json"])
        .and_then(|json| versao_preparada(&json).ok().flatten());
    let cifrado = saida(
        "/usr/bin/lsblk",
        &["--json", "--tree", "-o", "NAME,TYPE,MOUNTPOINTS"],
    )
    .and_then(|json| disco_cifrado(&json).ok())
    .unwrap_or(false);
    let secure_boot = saida("/usr/bin/mokutil", &["--sb-state"])
        .map(|texto| secure_boot_ligado(&texto))
        .unwrap_or(false);
    let papel = ler_papel(Path::new(CAMINHO_PAPEL));
    Sinal {
        os_version: versao_do_sistema(),
        staged_version: preparada,
        disk_encrypted: cifrado,
        secure_boot,
        agents_idle: agentes_no_sinal(papel, Path::new(TRAVA_DOS_AGENTES)),
    }
}

/// Só a máquina que roda os agentes diz se eles estão fora de uma rodada; as outras mandam `null`.
fn agentes_no_sinal(papel: Option<Papel>, trava: &Path) -> Option<bool> {
    papel
        .is_some_and(Papel::roda_agentes)
        .then(|| agentes_ociosos(trava))
}

fn saida(programa: &str, args: &[&str]) -> Option<String> {
    let resultado = Command::new(programa).args(args).output().ok()?;
    resultado
        .status
        .success()
        .then(|| String::from_utf8_lossy(&resultado.stdout).into_owned())
}

fn pair(config: &Config) -> ExitCode {
    // SAFETY: geteuid não tem efeito colateral.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("Rode com sudo: sudo novasce-sinal pair");
        return ExitCode::from(1);
    }
    let Some(papel) = ler_papel(Path::new(CAMINHO_PAPEL)) else {
        eprintln!("Defina o papel da máquina antes: abra Preparar esta máquina.");
        return ExitCode::from(1);
    };
    let pedido = PedidoDeRegistro {
        role: papel.no_tenancy(),
        variant: ler_variante(Path::new(CAMINHO_VARIANTE)),
        hostname: nome_da_maquina(),
        os_version: versao_do_sistema(),
    };
    let fim = registro::registrar(
        &ClienteTenancy::novo(&config.tenancy_api),
        &GuardaDoToken::padrao(),
        &pedido,
        &Espera::default(),
        &std::thread::sleep,
        &mut |r| {
            println!(
                "Código: {}. No Tenancy, abra Máquinas e telas e aprove. Vale 10 minutos.",
                formatar_codigo(&r.pairing_code)
            )
        },
    );
    match fim {
        Ok(FimDoRegistro::Aprovado { .. }) => {
            println!(
                "Aprovada. Para mandar o primeiro sinal agora: sudo systemctl start novasce-sinal"
            );
            ExitCode::SUCCESS
        }
        Ok(FimDoRegistro::Negado) => {
            eprintln!("O Tenancy recusou este código. Rode de novo para gerar outro.");
            ExitCode::from(1)
        }
        Ok(FimDoRegistro::Expirado | FimDoRegistro::Cancelado) => {
            eprintln!("O código venceu ou já foi usado. Rode de novo para gerar outro.");
            ExitCode::from(1)
        }
        Err(ErroDoRegistro::Tenancy(ErroTenancy::SemModulo)) => {
            eprintln!("O Tenancy ainda não recebe máquinas.");
            ExitCode::from(1)
        }
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_sinal_fala_dos_agentes_so_onde_eles_rodam() {
        let sem_trava = Path::new("/nao/existe/rodada.lock");
        assert_eq!(agentes_no_sinal(Some(Papel::Sede), sem_trava), Some(true));
        assert_eq!(
            agentes_no_sinal(Some(Papel::Autonoma), sem_trava),
            Some(true)
        );
        assert_eq!(agentes_no_sinal(Some(Papel::Notebook), sem_trava), None);
        assert_eq!(agentes_no_sinal(None, sem_trava), None);
    }

    #[test]
    fn comandos_conhecidos() {
        assert!(Cli::try_parse_from(["novasce-sinal", "heartbeat"]).is_ok());
        assert!(Cli::try_parse_from(["novasce-sinal", "pair"]).is_ok());
        assert!(Cli::try_parse_from(["novasce-sinal", "sala-pronta"]).is_ok());
        assert!(matches!(
            Cli::try_parse_from(["novasce-sinal", "url", "sala"]).unwrap().comando,
            Comando::Url { nome } if nome == "sala"
        ));
        assert!(Cli::try_parse_from(["novasce-sinal", "apagar"]).is_err());
    }
}
