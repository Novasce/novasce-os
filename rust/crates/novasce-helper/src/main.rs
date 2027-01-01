//! novasce-helper: roda como root pelo pkexec (política com.novasce.helper, só
//! para wheel). Cada evento sai numa linha JSON no stdout, para o Preparar ler.
use clap::{Parser, Subcommand};
use novasce_core::config::Config;
use novasce_core::conta_da_maquina::{ContaDaMaquina, Qual};
use novasce_core::contrato::{Papel, PedidoDeRegistro};
use novasce_core::registro::{self, Aviso, ErroDoRegistro, Espera, FimDoRegistro};
use novasce_core::sistema::{
    ler_papel, ler_variante, nome_da_maquina, versao_do_sistema, CAMINHO_PAPEL, CAMINHO_VARIANTE,
};
use novasce_core::tenancy::{ClienteTenancy, ErroTenancy};
use novasce_core::token::GuardaDoToken;
use novasce_helper::acoes::{self, Ambiente, ExecutorReal};
use novasce_helper::{conta_da_maquina, troca, versao};
use serde_json::{json, Value};
use std::error::Error;
use std::io::{IsTerminal, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Ajudante do Novasce OS que roda como administrador (pelo pkexec).
#[derive(Parser)]
#[command(name = "novasce-helper", version)]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Grava o papel e o nome da máquina (sede, notebook ou autonoma), e liga o que é dele.
    Papel { papel: Papel },
    /// Troca o papel de uma máquina já em uso para autonoma, ou volta ao de antes.
    /// Sem --fazer, só mostra o que mudaria.
    TrocarPapel {
        #[arg(required_unless_present = "voltar", conflicts_with = "voltar")]
        papel: Option<Papel>,
        /// Volta ao papel de antes da troca.
        #[arg(long)]
        voltar: bool,
        /// Faz a troca. Sem isto, nada muda.
        #[arg(long)]
        fazer: bool,
    },
    /// Registra a máquina no Tenancy e espera a aprovação.
    Registrar,
    /// Lista o time do Tenancy para escolher o dono (só nas primeiras 24 h).
    Time,
    /// Cria a conta pessoal com a senha da pessoa, que vem numa linha da entrada padrão
    /// (nunca na linha de comando). Com --dono, também grava o dono do notebook no Tenancy.
    CriarConta {
        #[arg(long)]
        nome: String,
        #[arg(long)]
        email: String,
        #[arg(long)]
        dono: Option<String>,
    },
    /// Cria a conta Sede: entrada automática, sem carteira, sem terminal e sem sono.
    PrepararSede,
    /// O nome, o e-mail e os acessos da máquina que trabalha sozinha.
    ContaDaMaquina {
        #[command(subcommand)]
        pedido: PedidoDaConta,
    },
    /// Marca a máquina como preparada.
    Concluir,
    /// Volta à versão de antes ou vai para a nova, sem dizer qual: só há uma de cada.
    Versao {
        #[command(subcommand)]
        acao: versao::Acao,
    },
}

#[derive(Subcommand)]
enum PedidoDaConta {
    /// Guarda o nome e o e-mail, e põe os dois como autor do git da conta dos agentes.
    Gravar {
        #[arg(long)]
        nome: String,
        /// Sem ele, o autor do git fica como está.
        #[arg(long, default_value = "")]
        email: String,
    },
    /// Diz que acessos a máquina tem e de quem são. Nunca mostra o valor de nenhum.
    Acessos,
    /// Tira um acesso só desta máquina, com a ferramenta oficial dele.
    Tirar { qual: Qual },
}

