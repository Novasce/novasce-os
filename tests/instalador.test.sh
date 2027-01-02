#!/usr/bin/env bash
# Testa o instalador da casa sem root, sem podman e sem pendrive:
# a configuração do bootc-image-builder (instalador/gerar.sh --so-config) e a escolha
# do aparelho no gravar-pendrive.sh, com um lsblk de mentira.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

ok() { echo "ok    $1"; }
falha() { echo "FALHA $1"; exit 1; }

# --- gerar.sh: a configuração de cada variante

for v in nvidia padrao; do
  bash "$RAIZ/instalador/gerar.sh" --so-config "$TMP/$v" "$v"
  python3 - "$TMP/$v/config.toml" "$TMP/$v/kickstart.ks" <<'PY'
import sys, tomllib
with open(sys.argv[1], "rb") as f:
    d = tomllib.load(f)
inst = d["customizations"]["installer"]
assert inst["modules"]["disable"] == ["org.fedoraproject.Anaconda.Modules.Users"], inst["modules"]
assert "enable" not in inst["modules"], "nenhum módulo a mais"
assert set(d["customizations"]) == {"installer"}, "só a seção do instalador"
open(sys.argv[2], "w").write(inst["kickstart"]["contents"])
PY
  ok "$v: config.toml lê no TOML e desliga só o módulo Users"

  KS="$TMP/$v/kickstart.ks"
  # O que apagaria disco, escolheria disco, tiraria a tela ou repetiria o que o builder já põe.
  if grep -nEi '^[[:space:]]*(clearpart|autopart|zerombr|ignoredisk|part|partition|reqpart|logvol|volgroup|raid|btrfs|harddrive|cmdline|text|reboot|poweroff|shutdown|halt|ostreecontainer|ostreesetup|user|rootpw)\b|^[[:space:]]*bootc[[:space:]]+--' "$KS"; then
    falha "$v: o kickstart tem diretiva proibida (linha acima)"
  fi
  ok "$v: o kickstart não escolhe disco nem apaga nada"

  grep -qx "bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry ghcr.io/novasce/novasce-os:stable-$v" "$KS" \
    || falha "$v: falta o bootc switch com a assinatura obrigatória"
  ok "$v: aponta para ghcr.io/novasce/novasce-os:stable-$v com a assinatura obrigatória"

  grep -q "printf 'universalblue\\\\nuniversalblue\\\\n' | mokutil --import \"\$CHAVE_MOK\"" "$KS" \
    || falha "$v: o MOK não está como no ISO do Aurora"
  [ "$(grep -c '^%post' "$KS")" = "$(grep -c '^%end' "$KS")" ] || falha "$v: %post sem %end"
  ok "$v: MOK da Universal Blue como no Aurora"

  if command -v ksvalidator >/dev/null; then
    # Como o builder monta: a cópia da imagem e o switch dele vêm antes do nosso.
    {
      echo "ostreecontainer --url=/run/install/repo/container --transport=oci --no-signature-verification"
      printf '%%post --erroronfail\nbootc switch --mutate-in-place --transport registry ghcr.io/novasce/novasce-os:stable-%s\n%%end\n' "$v"
      cat "$KS"
    } >"$TMP/$v/completo.ks"
    ksvalidator "$TMP/$v/completo.ks" || falha "$v: ksvalidator recusou o kickstart"
    ok "$v: ksvalidator aceita o kickstart montado"
  else
    echo "pula  $v: ksvalidator ausente"
  fi

  P="$TMP/$v/politica.json"
  jq -e '.default == [{"type": "reject"}]' "$P" >/dev/null || falha "política: o padrão não recusa"
  jq -e '.transports.docker["ghcr.io/novasce/novasce-os"] == [{"type": "sigstoreSigned", "keyPath": "/usr/lib/pki/containers/novasce-os.pub", "signedIdentity": {"type": "matchRepository"}}]' "$P" >/dev/null \
    || falha "política: a imagem da casa não exige a assinatura"
  jq -e '.transports.docker | keys == ["ghcr.io/novasce/novasce-os", "quay.io/centos-bootc/bootc-image-builder"]' "$P" >/dev/null \
    || falha "política: aceita mais do que a imagem da casa e o builder"
  ok "$v: a política do pull só aceita a imagem da casa assinada"
done

if bash "$RAIZ/instalador/gerar.sh" --so-config "$TMP/x" outra 2>/dev/null; then
  falha "variante desconhecida passou"
fi
ok "variante desconhecida é recusada"

# --- gerar.sh: o builder, os repositórios e o que o manifesto precisa dizer

GERAR="$RAIZ/instalador/gerar.sh"
# shellcheck disable=SC1090
[[ "$(unset NOVASCE_BIB; source "$GERAR"; echo "$BIB")" =~ ^quay\.io/centos-bootc/bootc-image-builder@sha256:[0-9a-f]{64}$ ]] \
  || falha "o builder não está preso pelo digest"
