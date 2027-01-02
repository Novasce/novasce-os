#!/usr/bin/bash
# Vai e volta de versão duas vezes numa máquina virtual, com o bootc, o rpm-ostree, o uupd e o SELinux de
# verdade, e o novasce-helper deste repositório por cima da imagem publicada (docs/voltar-versao.md). Também liga
# na outra versão por fora dos Ajustes, pelo terminal e pelo menu de ligar, e confere que nenhuma conta some.
# Precisa de root, podman, buildah, qemu com KVM, OVMF e uns 60 GB livres. Não publica nada: o registro é local.
#   sudo bash tests/volta-vm.sh
set -euo pipefail

BASE=${BASE:-ghcr.io/novasce/novasce-os:stable-padrao}
REPO=$(cd "$(dirname "$0")/.." && pwd)
T=${T:-/var/tmp/volta-vm}
V1=2026.1.3.1 V2=2026.1.10.1 V3=2026.1.17.1
LOCAL=localhost:5000/novasce:teste
falhas=0

passo() { printf '\n== %s\n' "$*"; }
confere() {
  local nome=$1
  shift
  if "$@" >/dev/null 2>&1; then echo "ok    $nome"; else
    echo "FALHA $nome"
    falhas=$((falhas + 1))
  fi
}

mkdir -p "$T"
[ -e "$T/chave" ] || ssh-keygen -q -t ed25519 -N '' -f "$T/chave"
na() { ssh -q -i "$T/chave" -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 root@127.0.0.1 "$@"; }
confere_na() { confere "$1" na "$2"; }

passo "O ajudante, compilado sobre a mesma base"
podman build -q -t volta-apps -f - "$REPO" <<EOF
FROM $BASE
# Um espelho do Fedora no meio de uma troca entrega índice que não confere: tenta de novo, do zero.
RUN for i in 1 2 3; do dnf5 install -y --setopt=install_weak_deps=False rust cargo gcc && break; dnf5 clean all; sleep 20; done \\
 && command -v cargo gcc && mkdir -p /var/roothome
COPY rust /src
RUN cd /src && cargo build --release --locked -p novasce-helper -p novasce-sinal && install -D -t /out target/release/novasce-helper target/release/novasce-sinal
EOF

passo "Três versões: a de antes ($V1), a nova ($V2) e uma que sai depois ($V3)"
# A de antes não tem a cara nova. A política é a da casa, com o registro local a mais, que não assina.
LIVRE='[{"type":"insecureAcceptAnything"}]'
for v in $V1 $V2 $V3; do
  extra=true
  [ "$v" = "$V1" ] && extra="rm -rf /usr/bin/novasce-cara /usr/share/plasma/wallpapers/com.novasce.entrada"
  podman build -q -t "volta:$v" --label org.opencontainers.image.version="$v" -f - "$REPO" <<EOF
FROM $BASE
COPY --from=volta-apps /out/novasce-helper /usr/libexec/novasce/novasce-helper
COPY --from=volta-apps /out/novasce-sinal /usr/bin/novasce-sinal
COPY system_files/usr/lib/systemd/system/novasce-sinal-minuto.service /usr/lib/systemd/system/
COPY system_files/usr/lib/systemd/system/novasce-versao.service system_files/usr/lib/systemd/system/novasce-versao-desligar.service /usr/lib/systemd/system/
COPY system_files/usr/lib/systemd/system/uupd.service.d/50-novasce-versao.conf /usr/lib/systemd/system/uupd.service.d/
COPY system_files/usr/lib/tmpfiles.d/novasce-versao.conf /usr/lib/tmpfiles.d/
RUN systemctl enable sshd.service novasce-versao.service novasce-versao-desligar.service && systemctl set-default multi-user.target \
 && systemctl disable uupd.timer && $extra \
 && jq '.transports.docker["10.0.2.2:5000"] = $LIVRE | .transports["containers-storage"][""] = $LIVRE' /etc/containers/policy.json >/tmp/p \
 && cat /tmp/p >/etc/containers/policy.json \
 && printf '[[registry]]\nlocation="10.0.2.2:5000"\ninsecure=true\n' >/etc/containers/registries.conf.d/99-volta.conf \
 && echo "$v" >/usr/share/novasce/volta-vm
