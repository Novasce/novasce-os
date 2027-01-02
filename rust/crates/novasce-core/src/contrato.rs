//! Tipos do contrato máquina ↔ Tenancy (índice dos marcos, seção 3). JSON em camelCase.
//! Todo tipo que carrega token tem `Debug` escrito à mão, para o token nunca ir para log.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Papel {
    /// Com a TV: entra sozinha na conta Sede, mostra a Sala e roda os agentes.
    Sede,
    /// De uma pessoa: login normal, dorme e tranca como qualquer notebook.
    Notebook,
    /// "Trabalha sozinha": roda os agentes sem TV e sem ninguém entrar.
    Autonoma,
}

impl Papel {
    pub fn como_texto(self) -> &'static str {
        match self {
            Papel::Sede => "sede",
            Papel::Notebook => "notebook",
            Papel::Autonoma => "autonoma",
        }
    }

    /// Como a tela chama o papel.
    pub fn nome_na_tela(self) -> &'static str {
        match self {
            Papel::Sede => "Sede",
            Papel::Notebook => "Notebook",
            Papel::Autonoma => "Trabalha sozinha",
        }
    }

    /// O executor dos agentes roda nesta máquina?
    pub fn roda_agentes(self) -> bool {
        matches!(self, Papel::Sede | Papel::Autonoma)
    }

    /// O papel que vai no registro (`role` do `/os/machines/pair`). O contrato do Tenancy só
    /// conhece `sede` e `notebook`, e as rotas `/os/*` não mudam: a máquina que trabalha sozinha
    /// se registra como `sede`, que também roda os agentes e não tem dono.
    pub fn no_tenancy(self) -> Papel {
        match self {
            Papel::Autonoma => Papel::Sede,
            outro => outro,
        }
    }
}

