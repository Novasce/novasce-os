#!/usr/bin/bash
# Confere, dentro da imagem montada, o que o M3 entrega.
# Uso no CI (workflow build, igual ao tests/imagem.sh do M1):
#   podman run --rm --entrypoint /usr/bin/bash -v "$PWD:/repo:ro" novasce-os:nvidia /repo/tests/imagem-m3.sh
set -uo pipefail
falhou=0
confere() {
  if bash -c "$2" >/dev/null 2>&1; then echo "ok    $1"; else echo "FALHA $1"; falhou=1; fi
}

# Um por um: `command -v a b c` dá certo se um só existir.
comandos() {
  local c falta=""
  for c in "${@:2}"; do command -v "$c" >/dev/null || falta+=" $c"; done
  confere "$1${falta:+ (falta:$falta)}" "test -z '$falta'"
}

for b in novasce-comecar novasce-ajuda novasce-voz novasce-sede novasce-ajustes novasce-nuvem novasce-sincronizar novasce-barra novasce-tranca novasce-voltar-a-sede novasce-navegador-sede novasce-voz-medir claude codex gemini; do
  confere "bin $b" "test -x /usr/bin/$b"
done
for b in novasce-sinal-local novasce-login-qr git-credencial whisper-cli cli-primeiro-uso novasce-sede-guarda novasce-internet; do
  confere "libexec $b" "test -x /usr/libexec/novasce/$b"
done
confere "modelos da voz" "test -s /usr/share/novasce/voz/ggml-small-q5_1.bin && test -s /usr/share/novasce/voz/ggml-base-q5_1.bin"
confere "vocabulário da voz" "test -s /usr/share/novasce/voz/vocabulario.toml"
confere "apps.toml" "test -s /usr/share/novasce/apps.toml"
confere "índice da ajuda" "test \$(jq length /usr/share/novasce/ajuda/indice.json) -gt 30"
confere "a ajuda por extenso, para a pergunta à IA" "test \$(jq 'map(select(.titulo != \"\" and .texto != \"\")) | length' /usr/share/novasce/ajuda/textos.json) -gt 50"
confere "notas de versão" "jq -e 'type == \"array\"' /usr/share/novasce/notas/versoes.json"
confere "socket do sinal local" "systemctl is-enabled novasce-sinal-local.socket | grep -qx enabled"
confere "serviço que sabe desde quando falta internet" "systemctl is-enabled novasce-internet.service | grep -qx enabled"
confere "o nome do serviço no barramento" "grep -q 'own=\"com.novasce.Internet\"' /usr/share/dbus-1/system.d/com.novasce.Internet.conf"
confere "QR do login" "systemctl is-enabled novasce-login-qr.path | grep -qx enabled"
confere "guarda da Sede ligada" "systemctl is-enabled novasce-sede-guarda.service | grep -qx enabled"
confere "Sede entra sozinha sem Relogin (que quebrava o Trocar usuário)" "grep -qx 'User=sede' /usr/share/novasce/sede/50-novasce-sede-autologin.conf && ! grep -qi '^Relogin' /usr/share/novasce/sede/50-novasce-sede-autologin.conf"
for u in novasce-barra novasce-sincronizar app-org.novasce.voz novasce-ydotoold novasce-sede novasce-tranca; do
  confere "unidade de usuário $u" "systemctl --global is-enabled $u.service | grep -qx enabled"
done
confere "regra uinput" "test -s /usr/lib/udev/rules.d/70-novasce-uinput.rules"
confere "polkit da sede" "test -s /usr/share/polkit-1/rules.d/50-novasce-sede.rules"
confere "executor do KRunner" "test -s /usr/share/krunner/dbusplugins/novasce-busca.desktop"
confere "Começar no login" "grep -q -- '--se-pendente' /etc/xdg/autostart/novasce-comecar.desktop"
confere "Ajustes no menu" "grep -qx 'Exec=/usr/bin/novasce-ajustes' /usr/share/applications/novasce-ajustes.desktop && desktop-file-validate /usr/share/applications/novasce-ajustes.desktop"
for t in loja senhas; do
  confere "$t no menu" "grep -qx 'Exec=/usr/bin/novasce-ajuda --$t' /usr/share/applications/novasce-$t.desktop && desktop-file-validate /usr/share/applications/novasce-$t.desktop"
  confere "ícone de $t, com a cara nova e sem ela" "test -s /usr/share/icons/hicolor/scalable/status/novasce-$t.svg && test -s /usr/share/icons/novasce-cara-nova/apps/scalable/novasce-$t.svg"
