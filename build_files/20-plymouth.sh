#!/usr/bin/bash
# Tela de boot: tema próprio no plugin script. As imagens saem do vetor oficial.
# O initramfs é refeito no 90-initramfs.sh, que leva o tema para o boot.
set -euo pipefail

TEMA=/usr/share/plymouth/themes/novasce
PECAS=/ctx/marca/plymouth

test -f "$TEMA/novasce.plymouth"
test -f "$TEMA/novasce.script"
test -f /usr/lib64/plymouth/script.so
grep -qx 'Theme=novasce' /etc/plymouth/plymouthd.conf

sed 's/fill="currentColor"/fill="#F5F5F7"/' /ctx/marca/catavento.svg |
  rsvg-convert -h 368 --keep-aspect-ratio -o "$TEMA/catavento.png"
for peca in trilho linha ponto nome pedido; do
  rsvg-convert "$PECAS/$peca.svg" -o "$TEMA/$peca.png"
done

# A tela de ligar da cara nova: fundo branco e cata-vento verde. Vem na imagem e fica desligada
# (o plymouthd.conf segue com Theme=novasce); como ligar está no docs/cara-nova.md.
NOVA=/usr/share/plymouth/themes/novasce-cara-nova
test -f "$NOVA/novasce-cara-nova.plymouth"
test -f "$NOVA/novasce-cara-nova.script"
sed 's/fill="currentColor"/fill="#00666C"/' /ctx/marca/catavento.svg |
  rsvg-convert -h 368 --keep-aspect-ratio -o "$NOVA/catavento.png"
for peca in trilho linha ponto branco ligando versao desligando reiniciando titulo campo caps errada errada-caps vazia; do
  rsvg-convert "/ctx/marca/plymouth-cara-nova/$peca.svg" -o "$NOVA/$peca.png"
done

# Quem avisa a tela de ligar que esta é a primeira vez de uma versão nova. Com a tela de hoje, ele não faz nada.
chmod 0755 /usr/libexec/novasce/ligar-versao /usr/libexec/novasce/ligar-pronta
systemctl enable novasce-ligar-versao.service

# Nada de animação de giro nos temas.
shopt -s nullglob
giro=("$TEMA"/throbber* "$TEMA"/animation* "$TEMA"/spinner* "$NOVA"/throbber* "$NOVA"/animation* "$NOVA"/spinner*)
if [ "${#giro[@]}" -gt 0 ]; then
  echo "O tema de boot não pode ter animação de giro: ${giro[*]}" >&2
  exit 1
fi
