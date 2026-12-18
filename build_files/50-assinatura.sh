#!/usr/bin/bash
# A máquina só aplica a imagem da Novasce assinada com a chave da casa.
# A política do Aurora é mesclada, não trocada: ghcr.io/ublue-os continua confiável.
set -euo pipefail

CHAVE=/usr/lib/pki/containers/novasce-os.pub
# A política vale em /etc/containers/policy.json: o containers/image lê o primeiro que achar
# (~/.config, depois /etc, depois /usr/share), e o rpm-ostree e o bootc das versões antigas só leem o /etc.
# Desde 28/11/2026 o Aurora traz a política só em /usr/share/containers/policy.json: a mescla parte de lá.
POLITICA=/etc/containers/policy.json
ORIGEM=$POLITICA
test -f "$ORIGEM" || ORIGEM=/usr/share/containers/policy.json
test -f "$ORIGEM" || { echo "Nenhuma política de contêiner no Aurora (nem em /etc, nem em /usr/share)." >&2; exit 1; }

test -s /ctx/cosign.pub || { echo "Falta o cosign.pub na raiz do repositório (M0, item 2)." >&2; exit 1; }
grep -q 'BEGIN PUBLIC KEY' /ctx/cosign.pub
install -Dm0644 /ctx/cosign.pub "$CHAVE"

jq --arg chave "$CHAVE" '
  .transports.docker["ghcr.io/novasce/novasce-os"] = [{
    "type": "sigstoreSigned",
    "keyPath": $chave,
    "signedIdentity": { "type": "matchRepository" }
  }]' "$ORIGEM" >/tmp/policy.json.novo
install -Dm0644 /tmp/policy.json.novo "$POLITICA"
rm /tmp/policy.json.novo

jq -e '.default[0].type == "reject"' "$POLITICA" >/dev/null
jq -e '.transports.docker["ghcr.io/ublue-os"][0].type == "sigstoreSigned"' "$POLITICA" >/dev/null
jq -e '.transports.docker["ghcr.io/novasce/novasce-os"][0].keyPath == "/usr/lib/pki/containers/novasce-os.pub"' "$POLITICA" >/dev/null
