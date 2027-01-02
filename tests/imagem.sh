#!/usr/bin/bash
# Confere a imagem montada. Roda DENTRO da imagem, no CI (workflow build):
#   podman run --rm --entrypoint /usr/bin/bash -v "$PWD:/repo:ro" novasce-os:nvidia /repo/tests/imagem.sh nvidia
# Cada linha diz ok ou FALHA. Sai com erro se alguma falhar.
set -uo pipefail

VARIANTE=${1:?passe a variante: nvidia ou padrao}
REPO=${REPO:-/repo}
falhas=0

conferir() {
  local nome=$1
  shift
  if "$@" >/dev/null 2>&1; then
    printf 'ok    %s\n' "$nome"
  else
    printf 'FALHA %s\n' "$nome"
    falhas=$((falhas + 1))
  fi
}

PERFIL=/usr/share/kde-settings/kde-profile/default/xdg
LNF=/usr/share/plasma/look-and-feel/com.novasce.desktop
TEMA=/usr/share/plymouth/themes/novasce
KVER=$(rpm -q --queryformat '%{evr}.%{arch}' kernel-core)

echo "== Nome e versão"
conferir "os-release diz Novasce OS" grep -qx 'NAME="Novasce OS"' /usr/lib/os-release
conferir "os-release mantém ID=aurora" grep -qx 'ID=aurora' /usr/lib/os-release
conferir "IMAGE_VERSION no formato AAAA.MM.DD.N" grep -qE '^IMAGE_VERSION="[0-9]{4}\.[0-9]{2}\.[0-9]{2}\.[0-9]+"$' /usr/lib/os-release
conferir "variante gravada" grep -qx "$VARIANTE" /usr/share/novasce/variante
conferir "image-info aponta para a Novasce" jq -e '."image-ref" == "ostree-image-signed:docker://ghcr.io/novasce/novasce-os"' /usr/share/ublue-os/image-info.json
conferir "Sobre este sistema" grep -qx 'Name=Novasce OS' "$PERFIL/kcm-about-distrorc"

echo "== Marca"
conferir "papel de parede 16:9" test -s /usr/share/wallpapers/Novasce/contents/images/3840x2160.png
conferir "papel de parede 16:10" test -s /usr/share/wallpapers/Novasce/contents/images/3840x2400.png
conferir "o papel do Aurora aponta para o da Novasce" test "$(readlink /usr/share/wallpapers/Aurora)" = Novasce
conferir "conta nova nasce com o papel da Novasce" grep -qx 'Image=Novasce' "$LNF/contents/defaults"
conferir "conta que já existia ganha o papel da Novasce" grep -q 'wallpapers/Novasce' /usr/share/plasma/shells/org.kde.plasma.desktop/contents/updates/91-novasce-papel-de-parede.js
conferir "logo teal do menu" grep -q 'fill="#00666C"' /usr/share/icons/hicolor/scalable/apps/novasce-logo.svg
conferir "ícone start-here é o cata-vento" grep -q 'fill="#00666C"' /usr/share/icons/hicolor/scalable/places/distributor-logo-symbolic.svg
conferir "fonte Inter instalada" sh -c 'fc-list : family | grep -qE "^Inter(,|\$)"'

echo "== Boot"
conferir "tema de boot é o novasce" grep -qx 'Theme=novasce' /etc/plymouth/plymouthd.conf
conferir "plugin script instalado" test -f /usr/lib64/plymouth/script.so
for peca in catavento trilho linha ponto nome pedido; do
  conferir "boot: $peca.png" test -s "$TEMA/$peca.png"
done
conferir "initramfs leva o tema" sh -c "lsinitrd /usr/lib/modules/$KVER/initramfs.img | grep -q 'usr/share/plymouth/themes/novasce/novasce.script'"

