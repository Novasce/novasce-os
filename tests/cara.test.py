"""Testa o que o novasce-cara faz com os arquivos da pessoa: guardar, vestir e devolver. Roda no macOS e no Linux."""
import base64
import contextlib
import datetime
import http.server
import importlib.machinery
import importlib.util
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from xml.etree import ElementTree

RAIZ = Path(__file__).resolve().parent.parent
SHARE = RAIZ / "system_files/usr/share"
TEMA = "icons/novasce-cara-nova"
sys.dont_write_bytecode = True


def carrega(nome, arquivo):
    leitor = importlib.machinery.SourceFileLoader(nome, str(RAIZ / arquivo))
    modulo = importlib.util.module_from_spec(importlib.util.spec_from_loader(nome, leitor))
    leitor.exec_module(modulo)
    return modulo


ANTES = {
    "kdeglobals": "[Colors:View]\nBackgroundNormal=1,2,3\n\n[General]\nColorScheme=NovasceClaro\nNome[$e]=$HOME/x\n\n[Icons]\nTheme=breeze\n\n[KDE]\nSingleClick=true\n",
    "kwinrc": "[Windows]\nFocusPolicy=FocusFollowsMouse\n",
    "plasma-org.kde.plasma.desktop-appletsrc": "[Containments][1]\nplugin=org.kde.plasma.folder\n",
    "plasmashellrc": "[Updates]\nperformed=a.js\n",
    "ksplashrc": "[KSplash]\nEngine=KSplashQML\nTheme=com.novasce.desktop\n",
    "kscreenlockerrc": "[Daemon]\nTimeout=3\n\n[Greeter][LnF][General]\nalwaysShowClock=false\n",
}


