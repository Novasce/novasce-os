#!/usr/bin/bash
# Serviços que nascem ligados em toda máquina. O executor dos agentes NÃO entra
# aqui: ele liga na sede, depois do doctor (novasce-primeiro-uso).
set -euo pipefail

systemctl enable novasce-sinal.timer
# Depois de uma volta de versão, solta a busca automática quando a máquina sai da versão de antes.
systemctl enable novasce-versao.service
