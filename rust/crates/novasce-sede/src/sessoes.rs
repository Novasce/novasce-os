//! Sessões do logind na sede: a da conta Sede, e se dá para reiniciar sem fechar o app de alguém.
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct Sessao {
    pub id: String,
    pub usuario: String,
    pub assento: String,
    /// "online", "active" ou "closing" (do logind). Sessão que fechou com processo
    /// sobrando fica em "closing" e ainda aparece na lista.
    pub estado: String,
}

const TELAS_DE_LOGIN: [&str; 4] = ["plasmalogin", "sddm", "gdm", "lightdm"];

/// A sessão da Sede no seat0. A que está fechando não serve para voltar.
pub fn sessao_da_sede<'a>(l: &'a [Sessao], conta_sede: &str) -> Option<&'a Sessao> {
    l.iter()
        .find(|s| s.usuario == conta_sede && s.assento == "seat0" && s.estado != "closing")
}

/// O que o "Voltar à Sede" de uma conta pessoal faz.
#[derive(Debug, Clone, PartialEq)]
pub enum Volta {
    /// Máquina que não é a sede: não há Sede para onde voltar.
    SoNaSede,
    /// Quem pediu já é a conta Sede.
    JaNaSede,
    /// A Sede não está aberta. Ela volta sozinha quando a conta pessoal encerrar a sessão (a guarda).
    SedeFechada,
    /// Tranca esta conta e ativa a sessão da Sede, como a tranca faz depois de 5 minutos.
    Ativar(String),
}

pub fn como_voltar(e_sede: bool, conta_atual: &str, conta_sede: &str, l: &[Sessao]) -> Volta {
    if !e_sede {
        return Volta::SoNaSede;
    }
    if conta_atual == conta_sede {
        return Volta::JaNaSede;
    }
    match sessao_da_sede(l, conta_sede) {
        Some(s) => Volta::Ativar(s.id.clone()),
        None => Volta::SedeFechada,
    }
}

/// O texto do aviso quando a volta não acontece.
pub fn aviso_da_volta(v: &Volta) -> Option<&'static str> {
    match v {
        Volta::Ativar(_) => None,
        Volta::SoNaSede => Some("Só a máquina da sede tem a conta Sede."),
        Volta::JaNaSede => Some("Esta já é a conta Sede."),
        Volta::SedeFechada => Some(
            "A Sede não está aberta. Encerre a sua sessão, e em uns 2 minutos a TV volta para a Sala.",
        ),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PodeReiniciar {
    Sim,
    AgentesEmRodada,
    OutraConta(String),
}

/// `agentes` é a saída de `systemctl is-active novasce-assistente.service` (oneshot: "activating" durante a rodada).
pub fn pode_reiniciar(agentes: &str, l: &[Sessao], conta_sede: &str) -> PodeReiniciar {
    if matches!(agentes.trim(), "active" | "activating" | "reloading") {
        return PodeReiniciar::AgentesEmRodada;
    }
    match l.iter().find(|s| {
        s.usuario != conta_sede
            && !s.usuario.is_empty()
            && !TELAS_DE_LOGIN.contains(&s.usuario.as_str())
    }) {
        Some(s) => PodeReiniciar::OutraConta(s.usuario.clone()),
        None => PodeReiniciar::Sim,
    }
}

/// Para quem pede de dentro da própria conta (os Ajustes e o aviso da barra): ela não conta, nem a
/// sessão que já fechou e ficou na lista por causa de um processo que sobrou.
pub fn pode_reiniciar_de(
    conta: &str,
    agentes: &str,
    l: &[Sessao],
    conta_sede: &str,
) -> PodeReiniciar {
    let outras: Vec<Sessao> = l
        .iter()
        .filter(|s| s.usuario != conta && s.estado != "closing")
        .cloned()
        .collect();
    pode_reiniciar(agentes, &outras, conta_sede)
}

/// O que a TV da sede mostra, para a guarda decidir.
#[derive(Debug, Clone, PartialEq)]
pub enum Tela {
    /// A Sede na frente, uma conta pessoal aberta (mesmo trancada), um terminal no seat0,
    /// ou o boot ainda sem tela de login: a guarda não mexe.
    Ocupada,
    /// Só a tela de login, sem a Sede: reiniciar a tela de login faz a Sede entrar de novo.
    SoLogin,
    /// A tela de login na frente e a Sede aberta por trás, sem conta pessoal (alguém encerrou
    /// a sessão depois de um Trocar usuário): ativar a sessão da Sede (decisão de 27/10).
    SedePorTras(String),
}

/// Sessão fechando não conta; terminal (Ctrl+Alt+F3) no seat0 conta como conta dentro.
pub fn o_que_a_tv_mostra(l: &[Sessao], conta_sede: &str) -> Tela {
    let mut tela_de_login = false;
    let mut sede = None;
    for s in l
        .iter()
        .filter(|s| s.assento == "seat0" && s.estado != "closing")
    {
        if TELAS_DE_LOGIN.contains(&s.usuario.as_str()) {
            tela_de_login = true;
        } else if s.usuario == conta_sede {
            if s.estado == "active" {
                return Tela::Ocupada;
            }
            sede = Some(s.id.clone());
        } else if !s.usuario.is_empty() {
            return Tela::Ocupada;
        }
    }
    match (tela_de_login, sede) {
        (false, _) => Tela::Ocupada,
        (true, Some(id)) => Tela::SedePorTras(id),
        (true, None) => Tela::SoLogin,
    }
}

/// Conta as conferências seguidas com a TV só no login. Na `vezes`-ésima seguida,
/// diz que é hora de reiniciar a tela de login, e a conta recomeça.
pub struct Guarda {
    seguidas: u32,
    vezes: u32,
}

impl Guarda {
    pub fn nova(vezes: u32) -> Self {
        Self { seguidas: 0, vezes }
    }

    pub fn conferir(&mut self, so_login: bool) -> bool {
        if !so_login {
            self.seguidas = 0;
            return false;
        }
        self.seguidas += 1;
        if self.seguidas >= self.vezes {
            self.seguidas = 0;
            return true;
        }
        false
    }
}

pub fn motivo(p: &PodeReiniciar) -> Option<String> {
    match p {
        PodeReiniciar::Sim => None,
        PodeReiniciar::AgentesEmRodada => {
            Some("Os agentes estão numa rodada. O botão volta quando ela terminar.".into())
        }
        PodeReiniciar::OutraConta(u) => Some(format!(
            "A conta de {u} está aberta por trás. Reiniciar fecharia os apps dessa pessoa."
        )),
    }
}

pub fn agentes_agora() -> String {
    Command::new("systemctl")
        .args(["is-active", "novasce-assistente.service"])
        .output()
        .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
        .unwrap_or_default()
}

/// Desde o systemd 256, o gerenciador de serviços de cada conta também é uma sessão, e o de quem tem
/// serviço sempre ligado fica na lista mesmo sem ninguém dentro.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn e_de_gente(classe: &str) -> bool {
    !classe.starts_with("manager")
}

