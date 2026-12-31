//! /usr/libexec/novasce/novasce-login-qr (root): gera o fundo do login com o QR desta máquina.
use novasce_casa::nucleo::{ler_maquina, Config, Maquina, Tenancy, CAMINHO_MAQUINA};
use novasce_chamados::esqueci::{textos, url_esqueci};
use novasce_chamados::login::{conf_greeter, svg_cartao, svg_fundo};

const PAPEL: &str = "/usr/share/wallpapers/Novasce/contents/images/3840x2160.png";
// Fora de /var/lib/novasce (0700, só root): o greeter roda sem ser root e precisa ler o fundo.
const PASTA: &str = "/var/lib/novasce-login";
const CONF: &str = "/etc/plasmalogin.conf.d/90-novasce-qr.conf";
// A tela de entrar da cara nova (docs/cara-nova.md): vem desligada; quem liga é o `novasce-cara entrada ligar`.
// Ligada, sai também o cartão sozinho, transparente, que o fundo da frequência põe por cima.
const CARA_NOVA: &str = "/etc/novasce/entrada-cara-nova";
const CARTAO: &str = "/var/lib/novasce-login/cartao";

fn main() {
    let cara_nova = std::path::Path::new(CARA_NOVA).exists();
    if !cara_nova {
        let _ = std::fs::remove_file(format!("{CARTAO}.png"));
    }
    let Ok(token) = ler_maquina(std::path::Path::new(CAMINHO_MAQUINA)) else {
        eprintln!("máquina ainda não registrada; o login fica sem QR");
        let _ = std::fs::remove_file(CONF);
        let _ = std::fs::remove_file(format!("{CARTAO}.png"));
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
    let url = url_esqueci(&config.tenancy_web, &token.machine_id);
    std::fs::create_dir_all(PASTA).expect("pasta do login");
    if cara_nova {
        let svg = svg_cartao(&url, &titulo, &linha, 3840, 2160).expect("QR");
        std::fs::write(format!("{CARTAO}.svg"), svg).expect("svg do cartão");
        if !rsvg(&format!("{CARTAO}.svg"), &format!("{CARTAO}.png")) {
            eprintln!("rsvg-convert falhou; a tela de entrar da cara nova fica sem o cartão");
        }
    }
    let svg = svg_fundo(PAPEL, &url, &titulo, &linha, 3840, 2160).expect("QR");
    let arquivo_svg = format!("{PASTA}/fundo.svg");
    let arquivo_png = format!("{PASTA}/fundo.png");
    std::fs::write(&arquivo_svg, svg).expect("svg");
    if !rsvg(&arquivo_svg, &arquivo_png) {
        eprintln!("rsvg-convert falhou; o login fica com o papel de parede da casa");
        return;
    }
    std::fs::create_dir_all("/etc/plasmalogin.conf.d").expect("conf.d");
    std::fs::write(CONF, conf_greeter(&arquivo_png)).expect("conf do greeter");
}

fn rsvg(svg: &str, png: &str) -> bool {
    std::process::Command::new("rsvg-convert")
        .args(["-o", png, svg])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