EOF
done

passo "Registro local e disco"
podman rm -f registro >/dev/null 2>&1 || true
podman run -d --name registro -p 5000:5000 docker.io/library/registry:2 >/dev/null
# Sem comprimir: as camadas ficam com o mesmo nome que têm no disco, e a máquina só baixa o que mudou.
publica() { buildah push -q --disable-compression --tls-verify=false "volta:$1" "docker://$LOCAL"; }
publica $V1
rm -f "$T/disco.raw"
truncate -s 40G "$T/disco.raw"
podman run --rm --privileged --pid=host --security-opt label=type:unconfined_t -v /dev:/dev \
  -v /var/lib/containers:/var/lib/containers -v "$T:/vm" "volta:$V1" \
  bootc install to-disk --via-loopback --generic-image --filesystem btrfs --wipe --skip-fetch-check \
  --target-imgref 10.0.2.2:5000/novasce:teste --root-ssh-authorized-keys /vm/chave.pub \
  --karg console=ttyS0,115200n8 --karg plymouth.enable=0 /vm/disco.raw

passo "Ligar"
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$T/vars.fd"
qemu-system-x86_64 -enable-kvm -cpu host -smp "$(nproc)" -m 6G -machine q35 -display none \
  -serial "file:$T/serial.log" -pidfile "$T/pid" -daemonize \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive "if=pflash,format=raw,file=$T/vars.fd" \
  -drive "file=$T/disco.raw,format=raw,if=virtio,cache=unsafe" \
  -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22
fim() {
  [ "$falhas" -eq 0 ] || tail -n 60 "$T/serial.log" || true
  kill "$(cat "$T/pid")" 2>/dev/null || true
  podman rm -f registro >/dev/null 2>&1 || true
}
trap fim EXIT

# Espera a máquina atender com outro número de partida: o ssh ainda responde enquanto ela desliga.
partida=
espera_ligar() {
  local i agora
  for i in $(seq 1 120); do
    agora=$(na cat /proc/sys/kernel/random/boot_id 2>/dev/null || true)
    if [ -n "$agora" ] && [ "$agora" != "$partida" ]; then
      partida=$agora
      na timeout 90 systemctl is-system-running --wait >/dev/null 2>&1 || true
      echo "ligou em $(na cat /usr/share/novasce/volta-vm), depois de $((i * 5)) s ou menos"
      return 0
    fi
    sleep 5
  done
  echo "A máquina não ligou."
  falhas=$((falhas + 1))
  exit 1
}
reiniciar() { na systemctl reboot || true; espera_ligar; }
ordem() { na rpm-ostree status --json | jq -r '[.deployments[] | .version + (if .staged then "*" else "" end)] | join(" ")'; }
confere_ordem() {
  local agora
  agora=$(ordem)
  confere "$1: $agora" test "$agora" = "$2"
}
ligada() { confere "ligada em $1" test "$(na cat /usr/share/novasce/volta-vm)" = "$1"; }
pede() { na PKEXEC_UID=1000 /usr/libexec/novasce/novasce-helper versao "$1" | tee /dev/stderr; }
busca() {
  na 'uupd --json --log-level debug --disable-module-flatpak --disable-module-brew --disable-module-distrobox' >"$T/uupd.log" 2>&1 || true
  grep -o '"disabled_by_config":[a-z]*' "$T/uupd.log" || true
  grep -iE 'module_fail|"level":"ERROR"' "$T/uupd.log" | cut -c1-600 || true
}

espera_ligar
ligada $V1
na 'bootc --version; rpm-ostree --version | head -2; uupd --version; getenforce; systemctl cat uupd.service | grep ExecStart='
confere_na "só a versão em uso: recusa" "! /usr/libexec/novasce/novasce-helper versao voltar"
na '/usr/libexec/novasce/novasce-helper versao voltar' || true

