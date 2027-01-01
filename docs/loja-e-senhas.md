# A Loja e as Senhas

Duas telas da Ajuda, com nome próprio no menu do KDE, na busca e no fim da lista "Tudo" da cara nova.

| Quero | Comando |
|---|---|
| Abrir a Loja | `novasce-ajuda --loja` |
| Abrir as Senhas | `novasce-ajuda --senhas` |
| Ver no navegador, sem Tauri | `VITE_PONTE=falsa npm exec -w apps/ajuda -- vite` e `?modo=loja` ou `?modo=senhas` |

Estados no navegador: `rede=fora`, `falha=rede`, `falha=espaco`, `falha=outro`, `bitwarden=sem`, `completa=sem` e `demora=` em milissegundos.

## A Loja

- **O que pode ser instalado** é a lista `[loja].aplicativos` do `apps.toml` da imagem. O reforço em `/etc/novasce` não vale para ela. O nome e o para que serve de cada um ficam em `ajuda/conteudo/recomendados.ts`; o teste de `ajuda/` confere que as duas listas são a mesma.
- **Quem instala** é `novasce-casa/src/loja.rs`: Flatpak da conta (`--user`), do Flathub, uma instalação por vez. O nome que vai ao comando sai da lista, nunca do que a tela mandou.
- **Fechar a janela no meio** só a esconde. A instalação segue, e a Ajuda sai quando ela acaba. Aberta de novo antes do fim, a Loja mostra "Instalando". Sair da conta ou desligar interrompe, e a linha volta a "Instalar".
- **O motivo da falha** sai do que o Flatpak escreve, em inglês (`LC_MESSAGES=C`; com `LC_ALL=C` ele baixaria todos os idiomas): `flatpak::motivo`. Frase nova do Flatpak cai em "não foi instalado", com a mesma saída.
- **"Sem internet"** só com o Wi-Fi desligado ou sem rede nenhuma, pelo `novasce-internet` (`docs/sem-internet.md`). Com rede ligada e sem resposta, o botão instala e a falha explica.
- **"Ver todos os aplicativos"** abre a primeira loja de `[loja].completa` que estiver instalada. Ela é do sistema: pode pedir senha de administrador.

## As Senhas

As da pessoa ficam no Bitwarden e as do time no Cofre do Tenancy. A tela só abre um e outro: não tem campo, não lê, não guarda, não copia e não anota nada. Sem o Bitwarden, o botão instala pelo mesmo caminho da Loja.

## Só na máquina

Conferir uma vez, com a imagem publicada e uma conta sem `wheel`:

- Instalar e abrir um dos escolhidos, do Flathub de verdade, sem nenhuma pergunta de senha.
- "Ver todos os aplicativos" abrir a loja do sistema.
- "Loja" e "Senhas" na busca, no "Tudo" e, com a cara nova desligada, no menu do KDE.
- Abrir o Bitwarden e o Cofre pelas Senhas.
