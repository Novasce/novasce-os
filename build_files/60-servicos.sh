#!/usr/bin/bash
# Serviços que nascem ligados em toda máquina. O executor dos agentes NÃO entra
# aqui: ele liga na sede, depois do doctor (novasce-primeiro-uso).
set -euo pipefail

# O de minuto em minuto confere o papel ao ligar: na máquina de uma pessoa, ele não sobe.
systemctl enable novasce-sinal.timer novasce-sinal-minuto.service
