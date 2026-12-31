//! /usr/libexec/novasce/novasce-login-qr (root): gera o fundo do login com o QR desta máquina.
use novasce_casa::nucleo::{ler_maquina, Config, Maquina, Tenancy, CAMINHO_MAQUINA};
use novasce_chamados::esqueci::{textos, url_esqueci};
use novasce_chamados::login::{conf_greeter, svg_fundo};

const PAPEL: &str = "/usr/share/wallpapers/Novasce/contents/images/3840x2160.png";
// Fora de /var/lib/novasce (0700, só root): o greeter roda sem ser root e precisa ler o fundo.
const PASTA: &str = "/var/lib/novasce-login";
const FUNDO: &str = "/var/lib/novasce-login/fundo.png";
// O arquivo principal, e não o conf.d: tudo que fica em conf.d (de /etc ou de /usr) perde para o
// /usr/lib/plasmalogin/defaults.conf, que traz o papel da casa, e o cartão não aparecia.
const CONF: &str = "/etc/plasmalogin.conf";
const CONF_ANTIGO: &str = "/etc/plasmalogin.conf.d/90-novasce-qr.conf";

fn configura(com_qr: bool) {
    let _ = std::fs::remove_file(CONF_ANTIGO);
    let atual = match std::fs::read_to_string(CONF) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            eprintln!("não li o {CONF}, então nada mudou nele: {e}");
            return;
        }
    };
    let novo = conf_greeter(&atual, FUNDO, com_qr);
    if novo != atual {
        std::fs::write(CONF, novo).expect("conf do greeter");
    }
}

fn main() {
    let Ok(token) = ler_maquina(std::path::Path::new(CAMINHO_MAQUINA)) else {
        eprintln!("máquina ainda não registrada; o login fica sem QR");
        configura(false);
        return;
    };
    let config = Config::carregar().expect("config.toml da máquina");
    let maquina: Option<Maquina> = Tenancy::new(&config.tenancy_api, Some(token.machine_token))
        .get("/os/machine")
        .ok();
    let nome = maquina
        .as_ref()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "computador".into());
    let dono = maquina
        .as_ref()
        .and_then(|m| m.owner.as_ref())
        .map(|o| o.first_name.clone());
    let (titulo, linha) = textos(&nome, dono.as_deref());
    std::fs::create_dir_all(PASTA).expect("pasta do login");
    // O rsvg-convert só abre imagem que está na pasta do desenho; de fora, o papel sai transparente.
    let papel = format!("{PASTA}/papel.png");
    std::fs::copy(PAPEL, &papel).expect("papel da casa");
    let svg = svg_fundo(
        &papel,
        &url_esqueci(&config.tenancy_web, &token.machine_id),
        &titulo,
        &linha,
        3840,
        2160,
    )
    .expect("QR");
    let arquivo_svg = format!("{PASTA}/fundo.svg");
    std::fs::write(&arquivo_svg, svg).expect("svg");
    let ok = std::process::Command::new("rsvg-convert")
        .args(["-o", FUNDO, &arquivo_svg])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("rsvg-convert falhou; o login fica com o papel de parede da casa");
        return;
    }
    configura(true);
}
