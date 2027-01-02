#!/usr/bin/env bash
# Novasce OS · gera o instalador da casa (pendrive que já instala o Novasce OS).
#
# Roda na sede, como root, a partir das imagens assinadas do GHCR:
#   sudo bash instalador/gerar.sh [as-duas|nvidia|padrao]
# Sai em /var/lib/novasce-instalador/: o ISO, o .sha256 e um .txt com a versão e o digest.
#
# Só até o manifesto (a lista do que entra no ISO): baixa e confere a imagem e para antes de montar.
# Leva poucos minutos e é o que o CI roda. Usa as mesmas funções do caminho inteiro:
#   sudo bash instalador/gerar.sh --ate-manifesto [as-duas|nvidia|padrao]
#
# Só escreve a configuração do builder, sem root e sem podman (é o que o teste usa):
#   bash instalador/gerar.sh --so-config <pasta> <nvidia|padrao>
#
# O que o ISO faz (anaconda-iso do bootc-image-builder, conferido no código do osbuild/images):
# - Sem kickstart nosso, o builder gera um kickstart automático que apaga todos os discos
#   (clearpart --all e autopart), sem cifra. Por isso o kickstart da casa vai sempre, e ele
#   não escolhe disco nem apaga nada: a escolha do disco e a cifra ficam na tela do instalador.
# - O builder já põe a cópia da imagem e um "bootc switch" sem conferir assinatura. O nosso
#   %post vem depois dele e troca para o GHCR com a assinatura obrigatória.
# - A conta não nasce no instalador: o módulo Users fica desligado e a conta nasce no primeiro
#   boot, no Plasma Setup, como no Aurora. O MOK da Universal Blue entra como no ISO do Aurora.
set -euo pipefail

IMAGEM=ghcr.io/novasce/novasce-os
BIB=${NOVASCE_BIB:-quay.io/centos-bootc/bootc-image-builder:latest}
SAIDA=${NOVASCE_SAIDA:-/var/lib/novasce-instalador}
CHAVE=/usr/lib/pki/containers/novasce-os.pub
ANEXOS=/etc/containers/registries.d/novasce-os.yaml
LIVRE_MIN_GB=45
# Até o manifesto não nasce ISO: basta caber a imagem.
LIVRE_MIN_MANIFESTO_GB=20

variantes() {
  case "${1:-as-duas}" in
    as-duas) echo "nvidia padrao" ;;
    nvidia | padrao) echo "$1" ;;
    *)
      echo "Variante desconhecida: '$1'. Use nvidia, padrao ou as-duas." >&2
      return 1
      ;;
  esac
}

# config.toml do bootc-image-builder para uma variante.
escrever_config() {
  local variante=$1 pasta=$2
  local ref="${IMAGEM}:stable-${variante}"
  mkdir -p "$pasta"
  cat >"$pasta/config.toml" <<EOF
# Novasce OS · instalador ${variante} (gerado por instalador/gerar.sh).

[customizations.installer.modules]
# A conta nasce no primeiro boot, no Plasma Setup, como no Aurora.
disable = ["org.fedoraproject.Anaconda.Modules.Users"]

[customizations.installer.kickstart]
# String literal ('''): o TOML não mexe nas barras do kickstart.
contents = '''
# Disco, cifra, idioma e rede ficam com quem instala. Este arquivo nao escolhe disco
# nem apaga nada: sem clearpart, autopart, part, zerombr nem ignoredisk.

%post --erroronfail
set -e
# A maquina passa a buscar a imagem no GHCR, e a primeira atualizacao ja confere a assinatura da casa.
bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry ${ref}
%end

%post
# A chave da Universal Blue (o driver NVIDIA e assinado por ela), como no ISO do Aurora:
# a tela azul do MOK aparece no primeiro boot e pede a senha universalblue.
CHAVE_MOK=/etc/pki/akmods/certs/akmods-ublue.der
if [ ! -d /sys/firmware/efi ]; then echo "Sem EFI: o MOK fica de fora."; exit 0; fi
if [ ! -f "\$CHAVE_MOK" ]; then echo "Sem \$CHAVE_MOK na imagem: o MOK fica de fora."; exit 0; fi
mokutil --timeout -1 || :
printf 'universalblue\nuniversalblue\n' | mokutil --import "\$CHAVE_MOK" || :
%end
'''
EOF
}

# Política só para este pull: a imagem da casa só entra assinada com a chave da casa.
escrever_politica() {
  local pasta=$1
  mkdir -p "$pasta"
  jq -n --arg chave "$CHAVE" --arg imagem "$IMAGEM" --arg bib "${BIB%%[:@]*}" '{
    default: [{type: "reject"}],
    transports: {
      docker: {
        ($imagem): [{type: "sigstoreSigned", keyPath: $chave, signedIdentity: {type: "matchRepository"}}],
        ($bib): [{type: "insecureAcceptAnything"}]
      }
    }
  }' >"$pasta/politica.json"
}