/// Falso quando ninguém lê mais: a janela do Preparar fechou. O `println!` derrubaria o ajudante no meio
/// do que ele está fazendo.
fn emitir(valor: Value) -> bool {
    writeln!(std::io::stdout(), "{valor}").is_ok()
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(erro) => {
            // O Preparar só lê o JSON da saída: o pedido errado também sai por lá.
            if erro.use_stderr() {
                emitir(json!({"evento": "erro", "mensagem": pedido_errado(&erro)}));
            }
            erro.exit()
        }
    };
    // SAFETY: geteuid não tem efeito colateral.
    if unsafe { libc::geteuid() } != 0 {
        emitir(
            json!({"evento": "erro", "mensagem": "O ajudante precisa de administrador. Abra pelo Preparar esta máquina."}),
        );
        return ExitCode::from(1);
    }
    match executar(cli.comando) {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensagem) => {
            emitir(json!({"evento": "erro", "mensagem": mensagem}));
            ExitCode::from(1)
        }
    }
}

/// O motivo em português, quando é o papel que não existe.
fn pedido_errado(erro: &clap::Error) -> String {
    erro.source()
        .map(ToString::to_string)
        .unwrap_or_else(|| "O ajudante não entendeu o pedido.".to_string())
}

fn executar(comando: Comando) -> Result<(), String> {
    let executor = ExecutorReal;
    let amb = Ambiente {
        raiz: PathBuf::from("/"),
        executor: &executor,
    };
    match comando {
        Comando::Papel { papel } => {
            acoes::definir_papel(&amb, papel).map_err(|e| e.to_string())?;
            emitir(json!({"evento": "papel", "papel": papel.como_texto()}));
        }
        Comando::TrocarPapel {
            papel,
            voltar: _,
            fazer,
        } => {
            let plano = match papel {
                Some(papel) => troca::planejar(&amb, papel),
                None => troca::planejar_volta(&amb),
            }
            .map_err(|e| e.to_string())?;
            if fazer {
                troca::fazer(&amb, &plano).map_err(|e| e.to_string())?;
            }
            if std::io::stdout().is_terminal() {
                print!("{}", plano.para_o_terminal(fazer));
            } else {
                emitir(plano.evento(fazer));
            }
        }
        Comando::Registrar => registrar()?,
        Comando::Time => {
            let token = token_da_maquina()?;
            let pessoas = cliente()?.time(&token).map_err(texto_do_tenancy)?;
            emitir(json!({"evento": "time", "pessoas": pessoas}));
        }
        Comando::CriarConta { nome, email, dono } => {
            let senha =
                acoes::ler_senha(&mut std::io::stdin().lock()).map_err(|e| e.to_string())?;
            acoes::conferir_conta_nova(&amb, &nome, &email, &senha).map_err(|e| e.to_string())?;
            if let Some(id) = dono.as_deref() {
                let token = token_da_maquina()?;
                cliente()?
                    .garantir_dono(&token, id)
                    .map_err(texto_do_tenancy)?;
            }
            let login = acoes::criar_conta_pessoal(&amb, &nome, &email, &senha)
                .map_err(|e| e.to_string())?;
            emitir(json!({"evento": "conta", "login": login}));
        }
        Comando::PrepararSede => {
            acoes::preparar_sede(&amb).map_err(|e| e.to_string())?;
            emitir(json!({"evento": "sede"}));
        }
        Comando::ContaDaMaquina { pedido } => {
            match pedido {
                PedidoDaConta::Gravar { nome, email } => {
                    let conta = ContaDaMaquina::nova(&nome, &email).map_err(|e| e.to_string())?;
                    let git = conta_da_maquina::gravar(&amb, &conta).map_err(|e| e.to_string())?;
                    emitir(json!({"evento": "conta-da-maquina", "git": git}));
                    return Ok(());
                }
                PedidoDaConta::Tirar { qual } => {
                    conta_da_maquina::tirar(&amb, qual).map_err(|e| e.to_string())?
                }
                PedidoDaConta::Acessos => {}
            }
            let acessos = conta_da_maquina::acessos(&amb).map_err(|e| e.to_string())?;
            emitir(json!({"evento": "acessos", "acessos": acessos}));
        }
        Comando::Concluir => {
            acoes::concluir(&amb).map_err(|e| e.to_string())?;
            emitir(json!({"evento": "concluido"}));
        }
        Comando::Versao { acao } => {
            if matches!(
                acao,
                versao::Acao::Voltar | versao::Acao::Ir | versao::Acao::Desligar
            ) {
                versao::abrir_o_disco().map_err(|_| versao::ErroVersao::Recusado.to_string())?;
            }
            let feito = versao::fazer(&amb, acao, versao::quem_pediu(), versao::agora())
                .map_err(|e| e.to_string())?;
            emitir(feito.evento());
        }
    }
    Ok(())
}

