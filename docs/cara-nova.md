# Cara nova da mesa

Vem na imagem, desligada: a mesa padrão não muda para ninguém. Cada pessoa liga e desliga na própria conta, sem administrador.

| Quero | Comando |
|---|---|
| Ligar | `novasce-cara ligar` |
| Voltar à mesa de antes | `novasce-cara desligar` |
| Saber se está ligada | `novasce-cara estado` |
| Medir o gasto (uns 50 segundos) | `novasce-cara medir` |
| Tirar a cópia instalada só numa conta | `novasce-cara remover` |

Sem mesa na tela, entre por um terminal (Ctrl + Alt + F3), rode `novasce-cara desligar` e entre de novo.

## As peças

| Peça | Onde (`system_files/usr/share/`) |
|---|---|
| Fundo com a saudação e a frequência | `plasma/wallpapers/com.novasce.frequencia` |
| Fundo da tela de entrar | `plasma/wallpapers/com.novasce.entrada` |
| Tela de trancar | `plasma/shells/com.novasce.tranca` |
| "Buscar" e a tela de busca | `plasma/plasmoids/com.novasce.topo` |
| "Sem internet" no alto e a linha debaixo da saudação (`docs/sem-internet.md`) | `SemInternet.qml` do topo e do fundo, com o `Internet.qml` do fundo |
| Linha de aplicativos e "Tudo" | `plasma/plasmoids/com.novasce.linha` |
| Relógio e a gaveta dos avisos | `plasma/plasmoids/com.novasce.avisos` |
| Barras brancas | `plasma/desktoptheme/novasce-cara-nova` |
| Moldura das janelas | `kwin/decorations/kwin4_decoration_qml_novasce` |
| "Ao lado": duas janelas meio a meio | `kwin/scripts/com.novasce.aolado`; a palavra na moldura é o `AoLado.qml` |
| Cores | `color-schemes/NovasceCaraNova.colors` |
| Letras, com a licença ao lado | `fonts/novasce-cara-nova` |
| Ícones da linha e o desenho da mesa (`mesa.js`) | `novasce/cara-nova` |
| Ícones de pastas, arquivos, sinais e aplicativos | `icons/novasce-cara-nova` |
| A Sala, só na conta da TV (`docs/sala-na-tv.md`) | a página do Tenancy, e a de reserva em `novasce/sala-reserva` |

- `cara-nova/pecas.txt` é a lista única para a montagem, o pacote e a conferência; a do `novasce-cara` (`SHARE`) tem de ser igual, e o teste confere.
- Os shaders são `cara-nova/fita.vert` e `fita.frag`. `cara-nova/compilar.sh` gera os `.qsb` no estágio `apps`, com o Qt da mesma base: eles não entram no git.
- Letras: Inter Tight e Instrument Serif, as duas em SIL Open Font License 1.1, que permite redistribuir com o texto da licença junto. A letra do manual não tem licença de distribuição e não entra aqui.
- A bandeja é a do KDE: os quatro sinais da casa aparecem como na mesa de hoje. O sino dela fica atrás da seta: é ele que mostra o aviso na tela, então não pode sair da bandeja.
- Na linha e na busca, "Ajustes" abre os Ajustes da casa (`docs/ajustes.md`); o painel completo do KDE está a um toque dentro deles, e na busca se acha por Configurações do Sistema. Sem os Ajustes da casa na imagem, abre o do KDE.
- Na linha e na busca, o Tenancy instalado (`com.novasce.Tenancy`, do Flatpak) passa na frente do Tenancy da web. Com ele, IA e Notas são portas do mesmo programa. Sem ele instalado, nada muda; instalado depois, vale na entrada seguinte (`docs/tenancy-instalado.md`).

## Os ícones da casa

Um tema de ícones na família dos sete da linha: grade de 24, traço de 1,35, pontas redondas, sem fundo. Cada ícone tem dois desenhos, o de 24 (serve de 22 para cima) e um à parte para 16. De 40 pixels para cima o de 24 sai com o traço de 1, para não pesar. As pastas têm um fundo verde bem claro de 23 para cima, para achar uma pasta de relance: é o verde da marca quase transparente, e nenhum outro ícone tem. Não trocar pela cor de destaque do esquema: no item selecionado ela vira a cor do traço e a pasta some num bloco cheio. A cor segue o esquema do KDE, e o que muda de um sinal para outro é a forma, nunca a cor.