echo "== Área de trabalho"
conferir "look-and-feel Novasce" test -f "$LNF/metadata.json"
conferir "abertura com a linha pelo stage" grep -q 'stage / 6' "$LNF/contents/splash/Splash.qml"
conferir "abertura não gira" sh -c "! grep -q RotationAnimator $LNF/contents/splash/Splash.qml"
conferir "abertura com o cata-vento" test -s "$LNF/contents/splash/images/catavento.svgz"
conferir "layout B com menu global" grep -q 'org.kde.plasma.appmenu' "$LNF/contents/layouts/org.kde.plasma.desktop-layout.js"
conferir "perfil usa o look-and-feel Novasce" grep -qx 'LookAndFeelPackage=com.novasce.desktop' "$PERFIL/kdeglobals"
conferir "perfil claro com destaque teal" grep -qx 'AccentColor=0,102,108' "$PERFIL/kdeglobals"
conferir "perfil traz as cores do esquema" grep -q '^\[Colors:Selection\]' "$PERFIL/kdeglobals"
conferir "abertura Novasce no perfil" grep -qx 'Theme=com.novasce.desktop' "$PERFIL/ksplashrc"
conferir "bloqueio com o papel teal" grep -q 'wallpapers/Novasce' "$PERFIL/kscreenlockerrc"
conferir "login com o papel teal" grep -q 'wallpapers/Novasce' /usr/lib/plasmalogin/defaults.conf
conferir "esquema Novasce Claro" grep -qx 'Name=Novasce Claro' /usr/share/color-schemes/NovasceClaro.colors
conferir "esquema Novasce Grafite" grep -qx 'BackgroundNormal=30,30,32' /usr/share/color-schemes/NovasceGrafite.colors
for esquema in NovasceClaro NovasceGrafite; do
  conferir "$esquema sem o nome traduzido do Breeze" sh -c "! grep -q '^Name\[' /usr/share/color-schemes/$esquema.colors"
done

echo "== Cara nova (vem desligada)"
conferir "comando da cara nova roda" /usr/bin/novasce-cara --help
while read -r peca; do
  conferir "peça: $peca" test -e "/usr/share/$peca"
done <"$REPO/cara-nova/pecas.txt"
# Os avisos e o "Ao lado" usam estes pedaços do Plasma e do KWin: se um mudar de nome, a montagem para aqui.
QML=/usr/lib64/qt6/qml/org/kde
for modulo in notificationmanager plasma/clock taskmanager layershell plasma/workspace/dbus; do
  conferir "módulo do Plasma: $modulo" test -f "$QML/$modulo/qmldir"
done
for nome in notificationsInhibitedUntil historyBlacklistedApplications invokeDefaultAction ExpiredRole CriticalUrgency; do
  conferir "servidor de avisos do Plasma tem $nome" sh -c "grep -rqs $nome $QML/notificationmanager"
done
conferir "o não perturbe se desfaz pelo kwriteconfig6" test -x /usr/bin/kwriteconfig6
conferir "\"Ao lado\" vem desligado" sh -c "! grep -rqs aoladoEnabled=true /etc/xdg $LNF $PERFIL"
for s in vert frag; do
  conferir "shader compilado: fita.$s.qsb" test -s "/usr/share/plasma/wallpapers/com.novasce.frequencia/contents/ui/fita.$s.qsb"
done
conferir "ícones da casa: todos os nomes ligados, e os do KDE continuam do KDE" python3 -I "$REPO/cara-nova/icones/nomes.py" --conferir /usr/share/icons/novasce-cara-nova
# O localizador do próprio KDE, com a conta usando o tema: o nosso, o que continua do Breeze e o que é de outra empresa.
casa_icones=$(mktemp -d)
printf '[Icons]\nTheme=novasce-cara-nova\n' >"$casa_icones/kdeglobals"
for par in folder-downloads:novasce-cara-nova/places user-trash-full:novasce-cara-nova/places application-pdf:novasce-cara-nova/mimetypes \
  network-wireless-connected-80-limited-symbolic:novasce-cara-nova/status battery-050-charging-symbolic:novasce-cara-nova/status \
  org.kde.dolphin:novasce-cara-nova/apps preferences-system-network:novasce-cara-nova/kde edit-copy:breeze/actions novasce-whatsapp:hicolor/; do
  conferir "o KDE acha ${par%%:*} em ${par#*:}" sh -c "XDG_CONFIG_HOME=$casa_icones QT_QPA_PLATFORM=offscreen kiconfinder6 ${par%%:*} | grep '/${par#*:}'"
