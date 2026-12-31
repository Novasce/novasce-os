#!/usr/bin/bash
# Instala a cara nova só na conta de quem roda, dentro da pasta da pessoa, e liga.
# Não pede administrador. Para tirar tudo: ~/.local/bin/novasce-cara remover
set -euo pipefail

aqui=$(cd "$(dirname "$0")" && pwd)
dados=${XDG_DATA_HOME:-$HOME/.local/share}
cara=$HOME/.local/bin/novasce-cara

para() { echo "$1" >&2; exit 1; }
[ "$(id -u)" -ne 0 ] || para "Rode com a sua conta, sem sudo."
[ ! -e /usr/share/novasce/cara-nova ] || para "Este sistema já traz a cara nova. Use: novasce-cara ligar"
command -v plasmashell >/dev/null || para "Esta máquina não tem o KDE Plasma."
versao=$(plasmashell --version | grep -oE '[0-9]+\.[0-9]+' | head -n1)
[ "$versao" = 6.8 ] || echo "Aviso: a cara nova foi testada no Plasma 6.8, e aqui é o $versao."

# Já instalada: desliga antes de trocar os arquivos por baixo da mesa.
[ ! -x "$cara" ] || "$cara" desligar

install -d "$dados" "$HOME/.local/bin"
rm -rf "$dados/icons/novasce-cara-nova" # os atalhos de antes podem não valer mais
cp -R "$aqui/share/." "$dados/"
install -m0755 "$aqui/bin/novasce-cara" "$cara"
python3 -I "$aqui/bin/nomes-dos-icones.py" "$dados/icons/novasce-cara-nova"
fc-cache -f "$dados/fonts/novasce-cara-nova"
"$cara" ligar
echo "Para apagar tudo desta conta: $cara remover"