class Cara(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        casa = Path(self.tmp.name)
        for v, p in (("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "estado"), ("XDG_DATA_HOME", "dados")):
            os.environ[v] = str(casa / p)
        self.c = carrega("cara", "system_files/usr/bin/novasce-cara")
        self.c.PECAS = SHARE
        self.config = casa / "config"
        self.config.mkdir()
        for nome, texto in ANTES.items():
            (self.config / nome).write_text(texto)
        (self.config / "kdeglobals").chmod(0o600)

    def le(self, nome):
        p = self.config / nome
        return p.read_text() if p.exists() else None

    def test_vai_e_volta_byte_a_byte(self):
        self.c.guarda()
        self.c.veste()
        self.assertIn("ColorScheme=NovasceCaraNova", self.le("kdeglobals"))
        self.assertNotIn("BackgroundNormal=1,2,3", self.le("kdeglobals"))
        self.assertIn("SingleClick=true", self.le("kdeglobals"))
        self.assertIn("name=novasce-cara-nova", self.le("plasmarc"))
        self.assertIn("[Icons]\nTheme=novasce-cara-nova\n", self.le("kdeglobals"))
        self.assertIn("Theme=com.novasce.caranova", self.le("ksplashrc"))
        (self.config / "plasmashellrc").write_text("outro\n")
        self.c.devolve()
        for nome, texto in ANTES.items():
            self.assertEqual(self.le(nome), texto, nome)
        self.assertIsNone(self.le("plasmarc"), "arquivo que não existia tem de sumir")
        self.assertEqual((self.config / "kdeglobals").stat().st_mode & 0o777, 0o600)

    def test_o_que_a_pessoa_mudou_no_meio_fica(self):
        self.c.guarda()
        self.c.veste()
        p = self.config / "kdeglobals"
        p.write_text(p.read_text().replace("[KDE]\n", "[KDE]\nDoubleClickInterval=300\n") + "\n[Sons]\nTema=x\n")
        self.c.devolve()
        s = self.c.secoes(self.le("kdeglobals"))
        self.assertEqual(self.c.pega(s, "[KDE]", "DoubleClickInterval"), "DoubleClickInterval=300")
        self.assertEqual(self.c.pega(s, "[Sons]", "Tema"), "Tema=x")
        self.assertEqual(self.c.pega(s, "[General]", "ColorScheme"), "ColorScheme=NovasceClaro")
        self.assertIsNone(self.c.pega(s, "[General]", "font"))
        self.assertIsNone(self.c.pega(s, "[KDE]", "contrast"))
        self.assertEqual(self.c.pega(s, "[Icons]", "Theme"), "Theme=breeze")
        self.assertEqual([[y for y in x if y] for c, x in s if c == "[Colors:View]"], [["BackgroundNormal=1,2,3"]])

    def test_guardar_pela_metade_nao_conta_como_ligada(self):
        (self.c.ESTADO / "antes.tmp").mkdir(parents=True)
        self.assertFalse(self.c.ligada())
        self.c.guarda()
        self.assertTrue(self.c.ligada())

    def test_as_duas_listas_de_pecas_sao_a_mesma(self):
        pecas = (RAIZ / "cara-nova/pecas.txt").read_text().split()
        self.assertEqual(sorted(pecas), sorted(self.c.SHARE))
        for p in pecas:
            self.assertTrue((SHARE / p).exists(), p)

    def test_tenancy_instalado_passa_na_frente_do_da_web(self):
        for peca in ("com.novasce.linha/contents/ui/main.qml", "com.novasce.topo/contents/ui/Busca.qml"):
            texto = (SHARE / "plasma/plasmoids" / peca).read_text(encoding="utf-8")
            self.assertIn('[["com.novasce.Tenancy", "novasce-tenancy"], "Tenancy", "tenancy"]', texto, peca)
            self.assertNotIn('["novasce-tenancy", "Tenancy"', texto, peca)

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_com_o_tenancy_instalado_ia_e_notas_sao_portas_dele(self):
        """Sem ele, são o Claude e o Obsidian. Com ele, abrem o programa, e a janela aparece só no lugar do Tenancy."""
        r = self.no_node("com.novasce.linha/contents/ui/main.qml", [r"readonly property var apps: (\[[^\n]*\n\s+\.map[^\n]*\n\s+\.filter[^\n]*)", r"readonly property var portas: ([^\n]*)",
            r"\n    (function lugar[^\n]*)", r"\n            (function abrePorta\(.*?\n            \})\n", r"launcherList: ([^\n]*)"], """
            const base = ["novasce-tenancy", "novasce-whatsapp", "novasce-claude", "org.kde.dolphin", "com.google.Chrome", "md.obsidian.Obsidian", "novasce-ajustes"];
            for (const temos of [base, base.concat("com.novasce.Tenancy"), ["com.novasce.Tenancy"]]) {
                const StandardPaths = { locate: (_, a) => temos.includes(a.slice(13, -8)) ? a : "" };
                const apps = @0, portas = @1, lista = (raiz => @4)({ apps, portas }); @2
                const raiz = { apps, lugar }, moram = { count: lista.length, itemAt: i => ({ vez: lugar(lista[i]) }) };
                const tarefas = { makeModelIndex: i => i, requestActivate: i => aberto.push(lista[i]) }, aberto = []; @3
                portas.forEach(abrePorta);
                r.push([apps.map(a => a[1]).join(" "), lista.length, aberto, lugar("applications:md.obsidian.Obsidian.desktop")]) }""")
        tenancy = "applications:com.novasce.Tenancy.desktop"
        self.assertEqual(r[0], ["Tenancy WhatsApp Claude Arquivos Internet Notas Ajustes", 7, [], 5])
        self.assertEqual(r[1], ["Tenancy WhatsApp IA Arquivos Internet Notas Ajustes", 5, [tenancy, tenancy], -1])
        self.assertEqual(r[2], ["Tenancy IA Notas", 1, [tenancy, tenancy], -1], "sem o Claude e o Obsidian as portas continuam")

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_na_busca_ia_e_notas_abrem_o_tenancy_e_os_de_antes_seguem_pelo_nome(self):
        f = r"\n    (function %s\(.*?\n    \})\n"
        linha = r"\n    (function %s\([^\n]*\})[^\n]*\n"
        r = self.no_node("com.novasce.topo/contents/ui/Busca.qml",
            [f % "arruma", linha % "liso", linha % "peso", r"readonly property var portas: ([^\n]*)", r"readonly property var daCasa: (\[[^\n]*\n\s+\.map[^\n]*\n\s+\.filter[^\n]*)", linha % "app"], """
            for (const temos of [["novasce-tenancy", "novasce-claude", "md.obsidian.Obsidian"], ["com.novasce.Tenancy", "novasce-tenancy", "novasce-claude", "md.obsidian.Obsidian"]]) {
                const StandardPaths = { locate: (_, a) => temos.includes(a.slice(13, -8)) ? a : "" }, Milou = { ResultsModel: {} }, Qt = {}, TaskManager = { AbstractTasksModel: {} };
                const portas = @3, daCasa = @4, atalhos = { count: daCasa.length, makeModelIndex: i => i, data: i => "applications:" + daCasa[i][0] + ".desktop" };
                let termo = "", itens = [], espera = false; const cabem = 12, dasTarefas = 3, figura = n => n, achaArquivos = () => [], busca = { rowCount: () => 0 };
                @1; @2; @5; @0;
                for (termo of ["ia", "nota", "obs", "clau", "ten"]) { arruma(); r.push(itens.map(i => i.nome + ", " + i.tipo + ", " + daCasa[i.casa][0])) } }""")
        self.assertEqual(r[:5], [[], ["Notas, Aplicativo, md.obsidian.Obsidian"], [], ["Claude, Aplicativo, novasce-claude"], ["Tenancy, Aplicativo, novasce-tenancy"]])
        self.assertEqual(r[5:], [["IA, Tenancy, com.novasce.Tenancy"], ["Notas, Tenancy, com.novasce.Tenancy"], ["Obsidian, Aplicativo, md.obsidian.Obsidian"],
                                 ["Claude, Aplicativo, novasce-claude"], ["Tenancy, Aplicativo, com.novasce.Tenancy"]])

    def de_mentira(self, **programas):
        """Uma pasta com programas de mentira na frente do PATH. Cada um anota o que lhe pediram."""
        pasta = Path(self.tmp.name) / "bin"
        pasta.mkdir(exist_ok=True)
        for nome, corpo in programas.items():
            p = pasta / nome.replace("_", "-")
            p.write_text(f'#!/bin/bash\necho "{p.name} $*" >>"{pasta}/pedidos"\n{corpo}\n')
            p.chmod(0o755)
        (pasta / "pedidos").write_text("")
        return pasta, lambda: (pasta / "pedidos").read_text().splitlines()

    def test_o_icone_do_tenancy_abre_o_instalado_e_sem_ele_a_pagina(self):
        programa = (RAIZ / "system_files/usr/libexec/novasce/abrir-web").read_text()
        for tem, qual, fim in [("com.novasce.Tenancy com.google.Chrome", "tenancy", "flatpak run com.novasce.Tenancy"),
                               ("com.google.Chrome", "tenancy", "flatpak run com.google.Chrome --no-default-browser-check --app=https://t.exemplo.invalid"),
                               ("", "tenancy", "xdg-open https://t.exemplo.invalid"),
                               ("com.novasce.Tenancy com.google.Chrome", "claude", "flatpak run com.google.Chrome --no-default-browser-check --app=https://t.exemplo.invalid")]:
            pasta, pedidos = self.de_mentira(flatpak=f'[ "$1" != info ] || [[ " {tem} " == *" $2 "* ]]', xdg_open="", novasce_sinal="echo https://t.exemplo.invalid")
            subprocess.run(["bash", "-c", programa.replace("/usr/bin/novasce-sinal", "novasce-sinal"), "abrir-web", qual], check=True, env={"PATH": f"{pasta}:/usr/bin:/bin"})
            self.assertEqual(pedidos()[-1], fim, tem)

    def test_sem_rede_ao_ligar_os_aplicativos_chegam_na_volta(self):
        programa = RAIZ / "system_files/usr/libexec/novasce/aplicativos-na-volta"
        pasta = Path(self.tmp.name) / "bin"
        for rede, pede, saida, vezes in [("exit 0", "exit 0", 0, 1),  # a internet voltou e tudo chegou
                                         (f'[ "$1" = esperar ] || [ "$(grep -c ^flatpak "{pasta}/pedidos")" -ge 2 ]', "exit 0", 0, 2),  # caiu no meio: pede de novo
                                         ("exit 0", "exit 1", 1, 6)]:  # o Flatpak recusa sempre: desiste e diz
            pasta, pedidos = self.de_mentira(flatpak=pede, internet=rede)
            r = subprocess.run(["bash", programa], capture_output=True, text=True, env={"PATH": f"{pasta}:/usr/bin:/bin", "NOVASCE_INTERNET": str(pasta / "internet"), "NOVASCE_ESPERA": "0"})
            self.assertEqual((r.returncode, pedidos().count("flatpak preinstall --system -y --noninteractive")), (saida, vezes))
            self.assertEqual(pedidos()[0], "internet esperar", "primeiro espera, depois pede")

    def test_o_canal_do_tenancy_vai_inteiro_ou_nao_vai(self):
        """Os dois arquivos moram juntos: parados em build_files/tenancy, ou ligados em /usr/share/flatpak."""
        import base64
        parados = [RAIZ / "build_files/tenancy" / n for n in ("novasce.flatpakrepo", "novasce-tenancy.preinstall")]
        ligados = [SHARE / "flatpak/remotes.d/novasce.flatpakrepo", SHARE / "flatpak/preinstall.d/novasce-tenancy.preinstall"]
        self.assertIn([p.exists() for p in parados + ligados], ([True, True, False, False], [False, False, True, True]))
        canal, pede = [p.read_text() for p in parados + ligados if p.exists()]
        self.assertRegex(canal, r"(?m)^Url=https://")
        self.assertGreater(len(base64.b64decode(re.search(r"(?m)^GPGKey=(.+)$", canal).group(1), validate=True)), 500, "sem a chave, o Flatpak não confere assinatura")
        self.assertIn("[Flatpak Preinstall com.novasce.Tenancy]\nBranch=", pede)

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_ajustes_abre_os_da_casa_e_o_painel_do_kde_continua_na_busca(self):
        base = r"readonly property var %s: (%s[^\n]*\n\s+\.map[^\n]*\n\s+\.filter[^\n]*)"
        js = """for (const temos of [["novasce-ajustes", "systemsettings", "com.novasce.Tenancy", "novasce-tenancy"], ["systemsettings"]]) {
                const StandardPaths = { GenericDataLocation: 0, locate: (_, a) => temos.includes(a.split("/")[1].replace(".desktop", "")) ? a : "" };
                """
        linha = self.no_node("com.novasce.linha/contents/ui/main.qml", [base % ("apps", r"\[")], js + 'r.push(@0.filter(a => a[1] === "Ajustes").map(a => a[0])[0]) }')
        # Numa imagem sem os Ajustes da casa, o do KDE continua no lugar.
        self.assertEqual(linha, ["novasce-ajustes", "systemsettings"])
        busca = self.no_node("com.novasce.topo/contents/ui/Busca.qml", [base % ("daCasa", r"\["), r"readonly property var reservas: ([^\n]*)", r"readonly property var portas: ([^\n]*)"],
            js + 'const portas = @2, daCasa = @0; r.push([daCasa.find(a => a[1] === "Ajustes")[0], @1]) }')
        # O Tenancy da web some da busca; o painel completo do KDE ainda se acha pelo nome dele.
        self.assertEqual(busca, [["novasce-ajustes", ["novasce-tenancy"]], ["systemsettings", ["novasce-ajustes"]]])

    def test_entrada_liga_e_volta_byte_a_byte(self):
        from unittest import mock
        casa = Path(self.tmp.name)
        c = self.c
        c.ENTRADA_CONFIG, c.ENTRADA_ESTADO, c.ENTRADA_CHAVE = casa / "greeter/.config", casa / "login/cara", casa / "etc/entrada-cara-nova"
        c.ENTRADA_ETC = casa / "etc"
        c.ENTRADA_CONFIG.mkdir(parents=True)
        c.ENTRADA_ETC.mkdir()
        antes = "[General]\nColorScheme=BreezeLight\n\n[Icons]\nTheme=breeze\n"
        (c.ENTRADA_CONFIG / "kdeglobals").write_text(antes)
        principal = "[Autologin]\n\n[General]\n\n[Users]\n"  # como vem no /etc/plasmalogin.conf
        (c.ENTRADA_ETC / "plasmalogin.conf").write_text(principal)
        refeito = []
        with mock.patch.object(c.os, "getuid", return_value=0), mock.patch.object(c, "refaz_o_fundo", lambda: refeito.append(1)), mock.patch.object(c, "da_conta_do_greeter", lambda: None):
            self.assertEqual(c.entrada("ligar"), 0)
            g = (c.ENTRADA_CONFIG / "kdeglobals").read_text()
            self.assertIn("ColorScheme=NovasceCaraNova", g)
            self.assertIn("Theme=breeze", g)
            self.assertTrue(c.ENTRADA_CHAVE.exists())
            conf = (c.ENTRADA_ETC / "plasmalogin.conf").read_text()
            self.assertIn("WallpaperPluginId=com.novasce.entrada", conf)
            self.assertIn("ShowClock=false", conf)
            self.assertIn("[Autologin]", conf)
            self.assertEqual(c.entrada("ligar"), 0, "ligar de novo não guarda a cara nova como se fosse a de antes")
            self.assertFalse(self.le("kwinrc") and "kwin4_decoration_qml_novasce" in self.le("kwinrc"), "a entrada não mexe na conta de quem roda")
            self.assertEqual(c.entrada("desligar"), 0)
        self.assertEqual((c.ENTRADA_CONFIG / "kdeglobals").read_text(), antes)
        self.assertEqual((c.ENTRADA_ETC / "plasmalogin.conf").read_text(), principal)
        self.assertFalse(c.ENTRADA_CHAVE.exists())
        self.assertEqual(len(refeito), 2)
        self.assertEqual(c.CONFIG, self.config, "a casa de quem roda volta a ser a de antes")

    def test_entrada_ligada_pela_imagem_anterior_se_refaz_com_o_cartao(self):
        from unittest import mock
        c, casa = self.c, Path(self.tmp.name)
        c.ENTRADA_CONFIG, c.ENTRADA_ESTADO, c.ENTRADA_CHAVE, c.ENTRADA_ETC = casa / "greeter/.config", casa / "login/cara", casa / "etc/entrada-cara-nova", casa / "etc"
        c.ENTRADA_ETC.mkdir()
        conf, principal = c.ENTRADA_ETC / "plasmalogin.conf", "[Autologin]\n\n[General]\n\n[Users]\n"
        conf.write_text(principal)
        do_antigo = {"plasmalogin.conf": {  # o que a 2026.12.31.2 grava
            "[Greeter]": {"WallpaperPluginId": "com.novasce.frequencia"},
            "[Greeter][Wallpaper][com.novasce.frequencia][General]": {"saudacao": "false", "cartao": "file:///var/lib/novasce-login/cartao.png"}}}
        with mock.patch.object(c.os, "getuid", return_value=0), mock.patch.object(c, "refaz_o_fundo", lambda: None), mock.patch.object(c, "da_conta_do_greeter", lambda: None):
            self.assertEqual(c.entrada("renovar"), 0)
            self.assertEqual(conf.read_text(), principal, "desligada, nada muda")
            for renova in (True, False):
                with mock.patch.object(c, "ENTRADA_FUNDO", do_antigo):
                    c.entrada("ligar")
                antigo = conf.read_text()
                self.assertIn("WallpaperPluginId=com.novasce.frequencia", antigo)
                if renova:
                    with mock.patch.object(c, "PECAS", casa / "sem-as-pecas"):
                        c.entrada("renovar")
                    self.assertEqual(conf.read_text(), antigo, "sem a peça nova, fica como está")
                    c.entrada("renovar")
                    s = c.secoes(conf.read_text())
                    self.assertEqual(c.pega(s, "[Greeter]", "WallpaperPluginId"), "WallpaperPluginId=com.novasce.entrada")
                    self.assertEqual(c.pega(s, "[Greeter][Wallpaper][com.novasce.entrada][General]", "cartao"), "cartao=file:///var/lib/novasce-login/cartao.png")
                    self.assertNotIn("frequencia", conf.read_text())
                    novo = conf.read_text()
                    c.entrada("renovar")
                    self.assertEqual(conf.read_text(), novo)
                c.entrada("desligar")
                self.assertEqual(conf.read_text(), principal, "a volta é byte a byte, com ou sem o passo")
        servico = (RAIZ / "system_files/usr/lib/systemd/system/novasce-login-qr.service").read_text()
        self.assertIn("ExecStartPre=-/usr/bin/novasce-cara entrada renovar\nExecStart=", servico)

    def test_entrada_recusa_atalho_na_pasta_da_conta_do_greeter(self):
        from unittest import mock
        c, casa = self.c, Path(self.tmp.name)
        fora = casa / "fora"
        fora.mkdir()
        (fora / "kdeglobals").write_text("de outro\n")
        c.ENTRADA_ESTADO, c.ENTRADA_CHAVE, c.ENTRADA_ETC = casa / "login/cara", casa / "etc/entrada-cara-nova", casa / "etc"
        for n, atalho in enumerate((".", ".config", ".config/kdeglobals", ".config/kdeglobals.novasce")):
            greeter = casa / f"greeter{n}"
            c.ENTRADA_CONFIG = greeter / ".config"
            onde = greeter / atalho
            onde.parent.mkdir(parents=True, exist_ok=True)
            onde.symlink_to(fora if n < 2 else fora / "kdeglobals")
            with mock.patch.object(c.os, "getuid", return_value=0), mock.patch.object(c, "refaz_o_fundo", lambda: self.fail("não era para mexer")):
                for acao in ("ligar", "desligar"):
                    self.assertEqual(c.entrada(acao), 1, (atalho, acao))
            self.assertFalse(c.ENTRADA_CHAVE.exists() or c.ENTRADA_ESTADO.exists(), atalho)
            self.assertEqual({f.name: f.read_text() for f in fora.iterdir()}, {"kdeglobals": "de outro\n"}, atalho)

    def test_dono_da_pasta_do_greeter_nao_segue_atalho(self):
        import pwd
        from unittest import mock
        c, dados = self.c, []
        c.ENTRADA_CONFIG = Path(self.tmp.name) / "greeter/.config"
        c.ENTRADA_CONFIG.mkdir(parents=True)
        (c.ENTRADA_CONFIG / "kdeglobals").symlink_to("/lugar/nenhum")
        with mock.patch.object(pwd, "getpwnam", return_value=mock.Mock(pw_uid=7, pw_gid=8)), mock.patch.object(c.os, "lchown", lambda *a: dados.append(a)), mock.patch.object(c.os, "chown", lambda *a: self.fail("chown segue o atalho")):
            c.da_conta_do_greeter()
        self.assertEqual(dados, [(f, 7, 8) for f in (c.ENTRADA_CONFIG.parent, c.ENTRADA_CONFIG, c.ENTRADA_CONFIG / "kdeglobals")])

    def test_fechar_o_terminal_no_meio_nao_para_a_troca(self):
        from unittest import mock
        c, feito = self.c, []
        antes = signal.getsignal(signal.SIGHUP)
        self.addCleanup(signal.signal, signal.SIGHUP, antes)
        self.addCleanup(setattr, sys, "stdout", sys.stdout)

        class Fechado:  # o terminal que sumiu responde assim a quem escreve
            def write(self, _):
                raise OSError(5, "Input/output error")

            def flush(self):
                pass

        def roda(*cmd, **_):
            feito.append(cmd[2])
            if cmd[2] == "stop":
                sys.stdout = Fechado()
                os.kill(os.getpid(), signal.SIGHUP)
            return 0, "active"

        with mock.patch.multiple(c, PRECISA=[], painel=lambda _: "active", roda=roda, avisa_programas=lambda: None, monta=lambda: False, faltando=lambda: ["com.novasce.topo"], solta_atalho=lambda: None):
            self.assertEqual(c.ligar(), 1)
        self.assertEqual([x for x in feito if x in ("stop", "start")][-1], "start", "o painel volta")
        self.assertFalse(c.ligada())
        for nome, texto in ANTES.items():
            self.assertEqual(self.le(nome), texto, nome)

    def test_fechar_o_terminal_no_meio_nao_para_a_volta(self):
        from unittest import mock
        c, feito = self.c, []
        self.addCleanup(signal.signal, signal.SIGHUP, signal.getsignal(signal.SIGHUP))
        c.guarda()
        c.veste()

        def roda(*cmd, **_):
            feito.append(cmd[2])
            if cmd[2] == "stop":
                os.kill(os.getpid(), signal.SIGHUP)  # sem a proteção, o teste morre aqui
            return 0, "active"

        with mock.patch.multiple(c, roda=roda, avisa_programas=lambda: None, solta_atalho=lambda: None):
            self.assertEqual(c.desligar(), 0)
        self.assertEqual([x for x in feito if x in ("stop", "start")], ["stop", "start"])
        self.assertFalse(c.ligada())
        for nome, texto in ANTES.items():
            self.assertEqual(self.le(nome), texto, nome)

    def test_a_tranca_entra_e_sai_com_a_cara_nova(self):
        from unittest import mock
        c = self.c
        gancho = self.config / "systemd/user/plasma-kwin_wayland.service.d/novasce-cara.conf"
        with mock.patch.object(c, "roda", lambda *_, **__: (0, "")):
            c.guarda()
            c.veste()
            c.liga_guardas()
            self.assertEqual(gancho.read_text(), "[Service]\nEnvironment=PLASMA_DEFAULT_SHELL=com.novasce.tranca\n")
            s = c.secoes(self.le("kscreenlockerrc"))
            self.assertEqual(c.pega(s, "[Greeter][LnF][General]", "novasce"), "novasce=true")
            self.assertEqual(c.pega(s, "[Daemon]", "Timeout"), "Timeout=3", "o tempo que a pessoa escolheu para trancar fica")
            self.assertEqual(c.desligar(), 0)
        self.assertEqual(self.le("kscreenlockerrc"), ANTES["kscreenlockerrc"])
        self.assertFalse(gancho.parent.exists())
        # O nome do pacote, o arquivo que o kscreenlocker procura e a chave têm de bater com o que o comando grava.
        pacote = SHARE / "plasma/shells/com.novasce.tranca"
        meta = json.loads((pacote / "metadata.json").read_text())
        self.assertEqual((meta["KPlugin"]["Id"], meta["X-Plasma-APIVersion"]), ("com.novasce.tranca", "2"))
        self.assertIn('<entry name="novasce" type="Bool"><default>false</default>', (pacote / "contents/lockscreen/config.xml").read_text())

    def test_quem_ja_tinha_a_cara_nova_recebe_a_tranca_com_a_imagem(self):
        """Ligou numa imagem sem a tranca, que não guardou o kscreenlockerrc, e recebeu esta."""
        from unittest import mock
        c = self.c
        gancho = self.config / "systemd/user/plasma-kwin_wayland.service.d/novasce-cara.conf"
        with mock.patch.multiple(c, roda=lambda *_, **__: (0, ""), monta=lambda: True):
            novas = c.CHAVES
            with mock.patch.object(c, "CHAVES", {n: g for n, g in novas.items() if n != "kscreenlockerrc"}):
                c.guarda()
                c.veste()
                c.grava(c.ESTADO / "antes/versao", c.versao())
            self.assertFalse(gancho.exists())
            c.renova()
            self.assertTrue(gancho.exists(), "sem o gancho, a tranca segue a do KDE")
            self.assertEqual(c.pega(c.secoes(self.le("kscreenlockerrc")), "[Greeter][LnF][General]", "novasce"), "novasce=true")
            self.assertEqual(c.desligar(), 0)
        self.assertFalse(gancho.exists())
        for nome, texto in ANTES.items():
            self.assertEqual(self.le(nome), texto, nome)

    def test_a_porta_da_tranca_nao_depende_do_desenho(self):
        """A porta escolhe a tela, e só o que vem no Qt pode fazer falta a ela. Destrancar é do KDE: ninguém aqui toca no logind."""
        pasta = SHARE / "plasma/shells/com.novasce.tranca/contents/lockscreen"
        porta = (pasta / "LockScreen.qml").read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"^import .*", porta, re.M), ["import QtQuick"])
        self.assertIn("org.kde.plasma.desktop/contents/lockscreen/LockScreen.qml", porta)
        self.assertIn('"Reserva.qml"', porta)
        self.assertEqual(re.findall(r"^import .*", (pasta / "Reserva.qml").read_text(encoding="utf-8"), re.M), ["import QtQuick"])
        for f in pasta.glob("*.qml"):
            self.assertIsNone(re.search(r"loginctl|login1|DBus|XMLHttpRequest", f.read_text(encoding="utf-8")), f.name)

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_enter_antes_de_o_kde_pedir_a_senha(self):
        """O KDE perde a resposta dada dentro do aviso da pergunta: ela vai na volta seguinte do laço, uma vez só."""
        kde = """const fila = [], Qt = { callLater: f => fila.includes(f) || fila.push(f), quit: () => r.push("sai") };
            const volta = () => fila.splice(0).forEach(f => f());
            let avisando = false;
            const authenticator = { startAuthenticating: () => r.push("começa"), stopAuthenticating: () => r.push("para"), respond: s => r.push((avisando ? "perdida " : "recebida ") + s) };
            const pergunta = () => { avisando = true; pedido("Senha:"); pedido("Senha:"); avisando = false; volta() };
            """
        f = r"\n    (function %s\(.*?\n    \})\n"
        linha = r"\n    (function %s\([^\n]*\})[^\n]*\n"
        tempo = r"Timer \{ interval: 20000; running: %s; onTriggered: (\{.*?\}) \}\n"
        desenho = self.no_node("../shells/com.novasce.tranca/contents/lockscreen/Desenho.qml",
            [f % "pedido", linha % "mandaGuardada", f % "manda", f % "envia", linha % "limpa", tempo % r"Comum\.conferindo"], kde + """
            const Comum = { senha: "", pediu: false, guardada: false, conferindo: false, aberta: false }, campo = { get text() { return Comum.senha } }, tela = { limpa };
            @0; @1; @2; @3; @4; const acabou = () => @5;
            Comum.senha = "certa"; envia(); envia(); pergunta(); r.push(Comum.conferindo);
            Comum.conferindo = false; pergunta(); Comum.senha = "outra"; envia();
            Comum.conferindo = false; envia(); acabou(); r.push([Comum.conferindo, Comum.senha]); pergunta();
            envia(); Comum.conferindo = false; envia(); limpa(); pergunta()""")
        self.assertEqual(desenho, ["começa", "recebida certa", True, "recebida outra", "começa", "para", "começa", [False, "outra"], "recebida outra", "começa"])
        reserva = self.no_node("../shells/com.novasce.tranca/contents/lockscreen/Reserva.qml",
            [linha % "pedido", linha % "mandaGuardada", linha % "manda", r"onAccepted: (\{.*?\n                \})\n", r"function onFailed(\(tipo\) \{.*?\n        \})\n", tempo % r"reserva\.conferindo"], kde + """
            let pediu = false, guardada = false, conferindo = false; const campo = { text: "" }, aviso = {};
            @0; @1; @2;
            const reserva = { manda, get pediu() { return pediu }, set pediu(v) { pediu = v }, get guardada() { return guardada }, set guardada(v) { guardada = v }, get conferindo() { return conferindo }, set conferindo(v) { conferindo = v } };
            const enter = t => { const text = campo.text = t; @3 }, falhou = tipo => (function @4)(tipo), acabou = () => @5;
            enter("certa"); enter("certa"); pergunta(); r.push(aviso.text); falhou(0); r.push(campo.text, conferindo); pergunta();
            enter("outra"); acabou(); r.push([conferindo, campo.text]); enter(""); pergunta()""")
        self.assertEqual(reserva, ["recebida certa", "Conferindo", "começa", "", False, "recebida outra", "para", "começa", [False, "outra"]])

    def test_o_fundo_da_entrada_so_importa_o_que_nao_falha(self):
        ui = SHARE / "plasma/wallpapers/com.novasce.entrada/contents/ui"
        main = (ui / "main.qml").read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"^import .*", main, re.M), ["import QtQuick", "import org.kde.plasma.plasmoid"])
        # A linha da tela de ligar e a da tela de entrar moram no mesmo lugar.
        script = (SHARE / "plymouth/themes/novasce-cara-nova/novasce-cara-nova.script").read_text(encoding="utf-8")
        entrada = (ui / "Entrada.qml").read_text(encoding="utf-8")
        self.assertIn("A * 0.583", script)
        self.assertIn("alturaDaLinha: .583", entrada)
        self.assertIn("L * 0.125", script)
        self.assertIn("entrada.width * .125", entrada)

    def programa(self, nome):
        arq = SHARE / "plasma/plasmoids/com.novasce.topo/contents/code" / nome
        spec = importlib.util.spec_from_file_location(nome[:-3], arq)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        return m

    def lista_de_ensaio(self):
        m, casa = self.programa("arquivos.py"), Path(self.tmp.name) / "pessoa"
        agora = time.time()
        for nome, dias in (("Trabalho/Relatório da obra.pdf", 1), ("Trabalho/relatorio velho.odt", 400), ("Trabalho/Obra/planta.png", 0), (".segredo/relatorio.txt", 0), ("node_modules/relatorio.js", 0), ("ontem no mar.txt", 30)):
            f = casa / nome
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text("x")
            os.utime(f, (agora - 86400 * dias,) * 2)
        rede = casa / "Rede"
        rede.mkdir()
        (rede / "relatorio da rede.txt").write_text("x")
        os.utime(rede, (agora - 86400 * 9,) * 2)
        return m, casa, "\n".join(m.linhas(m.varre(str(casa), {str(rede)}), datetime.date.today())) + "\n"

    def test_lista_de_arquivos_so_nomes_do_mais_novo_ao_mais_velho(self):
        m, casa, texto = self.lista_de_ensaio()
        campos = [x.split("\t") for x in texto.splitlines()]
        nomes = [os.path.basename(c[3]) for c in campos if c[2] == "f"]
        self.assertEqual(nomes, ["planta.png", "Relatório da obra.pdf", "ontem no mar.txt", "relatorio velho.odt"], "escondido, dependência e pasta de rede ficam de fora")
        obra = next(c for c in campos if c[3].endswith("da obra.pdf"))
        self.assertEqual(obra[0], "\x02ontem\x01relatorio\x01da\x01obra\x01pdf")
        self.assertEqual(m.montagens_de_rede("a /casa/Minha\\040nuvem fuse.rclone rw 0 0\nb /x btrfs rw 0 0\nc /y nfs4 rw 0 0\n"), {"/casa/Minha nuvem", "/y"})
        self.assertEqual(m.varre(str(casa), prazo=-1), [], "o prazo vale")

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_a_busca_acha_pelo_comeco_de_cada_palavra(self):
        """Roda o achaArquivos do Busca.qml sobre a lista que o arquivos.py escreve."""
        texto = self.lista_de_ensaio()[2]
        qml = (SHARE / "plasma/plasmoids/com.novasce.topo/contents/ui/Busca.qml").read_text(encoding="utf-8")
        funcao = re.search(r"\n    function achaArquivos.*?\n    }\n", qml, re.S).group(0)
        casos = {"relat": ["Relatório da obra.pdf", "relatorio velho.odt"], "obra rel": ["Relatório da obra.pdf"], "atorio": [], "ontem": ["Relatório da obra.pdf", "ontem no mar.txt"], "relat ontem": ["Relatório da obra.pdf"], "...": []}
        js = f"const arquivos = {json.dumps(texto)};{funcao};console.log(JSON.stringify({json.dumps(list(casos))}.map(q => achaArquivos(q, 9).map(f => f.caminho.split('/').pop()))))"
        saida = json.loads(subprocess.run(["node", "-e", js], capture_output=True, text=True, check=True).stdout)
        self.assertEqual(dict(zip(casos, saida)), casos)

    def no_node(self, arquivo, trecho, js):
        """Roda no node um pedaço do QML, com o resto da tela de mentira, e devolve o que o js pôs em r."""
        qml = (SHARE / "plasma/plasmoids" / arquivo).read_text(encoding="utf-8")
        pedacos = [re.search(t, qml, re.S).group(1) for t in trecho]
        for n, p in enumerate(pedacos):
            js = js.replace(f"@{n}", p)
        saida = subprocess.run(["node", "-e", f"const r = [];{js};console.log(JSON.stringify(r))"], capture_output=True, text=True)
        self.assertEqual(saida.returncode, 0, saida.stderr)
        return json.loads(saida.stdout)

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_a_busca_mostra_aplicativo_que_nao_e_da_casa(self):
        """O KDE dá o aplicativo com o código exec://, o mesmo do comando de terminal. Copiado do Plasma 6.8.4."""
        do_kde = [["exec:///usr/bin/konsole", "Konsole", "org.kde.konsole"], ["exec:///usr/bin/systemsettings", "Configurações do sistema", "systemsettings"],
                  ["exec:///usr/bin/konsole-comando", "Executar konsole", ""], ["exec:///usr/libexec/novasce/abrir-web tenancy", "Tenancy", "novasce-tenancy"],
                  ["exec:///usr/bin/tenancy", "Tenancy", "com.novasce.Tenancy"], ["krunner_systemsettings_kcm_soundtheme", "Sons do sistema", "kcm_soundtheme"], ["krunner_keys", "Abrir nova janela - Konsole", ""],
                  ["exec:///usr/bin/novasce-ajuda --loja", "Loja", "novasce-loja"], ["exec:///usr/bin/novasce-ajuda --senhas", "Senhas", "novasce-senhas"]]
        f = r"\n    (function %s\(.*?\n    \})\n"
        linha = r"\n    (function %s\([^\n]*\})[^\n]*\n"
        r = self.no_node("com.novasce.topo/contents/ui/Busca.qml",
            [f % "arruma", linha % "liso", linha % "peso", linha % "caminho", r"readonly property var fontes: (\[[^\n]*\])"], f"const tudo = {json.dumps(do_kde)}; let doKde = [];" + """
            let termo = "", itens = [], espera = false; const cabem = 12, dasTarefas = 3, fontes = @4, reservas = ["novasce-tenancy"], portas = [["IA", "ia"], ["Notas", "notas"]];
            const Milou = { ResultsModel: { IdRole: 0, UrlsRole: 2, CategoryRole: 3 } }, Qt = { DisplayRole: 1, DecorationRole: 4 }, TaskManager = { AbstractTasksModel: {} };
            const busca = { rowCount: () => doKde.length, index: i => i, data: (i, papel) => papel === 2 ? (doKde[i][2] ? ["file:///usr/share/applications/" + doKde[i][2] + ".desktop"] : []) : doKde[i][papel] };
            const casa = ["com.novasce.Tenancy", "Tenancy", "tenancy"], atalhos = { count: 1, makeModelIndex: i => i, data: () => casa[0] }, app = () => casa, figura = n => n, achaArquivos = () => [];
            @1; @2; @3; @0;
            for (termo of ["konsole", "sistema", "tenancy", "loja", "senha"]) { doKde = tudo.filter(m => liso(m[1]).includes(termo)); arruma(); r.push(itens.map(i => i.nome + ", " + i.tipo)) }""")
        self.assertEqual(r[0], ["Konsole, Aplicativo"], "sem o comando de terminal e sem o atalho de teclado")
        self.assertEqual(r[1], ["Configurações do sistema, Aplicativo", "Sons do sistema, Ajuste"])
        self.assertEqual(r[2], ["Tenancy, Aplicativo"], "um Tenancy só")
        self.assertEqual(r[3:], [["Loja, Aplicativo"], ["Senhas, Aplicativo"]])

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_busca_fechada_nao_guarda_a_lista_e_clique_duplo_abre_uma_vez(self):
        busca = "com.novasce.topo/contents/ui/Busca.qml"
        r = self.no_node(busca, [r"onNewData: (\(c, d\) => \{.*?\n        \})\n"], """
            const tela = { visible: false, arquivos: "", termo: "", arruma() {} }, relogio = {}, disconnectSource = () => {};
            const chegou = @0;
            chegou("arquivos.py'", { stdout: "lista" }); r.push(tela.arquivos);
            tela.visible = true; chegou("arquivos.py'", { stdout: "lista" }); r.push(tela.arquivos)""")
        self.assertEqual(r, ["", "lista"])
        r = self.no_node(busca, [r"\n    (function roda\(i\) \{.*?\n    \})\n", r"\n    (function abreEndereco[^\n]*)"], """
            const termo = "x", total = 2, itens = [{ casa: -1, url: "file:///a" }], tarefas = [{ url: "https://t/1" }];
            const saida = { running: false, start() { this.running = true } }, Qt = { openUrlExternally: u => r.push(u) };
            @0 @1
            roda(0); roda(0); saida.running = false; roda(1); roda(1)""")
        self.assertEqual(r, ["file:///a", "https://t/1"])

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_tudo_fecha_janela_pelo_teclado(self):
        r = self.no_node("com.novasce.linha/contents/ui/Tudo.qml", [r"Keys.onPressed: (e => \{.*?\n            \})\n", r"\n    (function encerra[^\n]*)"], """
            const Qt = new Proxy({}, { get: (_, k) => k }), janelas = { makeModelIndex: i => i, requestClose: i => r.push("fecha " + i) };
            let noFechar = false; const qual = v => v + 10; @1
            const tela = { sel: 1, quantas: 2, encerra, traz: v => r.push("traz " + v), anda() { noFechar = false }, fecha: () => r.push("sai"), get noFechar() { return noFechar }, set noFechar(v) { noFechar = v } };
            const tecla = @0, t = (key, isAutoRepeat = false) => tecla({ key, isAutoRepeat });
            t("Key_Return"); t("Key_Right"); t("Key_Return"); t("Key_Return", true); t("Key_Return");
            t("Key_Right"); t("Key_Left"); t("Key_Enter"); t("Key_Right"); t("Key_Down"); t("Key_Enter");
            t("Key_Delete"); t("Key_Delete", true); t("Key_Escape")""")
        self.assertEqual(r, ["traz 1", "fecha 11", "traz 1", "traz 1", "traz 1", "fecha 11", "sai"])

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_tudo_abre_a_loja_e_as_senhas(self):
        """Depois das janelas vêm as duas portas: a seta chega nelas, Enter abre, e nada ali se fecha."""
        linha = r"\n    (function %s\([^\n]*)"
        r = self.no_node("com.novasce.linha/contents/ui/Tudo.qml", [r"readonly property var portas: (\[[^\n]*\n[^\n]*)", r"\n    (function porta\(.*?\n    \})\n", linha % "traz", linha % "encerra", linha % "anda"], """
            for (const instaladas of [true, false]) {
                const StandardPaths = { locate: (_, a) => instaladas ? a : "" }, portas = @0, quantas = 2, total = quantas + portas.length;
                const TaskManager = { AbstractTasksModel: {} }, rolo = {}, fecha = () => r.push("sai");
                const atalhos = { count: 2, makeModelIndex: i => i, data: i => "applications:" + ["novasce-loja", "novasce-senhas"][i] + ".desktop", requestActivate: i => r.push("abre " + i) };
                const janelas = { makeModelIndex: i => i, requestActivate: i => r.push("traz " + i), requestClose: i => r.push("fecha " + i) }, qual = v => v < quantas ? v + 10 : -1;
                let sel = 0, noFechar = false; @1; @2; @3; @4;
                for (let i = 0; i < 5; i++) { traz(sel); encerra(sel); anda(1) }
            }""")
        self.assertEqual(r, ["traz 10", "sai", "fecha 10", "traz 11", "sai", "fecha 11", "abre 0", "sai", "abre 1", "sai", "traz 10", "sai", "fecha 10"]
                         + ["traz 10", "sai", "fecha 10", "traz 11", "sai", "fecha 11"] * 2 + ["traz 10", "sai", "fecha 10"])

    def test_loja_e_senhas_no_menu_e_na_busca(self):
        """O menu do KDE e o motor da busca leem o arquivo .desktop: o nome, as palavras e o ícone nos dois temas."""
        for peca, nome, palavra in (("loja", "Loja", "instalar"), ("senhas", "Senhas", "bitwarden")):
            texto = (SHARE / f"applications/novasce-{peca}.desktop").read_text(encoding="utf-8")
            self.assertIn(f"\nName={nome}\n", texto)
            self.assertIn(f"\nExec=/usr/bin/novasce-ajuda --{peca}\n", texto)
            self.assertIn(f"\nIcon=novasce-{peca}\n", texto)
            self.assertIn(palavra + ";", texto)
            self.assertNotIn("NoDisplay", texto)
            self.assertIsNone(re.search("[\u2014\u00b7]", texto))
            for f in (f"hicolor/scalable/status/novasce-{peca}.svg", f"novasce-cara-nova/apps/scalable/novasce-{peca}.svg", f"novasce-cara-nova/apps/16/novasce-{peca}.svg"):
                self.assertTrue((SHARE / "icons" / f).exists(), f)

    def test_tarefas_do_tenancy(self):
        m, casa = self.programa("tarefas.py"), Path(self.tmp.name) / "pessoa"
        pedidos, resposta = [], {"status": 200, "corpo": {"data": [
            {"id": "1", "title": "Outra coisa", "status": "FAZENDO"}, {"id": "2", "title": "Orçamento\n da vitrine", "status": "FEITO"},
            {"id": "a/3", "title": "Refazer o orçamento", "status": "FAZENDO"}, {"id": 4, "title": "torta"}]}}

        class Servidor(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                pedidos.append((self.path, self.headers["Authorization"], self.headers["X-Linha"]))
                self.send_response(resposta["status"])
                self.send_header("Location", "/outro")
                self.end_headers()
                self.wfile.write(json.dumps(resposta["corpo"]).encode())

            def log_message(self, *_):
                pass

        srv = http.server.HTTPServer(("127.0.0.1", 0), Servidor)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.addCleanup(srv.server_close)
        self.addCleanup(srv.shutdown)
        (casa / ".config/novasce").mkdir(parents=True)
        config = casa / ".config/novasce/tenancy.json"
        config.write_text(json.dumps({"api": f"http://127.0.0.1:{srv.server_port}/api/v1", "web": "https://tenancy.exemplo.invalid"}))
        m.do_cofre = lambda: None
        self.assertEqual(m.main([], casa), {"estado": "sem-conta", "itens": []})

        def guarda(prazo, modo=0o600):
            meio = base64.urlsafe_b64encode(json.dumps({"exp": time.time() + prazo}).encode()).decode().rstrip("=")
            arq = casa / ".local/state/novasce/tenancy-sessao"
            arq.parent.mkdir(parents=True, exist_ok=True)
            arq.write_text(f"x.{meio}.x")
            arq.chmod(modo)
            return f"x.{meio}.x"

        guarda(60, 0o644)
        self.assertEqual(m.main([], casa)["estado"], "sem-conta", "reserva aberta a outros não se lê")
        guarda(-60)
        self.assertEqual(m.main(["obra"], casa)["estado"], "venceu")
        chave = guarda(60)
        self.assertEqual(m.main([], casa), {"estado": "ok", "itens": []})
        self.assertEqual(pedidos, [], "abrir a busca não usa a rede")
        r = m.main(["or%C3%A7amento"], casa)
        self.assertEqual([(t["titulo"], t["situacao"], t["url"]) for t in r["itens"]], [
            ("Refazer o orçamento", "Fazendo", "https://tenancy.exemplo.invalid/tarefas/a%2F3"),
            ("Orçamento da vitrine", "Feito", "https://tenancy.exemplo.invalid/tarefas/2"),
            ("Outra coisa", "Fazendo", "https://tenancy.exemplo.invalid/tarefas/1")])
        self.assertTrue(pedidos[0][0].startswith("/api/v1/tasks?search=or%C3%A7amento&page=1&"))
        self.assertEqual(pedidos[0][1:], (f"Bearer {chave}", "todas"))
        self.assertNotIn(chave, json.dumps(r))
        for status, estado in ((401, "venceu"), (403, "sem-acesso"), (500, "sem-rede"), (302, "sem-rede")):
            resposta["status"] = status
            self.assertEqual(m.main(["obra"], casa)["estado"], estado, status)
        self.assertFalse([p for p in pedidos if p[0] == "/outro"], "a chave não segue desvio")
        config.write_text(json.dumps({"api": "http://exemplo.invalid/api/v1"}))
        self.assertEqual(m.main(["obra"], casa)["estado"], "sem-conta", "sem https a chave não sai")

    def test_a_pergunta_a_ia_so_existe_para_quem_ligou(self):
        """Desligada, a busca é a de sempre: o texto dela mora num arquivo só, que nem se carrega (docs/pedir-pela-busca.md)."""
        ui = SHARE / "plasma/plasmoids/com.novasce.topo/contents/ui"
        for f in (SHARE / "plasma").rglob("*"):
            if f.suffix in (".qml", ".js", ".json") and f.name != "Pergunta.qml":
                sem_comentario = re.sub(r"(^|\s)//[^\n]*", "", f.read_text(encoding="utf-8"))
                self.assertIsNone(re.search(r"\bpedir\b|à IA|com\.novasce\.Pergunta", sem_comentario, re.I), f)
        busca = (ui / "Busca.qml").read_text(encoding="utf-8")
        self.assertIn("property bool perguntar: false", busca)
        self.assertEqual(re.findall(r"[^\n]*Pergunta\.qml\"[^\n]*", busca), ['    onPerguntarChanged: if (perguntar) daIa.setSource("Pergunta.qml", { tela: tela }); else { naPergunta = false; daIa.source = "" }'])
        self.assertNotIn("workspace.dbus", busca, "sem o módulo do barramento a busca continua abrindo")
        # Um id com o nome de um campo de outro objeto toma o lugar dele: "pergunta" é do relógio das tarefas.
        self.assertNotRegex(busca, r"\bid: pergunta\b")
        resposta = (ui / "Pergunta.qml").read_text(encoding="utf-8")
        self.assertNotRegex(resposta, r"RichText|StyledText|MarkdownText|openUrl|onLinkActivated|connectSource|TextEdit\.AutoText")
        self.assertEqual(resposta.count("text: p.estado.resposta"), 1)

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_o_enter_so_pergunta_na_linha_escolhida_pela_seta(self):
        linha = r"\n    (function %s\([^\n]*\})[^\n]*\n"
        r = self.no_node("com.novasce.topo/contents/ui/Busca.qml", [linha % "entra", r"\n    (function anda\(.*?\n    \})\n", r"onNewData: (\(c, d\) => \{.*?\n        \})\n"], """
            let sel = 0, naPergunta = false, total = 0, oferta = false, espera = false, termo = "x";
            const relogio = { running: false }, busca = { querying: false }, roda = i => r.push("abre " + i);
            const daIa = { item: { get oferta() { return oferta }, pergunta: t => r.push("pergunta " + t) } };
            @0; @1;
            const para = passos => { sel = 0; naPergunta = false; for (const p of passos) anda(p); return [sel, naPergunta] };
            total = 3; r.push(para([1, 1, 1]), para([-1]), para([]));              // desligada: as setas de sempre
            oferta = true; r.push(para([1, 1, 1]), para([1, 1, 1, 1]), para([-1]), para([-1, -1]));
            total = 0; r.push(para([1]), para([-1]), para([]));
            entra(); relogio.running = true; para([]); entra(); r.push(espera); para([1]); entra();   // com a linha escolhida, e só assim
            oferta = false; r.push(para([1]));
            const vez = { pergunta: "" };
            const abriu = (tela, saida) => { const disconnectSource = () => {}, vezDasTarefas = vez; (@2)("tarefas.py'", { stdout: saida }); return tela.perguntar };
            r.push(abriu({ visible: true }, '{"estado":"ok","itens":[]}'), abriu({ visible: true }, '{"estado":"ok","itens":[],"perguntar":true}'), abriu({ visible: true }, 'quebrou'))""")
        self.assertEqual(r[:3], [[0, False], [2, False], [0, False]])
        self.assertEqual(r[3:7], [[-1, True], [0, False], [-1, True], [2, False]])
        self.assertEqual(r[7:10], [[-1, True], [-1, True], [0, False]])
        self.assertEqual(r[10:13], ["abre 0", True, "pergunta x"])
        self.assertEqual(r[13:], [[0, False], False, True, False])

    def test_abrir_a_busca_diz_que_pode_perguntar_so_a_quem_ligou(self):
        """O programa de verdade, com a pasta da pessoa de mentira: sem a escolha, a resposta é a mesma de antes."""
        programa = SHARE / "plasma/plasmoids/com.novasce.topo/contents/code/tarefas.py"
        casa = Path(self.tmp.name) / "pessoa"
        (casa / ".config/novasce").mkdir(parents=True)
        for escolha in (None, '{"manha": true}', '{"perguntaIa": "true"}', '{"perguntaIa": true}', "[]", "{"):
            if escolha:
                (casa / ".config/novasce/preferencias.json").write_text(escolha)
            p = subprocess.run([sys.executable, "-IB", str(programa)], capture_output=True, text=True, env={"HOME": str(casa)})
            # Nem ligada: esta máquina de ensaio não tem papel, e sem papel ela não existe.
            self.assertEqual(json.loads(p.stdout), {"estado": "sem-conta", "itens": []}, p.stderr)

    def test_o_lugar_na_linha_nao_depende_do_que_esta_aberto(self):
        texto = (SHARE / "plasma/plasmoids/com.novasce.linha/contents/ui/main.qml").read_text(encoding="utf-8")
        self.assertIn("readonly property int lugares: apps.length + 1", texto)
        self.assertIn("x: vez * width; width: parent ? parent.width / raiz.lugares : 0", texto)
        self.assertNotIn("tarefas.count", texto)

    def test_texto_de_tela_sem_travessao_nem_ponto_do_meio(self):
        arquivos = [RAIZ / "system_files/usr/bin/novasce-cara", RAIZ / "cara-nova/instalar.sh"]
        arquivos += [f for p in self.c.SHARE for f in (SHARE / p).rglob("*") if f.suffix in (".qml", ".js", ".json", ".theme")]
        arquivos += (RAIZ / "cara-nova/icones").glob("*.py")
        arquivos += [f for p in self.c.SHARE for f in (SHARE / p).rglob("*") if f.suffix in (".qml", ".js", ".json", ".py")]
        for f in arquivos:
            self.assertIsNone(re.search("[\u2014\u00b7]", f.read_text(encoding="utf-8")), f)


# O que o Plasma 6.8 pede na barra (plasma-nm, plasma-pa, bluedevil, powerdevil e o aplicativo de avisos).
NIVEIS_WIFI = ("00", "20", "40", "60", "80", "100")
BARRA = [f"network-wireless-connected-{n}{x}" for n in NIVEIS_WIFI for x in ("", "-limited", "-locked")]
BARRA += [f"network-mobile-{n}" for n in ("0", "20", "40", "60", "80", "100")]
BARRA += ["network-wireless-disconnected", "network-wireless-bluetooth", "network-wired-activated", "network-wired-activated-limited",
          "network-wired-activated-locked", "network-wired-disconnected", "network-flightmode-on", "network-unavailable", "network-mobile-available"]
BARRA += [f"{p}-{n}" for p in ("audio-volume", "microphone-sensitivity") for n in ("muted", "low", "medium", "high")]
BARRA += ["audio-volume-high-warning", "audio-volume-high-danger", "battery-missing"]
BARRA += [f"battery-{n:03d}{x}" for n in range(0, 101, 10) for x in ("", "-charging", "-profile-performance", "-charging-profile-powersave")]
BARRA += ["network-bluetooth", "network-bluetooth-activated", "network-bluetooth-inactive", "notification-active", "notification-inactive", "notifications-disabled"]

# Um Breeze de mentira: um nome de cada caso que o nomes.py resolve.
BREEZE = """places/16/folder places/64/folder places/64/folder-git places/16/folder-downloads actions/16/folder-new actions/22/folder-new
actions/symbolic/folder-new-symbolic apps/48/preferences-system apps/48/preferences-system-network preferences/32/preferences-system-users
mimetypes/64/application-pdf mimetypes/64/text-x-python mimetypes/64/text-plain mimetypes/64/application-zip mimetypes/64/application-vnd.ms-excel
actions/22/text-wrap actions/22/image-rotate-symbolic devices/22/audio-card status/22/battery-ups actions/22/edit-copy
status/22/network-mobile-40-lte devices/64/drive-harddisk-encrypted mimetypes/64/none""".split()


class Icones(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.d = carrega("desenhar", "cara-nova/icones/desenhar.py")
        self.n = carrega("nomes", "cara-nova/icones/nomes.py")
        self.icones = Path(self.tmp.name) / "icons"
        self.tema = self.icones / "novasce-cara-nova"
        shutil.copytree(SHARE / TEMA, self.tema, symlinks=True)
        for nome in BREEZE:
            f = self.icones / "breeze" / f"{nome}.svg"
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text("<svg/>")
        (Path(self.tmp.name) / "types").write_text("application/x-coisa-nova\ntext/x-lingua\napplication/x-planilha\nx-content/audio-cdda\n")
        (Path(self.tmp.name) / "generic-icons").write_text("application/x-planilha:x-office-spreadsheet\n")

    def liga(self):
        return self.n.liga(self.tema, self.icones, Path(self.tmp.name))

    def alvo(self, nome):
        """O desenho que o KDE mostra para o nome: a volta completa, do nome pedido ao arquivo."""
        achado = self.n.acha(nome, {f.stem for f in self.tema.glob("*/*/*.svg")})
        return achado and next(self.tema.glob(f"*/*/{achado}.svg")).resolve()

    def test_os_svg_do_git_sao_os_do_desenhar(self):
        novo = Path(self.tmp.name) / "novo"
        self.d.grava(novo)
        lista = lambda p: {str(f.relative_to(p)): os.readlink(f) if f.is_symlink() else f.read_text() for f in p.rglob("*") if f.is_symlink() or f.is_file()}
        self.assertEqual(lista(novo), lista(SHARE / TEMA), "rode: python3 -I cara-nova/icones/desenhar.py")

    def test_todo_desenho_e_da_familia(self):
        for pasta, quadro, traco in (("16", "0 0 16 16", "1.01"), ("22", "1 1 22 22", "1.35"), ("scalable", "0 0 24 24", "1.35"), ("48", "0 0 24 24", "1")):
            arquivos = list((SHARE / TEMA).glob(f"*/{pasta}/*.svg"))
            self.assertEqual(len(arquivos), len(self.d.D))
            for f in arquivos:
                g = ElementTree.parse(f).getroot()
                self.assertEqual(g.get("viewBox"), quadro, f)
                self.assertEqual(g[1].get("stroke-width"), traco, f)
                self.assertEqual((g[1].get("class"), g[1].get("stroke"), g[1].get("stroke-linecap")), ("ColorScheme-Text", "currentColor", "round"), f)
                # Só as pastas, de 23 pixels para cima, têm o fundo claro; o resto é só o traço.
                claro = pasta in ("scalable", "48") and (f.stem == "folder" or f.stem.startswith("folder-"))
                self.assertEqual(re.findall(r"#[0-9A-Fa-f]{3,8}", f.read_text()), ["#060808", "#00666C"] if claro else ["#060808"], f)
                self.assertEqual(sum(c.get("fill") == "#00666C" and float(c.get("fill-opacity")) < .2 for c in g[1]), int(claro), f)
                self.assertEqual(f.read_text().count("ColorScheme-"), 2, f"{f}: só a cor do traço segue o esquema")

    def test_niveis_diferentes_tem_desenhos_diferentes(self):
        vistos = {}
        for nome, (contexto, _, grande, pequeno) in self.d.D.items():
            if contexto == "status":
                for tamanho, desenho in ((24, grande), (16, pequeno)):
                    self.assertNotIn((tamanho, desenho), vistos, f"{nome} igual a {vistos.get((tamanho, desenho))}")
                    vistos[tamanho, desenho] = nome

    def test_ligar_os_nomes(self):
        self.liga()
        self.assertEqual(self.n.confere(self.tema, self.icones), [])
        desenho = lambda nome: self.alvo(nome).stem
        for nome, esperado in {
            "folder-downloads": "folder-download", "folder-git": "folder", "folder-git-symbolic": "folder", "inode-directory": "folder",
            "application-pdf": "application-pdf", "text-x-python": "text-x-script", "text-plain": "text-x-generic", "application-zip": "application-x-archive",
            "application-vnd.ms-excel": "x-office-spreadsheet", "application-x-planilha": "x-office-spreadsheet",
            "application-x-coisa-nova": "application-octet-stream", "text-x-lingua": "text-x-generic",
            "network-mobile-40-lte": "network-mobile-40", "drive-harddisk-encrypted": "drive-harddisk", "org.kde.dolphin": "system-file-manager",
        }.items():
            self.assertEqual(desenho(nome), esperado, nome)
            self.assertIn("novasce-cara-nova", self.alvo(nome).parts, nome)

    def test_o_que_e_do_kde_continua_do_kde(self):
        self.liga()
        for nome in ("folder-new", "folder-new-symbolic", "preferences-system-network", "preferences-system-users", "text-wrap", "image-rotate-symbolic", "audio-card", "battery-ups"):
            self.assertIn("breeze", self.alvo(nome).parts, nome)
        self.assertIsNone(self.alvo("edit-copy"), "o que não cai em nenhum desenho nosso segue para o tema herdado")
        self.assertIsNone(self.alvo("com.google.Chrome"))
        self.assertIsNone(self.alvo("novasce-whatsapp"), "marca dos outros não se redesenha")
        self.assertIsNone(self.alvo("novasce-logo"), "o logo é só o vetor oficial")

    def test_sem_os_atalhos_a_conferencia_reclama(self):
        self.assertTrue(any("preferences-system-network" in e for e in self.n.confere(self.tema, self.icones)))

    def test_tamanho_que_o_tema_nao_tem_usa_o_mais_proximo(self):
        for nome in ("apps/96/preferences-system-novo", "apps/128/preferences-system-grande", "apps/8/preferences-system-mini", "apps/scalable/preferences-system-solto"):
            f = self.icones / "breeze" / f"{nome}.svg"
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text("<svg/>")
        self.liga()
        self.assertEqual(self.n.confere(self.tema, self.icones), [])
        for nome, tamanho in (("novo", "64"), ("grande", "64"), ("mini", "16"), ("solto", "64")):
            self.assertIn("breeze", (self.tema / "kde" / tamanho / f"preferences-system-{nome}.svg").resolve(strict=True).parts, nome)
        # Quem tem um tamanho do tema fica com ele: o vizinho não entra por cima.
        self.assertFalse((self.tema / "kde/64/preferences-system-network.svg").is_symlink())

    def test_atalho_quebrado_do_breeze_e_pulado_e_dito(self):
        for nome in ("apps/48/preferences-system-sumiu", "apps/22/preferences-system-network", "mimetypes/64/application-x-sumiu", "apps/96/preferences-system-sumiu"):
            f = self.icones / "breeze" / f"{nome}.svg"
            f.parent.mkdir(parents=True, exist_ok=True)
            f.symlink_to("nao-existe.svg")
        dito = io.StringIO()
        with contextlib.redirect_stdout(dito):
            self.liga()
            self.assertEqual(self.n.confere(self.tema, self.icones), [])
        for nome in ("apps/48/preferences-system-sumiu.svg", "apps/22/preferences-system-network.svg", "mimetypes/64/application-x-sumiu.svg"):
            self.assertIn(nome, dito.getvalue())
        self.assertFalse(any(f.is_symlink() and not f.exists() for f in self.tema.rglob("*")))
        self.assertIn("breeze", self.alvo("preferences-system-network").parts, "o tamanho que presta continua valendo")

    def test_ligar_de_novo_da_no_mesmo(self):
        lista = lambda: sorted((str(f), os.readlink(f)) for f in self.tema.rglob("*") if f.is_symlink())
        self.liga()
        antes = lista()
        (self.icones / "breeze/apps/48/preferences-system-network.svg").unlink()
        self.liga()
        self.assertEqual([x for x in antes if "preferences-system-network" not in x[0]], lista())

    def test_a_barra_acha_cada_nivel(self):
        self.liga()
        for nome in BARRA:
            for pedido in (nome, nome + "-symbolic"):
                achado = self.alvo(pedido)
                self.assertIsNotNone(achado, pedido)
                nivel = re.match(r"(battery-\d+(-charging)?|network-\w+(-connected)?-\d+)", nome)
                if nivel:
                    self.assertTrue(achado.stem.startswith(nivel[1]), f"{pedido} mostrou {achado.stem}")


class ConfereImagem(unittest.TestCase):
    def test_um_comando_que_falta_reprova(self):
        """As linhas de comandos do imagem-m3.sh, com um PATH em que falta um de cada vez."""
        texto = (RAIZ / "tests/imagem-m3.sh").read_text(encoding="utf-8")
        funcoes = texto[texto.index("falhou=0"):texto.index("\nfor b in")]
        linhas = re.findall(r"^(?:comandos|confere) .*(?:\bpactl\b|\bgitleaks rclone\b).*$", texto, re.M)
        self.assertEqual(len(linhas), 2)
        for linha in linhas:
            nomes = re.findall(r"[\w-]+", re.sub(r'^\w+ "[^"]*"|command -v', "", linha))
            self.assertGreater(len(nomes), 5)
            with tempfile.TemporaryDirectory() as t:
                for n in ("bash", *nomes):
                    os.symlink("/bin/bash", Path(t) / n)
                # Com a entrada num socket, o bash lê o .bashrc e o PATH de verdade volta.
                roda = lambda: subprocess.run(["/bin/bash", "--norc", "-c", f'{funcoes}\n{linha}\nexit "$falhou"'], env={"PATH": t}, stdin=subprocess.DEVNULL, capture_output=True, text=True)
                self.assertEqual(roda().returncode, 0, linha)
                for n in nomes:
                    os.unlink(Path(t) / n)
                    p = roda()
                    self.assertEqual((p.returncode, p.stdout[:5]), (1, "FALHA"), f"faltou {n} e passou")
                    self.assertIn(n, p.stdout)
                    os.symlink("/bin/bash", Path(t) / n)


class SemInternet(unittest.TestCase):
    """O que a mesa diz quando falta internet. A hora vem do serviço novasce-internet; sem ele, a mesa não diz nada."""
    UI = SHARE / "plasma/wallpapers/com.novasce.frequencia/contents/ui"
    TOPO = SHARE / "plasma/plasmoids/com.novasce.topo/contents/ui"

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_o_resumo(self):
        regra = (self.UI / "internet.js").read_text(encoding="utf-8").replace(".pragma library", "", 1)
        casos = """
            const as = (d, h, m) => new Date(2026, 11, d, h, m) / 1000, agora = new Date(2026, 11, 31, 15, 0)
            const diz = (o) => resumo(le(JSON.stringify({ tem: false, porque: "wifi-mudo", desde: null, desdeQueLigou: false, ...o })), agora)
            console.log(JSON.stringify([
                diz({ desde: as(31, 14, 5) }), diz({ desde: as(30, 23, 59) }), diz({ desde: as(28, 9, 0) }), diz({}),
                diz({ desde: as(31, 8, 2), desdeQueLigou: true, porque: "sem-rede" }),
                diz({ desde: as(31, 14, 5), porque: "wifi-desligado" }), diz({ desde: as(31, 14, 5), porque: "pagina" }),
                ...["", undefined, "null", "{", '{"tem":true}'].map(t => resumo(le(t), agora))]))"""
        p = subprocess.run(["node", "-e", regra + casos], capture_output=True, text=True, env={**os.environ, "TZ": "America/Maceio"})
        self.assertEqual(p.returncode, 0, p.stderr)
        fica = "As notas e os arquivos continuam aqui."
        ditos = json.loads(p.stdout)
        self.assertEqual(ditos[:7], [
            f"Sem internet desde 14:05. {fica}", f"Sem internet desde ontem, 23:59. {fica}", f"Sem internet desde 28/12, 09:00. {fica}", f"Sem internet. {fica}",
            f"Sem internet desde que o computador ligou, 08:02. {fica}",
            f"Sem internet desde 14:05: o Wi-Fi está desligado. {fica}", "Sem internet desde 14:05. A rede pede que você entre numa página."])
        self.assertEqual(ditos[7:], [""] * 5, "sem resposta do serviço, a mesa não inventa uma falta")
        self.assertNotRegex("".join(ditos), "[\u2014\u2013\u00b7]")

    def test_erro_na_frase_nao_derruba_a_mesa(self):
        # O módulo do Plasma que ouve o barramento só entra pelo Internet.qml e pela pergunta à IA, e os dois ficam atrás de um Loader.
        for main in (self.UI / "main.qml", self.TOPO / "main.qml"):
            texto = main.read_text(encoding="utf-8")
            self.assertRegex(texto, r'Loader \{[^\n]*source: "SemInternet\.qml" \}')
            self.assertNotIn("dbus", texto)
        usam = sorted(f.name for f in SHARE.glob("plasma/**/*.qml") if "workspace.dbus" in f.read_text(encoding="utf-8"))
        self.assertEqual(usam, ["Internet.qml", "Pergunta.qml"])

    def test_ninguem_fica_perguntando_se_a_rede_voltou(self):
        for f in (self.UI / "Internet.qml", self.UI / "SemInternet.qml", self.TOPO / "SemInternet.qml"):
            self.assertNotRegex(f.read_text(encoding="utf-8"), r"https?://|XMLHttpRequest|\bping\b|\bcurl\b|updateAll|update\(", f.name)
        unidade = (RAIZ / "system_files/usr/lib/systemd/system/novasce-internet.service").read_text()
        self.assertIn("PrivateNetwork=yes", unidade)


@unittest.skipUnless(shutil.which("jq") and sys.platform == "linux", "precisa do jq e do date do Linux")
class Sala(unittest.TestCase):
    """Roda o script da Sala com o Chrome, o Tenancy e o serviço da internet de mentira."""
    FALSOS = {
        "id": "echo sede",
        # Anota a página e fica aberto até alguém fechar, como o Chrome.
        "flatpak": 'case $1 in run) echo "abre ${@: -1}" >>"$T/diario"; echo $$ >"$T/chrome"; exec sleep 60;; kill) echo fecha >>"$T/diario"; kill "$(cat "$T/chrome")";; esac',
        "sleep": '[ "$1" = 60 ] && { echo espera-60 >>"$T/diario"; exec /usr/bin/sleep 0.05; }; exec /usr/bin/sleep 0.05',
        # O minuto de espera passa depressa.
        "timeout": 'shift; exec /usr/bin/timeout 0.2 "$@"',
        "novasce-sinal": 'case $1 in url) cat "$T/url";; sala-pronta) echo rede >>"$T/diario"; [ -e "$T/tenancy" ];; esac',
        # Os mesmos códigos do serviço: 1 sem rede nenhuma, 3 com rede e sem resposta.
        "novasce-internet": """case $1 in
            agora) cat "$T/estado"; case $(cat "$T/estado") in *'"tem":true'*) exit 0;; *sem-rede*) exit 1;; *) exit 3;; esac;;
            esperar) echo esperar >>"$T/diario"; until [ ! -e "$T/estado" ] || grep -qs '"tem":true' "$T/estado"; do /usr/bin/sleep 0.02; done;; esac""",
    }

    @contextlib.contextmanager
    def rodando(self, estado, tenancy=True, cara=False, url="https://exemplo.invalid/sala", guardada=None):
        """A Sala de pé; devolve a pasta, o diário e quem espera uma linha aparecer nele."""
        with tempfile.TemporaryDirectory() as t:
            t = Path(t)
            for nome, texto in self.FALSOS.items():
                # O Chrome de mentira dorme pelo sleep de verdade.
                (t / nome).write_text("#!/bin/bash\n" + texto.replace("exec sleep", "exec /usr/bin/sleep") + "\n")
                (t / nome).chmod(0o755)
            (t / "estado").write_text(json.dumps(estado, separators=(",", ":")))
            if tenancy:
                (t / "tenancy").touch()
            (t / "papel").write_text("sede\n")
            if cara:
                # Onde o novasce-cara anota que está ligada (`ligada()`, lá).
                self.assertIn('ESTADO / "antes/guardado.json"', (RAIZ / "system_files/usr/bin/novasce-cara").read_text(encoding="utf-8"))
                (t / ".local/state/novasce/cara/antes").mkdir(parents=True)
                (t / ".local/state/novasce/cara/antes/guardado.json").write_text("{}")
            (t / "url").write_text(url + "\n")
            if guardada:
                # O índice do Chrome, com os nomes e o endereço em claro (lido de um perfil de verdade).
                indice = t / self.INDICE
                indice.parent.mkdir(parents=True)
                indice.write_bytes(guardada)
            script = (RAIZ / "system_files/usr/libexec/novasce/sala").read_text(encoding="utf-8")
            for de, para in (("/usr/bin/novasce-sinal", t / "novasce-sinal"), ("/usr/libexec/novasce/novasce-internet", t / "novasce-internet"), ("/etc/novasce/papel", t / "papel"), ("/usr/share/novasce", SHARE / "novasce")):
                self.assertIn(de, script)
                script = script.replace(de, str(para))
            diario = lambda: (t / "diario").read_text().split("\n") if (t / "diario").exists() else []

            def ate(linha):
                fim = time.time() + 15
                while linha not in diario():
                    self.assertLess(time.time(), fim, diario())
                    time.sleep(.02)
            p = subprocess.Popen(["bash", "-c", script], env={"PATH": f"{t}:/usr/bin:/bin", "HOME": str(t), "T": str(t)}, start_new_session=True)
            try:
                yield t, diario, ate
            finally:
                os.killpg(p.pid, signal.SIGKILL)
                p.wait()

    RESERVA = "file://{}/.var/app/com.google.Chrome/sala-reserva/index.html"
    SALA = "abre https://exemplo.invalid/sala"
    NOVA = SALA + "?tela=nova"
    INDICE = ".var/app/com.google.Chrome/sala/Default/Service Worker/CacheStorage/96d7fc51/index.txt"
    GUARDADA = b"\n6\n\x0csala-pecas-1\x12$8fdad4d8\n8\n\x0fsala-guardada-1\x12$013fdb75\x12\x1chttps://exemplo.invalid/\x18\x01"

    def test_rede_que_barra_a_conferencia_do_sistema_nao_segura_a_sala(self):
        # O sistema confere um endereço só. O Tenancy responde: a Sala abre, sem esperar o sistema mudar de ideia.
        with self.rodando({"tem": False, "porque": "wifi-mudo", "desde": 1}) as (_, _, ate):
            ate(self.SALA)
        # E, se o Tenancy ainda não responde, ela segue tentando de minuto em minuto.
        with self.rodando({"tem": False, "porque": "cabo-mudo", "desde": None}, tenancy=False) as (t, diario, ate):
            ate(f"abre {self.RESERVA.format(t)}?sem-internet=")
            (t / "tenancy").touch()
            ate(self.SALA)

    def test_sem_rede_diz_desde_quando_nao_tenta_e_abre_sozinha_na_volta(self):
        caiu = datetime.datetime.now().replace(second=0, microsecond=0) - datetime.timedelta(days=2)
        with self.rodando({"tem": False, "porque": "sem-rede", "desde": int(caiu.timestamp())}) as (t, diario, ate):
            ate(f"abre {self.RESERVA.format(t)}?sem-internet={caiu:%d/%m,%%20%H:%M}")
            ate("esperar")
            self.assertNotIn("rede", diario(), "tentou sair sem rede nenhuma")
            (t / "estado").write_text('{"tem":true}')
            ate(self.SALA)
            self.assertNotIn("espera-60", diario(), "esperou o minuto em vez do aviso")

    def test_a_cara_da_sala_segue_a_da_conta_e_a_config_manda(self):
        com = {"tem": True}
        for cara, url, abre in (
            (False, "https://exemplo.invalid/sala", self.SALA),
            (True, "https://exemplo.invalid/sala", self.NOVA),
            (True, "https://exemplo.invalid/sala?claro=7-19", self.SALA + "?claro=7-19&tela=nova"),
            # A máquina que pede a Sala nova sem a mesa nova, e a que pede a de hoje com a mesa nova.
            (False, "https://exemplo.invalid/sala?tela=nova", self.NOVA),
            (True, "https://exemplo.invalid/sala?tela=hoje", self.SALA + "?tela=hoje"),
        ):
            with self.subTest(cara=cara, url=url), self.rodando(com, cara=cara, url=url) as (_, _, ate):
                ate(abre)

    def test_sem_rede_a_cara_nova_abre_a_sala_guardada(self):
        sem = {"tem": False, "porque": "sem-rede", "desde": 1}
        with self.rodando(sem, tenancy=False, cara=True, guardada=self.GUARDADA) as (_, diario, ate):
            ate(self.NOVA)
            self.assertEqual([x for x in diario() if x], [self.NOVA], "passou pela reserva ou bateu na rede")

    def test_sem_a_sala_guardada_quem_aparece_e_a_reserva(self):
        sem = {"tem": False, "porque": "sem-rede", "desde": None}
        # Nada guardado; guardada pela metade; guardada de outro endereço; e a cara de hoje, que não guarda.
        for cara, guardada, pedaco in (
            (True, None, "cara=nova&"),
            (True, self.GUARDADA.replace(b"sala-guardada-1", b"sala-outra-cois"), "cara=nova&"),
            (True, self.GUARDADA.replace(b"exemplo.invalid", b"outrolu.invalid"), "cara=nova&"),
            (False, self.GUARDADA, ""),
        ):
            with self.subTest(cara=cara, guardada=guardada), self.rodando(sem, tenancy=False, cara=cara, guardada=guardada) as (t, _, ate):
                ate(f"abre {self.RESERVA.format(t)}?{pedaco}sem-internet=")

    def test_a_volta_dos_dez_minutos_acha_a_reserva_pelo_nome(self):
        # A novasce-sede traz de volta a janela com este nome. O da página no Tenancy tem o teste dele lá.
        nome = re.search(r'^titulo_sala = "(.+)"$', (SHARE / "novasce/apps.toml").read_text(encoding="utf-8"), re.M)[1]
        self.assertIn(f"<title>{nome}</title>", (SHARE / "novasce/sala-reserva/index.html").read_text(encoding="utf-8"))

    def test_so_a_conta_da_tv_abre_a_sala(self):
        script = (RAIZ / "system_files/usr/libexec/novasce/sala").read_text(encoding="utf-8")
        for quem, papel in (("pessoa", "sede"), ("sede", "notebook"), ("sede", "autonoma")):
            with self.subTest(quem=quem, papel=papel), tempfile.TemporaryDirectory() as t:
                (Path(t) / "papel").write_text(papel + "\n")
                for nome, texto in (("id", f"echo {quem}"), ("flatpak", 'touch "$T/abriu"'), ("sleep", "exit 1")):
                    (Path(t) / nome).write_text(f"#!/bin/bash\n{texto}\n")
                    (Path(t) / nome).chmod(0o755)
                p = subprocess.run(["bash", "-c", script.replace("/etc/novasce/papel", f"{t}/papel")], env={"PATH": f"{t}:/usr/bin:/bin", "HOME": t, "T": t}, timeout=10)
                self.assertEqual(p.returncode, 0)
                self.assertEqual(sorted(x.name for x in Path(t).iterdir()), ["flatpak", "id", "papel", "sleep"], "deixou rastro numa conta sem TV")

    def test_quem_nao_tem_tv_nao_ve_a_sala_em_lugar_nenhum(self):
        # Na linha, na busca, no menu e nos Ajustes não há entrada da Sala: quem a abre é só o início da conta da TV.
        entrada = (RAIZ / "system_files/etc/xdg/autostart/novasce-sala.desktop").read_text(encoding="utf-8")
        self.assertIn("NoDisplay=true", entrada)
        menus = [*(SHARE / "applications").glob("*.desktop"), *(SHARE / "plasma/plasmoids").rglob("*.qml"), *(SHARE / "plasma/plasmoids").rglob("*.js"), SHARE / "novasce/cara-nova/mesa.js"]
        self.assertGreater(len(menus), 10)
        for f in menus:
            self.assertNotRegex(f.read_text(encoding="utf-8"), r"tela=nova|libexec/novasce/sala\b|url sala|Sala da Novasce", str(f))


class Irmas(unittest.TestCase):
    """Os avisos e o "Ao lado" têm arquivo próprio; rodam também daqui, para o passo da cara nova no CI valer por todos."""
    def roda(self, *cmd):
        p = subprocess.run(cmd, capture_output=True, text=True, cwd=RAIZ)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_pergunta_a_ia(self):
        self.roda(sys.executable, "-I", "tests/perguntar.test.py")

    def test_avisos(self):
        self.roda(sys.executable, "-I", "tests/avisos.test.py")

    @unittest.skipUnless(shutil.which("node"), "sem node")
    def test_ao_lado(self):
        self.roda("node", "--test", "tests/ao-lado.test.js")


if __name__ == "__main__":
    unittest.main()