/// O que alguém perderia se a máquina reiniciasse agora, a pedido desta conta. `None`: ninguém.
#[cfg(target_os = "linux")]
pub fn impede_reiniciar(conta: &str, conta_sede: &str) -> Option<String> {
    let Ok(l) = listar() else {
        return Some("Não deu para ver se outra conta está aberta. Tente de novo.".into());
    };
    match pode_reiniciar_de(conta, &agentes_agora(), &l, conta_sede) {
        // Aqui o botão não some, como some na Sala.
        PodeReiniciar::AgentesEmRodada => {
            Some("Os agentes estão numa rodada. Reinicie quando ela terminar.".into())
        }
        p => motivo(&p),
    }
}

/// Como `impede_reiniciar`, com tudo o que houver, e não só a primeira coisa.
#[cfg(target_os = "linux")]
pub fn tudo_o_que_impede(conta: &str, conta_sede: &str) -> Vec<String> {
    match listar() {
        Ok(l) => cada_motivo(conta, &agentes_agora(), &l, conta_sede),
        Err(_) => vec!["Não deu para ver se outra conta está aberta.".into()],
    }
}

/// Uma frase por conta aberta, e uma dos agentes.
pub fn cada_motivo(conta: &str, agentes: &str, l: &[Sessao], conta_sede: &str) -> Vec<String> {
    let mut frases = vec![];
    if pode_reiniciar(agentes, &[], conta_sede) == PodeReiniciar::AgentesEmRodada {
        frases.push("Os agentes estão numa rodada. Espere ela terminar.".into());
    }
    for s in l {
        let pode = pode_reiniciar_de(conta, "", std::slice::from_ref(s), conta_sede);
        if let Some(f) = motivo(&pode).filter(|f| !frases.contains(f)) {
            frases.push(f);
        }
    }
    frases
}