passo "Sai a $V2, e a máquina atualiza pelo uupd"
publica $V2
busca
confere_ordem "preparada" "$V2* $V1"
[ "$falhas" -eq 0 ] || exit 1
reiniciar
ligada $V2
confere_ordem "depois de atualizar" "$V2 $V1"

passo "Uso depois da atualização: conta, senha, rede, papel e a cara nova numa conta fechada"
na 'useradd -m -G wheel ana && useradd -m bia && echo "bia:cata-vento-7" | chpasswd && echo oi > /home/bia/arquivo.txt
  mkdir -p /etc/novasce && echo notebook > /etc/novasce/papel
  printf "[connection]\nid=casa\ntype=wifi\n[wifi]\nssid=casa\n" > /etc/NetworkManager/system-connections/casa.nmconnection
  chmod 600 /etc/NetworkManager/system-connections/casa.nmconnection
  runuser -u bia -- mkdir -p /home/bia/.local/state/novasce/cara/antes
  echo "{\"havia\":[],\"quando\":0}" | runuser -u bia -- tee /home/bia/.local/state/novasce/cara/antes/guardado.json >/dev/null'
SENHA=$(na "getent shadow bia")
confere_na "quem não administra não passa pelo polkit" "! runuser -u bia -- sh -c 'pkcheck --action-id com.novasce.helper --process \$\$'"
confere_na "sem ser root, o ajudante recusa" "! runuser -u bia -- /usr/libexec/novasce/novasce-helper versao voltar"

for volta in 1 2; do
  passo "Volta $volta: pedir, pedir de novo, desistir e pedir outra vez"
  if [ $volta = 2 ]; then
    publica $V3
    busca
    confere_ordem "com uma nova preparada" "$V3* $V2 $V1"
  fi
  pede voltar
  confere_ordem "pedida, e a preparada saiu" "$V1 $V2"
  pede voltar
  confere_ordem "pedir de novo não desfaz" "$V1 $V2"
  pede deixar
  confere_ordem "deixar como está" "$V2 $V1"
  confere_na "a busca volta a valer" "test ! -e /etc/uupd/novasce-segura.json && test ! -e /var/lib/novasce-versao/segura.json"
  pede voltar
  reiniciar
  ligada $V1
  confere "a senha é a de agora" test "$(na 'getent shadow bia')" = "$SENHA"
  confere_na "a marca do SELinux no shadow" "ls -Z /etc/shadow | grep -q :shadow_t:"
  confere_na "nada fora do lugar para o SELinux no que foi levado" "test -z \"\$(restorecon -nv /etc/passwd /etc/shadow /etc/group /etc/gshadow /etc/novasce/papel /etc/NetworkManager/system-connections/casa.nmconnection)\""
  confere_na "contas, arquivos, papel e rede" "id ana && test \$(cat /home/bia/arquivo.txt) = oi && grep -qx notebook /etc/novasce/papel && test \$(stat -c %a /etc/NetworkManager/system-connections/casa.nmconnection) = 600"
  confere_na "bia entra com a senha dela" "runuser -u ana -- sh -c 'echo cata-vento-7 | su bia -c id' | grep -q '(bia)'"
  confere_na "a cara nova da conta fechada desligou" "test -e /home/bia/.local/state/novasce/cara/ultima && test ! -e /home/bia/.local/state/novasce/cara/antes"
  confere_na "a conferência ao ligar deu certo" "systemctl show novasce-versao.service -p Result --value | grep -qx success && test -s /var/lib/novasce-versao/segura.json"
  confere_na "qualquer conta lê o registro da volta" "runuser -u bia -- cat /var/lib/novasce-versao/segura.json"
  confere_na "qualquer conta lê as peças da outra versão" "runuser -u bia -- sh -c 'ls /sysroot/ostree/deploy/*/deploy/*/usr/lib/systemd/system/novasce-versao.service | grep -q .'"
  publica $V3
  busca
  confere_ordem "a busca automática não traz a nova" "$V1 $V2"

  passo "Ida $volta"
  pede ir
  confere_ordem "pedida" "$V2 $V1"
  reiniciar
  ligada $V2
  confere_na "a busca se soltou sozinha" "test ! -e /etc/uupd/novasce-segura.json && test ! -e /etc/uupd/config.json && test ! -e /var/lib/novasce-versao/segura.json"
  confere "contas de volta do outro lado" test "$(na 'getent shadow bia')" = "$SENHA"
