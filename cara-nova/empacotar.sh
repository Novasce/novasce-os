#!/usr/bin/bash
# Monta o pacote que instala a cara nova numa conta só, sem administrador e sem imagem nova.
# Uso: cara-nova/empacotar.sh PASTA_DE_SAIDA  (roda onde houver o qsb: um contêiner do Fedora serve)
# Quem recebe: tar xzf novasce-cara-nova.tar.gz && bash novasce-cara-nova/instalar.sh
set -euo pipefail

saida=${1:?diga a pasta de saída}
raiz=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
p=$tmp/novasce-cara-nova

install -d "$p/share" "$p/bin"
while read -r peca; do
  install -d "$p/share/$(dirname "$peca")"
  cp -R "$raiz/system_files/usr/share/$peca" "$p/share/$peca"
done <"$raiz/cara-nova/pecas.txt"
bash "$raiz/cara-nova/compilar.sh" "$p/share/plasma/wallpapers/com.novasce.frequencia/contents/ui"
install -m0755 "$raiz/system_files/usr/bin/novasce-cara" "$p/bin/novasce-cara"
install -m0755 "$raiz/cara-nova/icones/nomes.py" "$p/bin/nomes-dos-icones.py"
install -m0755 "$raiz/cara-nova/instalar.sh" "$p/instalar.sh"
tar -C "$tmp" --owner=0 --group=0 -czf "$saida/novasce-cara-nova.tar.gz" novasce-cara-nova
echo "$saida/novasce-cara-nova.tar.gz"