done
for letra in 'Inter Tight' 'Instrument Serif'; do
  conferir "letra instalada: $letra" sh -c "fc-list : family | grep -q '^$letra'"
done
for licenca in InterTight-OFL.txt InstrumentSerif-OFL.txt; do
  conferir "licença da letra: $licenca" grep -q 'SIL Open Font License' "/usr/share/fonts/novasce-cara-nova/$licenca"
done
conferir "nenhuma letra sem licença na imagem" sh -c "! fc-list : family | grep -qi helonik"
conferir "conta nova segue na mesa de hoje" sh -c "! grep -rqs -e com.novasce.frequencia -e NovasceCaraNova -e com.novasce.caranova -e Theme=novasce-cara-nova $LNF $PERFIL /etc/xdg"
for peca in catavento trilho linha ponto branco ligando versao desligando reiniciando titulo campo caps errada errada-caps vazia; do
  conferir "ligar da cara nova: $peca.png" test -s "/usr/share/plymouth/themes/novasce-cara-nova/$peca.png"
done
conferir "aviso da versão nova na tela de ligar" systemctl is-enabled novasce-ligar-versao.service
# A tranca da casa cai na do KDE quando falha, então o arquivo dela tem de estar onde a porta procura.
conferir "a tela de trancar do KDE está onde a da casa procura" test -s /usr/share/plasma/shells/org.kde.plasma.desktop/contents/lockscreen/LockScreen.qml
conferir "a tranca da casa vem desligada" sh -c "! grep -rqs com.novasce.tranca /etc/systemd /usr/lib/systemd /etc/xdg /etc/environment $PERFIL"
conferir "ligar da cara nova vem desligado" sh -c "! grep -q novasce-cara-nova /etc/plymouth/plymouthd.conf"
# O que o `novasce-cara entrada ligar` grava: o nome do fundo no plasmalogin.conf e a chave em /etc/novasce.
conferir "entrar da cara nova vem desligado" sh -c "! grep -rqs -e com.novasce.frequencia -e com.novasce.entrada /etc/plasmalogin.conf /etc/plasmalogin.conf.d /usr/lib/plasmalogin && test ! -e /etc/novasce/entrada-cara-nova"

echo "== Apps"
conferir "novasce-sinal roda" /usr/bin/novasce-sinal --version
conferir "URL da Sala vem da config" test "$(/usr/bin/novasce-sinal url sala)" = "https://tenancy.novasce.com/sala"
conferir "novasce-helper roda" /usr/libexec/novasce/novasce-helper --help
conferir "Preparar instalado" test -x /usr/bin/novasce-preparar
conferir "Preparar acha todas as bibliotecas" sh -c '! ldd /usr/bin/novasce-preparar | grep -q "not found"'
for f in /usr/share/applications/novasce-*.desktop /etc/xdg/autostart/novasce-*.desktop /usr/share/novasce/sede/novasce-voltar-a-sede.desktop; do
  conferir "atalho válido: ${f##*/}" desktop-file-validate "$f"
done
# PNG de 256 px: a largura mora nos bytes 16 a 19 do arquivo (00 00 01 00).
for app in tenancy claude chatgpt gemini whatsapp; do
  conferir "ícone de verdade: $app" sh -c "test \"\$(od -An -tx1 -j16 -N4 /usr/share/icons/hicolor/256x256/apps/novasce-$app.png | tr -d ' \n')\" = 00000100"
done
conferir "nenhum ícone com a letra no quadrado" sh -c "! grep -lqs '<text' /usr/share/icons/hicolor/scalable/apps/novasce-*.svg"
for app in tenancy claude chatgpt gemini whatsapp material; do
  icone=$(sed -n 's/^Icon=//p' "/usr/share/applications/novasce-$app.desktop")
  conferir "o ícone do dock acha arquivo: $app ($icone)" sh -c "ls /usr/share/icons/*/*/*/$icone.* 2>/dev/null | grep -q ."
