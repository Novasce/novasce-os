# A Sala na TV

A Sala é uma página do Tenancy web (`/sala`). Esta máquina só abre o Chrome nela, em tela cheia, na conta da TV. Nenhum dado da Sala passa pelo sistema, e o token da tela mora no perfil do Chrome.

| Peça | Onde |
|---|---|
| Quem abre, e o que fazer sem rede | `/usr/libexec/novasce/sala`, pelo `autostart/novasce-sala.desktop` |
| A página de reserva | `novasce/sala-reserva/index.html` |
| O endereço | `sala_url`, no `config.toml` |
| A volta depois de dez minutos sem uso | `novasce-sede`: acha a janela pelo nome (`titulo_sala`, no `apps.toml`) |

## A cara nova

Vem desligada, como a mesa. Há dois jeitos de ligar, e vale na próxima vez que a Sala abrir:

- **Junto com a mesa:** `novasce-cara ligar` na conta da TV.
- **Só a Sala:** em `/etc/novasce/config.toml`, `sala_url = "https://tenancy.novasce.com/sala?tela=nova"`. Com `?tela=hoje`, a Sala fica na de hoje mesmo com a mesa nova.

O que a página mostra, e o que ela nunca mostra, é regra do Tenancy.

## Sem rede

| O que houve | O que aparece |
|---|---|
| A rede caiu com a Sala aberta | A Sala, com o último dado e a hora dele |
| A máquina ligou sem rede, na cara nova | A mesma coisa: a página se guardou no perfil do Chrome |
| A máquina ligou sem rede, na cara de hoje, ou antes de a Sala abrir uma vez | A página de reserva, que diz desde quando falta internet |

- **Como o script sabe que pode abrir sem rede:** procura o nome `sala-guardada-` no índice de caches do perfil, no endereço que esta TV usa. A página só cria esse nome depois de ter tudo guardado. Sem ele, o Chrome mostraria o erro dele, e por isso a reserva continua existindo.
- Quem percebe a volta, com a Sala guardada aberta, é a própria página. Com a reserva aberta, é o `novasce-internet` (`docs/sem-internet.md`).

## Quem não tem TV

O script sai sem fazer nada se a conta não é a `sede` ou se o papel da máquina não é `sede`. Não há entrada da Sala na linha, na busca, no menu nem nos Ajustes, e o teste `Sala` do `tests/cara.test.py` confere isso.

## O que só se prova na máquina

1. Na conta da TV, rode `novasce-cara ligar` e reinicie. A Sala abre branca, com a hora grande.
2. A três metros, leia em voz alta a menor linha da tela. Se alguém não conseguir, anote o tamanho da TV.
3. Tire o cabo e desligue o Wi-Fi. Em segundos aparece "Sem internet" e a hora do dado.
4. Ainda sem rede, reinicie. A Sala abre com o último dado, e nunca com a tela de erro do Chrome.
5. Ligue a rede. A linha some sozinha em até meio minuto.
6. Abra o Navegador da Sede e não mexa por dez minutos. A Sala volta para a frente.
7. Com a Sala na tela há um minuto, rode `nvidia-smi` por outra máquina ou por um terminal (Ctrl + Alt + F3) e anote o uso da placa e os watts.
8. Para voltar: `novasce-cara desligar` e reinicie.