| Quero | Onde |
|---|---|
| Mudar ou criar um desenho | `cara-nova/icones/desenhar.py`, e rodar `python3 -I cara-nova/icones/desenhar.py`: ele grava os SVG, que vão no git |
| Dar outro nome a um desenho, ou um tipo de arquivo novo | `APELIDOS` e `REGRAS` em `cara-nova/icones/nomes.py` |
| Ver todos juntos, a 16, 22, 32 e 64 | `python3 cara-nova/icones/folha.py folha.png` (precisa do PySide6) |
| Conferir numa máquina | `python3 -I cara-nova/icones/nomes.py --conferir /usr/share/icons/novasce-cara-nova` |

- **Os outros nomes não estão no git.** São uns 1.200 atalhos que o `nomes.py` cria na montagem e no `instalar.sh`, com o Breeze e os tipos de arquivo daquela máquina.
- **O KDE corta o nome antes de olhar o tema herdado.** Sem o atalho em `kde/`, `preferences-system-network` mostraria o nosso `preferences-system`. O `nomes.py` acha esses casos e devolve cada um ao Breeze; a montagem para se sobrar algum. Nome que o Breeze só tem em 96 ou 128 usa o tamanho mais próximo, e atalho quebrado no Breeze é pulado e dito no registro da montagem.
- **Marca dos outros não se redesenha.** WhatsApp, Claude, Chrome e os aplicativos do KDE com marca própria (Kate, Discover) mantêm o ícone deles. Arquivos e Ajustes têm o da casa, como já era na linha.
- **O logo continua o vetor oficial:** `novasce-logo` e `novasce-atualizacao` não estão no tema.
- **Brain e Espaços** têm desenho (`folder-novasce-brain` e `folder-novasce-espacos`), mas nada os põe nas pastas da pessoa ainda.
- Programa GTK já aberto pega os ícones na entrada seguinte. A tela de entrar não muda.

## A busca

Uma tela só. O que é da máquina aparece primeiro e funciona sem rede; as tarefas chegam depois, sempre embaixo.

| Acha | De onde vem |
|---|---|
| Aplicativo, ajuste do sistema, conta de cabeça | o motor de busca do KDE (KRunner) |
| Nota e ajuda da casa | o buscador da `novasce-barra`, pelo mesmo motor |
| Arquivo e pasta | `contents/code/arquivos.py`: lê só nomes e datas quando a busca abre, e a lista some quando ela fecha |
| Tarefa do Tenancy | `contents/code/tarefas.py`: `GET /tasks?search=`, com a conta do aplicativo do Tenancy |

- **Arquivo não vem do indexador do KDE:** o Aurora manda o Baloo pular a pasta da pessoa (`exclude folders=$HOME` no `baloofilerc` do `kde-settings`), então ele não acha arquivo nenhum dela.
- Vale o começo de cada palavra do nome, sem acento, em qualquer ordem. "hoje" e "ontem" também valem: "relat ontem".
- Ficam de fora: o que é escondido, `node_modules` e parecidos, e pasta de rede, que trava sem internet. A lista para nos 60 mil mais novos e em 3 segundos de leitura.
- **Tarefa:** o login do Novasce OS (`tenancy-pessoa`) não tem rota que liste tarefas. A busca usa a chave que o aplicativo do Tenancy guardou no cofre da pessoa (`tenancy-sessao`): só lê, manda só ao endereço da configuração, não segue desvio e não a escreve em lugar nenhum. Sem conta, com o cofre trancado, com a entrada vencida ou sem resposta, a tela diz isso numa linha.
- **Perguntar à IA** vem desligado, e cada pessoa liga nos Ajustes. Ligado, o que a busca não acha vira pergunta, e a resposta aparece no lugar da lista (`docs/pedir-pela-busca.md`). Desligado, nada na tela fala nisso, e o teste guarda.

## A linha e "Tudo"

O lugar de cada aplicativo sai da lista do `main.qml`, nunca do que está aberto: abrir e fechar não move ninguém. O último lugar é "Tudo", com o número de janelas abertas de aplicativos que não moram na linha; o toque abre a lista, para trazer à frente ou fechar. Embaixo dela, sempre no mesmo lugar, ficam a Loja e as Senhas (`docs/loja-e-senhas.md`), que se abrem e não se fecham por ali. Pelo teclado: setas para cima e para baixo escolhem, Enter traz à frente, e seta para a direita e Enter (ou Delete) fecha.

## Os avisos

