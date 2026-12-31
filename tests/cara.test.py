"""Testa o que o novasce-cara faz com os arquivos da pessoa: guardar, vestir e devolver. Roda no macOS e no Linux."""
import base64
import datetime
import http.server
import importlib.machinery
import importlib.util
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

RAIZ = Path(__file__).resolve().parent.parent
SHARE = RAIZ / "system_files/usr/share"
sys.dont_write_bytecode = True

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
        carrega = importlib.machinery.SourceFileLoader("cara", str(RAIZ / "system_files/usr/bin/novasce-cara"))
        self.c = importlib.util.module_from_spec(importlib.util.spec_from_loader("cara", carrega))
        carrega.exec_module(self.c)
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

    def test_a_tela_nao_promete_pedido_a_ia(self):
        for f in (SHARE / "plasma/plasmoids/com.novasce.topo").rglob("*"):
            if f.suffix in (".qml", ".json"):
                self.assertIsNone(re.search(r"\bpedir\b|à IA", f.read_text(encoding="utf-8"), re.I), f)

    def test_o_lugar_na_linha_nao_depende_do_que_esta_aberto(self):
        texto = (SHARE / "plasma/plasmoids/com.novasce.linha/contents/ui/main.qml").read_text(encoding="utf-8")
        self.assertIn("readonly property int lugares: apps.length + 1", texto)
        self.assertIn("x: vez * width; width: parent ? parent.width / raiz.lugares : 0", texto)
        self.assertNotIn("tarefas.count", texto)

    def test_texto_de_tela_sem_travessao_nem_ponto_do_meio(self):
        arquivos = [RAIZ / "system_files/usr/bin/novasce-cara", RAIZ / "cara-nova/instalar.sh"]
        arquivos += [f for p in self.c.SHARE for f in (SHARE / p).rglob("*") if f.suffix in (".qml", ".js", ".json", ".py")]
        for f in arquivos:
            self.assertIsNone(re.search("[\u2014\u00b7]", f.read_text(encoding="utf-8")), f)


if __name__ == "__main__":
    unittest.main()