done
for app in com.google.Chrome md.obsidian.Obsidian com.bitwarden.desktop; do
  conferir "pré-instala $app" grep -q "\[Flatpak Preinstall $app\]" /usr/share/flatpak/preinstall.d/novasce-*.preinstall
done
# O Tenancy instalado (docs/tenancy-instalado.md). Enquanto o canal dele não tem o aplicativo, os dois arquivos ficam fora.
conferir "o Flatpak da imagem instala os da casa ao ligar" sh -c "flatpak preinstall --help && systemctl --root=/ is-enabled flatpak-preinstall.service"
conferir "sem rede ao ligar, os aplicativos chegam na volta" test "$(systemctl --root=/ is-enabled novasce-aplicativos.service 2>/dev/null)" = enabled
conferir "a unidade dos aplicativos é válida" systemd-analyze verify --man=no --recursive-errors=no /usr/lib/systemd/system/novasce-aplicativos.service
CANAL=/usr/share/flatpak/remotes.d/novasce.flatpakrepo PRE=/usr/share/flatpak/preinstall.d/novasce-tenancy.preinstall
if [ -e "$CANAL" ] || [ -e "$PRE" ]; then
  conferir "pré-instala o Tenancy" grep -q '\[Flatpak Preinstall com.novasce.Tenancy\]' "$PRE"
  conferir "o canal do Tenancy é https" grep -q '^Url=https://' "$CANAL"
  # O próprio Flatpak lê o arquivo e diz se confere a assinatura do que vier de lá.
  conferir "o Flatpak confere a assinatura do canal do Tenancy" sh -c "flatpak remotes --system --columns=name,options | grep '^novasce' | grep -v no-gpg-verify"
else
  echo "aviso o Tenancy instalado ainda não vem na imagem: o ícone abre a página (docs/tenancy-instalado.md)"
fi
conferir "Chrome é o navegador do KDE" grep -qx 'BrowserApplication=com.google.Chrome.desktop' "$PERFIL/kdeglobals"
for lista in /etc/xdg/mimeapps.list "$PERFIL/mimeapps.list" "$PERFIL/kde-mimeapps.list"; do
  conferir "Chrome abre https em ${lista}" grep -qx 'x-scheme-handler/https=com.google.Chrome.desktop;' "$lista"
done

echo "== Papéis, contas e agentes"
conferir "política do ajudante" xmllint --noout /usr/share/polkit-1/actions/com.novasce.helper.policy
conferir "ajudante só para wheel" grep -q 'isInGroup("wheel")' /usr/share/polkit-1/rules.d/50-novasce-helper.rules
for f in novasce-agentes.sysusers novasce-agentes.tmpfiles 50-novasce-sede-sem-suspender.conf 50-novasce-sede-autologin.conf kscreenlockerrc powerdevilrc kwalletrc ksmserverrc chrome-flags.conf org.kde.konsole.desktop novasce-voltar-a-sede.desktop novasce-voltar-a-sede-na-sede.desktop; do
  conferir "arquivo da sede: $f" test -s "/usr/share/novasce/sede/$f"
done
conferir "agentes não nascem em todo notebook" test ! -e /usr/lib/sysusers.d/novasce-agentes.conf
conferir "executor só na sede e na que trabalha sozinha" grep -qx 'ExecCondition=/usr/bin/grep -qx -e sede -e autonoma /etc/novasce/papel' /usr/lib/systemd/system/novasce-assistente.service
for u in system/novasce-sede-guarda user/novasce-sede user/novasce-tranca; do
  conferir "só na sede: $u" grep -qx 'ExecCondition=/usr/bin/grep -qx sede /etc/novasce/papel' "/usr/lib/systemd/$u.service"