fn cliente() -> Result<ClienteTenancy, String> {
    let config = Config::carregar().map_err(|e| e.to_string())?;
    Ok(ClienteTenancy::novo(&config.tenancy_api))
}

fn token_da_maquina() -> Result<String, String> {
    match GuardaDoToken::padrao().ler() {
        Ok(Some(maquina)) => Ok(maquina.machine_token),
        Ok(None) => Err("Esta máquina ainda não foi registrada no Tenancy.".to_string()),
        Err(erro) => Err(erro.to_string()),
    }
}

fn texto_do_tenancy(erro: ErroTenancy) -> String {
    match erro {
        ErroTenancy::Proibido(mensagem) => format!(
            "O Tenancy não deixou: {mensagem}. A lista do time só abre nas primeiras 24 horas depois do registro, e só enquanto a máquina não tem dono."
        ),
        outro => outro.to_string(),
    }
}

/// O papel como está no disco agora. O Preparar grava de novo a cada escolha, até a mesma: quem voltou à
/// primeira pergunta cancela o código que tinha pedido.
fn escolha_do_papel(caminho: &Path) -> Option<(u64, i64, i64)> {
    let m = std::fs::metadata(caminho).ok()?;
    Some((m.ino(), m.mtime(), m.mtime_nsec()))
}

