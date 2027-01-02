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
# - Os pacotes do instalador (o Anaconda e o que ele usa) vêm do Fedora, com a assinatura conferida.
#   O conferir_manifesto para tudo se um pacote só vier sem conferência.
#
# O contorno de janeiro de 2027, com o construtor preso numa versão:
# - Do image-builder 89 em diante (novembro de 2026), o builder procura os repositórios numa lista
#   dele, pelo ID do os-release, e não conhece "aurora-45": "requested repository not found".
#   https://github.com/osbuild/image-builder/issues/2866
# - Antes do 89 ele lê os repositórios de /etc/yum.repos.d da imagem. O Fedora 45 mudou esses
#   arquivos para /usr/share/dnf5/repos.d, e o builder não olha lá: "There are no enabled repositories".
#   https://fedoraproject.org/wiki/Changes/RelocateRpmRepoConfigsToUsr
# - Por isso: o builder de outubro, pelo digest, e uma cópia local da imagem da casa, só para ele ler
#   os repositórios (--build-container), com os dois arquivos do Fedora no lugar antigo. Essa cópia
#   não entra no ISO, não sai da máquina e some no fim. O que o ISO instala é a imagem publicada.
# - Quando sai: com o https://github.com/osbuild/image-builder/pull/2904 publicado no builder, rode
#     sudo NOVASCE_BIB=quay.io/centos-bootc/bootc-image-builder:latest bash instalador/gerar.sh --ate-manifesto
#   Se fechar, troque o digest do BIB pelo dessa versão (podman image inspect --format '{{.Digest}}')
#   e tire o montar_repositorios, o escrever_repositorios e o --build-container.
set -euo pipefail

IMAGEM=ghcr.io/novasce/novasce-os
# O builder de 29/10/2026, sempre pelo digest. Como se troca está no alto.
BIB=${NOVASCE_BIB:-quay.io/centos-bootc/bootc-image-builder@sha256:b1673f20b9ea9326fd28a6afb487675fa0761685e6dc9afb8bb311245d22df66}
REPOSITORIOS=localhost/novasce-repositorios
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