done
conferir "arquivo da autonoma: a tela não tranca sozinha" grep -qx 'Autolock=false' /usr/share/novasce/autonoma/kscreenlockerrc
conferir "ajudante sabe trocar o papel" /usr/libexec/novasce/novasce-helper trocar-papel --help
conferir "ajudante recusa papel que não existe" sh -c "/usr/libexec/novasce/novasce-helper papel servidor 2>/dev/null | grep 'Não conheço o papel' >/dev/null"
conferir "executor marca a rodada" grep -q 'rodada.lock' /usr/lib/systemd/system/novasce-assistente.service
conferir "sinal ligado" test "$(systemctl --root=/ is-enabled novasce-sinal.timer 2>/dev/null)" = enabled
conferir "sinal de minuto em minuto ligado" test "$(systemctl --root=/ is-enabled novasce-sinal-minuto.service 2>/dev/null)" = enabled
conferir "sinal de minuto em minuto só na sede e na que trabalha sozinha" grep -qx 'ExecCondition=/usr/bin/grep -qx -e sede -e autonoma /etc/novasce/papel' /usr/lib/systemd/system/novasce-sinal-minuto.service
conferir "a unidade do sinal de minuto em minuto é válida" systemd-analyze verify --man=no --recursive-errors=no /usr/lib/systemd/system/novasce-sinal-minuto.service
conferir "o sinal de minuto em minuto sai sem mandar nada onde não há papel" /usr/bin/novasce-sinal minuto
conferir "anotar o dia dela sai bem onde não há papel" sh -c "echo '{}' | /usr/bin/novasce-sinal dia"
conferir "o caderno do dia nasce com a regra dele" sh -c "mkdir -p /tmp/dia && systemd-tmpfiles --root=/tmp/dia --create - </usr/lib/tmpfiles.d/novasce-dia.conf && test \"\$(stat -c %a /tmp/dia/var/lib/novasce-dia)\" = 3733"
# Duas contas de verdade: a 1002 ocupa antes o nome da anotação da 1001, e a 1001 anota do mesmo jeito.
conferir "uma conta não prende o dia de outra" sh -c "r=/tmp/dia-de-duas && mkdir -p \$r/etc/novasce \$r/var/lib && echo sede >\$r/etc/novasce/papel && install -d -m 3733 \$r/var/lib/novasce-dia \
  && setpriv --reuid 1002 --regid 1002 --clear-groups sh -c 'echo plantado >'\$r'/var/lib/novasce-dia/1001-n.json' \
  && echo '{\"id\":\"n\",\"estado\":\"rodando\"}' | setpriv --reuid 1001 --regid 1001 --clear-groups /usr/bin/novasce-sinal dia --raiz \$r \
  && grep -qx plantado \$r/var/lib/novasce-dia/1001-n.json && test \"\$(stat -c %u \$r/var/lib/novasce-dia/1001-n~1.json)\" = 1001"
