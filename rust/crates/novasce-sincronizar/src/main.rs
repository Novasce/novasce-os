#[cfg(target_os = "linux")]
mod servico {
    use novasce_casa::caminhos::Caminhos;
    use novasce_casa::config_casa::ConfigCasa;
    use novasce_casa::json_atomico;
    use novasce_casa::sistema::conta_atual;
    use novasce_internet::Vigia;
    use novasce_sincronizar::brain::{sem_rede, sincronizar_brain, Gitleaks};
    use novasce_sincronizar::documentos::{self, cache_bisync_padrao, ConfigDocs, ErroDocs};
    use novasce_sincronizar::estado::{
        self, com_memoria, cor, dica, do_resumo_brain, problema, quem_nao_respondeu, Cor,
        EstadoSync, Item, Motivo, Situacao,
    };
    use novasce_sincronizar::versoes;
    use std::sync::mpsc;
    use std::time::Duration;

    struct Nuvem {
        estado: EstadoSync,
        avisar: mpsc::Sender<()>,
    }

    impl ksni::Tray for Nuvem {
        fn id(&self) -> String {
            "novasce-2-nuvem".into()
        }
        fn title(&self) -> String {
            "Nuvem".into()
        }
        fn category(&self) -> ksni::Category {
            ksni::Category::ApplicationStatus
        }
        fn icon_name(&self) -> String {
            match cor(&self.estado) {
                Cor::Verde => "novasce-nuvem-ok",
                Cor::Laranja => "novasce-nuvem-problema",
                Cor::Neutra => "novasce-nuvem",
            }
            .into()
        }
        /// Um toque no sinal mostra o que está salvo; com duas versões, já abre na pergunta.
        fn activate(&mut self, _x: i32, _y: i32) {
            abrir_janela(self.estado.duas_versoes > 0);
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: dica(&self.estado, chrono::Utc::now()),
                ..Default::default()
            }
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            let mut itens: Vec<ksni::MenuItem<Self>> = Vec::new();
            if self.estado.duas_versoes > 0 {
                itens.push(
                    StandardItem {
                        label: "Escolher qual fica".into(),
                        activate: Box::new(|_| abrir_janela(true)),
                        ..Default::default()
                    }
                    .into(),
                );
            }
            itens.extend([
                StandardItem {
                    label: "Salvar agora".into(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.avisar.send(());
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Abrir Documentos".into(),
                    activate: Box::new(|_| {
                        let _ = novasce_casa::abrir::rodar_solto(&[
                            "xdg-open",
                            &Caminhos::da_pessoa().documentos().to_string_lossy(),
                        ]);
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Abrir o brain".into(),
                    activate: Box::new(|_| {
                        let _ = novasce_casa::abrir::rodar_solto(&[
                            "flatpak",
                            "run",
                            "md.obsidian.Obsidian",
                        ]);
                    }),
                    ..Default::default()
                }
                .into(),
            ]);
            itens
        }
    }

    fn abrir_janela(na_pergunta: bool) {
        let args: &[&str] = if na_pergunta {
            &["/usr/bin/novasce-nuvem", "duas-versoes"]
        } else {
            &["/usr/bin/novasce-nuvem"]
        };
        let _ = novasce_casa::abrir::rodar_solto(args);
    }

    pub fn rodar() {
        let c = Caminhos::da_pessoa();
        let casa = ConfigCasa::carregar();
        if conta_atual() == casa.sede.conta {
            return;
        }
        // Fica seguro até o programa fechar: é como a janela sabe que há alguém cuidando.
        let _vivo = estado::segurar_vivo(&c);
        let maquina = estado::nome_desta_maquina();
        let (tx, rx) = mpsc::channel::<()>();
        let inicial: EstadoSync = json_atomico::ler(&estado::caminho(&c));
        let servico = ksni::TrayService::new(Nuvem {
            estado: inicial,
            avisar: tx.clone(),
        });
        let alca = servico.handle();
        servico.spawn();

        // A volta da internet é mais um motivo para salvar, sem esperar a vez.
        let tx_volta = tx.clone();
        let internet = Vigia::nova(move || {
            let _ = tx_volta.send(());
        });
        let tx_obs = tx.clone();
        let mut observador =
            notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
                if let Ok(ev) = ev {
                    if ev
                        .paths
                        .iter()
                        .any(|p| !p.components().any(|x| x.as_os_str() == ".git"))
                    {
                        let _ = tx_obs.send(());
                    }
                }
            })
            .ok();
        if let Some(o) = observador.as_mut() {
            use notify::Watcher;
            let _ = o.watch(&c.brain(), notify::RecursiveMode::Recursive);
            let _ = o.watch(&c.documentos(), notify::RecursiveMode::Recursive);
        }