conferir_maquina() {
  local minimo=$1
  [ "$(id -u)" -eq 0 ] || { echo "Rode como root: sudo bash $0" >&2; exit 1; }
  [ "$(uname -m)" = x86_64 ] || { echo "O instalador é x86_64; esta máquina é $(uname -m)." >&2; exit 1; }
  local falta=""
  for c in podman jq sha256sum df; do command -v "$c" >/dev/null || falta="$falta $c"; done
  [ -z "$falta" ] || { echo "Faltam:$falta" >&2; exit 1; }
  [ -s "$CHAVE" ] || { echo "Falta a chave da casa em $CHAVE. Rode numa máquina com o Novasce OS." >&2; exit 1; }
  grep -q 'use-sigstore-attachments: true' "$ANEXOS" 2>/dev/null \
    || { echo "Falta $ANEXOS com use-sigstore-attachments: sem ele a assinatura não é lida." >&2; exit 1; }
  mkdir -p "$SAIDA"
  local livre
  livre=$(df -BG --output=avail "$SAIDA" | tail -n 1 | tr -dc 0-9)
  local raiz
  raiz=$(df -BG --output=avail /var/lib/containers 2>/dev/null | tail -n 1 | tr -dc 0-9)
  echo "Espaço livre: ${livre} GB em $SAIDA, ${raiz:-?} GB em /var/lib/containers."
  [ "$livre" -ge "$minimo" ] || { echo "Precisa de ${minimo} GB livres." >&2; exit 1; }
}

baixar() {
  local ref=$1 politica=$2
  echo "== baixando $ref"
  podman pull --signature-policy "$politica" "$ref"
}

# Uma chamada do builder. A ação é "manifest" (escreve a lista do que entra, na saída padrão)
# ou "build" (o ISO); o resto é igual nas duas, para a prova do manifesto valer para o ISO.
construtor() {
  local acao=$1 variante=$2 pasta=$3
  mkdir -p "$pasta/saida" "$SAIDA/cache" "$SAIDA/rpmmd"
  podman run --rm --privileged --pull=never \
    --security-opt label=type:unconfined_t \
    -v "$pasta/config.toml:/config.toml:ro" \
    -v "$pasta/saida:/output" \
    -v "$SAIDA/cache:/store" \
    -v "$SAIDA/rpmmd:/rpmmd" \
    -v /var/lib/containers/storage:/var/lib/containers/storage \
    "$BIB" "$acao" \
    --type anaconda-iso \
    --rootfs btrfs \
    "${IMAGEM}:stable-${variante}"
}

# Baixa a imagem da casa conferindo a assinatura e escreve o que o builder precisa.
preparar() {
  local variante=$1 trabalho=$2
  escrever_config "$variante" "$trabalho/$variante"
  baixar "${IMAGEM}:stable-${variante}" "$trabalho/politica.json"
}

gerar_manifesto() {
  local variante=$1 pasta=$2
  echo "== manifesto $variante ($(date +%T))"
  construtor manifest "$variante" "$pasta" >"$pasta/manifesto.json"
  echo "== manifesto $variante pronto ($(date +%T))"
}

gerar_iso() {
  local variante=$1 pasta=$2
  local ref="${IMAGEM}:stable-${variante}"
  local digest versao
  digest=$(podman image inspect --format '{{.Digest}}' "$ref")
  versao=$(podman image inspect --format '{{index .Labels "org.opencontainers.image.version"}}' "$ref")
  echo "== $variante: versão $versao, digest $digest"

  echo "== gerando o ISO $variante ($(date +%T))"
  construtor build "$variante" "$pasta"
  echo "== ISO $variante pronto ($(date +%T))"

  local feito
  feito=$(find "$pasta/saida" -name '*.iso' -type f | head -n 1)
  [ -n "$feito" ] || { echo "O builder terminou sem ISO em $pasta/saida." >&2; exit 1; }
  local iso="$SAIDA/novasce-os-${versao:-sem-versao}-${variante}.iso"
  mv "$feito" "$iso"
  (cd "$SAIDA" && sha256sum "$(basename "$iso")" >"$(basename "$iso").sha256")
  {
    echo "variante=$variante"
    echo "versao=$versao"
    echo "imagem=$ref"
    echo "digest=$digest"
    echo "builder=$BIB"
    echo "builder_digest=$(podman image inspect --format '{{.Digest}}' "$BIB")"
    echo "gerado=$(date -Iseconds)"
    echo "maquina=$(hostname)"
  } >"${iso%.iso}.txt"
  chmod 0644 "$iso" "$iso.sha256" "${iso%.iso}.txt"
  echo "== $iso"
  ls -lh "$iso"
  cat "$iso.sha256" "${iso%.iso}.txt"
}

main() {
  if [ "${1:-}" = --so-config ]; then
    local pasta=${2:?pasta}
    variantes "${3:?variante}" >/dev/null
    escrever_config "$3" "$pasta"
    escrever_politica "$pasta"
    return 0
  fi

  local so_manifesto="" minimo=$LIVRE_MIN_GB
  if [ "${1:-}" = --ate-manifesto ]; then
    so_manifesto=sim
    minimo=$LIVRE_MIN_MANIFESTO_GB
    shift
  fi

  local lista
  lista=$(variantes "${1:-as-duas}")
  conferir_maquina "$minimo"

  # Global, não local: o trap roda depois que o main retorna.
  TRABALHO=$(mktemp -d "$SAIDA/trabalho-XXXXXX")
  trap 'rm -rf "$TRABALHO"' EXIT
  escrever_politica "$TRABALHO"
  baixar "$BIB" "$TRABALHO/politica.json"

  local v
  for v in $lista; do
    preparar "$v" "$TRABALHO"
    gerar_manifesto "$v" "$TRABALHO/$v"
    [ -n "$so_manifesto" ] || gerar_iso "$v" "$TRABALHO/$v"
  done
  echo
  if [ -n "$so_manifesto" ]; then
    echo "Pronto: o manifesto fechou ($lista). Nenhum ISO foi gerado."
    return 0
  fi
  echo "Pronto. Os instaladores estão em $SAIDA:"
  ls -lh "$SAIDA"/*.iso
  echo "Para gravar o pendrive: sudo bash instalador/gravar-pendrive.sh"
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
  main "$@"
fi