# shellcheck disable=SC1090
[ "$(export NOVASCE_BIB=quay.io/x/y:z; source "$GERAR"; echo "$BIB")" = quay.io/x/y:z ] || falha "NOVASCE_BIB não vale"
ok "o builder vai pelo digest, e NOVASCE_BIB troca"

if grep -vE '^[[:space:]]*#' "$GERAR" | grep -nE -e '--force-repo|gpgcheck=0|nogpgcheck|no-gpg|insecureAcceptAnything.*IMAGEM|--tls-verify=false'; then
  falha "gerar.sh desliga uma conferência (linha acima)"
fi
ok "nada no gerar.sh desliga conferência de assinatura"

for v in nvidia padrao; do
  # shellcheck disable=SC1090
  (source "$GERAR"; escrever_repositorios "$v" "$TMP/$v")
  C="$TMP/$v/repositorios/Containerfile"
  [ "$(head -n 1 "$C")" = "FROM ghcr.io/novasce/novasce-os:stable-$v" ] || falha "$v: a cópia dos repositórios não parte da imagem da casa"
  # Roda o RUN da receita numa pasta de mentira: aceita os do Fedora e recusa um sem conferência.
  sed -n 's/^RUN //;2,$p' "$C" | sed 's/ \\$//' >"$TMP/$v/run.sh"
  F="$TMP/$v/raiz"
  sed -i "s#/usr/share/dnf5#$F/usr/share/dnf5#g; s#/etc/yum#$F/etc/yum#g" "$TMP/$v/run.sh"
  mkdir -p "$F/usr/share/dnf5/repos.d" "$F/etc/yum.repos.d"
  printf '[fedora]\nenabled=1\ngpgcheck=1\n[fedora-source]\nenabled=0\ngpgcheck=1\n' >"$F/usr/share/dnf5/repos.d/fedora.repo"
  printf '[updates]\nenabled=1\ngpgcheck=1\n' >"$F/usr/share/dnf5/repos.d/fedora-updates.repo"
  printf '[terra]\nenabled=1\ngpgcheck=0\n' | tee "$F/usr/share/dnf5/repos.d/terra.repo" >"$F/etc/yum.repos.d/terra.repo"
  sh "$TMP/$v/run.sh" || falha "$v: a receita dos repositórios não roda"
  [ "$(ls "$F/etc/yum.repos.d")" = "$(printf 'fedora-updates.repo\nfedora.repo')" ] || falha "$v: entrou repositório que não é do Fedora"
  printf '[updates]\nenabled=1\ngpgcheck=1\n[outro]\ngpgcheck=0\n' >"$F/usr/share/dnf5/repos.d/fedora-updates.repo"
  if sh "$TMP/$v/run.sh" >/dev/null 2>&1; then falha "$v: aceitou repositório sem conferir assinatura"; fi
  ok "$v: o builder lê só os repositórios do Fedora, com a assinatura conferida"
done

ID=$(printf 'a%.0s' {1..64})
LINHA="bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry ghcr.io/novasce/novasce-os:stable-padrao"
jq -n --arg id "sha256:$ID" --arg ks "$(printf 'set -e\n%s\n' "$LINHA" | base64 -w0)" '
  {id: "sha256:b", options: {metadata: {"rpm.check_gpg": true}}} as $p
  | {
    pipelines: [
      {name: "build", stages: [{type: "org.osbuild.rpm", options: {gpgkeys: ["-----BEGIN PGP PUBLIC KEY BLOCK-----"]}, inputs: {packages: {references: [$p, $p]}}}]},
      {name: "bootiso-tree", stages: [{type: "org.osbuild.skopeo", inputs: {images: {references: {($id): {name: "x"}}}}}]}
    ],
    sources: {"org.osbuild.inline": {items: {"sha256:c": {encoding: "base64", data: $ks}}}}
  }' >"$TMP/bom.json"
# shellcheck disable=SC1090
manifesto() { (source "$GERAR"; set -e; conferir_manifesto "$1" "$2" "$3") >/dev/null 2>&1; }
manifesto "$TMP/bom.json" "$ID" padrao || falha "manifesto bom recusado"
ok "aceita o manifesto com tudo conferido"
recusa_manifesto() {
  jq "$2" "$TMP/bom.json" >"$TMP/ruim.json"
  if manifesto "$TMP/ruim.json" "$ID" padrao; then falha "aceitou manifesto: $1"; fi
  ok "recusa manifesto: $1"
}
recusa_manifesto "um pacote sem conferir assinatura" 'del(.pipelines[0].stages[0].inputs.packages.references[1].options)'
recusa_manifesto "conferência desligada num pacote" '.pipelines[0].stages[0].inputs.packages.references[0].options.metadata["rpm.check_gpg"] = false'
recusa_manifesto "sem a chave do Fedora" 'del(.pipelines[0].stages[0].options.gpgkeys)'
recusa_manifesto "sem pacote nenhum" '.pipelines[0].stages = []'
recusa_manifesto "sem imagem para instalar" '.pipelines[1].stages = []'
recusa_manifesto "sem o kickstart da casa" '.sources["org.osbuild.inline"].items = {}'
if manifesto "$TMP/bom.json" "${ID/a/b}" padrao; then falha "aceitou outra imagem no lugar da casa"; fi
ok "recusa manifesto: instala outra imagem"
if manifesto "$TMP/bom.json" "$ID" nvidia; then falha "aceitou o kickstart da outra variante"; fi
ok "recusa manifesto: kickstart da outra variante"

