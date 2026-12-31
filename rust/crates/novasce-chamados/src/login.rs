//! Fundo do login com o cartão "Esqueceu a senha?" e o QR da máquina. Renderizado com rsvg-convert.
use crate::esqueci::modulos;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn quebrar(texto: &str, largura: usize) -> Vec<String> {
    let mut linhas = vec![String::new()];
    for p in texto.split_whitespace() {
        let atual = linhas.last_mut().unwrap();
        if !atual.is_empty() && atual.chars().count() + 1 + p.chars().count() > largura {
            linhas.push(p.to_string());
        } else {
            if !atual.is_empty() {
                atual.push(' ');
            }
            atual.push_str(p);
        }
    }
    linhas
}

/// Cartão branco no canto inferior direito, com QR, título e linha. Medidas proporcionais à tela.
pub fn svg_fundo(
    papel: &str,
    url: &str,
    titulo: &str,
    linha: &str,
    w: u32,
    h: u32,
) -> Result<String, String> {
    desenha(Some(papel), url, titulo, linha, w, h)
}

/// O mesmo cartão para a cara nova: sem papel (transparente), com contorno, para ir por cima da
/// frequência, que é o fundo da tela de entrar quando a cara nova da entrada está ligada.
pub fn svg_cartao(url: &str, titulo: &str, linha: &str, w: u32, h: u32) -> Result<String, String> {
    desenha(None, url, titulo, linha, w, h)
}