fn registrar() -> Result<(), String> {
    let escolha = escolha_do_papel(Path::new(CAMINHO_PAPEL));
    let papel = ler_papel(Path::new(CAMINHO_PAPEL))
        .ok_or("Defina o papel da máquina antes de registrar.")?;
    let pedido = PedidoDeRegistro {
        role: papel.no_tenancy(),
        variant: ler_variante(Path::new(CAMINHO_VARIANTE)),
        hostname: nome_da_maquina(),
        os_version: versao_do_sistema(),
    };
    let fim = registro::registrar_trocando_o_vencido(
        &cliente()?,
        &GuardaDoToken::padrao(),
        &pedido,
        &Espera {
            ainda_vale: &|| escolha_do_papel(Path::new(CAMINHO_PAPEL)) == escolha,
            ..Espera::default()
        },
        &std::thread::sleep,
        registro::CODIGOS_SEGUIDOS,
        &mut |aviso| {
            emitir(match aviso {
                Aviso::Codigo(r) => {
                    json!({"evento": "codigo", "codigo": r.pairing_code, "expiraEm": r.expires_at})
                }
                Aviso::Venceu => json!({"evento": "venceu"}),
            })
        },
    );
    emitir(match fim {
        Ok(FimDoRegistro::Aprovado { machine_id }) => {
            json!({"evento": "aprovado", "maquina": machine_id})
        }
        Ok(FimDoRegistro::Negado) => json!({"evento": "negado"}),
        Ok(FimDoRegistro::Expirado) => json!({"evento": "expirado"}),
        // Quem pediu já está noutra pergunta: um evento daqui se misturaria com o do código novo.
        Ok(FimDoRegistro::Cancelado) => return Ok(()),
        Err(ErroDoRegistro::Tenancy(ErroTenancy::SemModulo)) => json!({"evento": "sem-modulo"}),
        Err(erro) => return Err(erro.to_string()),
    });
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn criar_conta_com_e_sem_dono() {
        let com = Cli::try_parse_from([
            "novasce-helper",
            "criar-conta",
            "--nome",
            "Luan Silva",
            "--email",
            "luan@novasce.com",
            "--dono",
            "u1",
        ])
        .unwrap();
        assert!(matches!(com.comando, Comando::CriarConta { dono: Some(ref d), .. } if d == "u1"));
        let sem = Cli::try_parse_from([
            "novasce-helper",
            "criar-conta",
            "--nome",
            "Luan",
            "--email",
            "luan@novasce.com",
        ])
        .unwrap();
        assert!(matches!(
            sem.comando,
            Comando::CriarConta { dono: None, .. }
        ));
    }

    #[test]
    fn escolher_o_papel_de_novo_muda_a_escolha_mesmo_sendo_o_mesmo() {
        let d = tempfile::tempdir().unwrap();
        let papel = d.path().join("papel");
        assert_eq!(escolha_do_papel(&papel), None);
        let escolher = || {
            novasce_core::gravar::de_uma_vez(&papel, b"sede\n", 0o644).unwrap();
            escolha_do_papel(&papel)
        };
        let primeira = escolher();
        assert_eq!(escolha_do_papel(&papel), primeira);
        assert_ne!(escolher(), primeira);
    }

    #[test]
    fn papel_so_aceita_os_tres_que_existem() {
        assert!(Cli::try_parse_from(["novasce-helper", "papel", "sede"]).is_ok());
        assert!(Cli::try_parse_from(["novasce-helper", "papel", "notebook"]).is_ok());
        assert!(Cli::try_parse_from(["novasce-helper", "papel", "autonoma"]).is_ok());
        let erro = Cli::try_parse_from(["novasce-helper", "papel", "servidor"])
            .err()
            .unwrap();
        assert_eq!(
            pedido_errado(&erro),
            "Não conheço o papel \"servidor\". Os papéis são sede, notebook e autonoma."
        );
    }

    #[test]
    fn trocar_papel_so_mostra_ate_pedirem_para_fazer() {
        let pedido = |args: &[&str]| {
            Cli::try_parse_from([&["novasce-helper", "trocar-papel"], args].concat())
                .map(|c| c.comando)
        };
        assert!(matches!(
            pedido(&["autonoma"]),
            Ok(Comando::TrocarPapel {
                papel: Some(Papel::Autonoma),
                voltar: false,
                fazer: false
            })
        ));
        assert!(matches!(
            pedido(&["--voltar", "--fazer"]),
            Ok(Comando::TrocarPapel {
                papel: None,
                voltar: true,
                fazer: true
            })
        ));
        assert!(pedido(&[]).is_err());
        assert!(pedido(&["autonoma", "--voltar"]).is_err());
    }

    #[test]
    fn a_conta_da_maquina_so_entende_os_tres_pedidos() {
        let pedido = |args: &[&str]| {
            Cli::try_parse_from([&["novasce-helper", "conta-da-maquina"], args].concat())
                .map(|c| c.comando)
        };
        assert!(matches!(
            pedido(&["gravar", "--nome", "Oficina"]),
            Ok(Comando::ContaDaMaquina {
                pedido: PedidoDaConta::Gravar { nome, email }
            }) if nome == "Oficina" && email.is_empty()
        ));
        assert!(pedido(&["acessos"]).is_ok());
        assert!(matches!(
            pedido(&["tirar", "claude"]),
            Ok(Comando::ContaDaMaquina {
                pedido: PedidoDaConta::Tirar { qual: Qual::Claude }
            })
        ));
        let erro = pedido(&["tirar", "tudo"]).err().unwrap();
        assert_eq!(pedido_errado(&erro), "Não conheço esse acesso.");
    }

    #[test]
    fn trocar_de_versao_nao_aceita_nada_de_fora() {
        for acao in ["voltar", "ir", "deixar", "soltar", "conferir", "desligar"] {
            assert!(Cli::try_parse_from(["novasce-helper", "versao", acao]).is_ok());
            assert!(
                Cli::try_parse_from(["novasce-helper", "versao", acao, "2026.11.21.1"]).is_err()
            );
        }
        assert!(Cli::try_parse_from(["novasce-helper", "versao"]).is_err());
    }

    #[test]
    fn os_outros_comandos_existem() {
        for comando in ["registrar", "time", "preparar-sede", "concluir"] {
            assert!(
                Cli::try_parse_from(["novasce-helper", comando]).is_ok(),
                "{comando}"
            );
        }
    }
}
