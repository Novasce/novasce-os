//! A conversa com o `novasce-helper`, que roda como administrador pelo pkexec e responde uma linha JSON
//! por evento.
use novasce_casa::sinal_local::Senha;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

pub struct Ajudante {
    comando: Vec<OsString>,
}

impl Default for Ajudante {
    fn default() -> Self {
        Ajudante::em(["/usr/bin/pkexec", "/usr/libexec/novasce/novasce-helper"])
    }
}

/// Uma linha JSON por evento; o resto (avisos do pkexec) é ignorado.
fn ler_linhas(saida: &str) -> Vec<Value> {
    saida
        .lines()
        .filter_map(|linha| serde_json::from_str(linha).ok())
        .collect()
}

fn mensagem_de_erro(linhas: &[Value], codigo: Option<i32>) -> String {
    let do_ajudante = linhas
        .iter()
        .rev()
        .find(|v| v["evento"] == "erro")
        .and_then(|v| v["mensagem"].as_str());
    match (do_ajudante, codigo) {
        (Some(mensagem), _) => mensagem.to_string(),
        (None, Some(126 | 127)) => {
            "A senha de administrador não foi aceita, ou o pedido foi cancelado.".to_string()
        }
        _ => "O ajudante da Novasce parou sem dizer o motivo.".to_string(),
    }
}

impl Ajudante {
    pub fn em<S: Into<OsString>>(comando: impl IntoIterator<Item = S>) -> Ajudante {
        Ajudante {
            comando: comando.into_iter().map(Into::into).collect(),
        }
    }

    fn abrir(&self, args: &[&str], entrada: Stdio) -> Result<Child, String> {
        Command::new(&self.comando[0])
            .args(&self.comando[1..])
            .args(args)
            .stdin(entrada)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("O ajudante não abriu: {e}"))
    }

    /// Roda e devolve os eventos. A senha da pessoa vai pela entrada padrão: a linha de comando qualquer
    /// conta lê, e o pkexec deixa a entrada padrão com o ajudante.
    pub fn rodar(&self, args: &[&str], senha: Option<&Senha>) -> Result<Vec<Value>, String> {
        let entrada = senha.map_or_else(Stdio::null, |_| Stdio::piped());
        let mut filho = self.abrir(args, entrada)?;
        if let (Some(mut stdin), Some(senha)) = (filho.stdin.take(), senha) {
            // Se o pkexec for cancelado, a escrita falha; o código de saída diz o motivo.
            let _ = writeln!(stdin, "{}", senha.0);
        }
        let saida = filho
            .wait_with_output()
            .map_err(|e| format!("O ajudante parou: {e}"))?;
        let linhas = ler_linhas(&String::from_utf8_lossy(&saida.stdout));
        if saida.status.success() {
            Ok(linhas)
        } else {
            Err(mensagem_de_erro(&linhas, saida.status.code()))
        }
    }

    /// O evento `nome` da resposta.
    pub fn pedir(&self, args: &[&str], senha: Option<&Senha>, nome: &str) -> Result<Value, String> {
        self.rodar(args, senha)?
            .into_iter()
            .find(|v| v["evento"] == nome)
            .ok_or_else(|| "O ajudante respondeu outra coisa. Tente de novo.".to_string())
    }

    /// Abre e devolve na hora; cada evento chega por `ouvir`, até o ajudante terminar. Parou sem dizer por
    /// quê, chega um `erro`.
    pub fn acompanhar(
        &self,
        args: &[&str],
        mut ouvir: impl FnMut(Value) + Send + 'static,
    ) -> Result<std::thread::JoinHandle<()>, String> {
        let mut filho = self.abrir(args, Stdio::null())?;
        let saida = filho.stdout.take().ok_or("O ajudante abriu sem saída.")?;
        Ok(std::thread::spawn(move || {
            let mut houve_erro = false;
            for linha in BufReader::new(saida).lines().map_while(Result::ok) {
                if let Ok(valor) = serde_json::from_str::<Value>(&linha) {
                    houve_erro |= valor["evento"] == "erro";
                    ouvir(valor);
                }
            }
            let fim = filho.wait();
            if !houve_erro && !fim.as_ref().is_ok_and(|s| s.success()) {
                let codigo = fim.ok().and_then(|s| s.code());
                ouvir(json!({"evento": "erro", "mensagem": mensagem_de_erro(&[], codigo)}));
            }
        }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc::channel;

    /// Um ajudante de mentira: o script roda no lugar do pkexec.
    fn falso(script: &str) -> Ajudante {
        Ajudante::em(["/bin/sh", "-c", script, "ajudante"])
    }

    #[test]
    fn a_senha_vai_so_pela_entrada_padrao() {
        let d = tempfile::tempdir().unwrap();
        let visto = d.path().join("visto");
        // Anota a linha de comando inteira e o ambiente, como outra conta veria, e lê a senha como o de verdade.
        let script = format!(
            "tr '\\0' ' ' </proc/$$/cmdline >{v}; echo \"$@\" >>{v}; env >>{v}; read -r s; \
             [ \"$s\" = 'cata vento 7' ] && echo '{{\"evento\":\"conta\",\"login\":\"ana\"}}'",
            v = visto.display()
        );
        let senha = Senha("cata vento 7".into());
        let args = ["criar-conta", "--nome", "Ana Exemplo"];
        let resposta = falso(&script).pedir(&args, Some(&senha), "conta").unwrap();
        assert_eq!(resposta["login"], "ana");
        let visto = std::fs::read_to_string(visto).unwrap();
        // O próprio script de teste traz a senha para comparar: só essa cópia pode aparecer.
        assert!(visto.contains("criar-conta --nome Ana Exemplo"));
        assert_eq!(visto.matches("vento 7").count(), 1);
        assert!(!format!("{senha:?}").contains("vento"));
    }

    #[test]
    fn a_mensagem_do_ajudante_vem_primeiro_e_o_resto_da_saida_e_ignorado() {
        let erro = falso(
            "echo aviso do pkexec; echo '{\"evento\":\"erro\",\"mensagem\":\"Já existe.\"}'; exit 1",
        );
        assert_eq!(erro.rodar(&["x"], None).unwrap_err(), "Já existe.");
        for codigo in [126, 127] {
            let recusou = falso(&format!("exit {codigo}")).rodar(&["x"], None);
            assert!(recusou.unwrap_err().contains("senha de administrador"));
        }
        let outra = falso("echo '{\"evento\":\"papel\"}'").pedir(&["x"], None, "conta");
        assert!(outra.is_err());
    }

    fn ouvidos(script: &str) -> Vec<String> {
        let (manda, recebe) = channel();
        falso(script)
            .acompanhar(&["registrar"], move |v| manda.send(v).unwrap())
            .unwrap()
            .join()
            .unwrap();
        recebe
            .iter()
            .map(|v| v["evento"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn o_registro_chega_evento_a_evento_e_parar_do_nada_vira_erro() {
        let troca = "echo '{\"evento\":\"codigo\"}'; echo '{\"evento\":\"venceu\"}'; echo '{\"evento\":\"codigo\"}'";
        assert_eq!(ouvidos(troca), ["codigo", "venceu", "codigo"]);
        assert_eq!(ouvidos("exit 126"), ["erro"]);
        assert_eq!(
            ouvidos("echo '{\"evento\":\"erro\",\"mensagem\":\"x\"}'; exit 1"),
            ["erro"]
        );
    }
}
