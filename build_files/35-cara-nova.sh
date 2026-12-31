#!/usr/bin/bash
# Cara nova da mesa (docs/cara-nova.md): vem desligada. A pessoa liga com novasce-cara ligar.
# As peças chegam pelo system_files e os shaders pelo estágio apps; aqui só se garante que nada falta.
set -euo pipefail

# Vêm da base do Aurora: a moldura das janelas, o motor da busca, a tela por cima de tudo e o indexador de arquivos.
rpm -q aurorae plasma-milou layer-shell-qt kf6-baloo-file

while read -r peca; do
  test -e "/usr/share/$peca" || { echo "Falta a peça $peca" >&2; exit 1; }
done </ctx/cara-nova/pecas.txt
for s in vert frag; do
  test -s "/usr/share/plasma/wallpapers/com.novasce.frequencia/contents/ui/fita.$s.qsb"
done

# Ícones da casa: os outros nomes de cada desenho e os que continuam do Breeze desta base.
python3 -I /ctx/cara-nova/icones/nomes.py /usr/share/icons/novasce-cara-nova
python3 -I /ctx/cara-nova/icones/nomes.py --conferir /usr/share/icons/novasce-cara-nova

fc-cache -f /usr/share/fonts/novasce-cara-nova
fc-list : family | grep '^Inter Tight' >/dev/null
fc-list : family | grep '^Instrument Serif' >/dev/null