done
comandos "o que a Loja usa do sistema" flatpak kioclient
# "Ver todos os aplicativos" abre a primeira de [loja].completa; o Aurora instala o Bazaar no primeiro boot.
confere "a loja completa do sistema" "test -e /usr/share/applications/org.kde.discover.desktop || grep -rqs io.github.kolunmi.Bazaar /usr/share/flatpak /usr/share/ublue-os /etc/ublue-os /etc/flatpak"
confere "Nuvem no menu" "grep -qx 'Exec=/usr/bin/novasce-nuvem' /usr/share/applications/novasce-nuvem.desktop && desktop-file-validate /usr/share/applications/novasce-nuvem.desktop"
comandos "o que a Nuvem usa do sistema" git dolphin
# A junção se monta fora da pasta (git 2.38 ou mais novo), e a listagem é a do bisync do rclone.
confere "git junta sem mexer na pasta" "git merge-tree -h 2>&1 | grep -e --write-tree"
comandos "o que os Ajustes usam do sistema" pactl kscreen-doctor systemsettings busctl rpm-ostree getent
# A página do KDE que mudar de nome abriria o painel vazio.
for k in kcm_networkmanagement kcm_pulseaudio kcm_kscreen kcm_users kcm_keys; do
  confere "página $k do KDE" "test -n \"\$(find /usr/lib64/qt6/plugins/plasma/kcms /usr/share/applications -name '$k.*' -print -quit)\""
done
# O ajudante chama pelo caminho inteiro, na conta dos agentes (docs/conta-da-maquina.md).
for c in /usr/sbin/runuser /usr/bin/env /usr/bin/timeout /usr/bin/git /usr/bin/rclone; do
  confere "a conta da máquina usa $c" "test -x $c"
done
# Voltar à versão de antes (docs/voltar-versao.md).
comandos "o que a volta de versão usa do sistema" bootc rpm-ostree runuser pgrep uupd find
for acao in voltar ir deixar soltar conferir desligar; do
  confere "o ajudante sabe: versao $acao" "/usr/libexec/novasce/novasce-helper versao $acao --help"
done
confere "a volta não aceita dizer para qual versão" "! /usr/libexec/novasce/novasce-helper versao voltar 2026.01.01.1"
for u in novasce-versao novasce-versao-desligar; do
  confere "$u ligado" "systemctl is-enabled $u.service | grep -qx enabled"
done
confere "a busca segurada se confere antes de cada busca" "systemd-analyze cat-config systemd/system/uupd.service.d/50-novasce-versao.conf | grep -q 'versao conferir'"
confere "as unidades da volta não têm erro" "systemd-analyze verify /usr/lib/systemd/system/novasce-versao.service /usr/lib/systemd/system/novasce-versao-desligar.service"
confere "pasta do registro da volta" "grep -qx 'd /var/lib/novasce-versao 0755 root root -' /usr/lib/tmpfiles.d/novasce-versao.conf"
# O uupd de verdade lendo o que o ajudante grava: a parte do sistema para, e o resto continua.
echo '{"modules":{"system":{"disable":true}}}' >/tmp/uupd.json
confere "o uupd aceita parar só a parte do sistema" "uupd --config /tmp/uupd.json config-dump | jq -e '.modules.system.disable == true and .modules.flatpak.disable == false'"
confere "o uupd lê a configuração do /etc" "grep -q /etc/uupd/config.json /usr/bin/uupd"
# Se outro serviço também buscasse versão nova, a busca segurada não seguraria nada.
for t in rpm-ostreed-automatic.timer bootc-fetch-apply-updates.timer; do
  confere "só o uupd busca versão nova: $t desligado" "! systemctl is-enabled $t"
done
comandos "ferramentas" gitleaks rclone ydotool ydotoold wl-copy wl-paste parecord spectacle rsvg-convert

tmp=$(mktemp -d)
git -C "$tmp" init -q && git -C "$tmp" config user.email t@t && git -C "$tmp" config user.name t
# Token falso gerado na hora: um repetido ("a1B2" x 9) tem entropia baixa e a regra github-pat do
# gitleaks não dispara. Fora do arquivo, para a proteção de push do GitHub não confundir com um real.
falso=$(python3 -c "import secrets, string; print(''.join(secrets.choice(string.ascii_letters + string.digits) for _ in range(36)))")
printf 'token = "ghp_%s"\n' "$falso" >"$tmp/nota.md"
git -C "$tmp" add -A
confere "gitleaks segura token preparado" "gitleaks git --pre-commit --staged --no-banner --exit-code 0 --report-format json --report-path $tmp/r.json $tmp && grep -q nota.md $tmp/r.json"

python3 -c "import wave; w=wave.open('/tmp/silencio.wav','wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(b'\0\0'*16000); w.close()"
confere "whisper-cli carrega o modelo" "/usr/libexec/novasce/whisper-cli -m /usr/share/novasce/voz/ggml-base-q5_1.bin -f /tmp/silencio.wav -l pt -nt -np"
confere "sem travessão nos textos da casa" "! grep -rl \$'\\xe2\\x80\\x94' /usr/share/novasce/apps.toml /usr/share/novasce/ajuda /usr/share/applications/novasce-ajuda.desktop /usr/share/applications/novasce-ajustes.desktop /usr/share/applications/novasce-nuvem.desktop /usr/share/applications/novasce-comecar.desktop /usr/share/applications/novasce-loja.desktop /usr/share/applications/novasce-senhas.desktop"
confere "letras da marca nos apps da casa" "fc-list : family | grep '^Inter Tight' >/dev/null && fc-list : family | grep '^Instrument Serif' >/dev/null"
confere "licença ao lado das letras" "grep 'SIL Open Font License' /usr/share/fonts/novasce-cara-nova/InterTight-OFL.txt /usr/share/fonts/novasce-cara-nova/InstrumentSerif-OFL.txt >/dev/null"
exit "$falhou"