done

em_dia() { confere "contas em dia: $1" test "$(na 'jq -r .versao /var/lib/novasce-versao/contas.json')" = "$1"; }
# O menu de ligar: a segunda da lista, só desta vez, sem trocar a ordem. Aqui ninguém aperta tecla: o GRUB lê a
# escolha do grubenv, e ela sai dele logo depois.
GRUBENV=/boot/grub2/grubenv
pelo_menu() {
  na "mount -o remount,rw /boot; test -s $GRUBENV || grub2-editenv $GRUBENV create; grub2-editenv $GRUBENV set default=1; grub2-editenv $GRUBENV list" || true
  reiniciar
  na "mount -o remount,rw /boot; grub2-editenv $GRUBENV unset default" || true
}
SEGURADA='test -e /etc/uupd/novasce-segura.json && jq -e .modules.system.disable /etc/uupd/config.json'

passo "Por fora dos Ajustes, pelo terminal: conta criada e senha trocada na nova não somem"
na 'useradd -m cris && echo "bia:outra-senha-8" | chpasswd'
SENHA=$(na "getent shadow bia")
na 'bootc rollback'
reiniciar
ligada $V1
confere_na "a de antes ligou com as contas da última vez" "! id cris"
em_dia $V2
confere_na "a busca se segura, para não levar a conta embora" "$SEGURADA"
pede ir
reiniciar
ligada $V2
confere_na "a conta criada na nova continua lá" "id cris"
confere "a senha trocada na nova continua valendo" test "$(na 'getent shadow bia')" = "$SENHA"
confere_na "e a busca se soltou" "test ! -e /etc/uupd/novasce-segura.json"

passo "Por fora dos Ajustes, pelo menu de ligar: Deixar como está segura a busca, e nada some"
pelo_menu
ligada $V1
confere_ordem "escolhida no menu, sem trocar a ordem" "$V2 $V1"
em_dia $V2
pede deixar
confere_ordem "deixar como está" "$V1 $V2"
confere_na "a busca ficou segurada" "$SEGURADA"
pelo_menu
ligada $V2
em_dia $V2
confere_na "contas da nova no lugar" "id cris"
pede deixar
confere_ordem "fica na nova" "$V2 $V1"
confere_na "na nova a busca vale" "test ! -e /etc/uupd/novasce-segura.json"

passo "Pelos Ajustes, com uma conta criada depois do pedido; e a volta à nova por fora"
pede voltar
na 'useradd -m dora && echo "bia:terceira-senha-9" | chpasswd'
SENHA=$(na "getent shadow bia")
reiniciar
ligada $V1
em_dia $V1
confere_na "a conta criada entre o pedido e o reinício foi junto" "id cris && id dora"
confere "a senha trocada entre o pedido e o reinício foi junto" test "$(na 'getent shadow bia')" = "$SENHA"
confere_na "a marca do SELinux no shadow levado ao desligar" "ls -Z /etc/shadow | grep -q :shadow_t:"
na 'useradd -m eva'
na 'bootc rollback'
reiniciar
ligada $V2
em_dia $V1
confere_na "a nova ligou sem a conta criada na de antes" "! id eva"
pede voltar
reiniciar
ligada $V1
confere_na "a conta criada na de antes continua lá" "id eva && id dora && id cris"
pede ir
reiniciar
ligada $V2
em_dia $V2
confere_na "e pelos Ajustes ela vai junto" "id eva && id dora && id cris"