O relógio mostra quantos avisos esperam a pessoa, e o toque abre a gaveta. Não há servidor de avisos nosso: a lista é a do Plasma, pelo módulo `org.kde.notificationmanager`, no mesmo processo, sem ler arquivo nem usar rede.

| Pedaço | Onde (`com.novasce.avisos/contents/`) |
|---|---|
| A regra: quem espera, o texto limpo, as 8h | `code/regra.js`, testado em `tests/avisos.test.py` |
| O que funciona, sem tela | `ui/Avisos.qml` |
| Cor, letra e medida | `ui/Pele.qml`, e só ele |
| O desenho | `ui/Relogio.qml`, `ui/Gaveta.qml`, `ui/Aviso.qml` |

- **"Espera você":** tem ação (ou tinha quando chegou), é urgente, ou é da casa e ficou sem prazo. Fica até a pessoa responder ou tocar em "Tirar". O resto é "Só para saber", e sai quando a gaveta fecha depois de a pessoa ver; no histórico do KDE ele continua.
- **Programa da casa que pede resposta** manda `appname("Novasce OS")` com `Timeout::Never`, como a `novasce-barra` já faz.
- **Reiniciar ou sair da conta apaga a lista:** o Plasma guarda os avisos só na memória. O silêncio fica, porque é configuração.
- **Silêncio até amanhã** é o não perturbe do Plasma, até as 8h. Entre meia-noite e 5h, são as 8h do mesmo dia. Aviso crítico passa, a menos que a pessoa tenha desligado isso nas Configurações do KDE. O KDE cala o som dos avisos junto, e só o religa se vir o silêncio acabar: quando ele vence com a máquina desligada, quem religa é a gaveta, ao abrir, ou o `novasce-cara desligar`. O som que a pessoa calou por conta própria continua calado.
- Fora da lista: o que as Configurações do KDE tiram do histórico (de fábrica, a área de transferência e o VLC) e o andamento de cópias, que segue na bandeja.
- Teclado, na gaveta: setas escolhem, Enter faz, Delete tira, Esc fecha.

## Duas janelas lado a lado

"Ao lado" divide a tela entre a janela tocada e a última usada antes dela; outro toque, em qualquer uma das duas, devolve cada uma ao lugar de antes, inclusive tela cheia. Também está no menu da janela (Alt + F3, em "Extensões"), que serve às que desenham a própria moldura, e em Atalhos, sem tecla de fábrica.

| Caso | O que acontece |
|---|---|
| Uma janela só na tela | Nada se move, e a tela diz "Abra outra janela nesta tela para pôr as duas lado a lado" |
| Uma não encolhe até a metade | O corte anda até caber |
| As duas não cabem, ou uma tem tamanho fixo | Nada se move, e a tela diz que não cabem |
| Programa que não avisa o menor tamanho | As duas voltam ao lugar, com o mesmo recado |
| Dois monitores | Cada um com o seu par; nenhuma janela muda de monitor |
| O monitor sai com a tela dividida | A janela volta ao tamanho de antes, no monitor que ficou |
| Fechar uma das duas | A outra volta ao lugar de antes, se ainda estiver na metade dela; se a pessoa já a pôs em tela cheia ou arrumou à mão, fica como está |
| Uma terceira janela pede "Ao lado" | A divisão de antes acaba, e a que sobrou volta |

`node --test tests/ao-lado.test.js` roda o programa do KWin com um KWin de mentira.

## A abertura: da máquina ligando até a mesa

São três telas, e cada uma tem um dono. A linha conta o que já abriu, nunca o tempo que falta, e é a mesma do começo ao fim: enche na tela de ligar e, na de entrar, se estica e abre na frequência.

| Tela | De quem | Onde | Estado |
|---|---|---|---|
| Ligar (Plymouth): cata-vento verde no branco, a linha e a senha do disco | da máquina inteira | `plymouth/themes/novasce-cara-nova`, peças em `marca/plymouth-cara-nova` | na imagem e desligada |
| Entrar: a frequência, a hora e o campo do KDE | da máquina inteira | `plasma/wallpapers/com.novasce.entrada` | desligada; `sudo novasce-cara entrada ligar` |
| Carregar a mesa (KSplash) | de cada pessoa | `plasma/look-and-feel/com.novasce.caranova` | liga e desliga com o `novasce-cara` |

Como a tela de ligar funciona:

- **A linha:** o systemd avisa o Plymouth a cada serviço que abre. O `novasce-cara-nova.script` tem 13 marcos, na ordem medida numa máquina virtual, e a linha anda quando um chega. Marco que não existe naquela máquina não segura a linha: o seguinte passa por ele.
- **"Terminando a versão nova":** o `novasce-ligar-versao.service` compara a versão da imagem com a da última vez. Só fala quando ela subiu: nem na primeira vez, nem ao voltar de versão. Sem o tema da cara nova, sai sem fazer nada.
- **A senha do disco:** o título, o campo com um ponto por letra e uma linha de aviso (senha errada, Enter sem senha, Caps Lock). O idioma do teclado não aparece ali.
- **O fim:** o `ligar-pronta` roda antes do `plymouth quit` de fábrica, enche a linha e deixa a última imagem até a tela de entrar abrir. O `plymouth quit` continua lá: se o nosso falhar, é ele que tira a tela da frente.
- **Com o tema quebrado** a tela fica preta, mas a senha do disco digitada às cegas vale e a máquina liga (provado).
- As palavras são imagens feitas de `marca/plymouth-cara-nova/*.svg`: o initramfs não leva letra. Palavra nova é um SVG, o nome dele no `20-plymouth.sh` e no `tests/imagem.sh`.

A tela de ligar não muda para ninguém sem a palavra de quem administra o repositório. Quando vier:

- **Em todas as máquinas, na próxima imagem:** `Theme=novasce-cara-nova` em `system_files/etc/plymouth/plymouthd.conf`; no `build_files/90-initramfs.sh` e no `tests/imagem.sh`, conferir o `novasce-cara-nova.script` no lugar do `novasce.script`; e tirar do `tests/imagem.sh` a linha "ligar da cara nova vem desligado".
- **Numa máquina só, para ver antes (não provado nesta forma):** `sudo plymouth-set-default-theme novasce-cara-nova && sudo rpm-ostree initramfs --enable` e reiniciar. Volta com `sudo plymouth-set-default-theme novasce && sudo rpm-ostree initramfs --disable`.

## Como liga e como volta

- `ligar` para o painel, copia os arquivos que vai mexer para `~/.local/state/novasce/cara/antes`, troca só as chaves listadas em `CHAVES` e `GRUPOS`, roda o `mesa.js` e confere que as três peças abriram. Se uma não abriu, volta na hora.
- `desligar` devolve essas chaves e os dois arquivos do painel. O que a pessoa mudou no resto enquanto a cara nova estava ligada continua valendo.
- `desligar` também separa as janelas divididas e desfaz o não perturbe, mas só o que a gaveta ligou: o que a pessoa pôs pelo KDE fica.
- Quem já tinha a cara nova ligada recebe a mesa da imagem nova na entrada seguinte: a vigia compara o `mesa.js` e as chaves com os de quando ligou, refaz a mesa e grava de novo as guardas e o gancho da tranca. A mesa de antes, guardada, não muda.
- Cada peça grava a hora em que abriu (`vivo`). A cada entrada, `novasce-cara vigiar` confere; se em um minuto falta alguma, a mesa de antes volta e a pessoa recebe um aviso. Duas quedas do painel em 10 minutos fazem o mesmo.
- Peça nova que a mesa não dispensa entra em `VIVAS` e grava o `vivo` no `Component.onCompleted`.

## Instalar numa conta só, sem imagem nova

`cara-nova/empacotar.sh PASTA` gera `novasce-cara-nova.tar.gz`, onde houver o `qsb` (um contêiner do Fedora serve). Na máquina:

```
tar xzf novasce-cara-nova.tar.gz && bash novasce-cara-nova/instalar.sh
```

Fica tudo em `~/.local`. Quando a imagem trouxer a cara nova, tire a cópia com `~/.local/bin/novasce-cara remover`: ela passa na frente da do sistema.

## O gasto medido

Mesa à parte na RTX 2060 (KWin 6.8.4 virtual, OpenGL ES da NVIDIA, 60 Hz), 30/12/2026. Processador em % de um núcleo; placa em % do nvidia-smi, só da mesa medida.

| Cena | 1920x1080 | 3840x2160 |
|---|---|---|
| Mesa parada | 0,2% e placa 0% | 0,3% e placa 0% |
| Frequência viva (painel + KWin) | 6% e placa 12% | 6% e placa 20% |
| Janela em tela cheia | 0,2% e placa 0% | não medido |

A frequência só fica viva uns 6 segundos depois que a pessoa chega; o resto do tempo é a linha de mesa parada.