conferir "a fila de pedidos nasce desligada" test "$(systemctl --root=/ is-enabled novasce-pedidos.timer 2>/dev/null)" = disabled
conferir "a fila de pedidos só na que trabalha sozinha, e sai de quem mudou de papel" sh -c "r=/tmp/pedidos && mkdir -p \$r/etc/novasce \$r/var/lib/novasce-pedidos && echo sede >\$r/etc/novasce/papel && echo '{}' >\$r/var/lib/novasce-pedidos/11111111-2222-4333-8444-555555555555.json && /usr/bin/novasce-sinal pedidos --raiz \$r && test \"\$(ls \$r/var/lib/novasce-pedidos)\" = estado.json"
conferir "as unidades da fila de pedidos são válidas" systemd-analyze verify --man=no --recursive-errors=no /usr/lib/systemd/system/novasce-pedidos.service /usr/lib/systemd/system/novasce-pedidos.timer
conferir "a pasta dos pedidos não vem na imagem" test ! -e /var/lib/novasce-pedidos
conferir "a máquina não nasce com o sem-coletor" test ! -e /etc/novasce/sem-coletor
conferir "executor desligado até o doctor" test "$(systemctl --root=/ is-enabled novasce-assistente.timer 2>/dev/null)" != enabled
conferir "Sala com página de reserva" grep -q 'A Sala chega com o Tenancy' /usr/share/novasce/sala-reserva/index.html
conferir "reserva da Sala numa pasta que o Chrome do Flatpak enxerga" sh -c "grep -q 'RESERVA_PASTA=\"\$HOME/.var/app/' /usr/libexec/novasce/sala && ! grep -q 'file:///usr/share' /usr/libexec/novasce/sala"
conferir "Chrome da Sala sem a carteira do KDE" grep -q -- '--password-store=basic' /usr/libexec/novasce/sala
conferir "Chrome da conta Sede sem a carteira do KDE" grep -qx -- '--password-store=basic' /usr/share/novasce/sede/chrome-flags.conf
conferir "carteira do KDE desligada na Sede" grep -qx 'Enabled=false' /usr/share/novasce/sede/kwalletrc
conferir "Sede abre sempre vazia" grep -qx 'loginMode=emptySession' /usr/share/novasce/sede/ksmserverrc
conferir "Konsole escondido na Sede" grep -qx 'Hidden=true' /usr/share/novasce/sede/org.kde.konsole.desktop
conferir "Voltar à Sede chama o binário da volta" grep -qx 'Exec=/usr/bin/novasce-voltar-a-sede' /usr/share/novasce/sede/novasce-voltar-a-sede.desktop
conferir "Voltar à Sede escondido na própria Sede" grep -qx 'Hidden=true' /usr/share/novasce/sede/novasce-voltar-a-sede-na-sede.desktop
conferir "Voltar à Sede não vem no menu de todo notebook" test ! -e /usr/share/applications/novasce-voltar-a-sede.desktop
conferir "nologin existe para a Sede sair da lista de login" test -x /usr/sbin/nologin
conferir "nenhum e-mail no primeiro uso (a caixa vem de /etc/novasce/agentes-email)" sh -c "! grep -E '[A-Za-z0-9._-]+@[A-Za-z0-9-]+\.[a-z]+' /usr/bin/novasce-primeiro-uso | grep -v 'git@github.com' | grep -q ."
conferir "receita do TPM com o nome de agora" sh -c "grep -q 'ujust toggle-tpm2' /usr/bin/novasce-primeiro-uso && ! grep -q setup-luks-tpm-unlock /usr/bin/novasce-primeiro-uso"
conferir "Sala em perfil que persiste, sem modo anônimo" sh -c "grep -q 'user-data-dir' /usr/libexec/novasce/sala && ! grep -q incognito /usr/libexec/novasce/sala"
conferir "o sistema não guarda token de tela" sh -c "! grep -rqs 'tela.json' /usr/libexec/novasce /usr/share/novasce /etc/xdg/autostart"
conferir "nenhuma máquina registrada na imagem" test ! -e /var/lib/novasce/maquina.json
conferir "nenhum papel gravado na imagem" test ! -e /etc/novasce/papel

echo "== Assinatura e atualização"
conferir "chave pública da casa" cmp "$REPO/cosign.pub" /usr/lib/pki/containers/novasce-os.pub
conferir "política exige a assinatura da Novasce" jq -e '.transports.docker["ghcr.io/novasce/novasce-os"][0] | .type == "sigstoreSigned" and .keyPath == "/usr/lib/pki/containers/novasce-os.pub"' /etc/containers/policy.json
conferir "a base do Aurora continua confiável" jq -e '.transports.docker["ghcr.io/ublue-os"][0].type == "sigstoreSigned"' /etc/containers/policy.json
conferir "padrão recusa o que não tem regra" jq -e '.default[0].type == "reject"' /etc/containers/policy.json
conferir "anexos sigstore ligados" grep -q 'use-sigstore-attachments: true' /etc/containers/registries.d/novasce-os.yaml
conferir "atualização semanal" grep -qx 'OnCalendar=Sun \*-\*-\* 04:00:00' /usr/lib/systemd/system/uupd.timer.d/50-novasce-semanal.conf

echo
if [ "$falhas" -eq 0 ]; then
  echo "Tudo certo."
else
  echo "$falhas conferência(s) falharam."
  exit 1
fi