# A receita da cópia local que só serve para o builder ler os repositórios. Entram só os dois do
# Fedora, como vêm no pacote fedora-repos, e a montagem para se algum estiver sem conferir assinatura.
escrever_repositorios() {
  local variante=$1 pasta=$2
  mkdir -p "$pasta/repositorios"
  cat >"$pasta/repositorios/Containerfile" <<EOF
FROM ${IMAGEM}:stable-${variante}
RUN set -eu; \\
    cd /usr/share/dnf5/repos.d; \\
    for r in fedora.repo fedora-updates.repo; do \\
      grep -qx 'enabled=1' "\$r"; \\
      grep -qx 'gpgcheck=1' "\$r"; \\
      if grep '^gpgcheck=' "\$r" | grep -vx 'gpgcheck=1'; then exit 1; fi; \\
    done; \\
    rm -f /etc/yum.repos.d/*.repo; \\
    mkdir -p /etc/yum.repos.d; \\
    cp fedora.repo fedora-updates.repo /etc/yum.repos.d/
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

# O que o manifesto precisa dizer antes de virar ISO. Recebe o arquivo, o id da imagem da casa
# e a variante. Cada pacote entra com a assinatura conferida e com a chave à mão, o que se instala
# é a imagem da casa (pelo id, não pelo nome) e o kickstart da casa vai junto.
conferir_manifesto() {
  local arquivo=$1 id=${2#sha256:} variante=$3
  local pacotes sem
  pacotes=$(jq '[.pipelines[].stages[]? | select(.type == "org.osbuild.rpm") | .inputs.packages.references[]] | length' "$arquivo")
  [ "${pacotes:-0}" -gt 0 ] || { echo "Manifesto sem nenhum pacote: não é o que se esperava do builder." >&2; return 1; }
  sem=$(jq '[.pipelines[].stages[]? | select(.type == "org.osbuild.rpm") | .inputs.packages.references[]
    | select(.options.metadata["rpm.check_gpg"] != true)] | length' "$arquivo")
  [ "$sem" = 0 ] || { echo "Manifesto com $sem de $pacotes pacotes SEM conferir a assinatura. Parou aqui." >&2; return 1; }
  jq -e '[.pipelines[].stages[]? | select(.type == "org.osbuild.rpm")
    | (.options.gpgkeys // []) | length > 0 and all(.[]; contains("BEGIN PGP PUBLIC KEY"))] | all' "$arquivo" >/dev/null \
    || { echo "Manifesto com pacotes e sem a chave para conferir. Parou aqui." >&2; return 1; }
  jq -e --arg id "sha256:$id" '[.pipelines[].stages[]? | select(.type == "org.osbuild.skopeo")
    | .inputs.images.references | keys[]] == [$id]' "$arquivo" >/dev/null \
    || { echo "O manifesto não instala a imagem da casa ($id). Parou aqui." >&2; return 1; }
  jq -e --arg linha "bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry ${IMAGEM}:stable-${variante}" \
    '[.sources["org.osbuild.inline"].items[]? | .data | @base64d | split("\n")[]] | index($linha) != null' "$arquivo" >/dev/null \
    || { echo "O manifesto não leva o kickstart da casa. Parou aqui." >&2; return 1; }
  echo "Manifesto conferido: $pacotes pacotes, todos com a assinatura conferida; instala a imagem $id, com o kickstart da casa."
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

# Diz em que passo está; se parar, a última linha repete o passo.
PASSO="começar"
passo() {
  PASSO=$1
  echo "== $PASSO ($(date +%T))"
}

baixar() {
  local ref=$1 politica=$2
  passo "baixar $ref"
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
    --build-container "$REPOSITORIOS:$variante" \
    --type anaconda-iso \
    --rootfs btrfs \
    "${IMAGEM}:stable-${variante}"
}

montar_repositorios() {
  local variante=$1 pasta=$2
  passo "a cópia local $variante, para o builder ler os repositórios"
  escrever_repositorios "$variante" "$pasta"
  podman build --pull=never --network=none --tag "$REPOSITORIOS:$variante" "$pasta/repositorios"
}

# Baixa a imagem da casa conferindo a assinatura e escreve o que o builder precisa.
preparar() {
  local variante=$1 trabalho=$2
  escrever_config "$variante" "$trabalho/$variante"
  baixar "${IMAGEM}:stable-${variante}" "$trabalho/politica.json"
  montar_repositorios "$variante" "$trabalho/$variante"
}

id_da_casa() { podman image inspect --format '{{.Id}}' "${IMAGEM}:stable-$1"; }

gerar_manifesto() {
  local variante=$1 pasta=$2
  passo "o manifesto $variante"
  construtor manifest "$variante" "$pasta" >"$pasta/manifesto.json"
  conferir_manifesto "$pasta/manifesto.json" "$(id_da_casa "$variante")" "$variante"
}

gerar_iso() {
  local variante=$1 pasta=$2
  local ref="${IMAGEM}:stable-${variante}"
  local digest versao
  digest=$(podman image inspect --format '{{.Digest}}' "$ref")
  versao=$(podman image inspect --format '{{index .Labels "org.opencontainers.image.version"}}' "$ref")
  echo "== $variante: versão $versao, digest $digest"

  passo "o ISO $variante"
  construtor build "$variante" "$pasta"
  # O build resolve os pacotes de novo: vale o manifesto que ele usou.
  passo "conferir o que entrou no ISO $variante"
  conferir_manifesto "$pasta/saida/manifest-anaconda-iso.json" "$(id_da_casa "$variante")" "$variante"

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
  FEITOS="$FEITOS $(basename "$iso")"
  echo "== $iso"
  ls -lh "$iso"
  cat "$iso.sha256" "${iso%.iso}.txt"
}

# Arruma e, se não terminou, diz isso na última linha. Roda na saída, qualquer que seja.
TRABALHO=""
FEITOS=""
ao_sair() {
  local codigo=$? v
  for v in nvidia padrao; do
    podman rmi "$REPOSITORIOS:$v" >/dev/null 2>&1 || :
  done
  [ -z "$TRABALHO" ] || rm -rf "$TRABALHO"
  [ "$codigo" -eq 0 ] || echo "NÃO GEROU. Parou em: $PASSO (código $codigo). O motivo está nas linhas acima." >&2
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
  trap ao_sair EXIT
  PASSO="conferir a máquina"
  conferir_maquina "$minimo"

  TRABALHO=$(mktemp -d "$SAIDA/trabalho-XXXXXX")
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
    echo "O MANIFESTO FECHOU: $lista. Nenhum ISO foi gerado."
    return 0
  fi
  echo "Pronto. Os instaladores estão em $SAIDA:"
  ls -lh "$SAIDA"/*.iso
  echo "Para gravar o pendrive: sudo bash instalador/gravar-pendrive.sh"
  echo "GEROU:$FEITOS"
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
  main "$@"
fi