fn desenha(
    papel: Option<&str>,
    url: &str,
    titulo: &str,
    linha: &str,
    w: u32,
    h: u32,
) -> Result<String, String> {
    let m = modulos(url)?;
    let u = w as f64 / 1280.0;
    let (cw, ch) = (520.0 * u, 200.0 * u);
    let (cx, cy) = (w as f64 - cw - 40.0 * u, h as f64 - ch - 40.0 * u);
    let lado_qr = 156.0 * u;
    let modulo = lado_qr / (m.lado as f64 + 8.0);
    // Hoje: Inter sobre o papel teal. Cara nova: um peso só da Inter Tight, preto e chumbo da marca.
    let (tinta, apoio, letra, peso) = match papel {
        Some(_) => ("#1D1D1F", "#3B4446", "Inter", "700"),
        None => ("#060808", "#3A4245", "Inter Tight", "400"),
    };
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"##
    );
    match papel {
        Some(papel) => s.push_str(&format!(
            r##"<image href="file://{papel}" x="0" y="0" width="{w}" height="{h}" preserveAspectRatio="xMidYMid slice"/><rect x="{cx:.1}" y="{cy:.1}" width="{cw:.1}" height="{ch:.1}" rx="{r:.1}" fill="#fff"/>"##,
            r = 8.0 * u
        )),
        None => s.push_str(&format!(
            r##"<rect x="{cx:.1}" y="{cy:.1}" width="{cw:.1}" height="{ch:.1}" fill="#fff" stroke="#3A4245" stroke-opacity="0.18" stroke-width="{t:.1}"/>"##,
            t = u
        )),
    }
    let (qx, qy) = (cx + 22.0 * u, cy + 22.0 * u);
    for (i, escuro) in m.escuros.iter().enumerate() {
        if *escuro {
            let (x, y) = ((i % m.lado + 4) as f64, (i / m.lado + 4) as f64);
            s.push_str(&format!(r##"<rect x="{:.2}" y="{:.2}" width="{modulo:.2}" height="{modulo:.2}" fill="{tinta}"/>"##, qx + x * modulo, qy + y * modulo));
        }
    }
    let tx = qx + lado_qr + 22.0 * u;
    s.push_str(&format!(r##"<text x="{tx:.1}" y="{:.1}" font-family="{letra}" font-weight="{peso}" font-size="{:.1}" fill="{tinta}">{}</text>"##, cy + 52.0 * u, 20.0 * u, esc(titulo)));
    for (n, l) in quebrar(linha, 34).iter().enumerate() {
        s.push_str(&format!(r##"<text x="{tx:.1}" y="{:.1}" font-family="{letra}" font-size="{:.1}" fill="{apoio}">{}</text>"##, cy + (84.0 + 20.0 * n as f64) * u, 14.0 * u, esc(l)));
    }
    s.push_str("</svg>");
    Ok(s)
}

const GRUPO: &str = "[Greeter][Wallpaper][org.kde.image][General]";

/// O /etc/plasmalogin.conf com o fundo do QR ou sem ele (`com_qr`), sem mexer no resto do arquivo.
/// Um fundo que alguém escolheu à mão no mesmo arquivo fica como está.
pub fn conf_greeter(atual: &str, png: &str, com_qr: bool) -> String {
    let nossas = [
        format!("Image=file://{png}"),
        format!("PreviewImage=file://{png}"),
    ];
    let mut linhas: Vec<&str> = atual
        .lines()
        .filter(|l| !nossas.iter().any(|n| n == l.trim()))
        .collect();
    let fim_do_grupo = |linhas: &[&str], i: usize| {
        linhas[i + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .map_or(linhas.len(), |n| i + 1 + n)
    };
    let grupo = linhas.iter().position(|l| l.trim() == GRUPO);
    if com_qr {
        match grupo {
            Some(i) => {
                let de_alguem = linhas[i + 1..fim_do_grupo(&linhas, i)]
                    .iter()
                    .any(|l| l.trim_start().starts_with("Image"));
                if !de_alguem {
                    linhas.splice(i + 1..i + 1, nossas.iter().map(String::as_str));
                }
            }
            None => {
                linhas.push(GRUPO);
                linhas.extend(nossas.iter().map(String::as_str));
            }
        }
    } else if let Some(i) = grupo {
        let fim = fim_do_grupo(&linhas, i);
        if linhas[i + 1..fim].iter().all(|l| l.trim().is_empty()) {
            linhas.drain(i..fim);
        }
    }
    let mut texto = linhas.join("\n");
    if !texto.is_empty() {
        texto.push('\n');
    }
    texto
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn svg_do_fundo_tem_papel_qr_e_textos() {
        let svg = svg_fundo(
            "/usr/share/wallpapers/Novasce/contents/images/3840x2160.png",
            "https://t/os/esqueci?m=m-1",
            "Esqueceu a senha, Luan?",
            "Aponte o celular & veja.",
            3840,
            2160,
        )
        .unwrap();
        assert!(svg.contains(
            r#"href="file:///usr/share/wallpapers/Novasce/contents/images/3840x2160.png""#
        ));
        assert!(svg.contains("Esqueceu a senha, Luan?"));
        assert!(svg.contains("Aponte o celular &amp; veja."));
        assert!(svg.matches("<rect").count() > 100);
        assert!(!svg.contains('\u{2014}'));
    }

    #[test]
    fn cartao_da_cara_nova_sem_papel_e_com_contorno() {
        let svg = svg_cartao(
            "https://t/os/esqueci?m=m-1",
            "Esqueceu a senha?",
            "Aponte o celular.",
            3840,
            2160,
        )
        .unwrap();
        assert!(!svg.contains("<image"));
        assert!(svg.contains(r##"stroke="#3A4245""##));
        assert!(svg.contains(r#"font-family="Inter Tight" font-weight="400""#));
        assert!(svg.contains("Esqueceu a senha?"));
        assert!(svg.matches("<rect").count() > 100);
        assert!(!svg.contains('\u{2014}'));
    }

    #[test]
    fn configuracao_do_greeter() {
        let png = "/var/lib/novasce-login/fundo.png";
        let do_pacote = "[Autologin]\n#User=\n\n[Users]\n#RememberLastUser=true\n";
        let com = conf_greeter(do_pacote, png, true);
        assert_eq!(com, format!("{do_pacote}[Greeter][Wallpaper][org.kde.image][General]\nImage=file://{png}\nPreviewImage=file://{png}\n"));
        assert_eq!(
            conf_greeter(&com, png, true),
            com,
            "rodar de novo não repete"
        );
        assert_eq!(
            conf_greeter(&com, png, false),
            do_pacote,
            "sem registro, volta ao que era"
        );
        assert_eq!(conf_greeter(do_pacote, png, false), do_pacote);
    }

    #[test]
    fn configuracao_do_greeter_respeita_o_que_e_de_outro() {
        let png = "/var/lib/novasce-login/fundo.png";
        let a_mao = "[Greeter][Wallpaper][org.kde.image][General]\nImage=file:///srv/foto.png\n\n[Greeter]\nWallpaperPluginId=outro\n";
        assert_eq!(conf_greeter(a_mao, png, true), a_mao);
        assert_eq!(conf_greeter(a_mao, png, false), a_mao);
        let vazio = "[Greeter][Wallpaper][org.kde.image][General]\nFillMode=2\n[Users]\n";
        let com = conf_greeter(vazio, png, true);
        assert!(com.starts_with(&format!(
            "[Greeter][Wallpaper][org.kde.image][General]\nImage=file://{png}\n"
        )));
        assert!(com.ends_with("FillMode=2\n[Users]\n"));
        assert_eq!(conf_greeter(&com, png, false), vazio);
    }

    #[test]
    fn quebra_a_linha_em_pedacos() {
        let l = quebrar(
            "Só quem administra troca a senha deste computador. Aponte o celular para o código.",
            30,
        );
        assert!(l.iter().all(|x| x.chars().count() <= 30));
        assert_eq!(
            l.join(" "),
            "Só quem administra troca a senha deste computador. Aponte o celular para o código."
        );
    }
}