        let docs = ConfigDocs {
            local: c.documentos(),
            remoto: documentos::remoto_de(&casa.google.pasta),
            maquina: maquina.clone(),
            filtros: c.estado_novasce().join("filtros-documentos.txt"),
            cache_bisync: cache_bisync_padrao(&c.casa),
        };
        loop {
            if rx.recv_timeout(Duration::from_secs(180)).is_ok() {
                std::thread::sleep(Duration::from_secs(20));
                while rx.try_recv().is_ok() {}
            }
            let agora = chrono::Utc::now().to_rfc3339();
            let mut e: EstadoSync = json_atomico::ler(&estado::caminho(&c));
            let salvar = if internet.sem_rede() {
                sem_rede
            } else {
                sincronizar_brain
            };
            let resumo = salvar(&c.brain(), &maquina, &Gitleaks, &agora);
            if resumo.respondeu {
                internet.respondeu();
            }
            let brain = quem_nao_respondeu(
                do_resumo_brain(&resumo, &agora),
                internet.tem(),
                "O GitHub",
                "As notas estão",
            );
            e.brain = com_memoria(&e.brain, brain, &agora);
            e.duas_versoes = versoes::em_duvida(&c.brain()).map_or(0, |d| d.len());
            e.visto = Some(chrono::Utc::now().to_rfc3339());
            // O brain já tem resposta: ela não espera os Documentos, que podem demorar.
            let _ = json_atomico::gravar(&estado::caminho(&c), &e);
            if google_conectado() {
                let caminho = estado::caminho(&c);
                let mut parcial = e.clone();
                let mut progresso = |p| {
                    let subindo = Item {
                        estado: Situacao::Subindo,
                        progresso: Some(p),
                        ..Item::default()
                    };
                    let agora = chrono::Utc::now().to_rfc3339();
                    parcial.documentos = com_memoria(&parcial.documentos, subindo, &agora);
                    parcial.visto = Some(agora);
                    let _ = json_atomico::gravar(&caminho, &parcial);
                    let copia = parcial.clone();
                    alca.update(|t: &mut Nuvem| t.estado = copia);
                };
                let r = if internet.sem_rede() {
                    Err(ErroDocs::SemRede)
                } else {
                    documentos::rodar(&docs, &mut progresso)
                };
                if r.is_ok() {
                    internet.respondeu();
                }
                let agora = chrono::Utc::now().to_rfc3339();
                let novo = match r {
                    Ok(()) => Item {
                        estado: Situacao::Salvo,
                        quando: Some(agora.clone()),
                        ..Item::default()
                    },
                    Err(ErroDocs::SemRede) => problema(
                        Motivo::SemRede,
                        "Sem internet. Os Documentos estão neste computador e sobem quando a conexão voltar.",
                    ),
                    Err(ErroDocs::PrecisaResync) => {
                        let _ = std::fs::remove_dir_all(&docs.cache_bisync);
                        Item {
                            estado: Situacao::Subindo,
                            mensagem: Some("Conferindo os Documentos com o Drive de novo.".into()),
                            ..Item::default()
                        }
                    }
                    Err(ErroDocs::SemRemoto) => Item::default(),
                    Err(ErroDocs::Falhou(m)) => problema(
                        Motivo::Outro,
                        format!("Os Documentos não subiram. Nada foi apagado. {m}"),
                    ),
                };
                let novo = quem_nao_respondeu(
                    novo,
                    internet.tem(),
                    "O Google Drive",
                    "Os Documentos estão",
                );
                e.documentos = com_memoria(&e.documentos, novo, &agora);
            } else {
                e.documentos = Item::default();
            }
            e.visto = Some(chrono::Utc::now().to_rfc3339());
            let _ = json_atomico::gravar(&estado::caminho(&c), &e);
            alca.update(|t: &mut Nuvem| t.estado = e.clone());
        }
    }

    fn google_conectado() -> bool {
        std::process::Command::new("rclone")
            .arg("listremotes")
            .output()
            .map(|s| {
                String::from_utf8_lossy(&s.stdout)
                    .lines()
                    .any(|l| l.trim() == "gdrive:")
            })
            .unwrap_or(false)
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    servico::rodar();
}