#[cfg(target_os = "linux")]
pub fn listar() -> Result<Vec<Sessao>, String> {
    let con = zbus::blocking::Connection::system().map_err(|e| e.to_string())?;
    let p = zbus::blocking::Proxy::new(
        &con,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .map_err(|e| e.to_string())?;
    let l: Vec<(String, u32, String, String, zbus::zvariant::OwnedObjectPath)> =
        p.call("ListSessions", &()).map_err(|e| e.to_string())?;
    let ler = |caminho: &str, nome| propriedade(&con, caminho, nome).unwrap_or_default();
    Ok(l.into_iter()
        .filter(|(.., caminho)| e_de_gente(&ler(caminho, "Class")))
        .map(|(id, _, usuario, assento, caminho)| Sessao {
            estado: ler(&caminho, "State"),
            id,
            usuario,
            assento,
        })
        .collect())
}

#[cfg(target_os = "linux")]
fn propriedade(con: &zbus::blocking::Connection, caminho: &str, nome: &str) -> Option<String> {
    zbus::blocking::Proxy::new(
        con,
        "org.freedesktop.login1",
        caminho,
        "org.freedesktop.login1.Session",
    )
    .ok()?
    .get_property::<String>(nome)
    .ok()
}

#[cfg(target_os = "linux")]
pub fn ativar(id: &str) -> Result<(), String> {
    let con = zbus::blocking::Connection::system().map_err(|e| e.to_string())?;
    let p = zbus::blocking::Proxy::new(
        &con,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .map_err(|e| e.to_string())?;
    p.call::<_, _, ()>("ActivateSession", &(id,))
        .map_err(|e| e.to_string())
}

/// Tranca a conta desta sessão. Nenhum app fecha; na volta, o KDE pede a senha da pessoa.
#[cfg(target_os = "linux")]
pub fn trancar() {
    let _ = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.freedesktop.ScreenSaver",
            "/ScreenSaver",
            "org.freedesktop.ScreenSaver",
            "Lock",
        ])
        .status();
}

