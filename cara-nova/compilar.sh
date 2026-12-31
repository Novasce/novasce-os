#!/usr/bin/bash
# Compila os shaders da frequência (fita.vert e fita.frag) para o formato do Qt.
# Uso: compilar.sh PASTA_DE_SAIDA. Precisa do qsb (pacote qt6-qtshadertools) da mesma versão do Qt da imagem.
set -euo pipefail

saida=${1:?diga a pasta de saída}
aqui=$(cd "$(dirname "$0")" && pwd)
qsb=/usr/lib64/qt6/bin/qsb
test -x "$qsb" || { echo "Falta o qsb: dnf5 install qt6-qtshadertools" >&2; exit 1; }

install -d "$saida"
# O 440 é para placa de verdade; o 310 es é para o que só tem OpenGL ES.
"$qsb" --glsl "310 es,330,440" -b -o "$saida/fita.vert.qsb" "$aqui/fita.vert"
"$qsb" --glsl "310 es,330,440" -o "$saida/fita.frag.qsb" "$aqui/fita.frag"
test -s "$saida/fita.vert.qsb"
test -s "$saida/fita.frag.qsb"