passo "A conferência que falha ao ligar tenta de novo sozinha"
na 'mkdir -p /run/systemd/system/novasce-versao.service.d
  printf "[Service]\nExecStartPre=/usr/bin/mkdir /run/falhou-uma-vez\nExecStartPre=/usr/bin/rmdir /run/nao-existe\nRestartSec=2\n" > /run/systemd/system/novasce-versao.service.d/teste.conf
  systemctl daemon-reload; systemctl restart --no-block novasce-versao.service; sleep 1
  rm -r /run/systemd/system/novasce-versao.service.d; systemctl daemon-reload; sleep 40'
confere_na "falhou e se acertou" "test -d /run/falhou-uma-vez && systemctl show novasce-versao.service -p Result --value | grep -qx success && test \$(systemctl show novasce-versao.service -p NRestarts --value) -ge 1"

passo "O sinal de minuto em minuto na caixa dele, sem o /sysroot e o /ostree, com um Tenancy de mentira"
na 'cat > /run/tenancy.py' <<'EOF'
from http.server import BaseHTTPRequestHandler, HTTPServer
class T(BaseHTTPRequestHandler):
    def do_POST(self):
        corpo = self.rfile.read(int(self.headers["Content-Length"]))
        open("/run/chegou", "ab").write(self.path.encode() + b" " + corpo + b"\n")
        self.send_response(204)
        self.end_headers()
HTTPServer(("127.0.0.1", 8099), T).serve_forever()
EOF
na 'echo sede >/etc/novasce/papel; mkdir -p -m 700 /var/lib/novasce
  printf "tenancy_api = \"http://127.0.0.1:8099\"\n" >/etc/novasce/config.toml
  (umask 077; echo "{\"machineId\":\"m1\",\"machineToken\":\"nvos_m_teste\"}" >/var/lib/novasce/maquina.json)
  systemd-run -q --unit=tenancy-falso python3 /run/tenancy.py; sleep 2; systemctl start novasce-sinal-minuto.service; sleep 10
  systemctl --no-pager status novasce-sinal-minuto.service | head -15; journalctl -b --no-pager | grep -i "avc.*denied" | tail -5
  cat /run/novasce-sinal-minuto/estado.json' || true
confere_na "a foto chega, com a saúde da máquina" "grep '^/os/machine/sessoes ' /run/chegou | sed 's/^[^ ]* //' | jq -es '.[0].saude | .memTotalMb > 0 and .discoLivreGb > 0'"
confere_na "e o dia dela logo depois, mesmo vazio" "grep -qx '/os/machine/dia {\"sessoes\":\[\]}' /run/chegou"
# Daqui de fora, a máquina inteira como o serviço a vê.
VE="/proc/\$(systemctl show novasce-sinal-minuto.service -p MainPID --value)/root"
confere_na "ele lê o token" "test -s $VE/var/lib/novasce/maquina.json"
confere_na "fora da caixa, o /sysroot tem as versões" "ls /sysroot/ostree/deploy /ostree/deploy"
confere_na "na caixa, o /sysroot está vazio" "test -d $VE/sysroot && test -z \"\$(ls -A $VE/sysroot)\""
confere_na "e o /ostree não leva a lugar nenhum" "! ls $VE/ostree/deploy"
# A mesma caixa, com outro programa dentro: o que ele consegue ler de verdade, com os poderes que tem.
# shellcheck disable=SC2016 # os $$ são do systemd, lá dentro
na 'sed -e "/^ExecCondition=/d; /^Restart/d; /^WatchdogSec=/d; s/^Type=.*/Type=oneshot/; s/^RuntimeDirectory=.*/RuntimeDirectory=caixa/" \
  -e "s#^ExecStart=.*#ExecStart=/usr/bin/bash -c \"for f in /var/lib/novasce/maquina.json /etc/shadow /etc/gshadow /etc/ssh/sshd_config /etc/NetworkManager/system-connections/casa.nmconnection; do test -s \$\$f \&\& head -c1 \$\$f >/dev/null \&\& echo \$\$f; done >/run/caixa/le; chmod 644 /etc/shadow \&\& echo chmod >>/run/caixa/le; true\"#" \
  /usr/lib/systemd/system/novasce-sinal-minuto.service >/run/systemd/system/caixa.service
  systemctl daemon-reload; systemctl start caixa.service; cat /run/caixa/le' || true
