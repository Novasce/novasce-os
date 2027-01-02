#!/usr/bin/bash
# Serviços que nascem ligados em toda máquina. O executor dos agentes NÃO entra
# aqui: ele liga na sede, depois do doctor (novasce-primeiro-uso).
set -euo pipefail

# O de minuto em minuto confere o papel ao ligar: na máquina de uma pessoa, ele não sobe.
systemctl enable novasce-sinal.timer novasce-sinal-minuto.service
# Ao ligar, confere as contas e a busca depois de uma troca de versão. Ao desligar, leva as contas de novo.
systemctl enable novasce-versao.service novasce-versao-desligar.service
# A máquina que ligou sem rede recebe os aplicativos da casa quando a internet voltar.
systemctl enable novasce-aplicativos.service