# --- gravar-pendrive.sh: quem pode ser apagado

# shellcheck disable=SC1091
source "$RAIZ/instalador/gravar-pendrive.sh"
set +e

# Um notebook com o disco do sistema cifrado, um disco USB com o sistema montado,
# o Kingston de 62 GB montado pelo KDE e um pendrive pequeno.
lsblk() {
  cat <<'JSON'
{"blockdevices": [
  {"name": "nvme0n1", "size": 512110190592, "type": "disk", "tran": "nvme", "rm": false, "model": "Samsung", "mountpoints": [null],
   "children": [
     {"name": "nvme0n1p1", "size": 629145600, "type": "part", "tran": null, "rm": false, "model": null, "mountpoints": ["/boot/efi"]},
     {"name": "nvme0n1p3", "size": 510000000000, "type": "part", "tran": null, "rm": false, "model": null, "mountpoints": [null],
      "children": [{"name": "luks-abc", "size": 509000000000, "type": "crypt", "tran": null, "rm": false, "model": null, "mountpoints": ["/sysroot", "/var"]}]}
   ]},
  {"name": "sda", "size": 1000204886016, "type": "disk", "tran": "usb", "rm": false, "model": "Externo", "mountpoints": [null],
   "children": [{"name": "sda1", "size": 1000204000000, "type": "part", "tran": null, "rm": false, "model": null, "mountpoints": ["/var/home"]}]},
  {"name": "sdb", "size": 62008590336, "type": "disk", "tran": "usb", "rm": true, "model": "DataTraveler 3.0", "mountpoints": [null],
   "children": [{"name": "sdb1", "size": 7870000000, "type": "part", "tran": null, "rm": true, "model": null, "mountpoints": ["/run/media/eduardo/Aurora"]}]},
  {"name": "sdc", "size": 8004304896, "type": "disk", "tran": "usb", "rm": true, "model": "Pequeno", "mountpoints": [null]},
  {"name": "sr0", "size": 1073741312, "type": "rom", "tran": "sata", "rm": true, "model": "DVD", "mountpoints": [null]}
]}
JSON
}

ISO=8500000000
recusa() {
  local nome=$1 motivo=$2
  if validar_aparelho "$nome" "$ISO" 2>/dev/null; then falha "aceitou $nome ($motivo)"; fi
  ok "recusa $nome: $motivo"
}
recusa nvme0n1 "disco do sistema, cifrado"
recusa sda "disco USB com o sistema montado"
recusa sdb1 "partição, não o aparelho"
recusa sdc "pequeno demais para o ISO"
recusa sr0 "não é disco"
recusa sdz "não existe"
recusa "" "vazio"
recusa "sdb; rm" "nome com outros caracteres"
validar_aparelho sdb "$ISO" || falha "recusou o Kingston"
ok "aceita sdb: o Kingston no USB, montado só em /run/media"

perguntar() { printf '%s' "$RESPOSTA"; }
RESPOSTA="APAGAR sdb"; confirmar sdb 2>/dev/null || falha "frase certa recusada"
ok "confirma com a frase exata"
for RESPOSTA in "apagar sdb" "APAGAR sdc" "sim" ""; do
  if confirmar sdb 2>/dev/null; then falha "aceitou a frase '$RESPOSTA'"; fi
done
ok "recusa frase diferente, outro aparelho e sim"

mkdir -p "$TMP/isos"
: >"$TMP/isos/novasce-os-2026.10.29.1-nvidia.iso"
: >"$TMP/isos/novasce-os-2026.10.29.1-padrao.iso"
SAIDA="$TMP/isos"
RESPOSTA=2
[ "$(escolher_iso 2>/dev/null)" = "$TMP/isos/novasce-os-2026.10.29.1-padrao.iso" ] || falha "o número 2 não escolheu o padrão"
ok "escolhe o ISO pelo número da lista"
for RESPOSTA in 0 3 x ""; do
  if escolher_iso >/dev/null 2>&1; then falha "aceitou o número '$RESPOSTA'"; fi
done
ok "recusa número fora da lista"
SAIDA="$TMP/vazia"
if escolher_iso >/dev/null 2>&1; then falha "escolheu sem ISO"; fi
ok "sem ISO, pede para gerar antes"