impl FromStr for Papel {
    type Err = String;
    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim() {
            "sede" => Ok(Papel::Sede),
            "notebook" => Ok(Papel::Notebook),
            "autonoma" => Ok(Papel::Autonoma),
            outro => Err(format!(
                "Não conheço o papel \"{outro}\". Os papéis são sede, notebook e autonoma."
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variante {
    Nvidia,
    Padrao,
}

// ---------- Máquina ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PedidoDeRegistro {
    pub role: Papel,
    pub variant: Variante,
    pub hostname: String,
    pub os_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RespostaDeRegistro {
    pub pairing_code: String,
    pub poll_token: String,
    pub expires_at: String,
}

/// Contrato v2: o `200` do poll só traz estes dois. Recusado vem como `403`
/// e expirado ou já entregue como `410` (o cliente traduz).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoDoRegistro {
    Pending,
    Approved,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RespostaDaEspera {
    pub status: EstadoDoRegistro,
    #[serde(default)]
    pub machine_id: Option<String>,
    #[serde(default)]
    pub machine_token: Option<String>,
}

impl fmt::Debug for RespostaDaEspera {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RespostaDaEspera")
            .field("status", &self.status)
            .field("machine_id", &self.machine_id)
            .field(
                "machine_token",
                &self.machine_token.as_ref().map(|_| "(oculto)"),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pessoa {
    pub id: String,
    pub name: String,
    pub first_name: String,
    pub email: String,
    /// Até 14 dias depois da admissão (o M3 mostra as boas-vindas).
    pub is_new: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Maquina {
    pub id: String,
    pub name: String,
    pub role: Papel,
    pub owner: Option<Pessoa>,
    pub patrimony_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MembroDoTime {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PedidoDeDono {
    pub user_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sinal {
    pub os_version: String,
    pub staged_version: Option<String>,
    pub disk_encrypted: bool,
    pub secure_boot: bool,
    pub agents_idle: Option<bool>,
}

/// O estado de uma sessão, com o nome que o Tenancy conhece: nome fora da lista dele some sem erro. A lista
/// de lá tem outros (pergunta, aprovacao, parada, fechada), que este sistema não sabe ler ainda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoDaSessao {
    Trabalhando,
}

/// Uma sessão na foto. Só tem campo para o que pode sair: o título é sempre um nome genérico, escrito no
/// código. Nada aqui recebe texto de conversa, comando, caminho ou nome de projeto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessaoNaFoto {
    pub id: &'static str,
    pub titulo: &'static str,
    pub estado: EstadoDaSessao,
}

/// Quanto tempo algo esperou por cada coisa no último minuto, em %.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pressao {
    pub cpu: Option<f64>,
    pub memoria: Option<f64>,
    pub io: Option<f64>,
}

/// A saúde da máquina. `None` é "não sei", e vai como `null`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saude {
    pub nucleos: Option<u32>,
    pub mem_total_mb: Option<u64>,
    pub mem_disponivel_mb: Option<u64>,
    pub swap_total_mb: Option<u64>,
    pub swap_usado_mb: Option<u64>,
    pub zram: Option<bool>,
    pub pressao: Option<Pressao>,
    pub temp_cpu: Option<f64>,
    pub temp_gpu: Option<f64>,
    pub disco_livre_pct: Option<u8>,
    pub disco_livre_gb: Option<f64>,
}

/// `POST /os/machine/sessoes`: a foto de minuto em minuto. O Tenancy recusa a foto inteira se vier um
/// campo que ele não conhece neste nível.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Foto {
    pub sessoes: Vec<SessaoNaFoto>,
    pub memoria_usada_pct: Option<u8>,
    pub carga: Option<f64>,
    pub saude: Saude,
}

/// O estado de uma sessão no dia da máquina. `Espera`: parou esperando um sim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoNoDia {
    Rodando,
    Espera,
    Terminou,
    Caiu,
}

impl EstadoNoDia {
    pub fn aberta(self) -> bool {
        matches!(self, EstadoNoDia::Rodando | EstadoNoDia::Espera)
    }
}

/// Uma sessão no dia. Na do espaço pessoal, `titulo` e `resultado` vão sempre `null` (`novasce-sinal/src/dia.rs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessaoDoDia {
    pub id: String,
    pub titulo: Option<String>,
    pub quem: Option<String>,
    pub pessoal: bool,
    pub estado: EstadoNoDia,
    /// Segundos de 1970.
    pub comecou_em: i64,
    /// Quando chegou a este estado. `None` na que caiu: ninguém viu a hora.
    pub mudou_em: Option<i64>,
    pub resultado: Option<String>,
    /// O pedido da fila que ela faz (`CartaoDaFila::id`). Sem pedido, o campo nem vai: o relato é o de antes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pedido: Option<String>,
}

/// `POST /os/machine/dia`: a lista inteira, a cada vez. Vazia também vai: diz que esta máquina conta o dia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dia {
    pub sessoes: Vec<SessaoDoDia>,
}

/// `GET /os/machine/fila`. Esta rota responde dentro de `data`, como as do site.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RespostaDaFila {
    pub data: Vec<CartaoDaFila>,
}

/// Em `RespostaDaFila`: um cartão "Para a máquina" que ainda não acabou. Só o que se usa aqui.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CartaoDaFila {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// `BACKLOG` é o que espera a vez; nos outros alguém já mexeu.
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub assignee_name: Option<String>,
}

