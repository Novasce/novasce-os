//! O que vai junto com o pedido: o nome desta máquina e a versão. Nada além disso.
//! A tela diz isto à pessoa antes de mandar: campo novo aqui muda a frase de lá.

pub fn montar(maquina: Option<&str>, versao: Option<&str>) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for (campo, valor) in [("maquina", maquina), ("versao", versao)] {
        if let Some(v) = valor {
            m.insert(campo.into(), v.into());
        }
    }
    m.into()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_nome_e_a_versao() {
        assert_eq!(
            montar(Some("Notebook de teste"), Some("2026.12.30.1")),
            serde_json::json!({"maquina": "Notebook de teste", "versao": "2026.12.30.1"})
        );
        assert_eq!(
            montar(None, Some("2026.12.30.1")),
            serde_json::json!({"versao": "2026.12.30.1"})
        );
    }
}