## A tela de entrar

O Plasma Login Manager só aceita fundo, cores e ícones, e a cara nova fica dentro disso. O fundo é o `com.novasce.entrada`: a linha da tela de ligar vira a frequência, com a hora e a data sem sombra (o relógio do KDE sai pelo `ShowClock=false`). O cartão do "Esqueceu a senha?" sai sozinho, sem papel, com contorno fino, e se põe por cima, em pé e estreito, no canto direito: a fileira de botões do KDE vai até uns 316 pontos do meio da tela, e o "Other..." caía em cima do código; as cores e a letra entram no `kdeglobals` da conta do greeter. A caixa de senha, a senha errada, o Caps Lock e o teclado são do Plasma.

Quando a pessoa começa a entrar, o KDE desfoca o fundo e muda as cores dele. O desenho fica por cima desse filtro e clareia para 30%.

O fundo é outro programa, e erro nele não impede de entrar (provado numa máquina virtual, até entrar na conta): com o `Entrada.qml` quebrado fica o branco com a caixa da senha, sem a hora; com o `main.qml` quebrado, preto com a caixa da senha.

Ela é da máquina inteira, então vem desligada. Liga com `sudo novasce-cara entrada ligar`, só com a palavra de quem decide pela máquina, e volta com `sudo novasce-cara entrada desligar`, que devolve os dois arquivos byte a byte (`tests/cara.test.py`). O `ligar` grava a chave `/etc/novasce/entrada-cara-nova`, e o `novasce-login-qr` passa a desenhar também o `cartao.png`.

**Se a tela de entrar falhar** (preta, sem a caixa de senha ou voltando sozinha): Ctrl + Alt + F3, entre com a conta de administrador e rode:

```
sudo novasce-cara entrada desligar
sudo systemctl reboot -i
```

**Antes de voltar a uma versão que não tem a cara nova** (`bootc rollback` ou outra imagem), desligue as duas: `sudo novasce-cara entrada desligar` e, em cada conta que ligou, `novasce-cara desligar`. O que o `ligar` grava mora no `/etc` e nas contas, e a versão antiga não tem as peças nem o comando para desfazer. Voltar pelos Ajustes faz isso sozinho (`docs/voltar-versao.md`).

- Quem ligou a tela de entrar numa imagem anterior a esta não faz nada: o `novasce-login-qr.service` passa o `/etc/plasmalogin.conf` para o fundo novo quando a máquina liga. Na primeira vez a tela ainda pode abrir sem o cartão "Esqueceu a senha?"; na seguinte ele está lá. Para não esperar: `sudo systemctl start novasce-login-qr.service` e sair da conta.
- O comando recusa, sem mudar nada, se houver atalho simbólico na pasta da conta da tela de entrar.
- Provado em 31/12/2026 numa máquina virtual com a imagem publicada e estas peças: ligar, entrar, tela em pé e dois monitores.
- Não provado numa máquina de verdade: a placa de vídeo, o cartão com celular e a sincronia de cores da tela de login nas Configurações do KDE, que pode reescrever o `kdeglobals` do greeter.

## A tela de trancar

Liga e desliga com o `novasce-cara`, junto com a mesa. **Depois do `ligar`, ela muda na próxima vez que a pessoa entrar; depois do `desligar`, volta na hora.** Quem já usava a cara nova antes desta versão não faz nada: na primeira entrada a vigia põe a tranca, e ela aparece da entrada seguinte em diante.

Quem tranca, confere a senha e abre é o KDE (`kscreenlocker`). Só a aparência é nossa, e nada nos nossos arquivos abre a máquina: o KDE só aceita sair depois que a senha passou.

| Arquivo (`com.novasce.tranca/contents/lockscreen`) | O que faz |
|---|---|
| `LockScreen.qml` | a porta: só importa o `QtQuick` e escolhe a tela |
| `Desenho.qml`, `Comum.qml` | a tela da casa; o que é igual em todos os monitores |
| `Reserva.qml` | só um campo, para quando nem a da casa nem a do KDE abrem |

