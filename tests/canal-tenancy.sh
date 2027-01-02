#!/usr/bin/env bash
# Pergunta ao canal do Tenancy instalado se a imagem já pode contar com ele: o aplicativo está lá, no ramo que a
# pré-instalação pede, e assinado com a chave que vai na imagem. Só lê, não instala nada. Precisa do ostree e de rede.
# Rode antes de ligar o canal (docs/tenancy-instalado.md). Uso: bash tests/canal-tenancy.sh [pasta com os dois arquivos]
set -euo pipefail

AQUI=$(cd "$(dirname "$0")/.." && pwd)
PASTA=${1:-}
if [ -n "$PASTA" ]; then
  REPO=$PASTA/novasce.flatpakrepo PRE=$PASTA/novasce-tenancy.preinstall
else
  REPO=$AQUI/system_files/usr/share/flatpak/remotes.d/novasce.flatpakrepo
  PRE=$AQUI/system_files/usr/share/flatpak/preinstall.d/novasce-tenancy.preinstall
  [ -e "$REPO" ] || { REPO=$AQUI/build_files/tenancy/novasce.flatpakrepo; PRE=$AQUI/build_files/tenancy/novasce-tenancy.preinstall; }
fi
URL=$(sed -n 's/^Url=//p' "$REPO")
RAMO=$(sed -n 's/^Branch=//p' "$PRE")
REF=app/com.novasce.Tenancy/x86_64/$RAMO
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
sed -n 's/^GPGKey=//p' "$REPO" | base64 -d >"$T/chave.gpg"
ostree init --repo="$T/r" --mode=bare-user-only
ostree --repo="$T/r" remote add --set=gpg-verify=true --set=gpg-verify-summary=true --gpg-import="$T/chave.gpg" canal "$URL" >/dev/null

if ! ostree --repo="$T/r" remote refs canal >"$T/refs" 2>"$T/erro"; then
  cat "$T/erro" >&2
  echo "NÃO LIGUE: o canal não respondeu, ou a lista dele não está assinada com a chave da casa." >&2
  exit 1
fi
if ! grep -qx "canal:$REF" "$T/refs"; then
  echo "NÃO LIGUE: o canal responde e está assinado, mas não tem o Tenancy no ramo $RAMO. Ele tem:" >&2
  sed 's/^canal:/  /' "$T/refs" | grep '^  app/' >&2 || echo "  nenhum aplicativo" >&2
  exit 1
fi
if ! ostree --repo="$T/r" pull --commit-metadata-only --depth=0 canal "$REF" >/dev/null 2>"$T/erro"; then
  cat "$T/erro" >&2
  echo "NÃO LIGUE: o Tenancy está no canal, mas a assinatura dele não confere." >&2
  exit 1
fi
echo "Pode ligar: o canal tem o Tenancy no ramo $RAMO, assinado com a chave da casa."
ostree --repo="$T/r" show "canal:$REF" | grep -E '^(Date|    )' | head -3