confere_na "dentro da caixa se lê o token, e não o shadow, a chave de SSH nem a senha de Wi-Fi" "grep -qx /var/lib/novasce/maquina.json /run/caixa/le && ! grep -v -x -e /var/lib/novasce/maquina.json -e /etc/gshadow /run/caixa/le"
# O gshadow se lê nesta imagem, e o SELinux não deixa cobrir. Ele só tem nomes de grupo: nenhum tem senha.
na 'stat -c "%a %U %n" /etc/shadow /etc/gshadow'
confere_na "nenhum grupo tem senha" "! cut -d: -f2 /etc/gshadow | grep -v -x -e '' -e '!' -e '!!' -e '*' -e '!\*'"
na 'systemctl stop novasce-sinal-minuto.service tenancy-falso.service; rm /etc/novasce/config.toml /var/lib/novasce/maquina.json; echo notebook >/etc/novasce/papel' || true

passo "Soltar sem trocar de versão, e o prazo: na que tem esta tela, só onde ninguém vê o lembrete, e na que não tem"
pede voltar
reiniciar
ligada $V1
VELHA='jq ".desde -= 15 * 86400" /var/lib/novasce-versao/segura.json >/tmp/s && cat /tmp/s >/var/lib/novasce-versao/segura.json; systemctl reset-failed uupd.service; systemctl start uupd.service'
na "$VELHA" || true
confere_na "na de uma pessoa, a busca espera alguém decidir" "$SEGURADA"
na "echo sede >/etc/novasce/papel; systemctl reset-failed uupd.service; systemctl start uupd.service" || true
confere_na "na Sala, passados 14 dias, a busca se solta sozinha" "test ! -e /etc/uupd/novasce-segura.json && test ! -e /var/lib/novasce-versao/segura.json"
pede ir
pede deixar
confere_na "segurada de novo" "$SEGURADA"
# Daqui em diante, como a versão que não tem esta tela: sem a conferência antes da busca.
na 'echo notebook >/etc/novasce/papel; mkdir -p /etc/systemd/system/uupd.service.d && ln -s /dev/null /etc/systemd/system/uupd.service.d/50-novasce-versao.conf'
na "mkdir -p /etc/systemd/system/uupd.service.d && cat > /etc/systemd/system/uupd.service.d/50-novasce-segura.conf" <<<"$(sed -n '/^const PRAZO_TEXTO/,/^";/p' "$REPO/rust/crates/novasce-helper/src/versao.rs" | sed '1s/.*"//;$d')"
na 'systemctl daemon-reload; touch -d "-13 days" /etc/uupd/config.json; systemctl reset-failed uupd.service; systemctl start uupd.service' || true
confere_na "antes do prazo segue segurada" "test -e /etc/uupd/config.json"
na 'touch -d "-15 days" /etc/uupd/config.json; systemctl reset-failed uupd.service; systemctl start uupd.service' || true
confere_na "passado o prazo, solta" "test ! -e /etc/uupd/config.json"
pede soltar
busca
confere "solta, a mais nova chega" sh -c "echo '$(ordem)' | grep -q '^$V3\*'"
reiniciar
ligada $V3
confere_na "a versão seguinte nasce sem nada segurado" "test ! -e /etc/uupd/novasce-segura.json && test ! -e /etc/systemd/system/uupd.service.d/50-novasce-segura.conf"

echo
if [ "$falhas" -eq 0 ]; then echo "Foi e voltou duas vezes. Tudo certo."; else
  echo "$falhas conferência(s) falharam."
  exit 1
fi
