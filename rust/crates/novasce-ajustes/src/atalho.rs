//! O atalho de falar em vez de digitar, só para mostrar. Quem o guarda é o KDE, e trocá-lo por
//! fora da página dele pode tomar a tecla de outro atalho: daqui só se abre a página.
use novasce_casa::caminhos::Caminhos;

/// O nome que o app da voz registra no portal (apps/voz).
const DESCRICAO: &str = "Falar em vez de digitar";
const PADRAO: &str = "Super + Espaço";

fn tecla(t: &str) -> &str {
    match t {
        "Meta" => "Super",
        "Space" => "Espaço",
        "Return" => "Enter",
        "Del" => "Delete",
        outra => outra,
    }
}

/// `falar=Meta+Space,none,Falar em vez de digitar`: o primeiro campo é o que vale, e um segundo
/// atalho vem depois de um `\t` escrito por extenso. `Some(None)`: a pessoa tirou o atalho.
fn do_kde(kglobalshortcutsrc: &str) -> Option<Option<String>> {
    let linha = kglobalshortcutsrc
        .lines()
        .find_map(|l| l.strip_prefix("falar=").filter(|v| v.contains(DESCRICAO)))?;
    let vale = linha.split(',').next()?.split("\\t").next()?.trim();
    Some((!vale.is_empty() && vale != "none").then(|| {
        let teclas: Vec<&str> = vale.split('+').map(tecla).collect();
        teclas.join(" + ")
    }))
}

/// Antes do primeiro uso o KDE ainda não gravou nada, e vale o atalho de fábrica.
pub fn atual(c: &Caminhos) -> Option<String> {
    let texto = std::fs::read_to_string(c.config.join("kglobalshortcutsrc")).unwrap_or_default();
    do_kde(&texto).unwrap_or_else(|| Some(PADRAO.into()))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_o_atalho_que_o_kde_guardou() {
        let kde = "[kwin]\nfalar=Meta+F,none,Outra coisa\n[org.novasce.voz]\nfalar=Ctrl+Alt+Space\\tMeta+V,none,Falar em vez de digitar\n";
        assert_eq!(do_kde(kde), Some(Some("Ctrl + Alt + Espaço".into())));
        assert_eq!(
            do_kde("falar=none,none,Falar em vez de digitar"),
            Some(None)
        );
        assert_eq!(do_kde("[kwin]\n"), None);
    }

    #[test]
    fn sem_nada_gravado_vale_o_de_fabrica() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            atual(&Caminhos::em(d.path())).as_deref(),
            Some("Super + Espaço")
        );
    }
}
