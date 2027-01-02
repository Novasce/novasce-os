#!/usr/bin/env bash
# Abre o ISO pronto e confere o que importa: o kickstart da casa dentro, nada que escolha ou
# apague disco, e a imagem da casa como o que se instala. Precisa de xorriso e jq.
#   bash tests/instalador-iso.sh <arquivo.iso> <nvidia|padrao> <id da imagem da casa>
set -euo pipefail

ISO=${1:?iso} VARIANTE=${2:?variante} ID=${3:?id da imagem}
ID=${ID#sha256:}
TMP=$(mktemp -d)
trap 'chmod -R u+w "$TMP"; rm -rf "$TMP"' EXIT
ok() { echo "ok    $1"; }
falha() { echo "FALHA $1" >&2; exit 1; }
tirar() { xorriso -osirrox on -indev "$ISO" -extract "$1" "$2" >/dev/null 2>"$TMP/erro" || { cat "$TMP/erro" >&2; falha "não achei $1 no ISO"; }; }

tirar /osbuild.ks "$TMP/osbuild.ks"
tirar /osbuild-base.ks "$TMP/osbuild-base.ks"
CASA="bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry ghcr.io/novasce/novasce-os:stable-$VARIANTE"
grep -qxF "$CASA" "$TMP/osbuild.ks" || falha "o kickstart da casa não está no ISO"
ok "o kickstart da casa está no ISO, com a assinatura obrigatória"

# O do builder entra por %include, no alto; o %post da casa vem depois e é o que fica valendo.
inclui=$(grep -nE '^%include .*osbuild-base\.ks' "$TMP/osbuild.ks" | head -n 1 | cut -d: -f1)
casa=$(grep -nxF "$CASA" "$TMP/osbuild.ks" | head -n 1 | cut -d: -f1)
if [ -z "$inclui" ] || [ "$inclui" -ge "$casa" ]; then falha "o %post da casa não vem depois do que o builder põe"; fi
ok "o %post da casa roda depois do que o builder põe"

if grep -nEi '^[[:space:]]*(clearpart|autopart|zerombr|ignoredisk|part|partition|reqpart|logvol|volgroup|raid|btrfs|harddrive|cmdline|text|user|rootpw)\b' \
  "$TMP/osbuild.ks" "$TMP/osbuild-base.ks"; then
  falha "o kickstart do ISO escolhe disco, apaga disco ou tira a tela (linha acima)"
fi
ok "nenhum kickstart do ISO escolhe disco nem apaga nada"

tirar /EFI/BOOT/grub.cfg "$TMP/grub.cfg"
grep -q 'inst\.ks=.*:/osbuild\.ks' "$TMP/grub.cfg" || falha "o menu do ISO não chama o kickstart da casa"
ok "o menu do ISO chama o kickstart da casa"

tirar /container/index.json "$TMP/index.json"
manifesto=$(jq -r '.manifests[0].digest' "$TMP/index.json")
tirar "/container/blobs/sha256/${manifesto#sha256:}" "$TMP/imagem.json"
[ "$(jq -r .config.digest "$TMP/imagem.json")" = "sha256:$ID" ] || falha "a imagem dentro do ISO não é a da casa ($ID)"
ok "o que se instala é a imagem da casa ($ID)"
