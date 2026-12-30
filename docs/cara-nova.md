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
| "Buscar ou pedir" e a tela de busca | `plasma/plasmoids/com.novasce.topo` |
| Linha de aplicativos | `plasma/plasmoids/com.novasce.linha` |
| Barras brancas | `plasma/desktoptheme/novasce-cara-nova` |
| Moldura das janelas | `kwin/decorations/kwin4_decoration_qml_novasce` |
| Cores | `color-schemes/NovasceCaraNova.colors` |
| Letras, com a licença ao lado | `fonts/novasce-cara-nova` |
| Ícones e o desenho da mesa (`mesa.js`) | `novasce/cara-nova` |

- `cara-nova/pecas.txt` é a lista única para a montagem, o pacote e a conferência; a do `novasce-cara` (`SHARE`) tem de ser igual, e o teste confere.
- Os shaders são `cara-nova/fita.vert` e `fita.frag`. `cara-nova/compilar.sh` gera os `.qsb` no estágio `apps`, com o Qt da mesma base: eles não entram no git.
- Letras: Inter Tight e Instrument Serif, as duas em SIL Open Font License 1.1, que permite redistribuir com o texto da licença junto. A letra do manual não tem licença de distribuição e não entra aqui.
- A bandeja e o relógio são os do KDE: os quatro sinais da casa aparecem como na mesa de hoje.
- Na linha e na busca, o Tenancy instalado (`com.novasce.Tenancy`, do Flatpak) passa na frente do Tenancy da web. Sem ele instalado, nada muda; instalado depois, vale na entrada seguinte.

## Como liga e como volta

- `ligar` para o painel, copia os arquivos que vai mexer para `~/.local/state/novasce/cara/antes`, troca só as chaves listadas em `CHAVES` e `GRUPOS`, roda o `mesa.js` e confere que as três peças abriram. Se uma não abriu, volta na hora.
- `desligar` devolve essas chaves e os dois arquivos do painel. O que a pessoa mudou no resto enquanto a cara nova estava ligada continua valendo.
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

## Armadilhas

- Barra de cima com 52 px ou mais quebra a bandeja do KDE em duas linhas (Plasma 6.8).
- O fundo só guarda configuração com `configuration.writeConfig()`; os aplicativos do painel guardam sozinhos.
- Sem o `ColorSchemeHash` certo no `kdeglobals`, o KDE refaz as cores na entrada seguinte, tingidas pelo destaque.
- O KWin 6.8 lê a moldura no grupo `org.kde.kdecoration2` do `kwinrc`.
- O `OnFailure` do systemd dispara a cada queda do painel, não só na última: por isso o `caiu` conta.
- Moldura com erro não deixa janela sem botão: o KWin cai na moldura padrão dele.
- A cara nova não entra na tela Tema global do KDE de propósito: por lá, o KDE troca a mesa sem guardar a de antes.