// ---------- Pessoa (Começar e chamados, usados pelo M3) ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispositivoIniciado {
    pub user_code: String,
    pub verification_uri: String,
    pub device_code: String,
    pub interval: u64,
    pub expires_in: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PedidoDeToken {
    pub device_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PessoaComPapel {
    pub id: String,
    pub name: String,
    pub first_name: String,
    pub email: String,
    pub role: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenDaPessoa {
    pub user_token: String,
    pub user: PessoaComPapel,
}

impl fmt::Debug for TokenDaPessoa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenDaPessoa")
            .field("user_token", &"(oculto)")
            .field("user", &self.user)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Area {
    pub name: String,
    pub owner_name: String,
    pub doc_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrimeiraTarefa {
    pub id: String,
    pub title: String,
    pub due_at: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kit {
    pub available: bool,
    /// Caminho na API (`/os/me/kit`), baixado com o token da pessoa.
    #[serde(default)]
    pub download_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Espaco {
    pub slug: String,
    pub name: String,
    pub repo: String,
    pub member: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comecar {
    pub first_name: String,
    pub is_new: bool,
    /// A pessoa já teve outra máquina (troca de notebook).
    pub returning: bool,
    pub area: Option<Area>,
    pub first_task: Option<PrimeiraTarefa>,
    pub kit: Kit,
    pub spaces: Vec<Espaco>,
    pub email_signature_html: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChamadoAberto {
    pub ticket_id: String,
    /// O número que a pessoa vê ("#128").
    pub number: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TipoDeResposta {
    Pergunta,
    Solucao,
    Andamento,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RespostaDoChamado {
    pub id: String,
    #[serde(rename = "type")]
    pub tipo: TipoDeResposta,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chamado {
    pub id: String,
    pub number: u64,
    pub title: String,
    pub status: String,
    pub replies: Vec<RespostaDoChamado>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Retorno {
    pub resolved: bool,
}

// A tela (nvos_t_) não tem tipo aqui de propósito: o pareamento e o token da
// tela vivem na página /sala do Tenancy. O sistema nunca guarda token de tela.

// ---------- Erro no padrão Nest ----------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErroNest {
    pub status_code: Option<u16>,
    pub message: Value,
}

impl ErroNest {
    pub fn mensagem(&self) -> String {
        match &self.message {
            Value::String(texto) => texto.clone(),
            Value::Array(lista) => lista
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("; "),
            outro => outro.to_string(),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn pedido_de_registro_vai_em_camel_case() {
        let pedido = PedidoDeRegistro {
            role: Papel::Sede,
            variant: Variante::Nvidia,
            hostname: "novasce-sede".into(),
            os_version: "2026.10.24.1".into(),
        };
        assert_eq!(
            serde_json::to_value(&pedido).unwrap(),
            json!({"role": "sede", "variant": "nvidia", "hostname": "novasce-sede", "osVersion": "2026.10.24.1"})
        );
    }

    #[test]
    fn sinal_manda_null_quando_nao_sabe() {
        let sinal = Sinal {
            os_version: "2026.10.24.1".into(),
            staged_version: None,
            disk_encrypted: true,
            secure_boot: false,
            agents_idle: None,
        };
        assert_eq!(
            serde_json::to_value(&sinal).unwrap(),
            json!({"osVersion": "2026.10.24.1", "stagedVersion": null, "diskEncrypted": true, "secureBoot": false, "agentsIdle": null})
        );
    }

    #[test]
    fn espera_aprovada_traz_o_token_e_o_debug_esconde() {
        let r: RespostaDaEspera = serde_json::from_value(
            json!({"status": "approved", "machineId": "m1", "machineToken": "nvos_m_segredo"}),
        )
        .unwrap();
        assert_eq!(r.status, EstadoDoRegistro::Approved);
        assert_eq!(r.machine_token.as_deref(), Some("nvos_m_segredo"));
        assert!(!format!("{r:?}").contains("segredo"));
    }

    #[test]
    fn espera_pendente_vem_sem_token() {
        let r: RespostaDaEspera = serde_json::from_value(json!({"status": "pending"})).unwrap();
        assert_eq!(r.status, EstadoDoRegistro::Pending);
        assert_eq!(r.machine_id, None);
    }

    #[test]
    fn espera_so_conhece_pendente_e_aprovado() {
        assert!(serde_json::from_value::<RespostaDaEspera>(json!({"status": "denied"})).is_err());
    }

    #[test]
    fn maquina_sem_dono() {
        let m: Maquina = serde_json::from_value(
            json!({"id": "m1", "name": "Sede", "role": "sede", "owner": null, "patrimonyCode": null}),
        )
        .unwrap();
        assert_eq!(m.role, Papel::Sede);
        assert!(m.owner.is_none());
    }

    #[test]
    fn dono_novo_vem_marcado() {
        let m: Maquina = serde_json::from_value(json!({
            "id": "m2", "name": "Notebook do Luan", "role": "notebook",
            "owner": {"id": "u1", "name": "Luan Silva", "firstName": "Luan", "email": "luan@novasce.com", "isNew": true},
            "patrimonyCode": "NB-007"
        }))
        .unwrap();
        let dono = m.owner.unwrap();
        assert!(dono.is_new);
        assert_eq!(dono.first_name, "Luan");
    }

    #[test]
    fn papel_vem_do_texto() {
        assert_eq!("sede".parse::<Papel>(), Ok(Papel::Sede));
        assert_eq!(" notebook\n".parse::<Papel>(), Ok(Papel::Notebook));
        assert_eq!("autonoma\n".parse::<Papel>(), Ok(Papel::Autonoma));
        assert_eq!(Papel::Notebook.como_texto(), "notebook");
        for papel in [Papel::Sede, Papel::Notebook, Papel::Autonoma] {
            assert_eq!(papel.como_texto().parse::<Papel>(), Ok(papel));
        }
    }

    #[test]
    fn papel_desconhecido_e_recusado_com_a_lista_dos_que_existem() {
        for texto in ["servidor", "", "Autonoma", "sede2"] {
            let erro = texto.parse::<Papel>().unwrap_err();
            assert_eq!(
                erro,
                format!(
                    "Não conheço o papel \"{texto}\". Os papéis são sede, notebook e autonoma."
                )
            );
        }
    }

    #[test]
    fn a_maquina_que_trabalha_sozinha_se_registra_como_sede() {
        assert_eq!(Papel::Autonoma.no_tenancy(), Papel::Sede);
        assert_eq!(Papel::Sede.no_tenancy(), Papel::Sede);
        assert_eq!(Papel::Notebook.no_tenancy(), Papel::Notebook);
    }

    #[test]
    fn so_o_notebook_nao_roda_os_agentes() {
        assert!(Papel::Sede.roda_agentes());
        assert!(Papel::Autonoma.roda_agentes());
        assert!(!Papel::Notebook.roda_agentes());
    }

    #[test]
    fn comecar_do_contrato() {
        let c: Comecar = serde_json::from_value(json!({
            "firstName": "Luan", "isNew": true, "returning": false,
            "area": {"name": "Dev", "ownerName": "Eduardo", "docUrl": "https://t/doc"},
            "firstTask": {"id": "t1", "title": "Ler o Manual", "dueAt": null, "url": "https://t/t1"},
            "kit": {"available": true, "downloadPath": "/os/me/kit"},
            "spaces": [{"slug": "studio", "name": "Studio", "repo": "Novasce/studio", "member": true}],
            "emailSignatureHtml": "<p>Luan</p>"
        }))
        .unwrap();
        assert!(c.is_new);
        assert!(!c.returning);
        assert_eq!(c.spaces[0].slug, "studio");
        assert_eq!(c.kit.download_path.as_deref(), Some("/os/me/kit"));
    }

    #[test]
    fn chamados_com_numero_e_resposta_tipada() {
        let aberto: ChamadoAberto =
            serde_json::from_value(json!({"ticketId": "c1", "number": 128})).unwrap();
        assert_eq!(aberto.number, 128);
        let lista: Vec<Chamado> = serde_json::from_value(json!([{
            "id": "c1", "number": 128, "title": "Impressora", "status": "REVIEW",
            "replies": [{"id": "r1", "type": "SOLUCAO", "body": "Reinstalei", "createdAt": "2026-10-24T12:00:00Z"}]
        }]))
        .unwrap();
        assert_eq!(lista[0].number, 128);
        assert_eq!(lista[0].replies[0].tipo, TipoDeResposta::Solucao);
    }

    #[test]
    fn token_da_pessoa_nao_aparece_no_debug() {
        let t: TokenDaPessoa = serde_json::from_value(json!({
            "userToken": "nvos_u_segredo",
            "user": {"id": "u1", "name": "Luan Silva", "firstName": "Luan", "email": "luan@novasce.com", "role": "DEV"}
        }))
        .unwrap();
        assert!(!format!("{t:?}").contains("segredo"));
    }

    #[test]
    fn erro_do_nest_com_texto_ou_lista() {
        let um: ErroNest =
            serde_json::from_value(json!({"statusCode": 403, "message": "Prazo encerrado"}))
                .unwrap();
        assert_eq!(um.mensagem(), "Prazo encerrado");
        let lista: ErroNest = serde_json::from_value(
            json!({"statusCode": 400, "message": ["userId vazio", "role inválido"]}),
        )
        .unwrap();
        assert_eq!(lista.mensagem(), "userId vazio; role inválido");
    }
}