- **A tela do KDE entra sozinha** se o desenho não abre, se em 3 segundos não tem campo à vista, se a placa de vídeo caiu ou se a pessoa usa outro jeito de entrar além da senha e da digital. **F8** troca para ela a pedido.
- **Como liga:** `PLASMA_DEFAULT_SHELL` num complemento do `plasma-kwin_wayland.service` da pessoa e a chave `novasce` no `kscreenlockerrc`. Não se usa o `ShellPackage` do `plasmashellrc`, porque o painel lê o mesmo e trocaria a mesa.
- **O fundo escolhido no KDE para o bloqueio fica como está:** ele só aparece quando a tela do KDE entra.
- **Não aparecem na tela da casa:** a bateria e o controle da música que a do KDE mostra.
- **Se o `LockScreen.qml` se corromper**, o KDE abre a tela azul de emergência dele, que no 6.8.4 não aceita nem a senha certa (é assim também sem a cara nova). Saída: Ctrl + Alt + F3, entrar com a mesma conta, `loginctl` para ver o número da sessão com `seat0` e `tty2`, `loginctl unlock-session NÚMERO` e Ctrl + Alt + F2.
- **Não provado:** o leitor de digital, o cartão e uma placa de vídeo de verdade.

Provado em 31/12/2026 numa máquina virtual, quebrando de propósito: em todos os casos a senha errada manteve trancada, e a certa abriu em todos menos na tela azul do KDE.

Gasto parado, com a tela acesa, na mesma máquina virtual (sem placa de vídeo, processador da tranca e do KWin a cada 5 segundos):

| Tela | Primeiros 5 s | Depois de 10 s |
|---|---|---|
| Da casa | 8,8 s | zero; 0,09 s na virada do minuto |
| Do KDE | 2,0 s | de 0,7 a 0,8 s, sem parar |

A frequência acorda quando a tela abre, e sem placa isso pesa no começo; depois ela só anda um passo por minuto.

## Armadilhas

- A tela de entrar recusa o terceiro início em 30 segundos (`StartLimitBurst=2`): ensaio que reinicia o `plasmalogin` duas vezes seguidas vê uma tela preta que não é defeito.
- Na tranca, a senha não se responde dentro do aviso da pergunta (`onPromptForSecretChanged`): sai cedo demais e o KDE a perde. Vai na volta seguinte do laço, com `Qt.callLater`.
- Na tranca, o foco vai no `Loader`, não na tela que ele abriu: no item, o campo do KDE fica sem teclado.
- O KWin leva um instante para mudar o tamanho de uma janela: ler `frameGeometry` logo depois de mandar devolve o tamanho velho.
- O filtro de histórico do Plasma traz de fábrica o `@other`, que é todo programa sem nome conhecido, inclusive os da casa. A gaveta o tira da lista.
- O Plasma tira os botões do aviso quando o programa que o mandou fecha: a ação se anota na chegada.
- Na busca, um `id` com o nome de um campo de outro objeto toma o lugar dele sem erro: `id: pergunta` fez o relógio das tarefas parar de anotar o que perguntou.
- Na busca, o motor do KDE dá ao aplicativo o código `exec://`, igual ao do comando de terminal, e não o nome do motor (`krunner_services`). O que separa um do outro é o arquivo `.desktop` que só o aplicativo traz.
- O JavaScript do QML não tem tudo o que o do navegador tem: `flatMap` não existe no Qt 6 desta base, e o erro só aparece no registro do `plasmashell`, com a busca vazia.
- Barra de cima com 52 px ou mais quebra a bandeja do KDE em duas linhas (Plasma 6.8).
- O fundo só guarda configuração com `configuration.writeConfig()`; os aplicativos do painel guardam sozinhos.
- Sem o `ColorSchemeHash` certo no `kdeglobals`, o KDE refaz as cores na entrada seguinte, tingidas pelo destaque.
- O KWin 6.8 lê a moldura no grupo `org.kde.kdecoration2` do `kwinrc`.
- O `OnFailure` do systemd dispara a cada queda do painel, não só na última: por isso o `caiu` conta.
- Moldura com erro não deixa janela sem botão: o KWin cai na moldura padrão dele.
- A cara nova não entra na tela Tema global do KDE de propósito: por lá, o KDE troca a mesa sem guardar a de antes.
- A abertura da mesa (`com.novasce.caranova`) é um pacote de look-and-feel só com a abertura, porque o KSplash só acha tema assim. Ele aparece na tela de abertura do KDE; escolher por lá troca só a abertura, e ela fica até a pessoa escolher outra.
- O fundo da tela de entrar vai no `/etc/plasmalogin.conf`: o que fica em `/etc/plasmalogin.conf.d` perde para o `/usr/lib/plasmalogin/defaults.conf` do pacote (medido em 30/12/2026, Plasma 6.8.4).