/// Aviso do KDE no canto da tela, pela interface padrão de notificações.
#[cfg(target_os = "linux")]
pub fn avisar(titulo: &str, texto: &str) -> Result<(), String> {
    use std::collections::HashMap;
    let con = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let p = zbus::blocking::Proxy::new(
        &con,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .map_err(|e| e.to_string())?;
    let acoes: Vec<&str> = Vec::new();
    let dicas: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
    p.call::<_, _, u32>(
        "Notify",
        &(
            "Novasce",
            0u32,
            "novasce-ajuda",
            titulo,
            texto,
            acoes,
            dicas,
            8000i32,
        ),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn s(id: &str, u: &str) -> Sessao {
        Sessao {
            id: id.into(),
            usuario: u.into(),
            assento: "seat0".into(),
            estado: "active".into(),
        }
    }

    fn com_estado(id: &str, u: &str, estado: &str) -> Sessao {
        Sessao {
            estado: estado.into(),
            ..s(id, u)
        }
    }

    #[test]
    fn acha_a_sessao_da_sede() {
        let l = vec![s("3", "luan"), s("2", "sede")];
        assert_eq!(sessao_da_sede(&l, "sede").unwrap().id, "2");
        assert!(sessao_da_sede(&[s("3", "luan")], "sede").is_none());
        // A Sede que está fechando não serve: a nova, sim.
        let l = vec![
            com_estado("2", "sede", "closing"),
            com_estado("8", "sede", "online"),
        ];
        assert_eq!(sessao_da_sede(&l, "sede").unwrap().id, "8");
        assert!(sessao_da_sede(&[com_estado("2", "sede", "closing")], "sede").is_none());
    }

    #[test]
    fn voltar_a_sede_so_da_conta_pessoal_na_maquina_da_sede() {
        let l = vec![com_estado("2", "sede", "online"), s("3", "luan")];
        assert_eq!(
            como_voltar(true, "luan", "sede", &l),
            Volta::Ativar("2".into())
        );
        assert_eq!(como_voltar(false, "luan", "sede", &l), Volta::SoNaSede);
        assert_eq!(como_voltar(true, "sede", "sede", &l), Volta::JaNaSede);
        assert_eq!(
            como_voltar(true, "luan", "sede", &[s("3", "luan")]),
            Volta::SedeFechada
        );
        assert_eq!(aviso_da_volta(&Volta::Ativar("2".into())), None);
        for v in [Volta::SoNaSede, Volta::JaNaSede, Volta::SedeFechada] {
            let aviso = aviso_da_volta(&v).unwrap();
            assert!(!aviso.contains('\u{2014}'), "{aviso}");
        }
    }

    #[test]
    fn reiniciar_pela_propria_conta_nao_conta_ela_nem_quem_ja_saiu() {
        let pode = |agentes: &str, l: &[Sessao]| pode_reiniciar_de("ana", agentes, l, "sede");
        let ana = s("3", "ana");
        // A Sede fica sempre aberta por trás, e entra de novo sozinha.
        assert_eq!(
            pode("inactive\n", &[ana.clone(), s("2", "sede")]),
            PodeReiniciar::Sim
        );
        assert_eq!(
            pode("activating\n", std::slice::from_ref(&ana)),
            PodeReiniciar::AgentesEmRodada
        );
        assert_eq!(
            pode("inactive\n", &[ana.clone(), s("5", "luan")]),
            PodeReiniciar::OutraConta("luan".into())
        );
        // Sessão encerrada com processo sobrando não some da lista: não pode segurar para sempre.
        assert_eq!(
            pode("inactive\n", &[ana, com_estado("5", "luan", "closing")]),
            PodeReiniciar::Sim
        );
    }

    #[test]
    fn cada_coisa_aberta_ganha_a_sua_frase() {
        let l = [
            s("3", "ana"),
            s("5", "luan"),
            s("6", "luan"),
            s("2", "sede"),
            com_estado("7", "bia", "closing"),
        ];
        assert!(cada_motivo("ana", "inactive\n", &l[..1], "sede").is_empty());
        let f = cada_motivo("ana", "activating\n", &l, "sede");
        assert_eq!(f.len(), 2, "{f:?}");
        assert!(f[0].contains("agentes") && f[1].contains("luan"));
    }

    #[test]
    fn servico_sempre_ligado_de_uma_conta_nao_e_conta_aberta() {
        for (classe, conta) in [
            ("user", true),
            ("user-early", true),
            ("greeter", true),
            ("", true),
            ("manager", false),
            ("manager-early", false),
        ] {
            assert_eq!(e_de_gente(classe), conta, "{classe}");
        }
    }

    #[test]
    fn reiniciar_so_quando_ninguem_perde_nada() {
        assert_eq!(
            pode_reiniciar(
                "inactive\n",
                &[s("2", "sede"), s("9", "plasmalogin")],
                "sede"
            ),
            PodeReiniciar::Sim
        );
        assert_eq!(
            pode_reiniciar("activating\n", &[s("2", "sede")], "sede"),
            PodeReiniciar::AgentesEmRodada
        );
        assert_eq!(
            pode_reiniciar("inactive", &[s("2", "sede"), s("3", "luan")], "sede"),
            PodeReiniciar::OutraConta("luan".into())
        );
    }

    #[test]
    fn a_guarda_le_o_que_a_tv_mostra() {
        let login = s("9", "plasmalogin");
        let fechando = com_estado("2", "sede", "closing");
        let por_ssh = Sessao {
            assento: String::new(),
            ..s("7", "eduardo")
        };
        // Só o login, ninguém dentro: reiniciar a tela de login.
        assert_eq!(
            o_que_a_tv_mostra(std::slice::from_ref(&login), "sede"),
            Tela::SoLogin
        );
        assert_eq!(
            o_que_a_tv_mostra(&[fechando, login.clone()], "sede"),
            Tela::SoLogin
        );
        assert_eq!(
            o_que_a_tv_mostra(&[por_ssh, login.clone()], "sede"),
            Tela::SoLogin
        );
        // A Sede na frente: a guarda não mexe.
        assert_eq!(
            o_que_a_tv_mostra(&[s("2", "sede"), login.clone()], "sede"),
            Tela::Ocupada
        );
        assert_eq!(o_que_a_tv_mostra(&[s("2", "sede")], "sede"), Tela::Ocupada);
        // Conta pessoal aberta, mesmo trancada por trás da Sede: não mexe.
        assert_eq!(
            o_que_a_tv_mostra(&[s("3", "luan"), login.clone()], "sede"),
            Tela::Ocupada
        );
        assert_eq!(
            o_que_a_tv_mostra(
                &[
                    com_estado("2", "sede", "online"),
                    com_estado("3", "luan", "online"),
                    login.clone()
                ],
                "sede"
            ),
            Tela::Ocupada
        );
        // A conta pessoal encerrou a sessão e a Sede ficou por trás: ativar a Sede.
        assert_eq!(
            o_que_a_tv_mostra(
                &[
                    com_estado("2", "sede", "online"),
                    com_estado("3", "luan", "closing"),
                    login
                ],
                "sede"
            ),
            Tela::SedePorTras("2".into())
        );
        // Sem tela de login (o boot ainda não terminou), também não.
        assert_eq!(o_que_a_tv_mostra(&[], "sede"), Tela::Ocupada);
    }

    #[test]
    fn a_guarda_espera_as_conferencias_seguidas() {
        let mut g = Guarda::nova(4);
        assert!(!g.conferir(true));
        assert!(!g.conferir(true));
        assert!(!g.conferir(false));
        for _ in 0..3 {
            assert!(!g.conferir(true));
        }
        assert!(g.conferir(true));
        // Depois de mandar reiniciar, a conta recomeça.
        assert!(!g.conferir(true));
    }

    #[test]
    fn o_motivo_vira_texto() {
        assert_eq!(motivo(&PodeReiniciar::Sim), None);
        assert_eq!(
            motivo(&PodeReiniciar::AgentesEmRodada).unwrap(),
            "Os agentes estão numa rodada. O botão volta quando ela terminar."
        );
        assert_eq!(
            motivo(&PodeReiniciar::OutraConta("luan".into())).unwrap(),
            "A conta de luan está aberta por trás. Reiniciar fecharia os apps dessa pessoa."
        );
    }
}
