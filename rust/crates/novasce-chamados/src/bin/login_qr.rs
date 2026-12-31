//! /usr/libexec/novasce/novasce-login-qr (root): gera o fundo do login com o QR desta máquina.
use novasce_casa::nucleo::{ler_maquina, Config, Maquina, Tenancy, CAMINHO_MAQUINA};
use novasce_chamados::esqueci::{textos, url_esqueci};
use novasce_chamados::login::{conf_greeter, svg_cartao, svg_fundo};

const PAPEL: &str = "/usr/share/wallpapers/Novasce/contents/images/3840x2160.png";
// Fora de /var/lib/novasce (0700, só root): o greeter roda sem ser root e precisa ler o fundo.
const PASTA: &str = "/var/lib/novasce-login";
const FUNDO: &str = "/var/lib/novasce-login/fundo.png";
// O arquivo principal, e não o conf.d: tudo que fica em conf.d (de /etc ou de /usr) perde para o
// /usr/lib/plasmalogin/defaults.conf, que traz o papel da casa, e o cartão não aparecia.
const CONF: &str = "/etc/plasmalogin.conf";
const CONF_ANTIGO: &str = "/etc/plasmalogin.conf.d/90-novasce-qr.conf";
// A tela de entrar da cara nova (docs/cara-nova.md): vem desligada; quem liga é o `novasce-cara entrada ligar`.
// Ligada, sai também o cartão sozinho, transparente, que o fundo da frequência põe por cima.
const CARA_NOVA: &str = "/etc/novasce/entrada-cara-nova";
const CARTAO: &str = "/var/lib/novasce-login/cartao";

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
    let cara_nova = std::path::Path::new(CARA_NOVA).exists();
    if !cara_nova {
        let _ = std::fs::remove_file(format!("{CARTAO}.png"));
    }
    let Ok(token) = ler_maquina(std::path::Path::new(CAMINHO_MAQUINA)) else {
        eprintln!("máquina ainda não registrada; o login fica sem QR");
        configura(false);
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
    let arquivo_svg = desenha_fundo(PAPEL, PASTA, &url, &titulo, &linha);
    if !rsvg(&arquivo_svg, FUNDO) {
        eprintln!("rsvg-convert falhou; o login fica com o papel de parede da casa");
        return;
    }
    configura(true);
}

/// Grava em `pasta` o desenho do fundo e a cópia do papel que ele usa, e devolve o caminho do desenho.
/// O rsvg-convert só abre imagem que está na pasta do desenho: apontando para o papel original, ele some
/// sem erro, e a tela de entrar fica branca.
fn desenha_fundo(original: &str, pasta: &str, url: &str, titulo: &str, linha: &str) -> String {
    let papel = format!("{pasta}/papel.png");
    std::fs::copy(original, &papel).expect("papel da casa");
    let svg = svg_fundo(&papel, url, titulo, linha, 3840, 2160).expect("QR");
    let arquivo_svg = format!("{pasta}/fundo.svg");
    std::fs::write(&arquivo_svg, svg).expect("svg");
    arquivo_svg
}

fn rsvg(svg: &str, png: &str) -> bool {
    std::process::Command::new("rsvg-convert")
        .args(["-o", png, svg])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O que o rsvg-convert exige: a imagem do desenho mora na pasta do desenho, e é o papel da casa.
    #[test]
    fn o_fundo_usa_a_copia_do_papel_na_pasta_do_desenho() {
        let casa = tempfile::tempdir().unwrap();
        let login = tempfile::tempdir().unwrap();
        let original = casa.path().join("3840x2160.png");
        std::fs::write(&original, "o papel").unwrap();
        let svg = desenha_fundo(
            original.to_str().unwrap(),
            login.path().to_str().unwrap(),
            "https://t/os/esqueci?m=m-1",
            "Esqueceu a senha?",
            "Aponte o celular.",
        );
        let desenho = std::fs::read_to_string(&svg).unwrap();
        let imagem = desenho
            .split_once(r#"<image href="file://"#)
            .and_then(|(_, resto)| resto.split_once('"'))
            .expect("o desenho tem o papel")
            .0;
        let imagem = std::path::Path::new(imagem);
        assert_eq!(imagem.parent(), std::path::Path::new(&svg).parent());
        assert_eq!(std::fs::read_to_string(imagem).unwrap(), "o papel");
    }
}
