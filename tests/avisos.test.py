"""Testa a regra dos avisos (regra.js, no node) e a volta do não perturbe e dos atalhos (novasce-cara). Roda no macOS e no Linux."""
import importlib.machinery
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

RAIZ = Path(__file__).resolve().parent.parent
SHARE = RAIZ / "system_files/usr/share"
PECA = SHARE / "plasma/plasmoids/com.novasce.avisos/contents"
sys.dont_write_bytecode = True


@unittest.skipUnless(shutil.which("node"), "sem node")
class Regra(unittest.TestCase):
    def roda(self, expressao, fuso="America/Maceio"):
        regra = (PECA / "code/regra.js").read_text(encoding="utf-8").replace(".pragma library", "", 1)
        p = subprocess.run(["node", "-e", f"{regra};console.log(JSON.stringify({expressao}))"], capture_output=True, text=True, env={**os.environ, "TZ": fuso})
        self.assertEqual(p.returncode, 0, p.stderr)
        return json.loads(p.stdout)

    def test_quem_espera_a_pessoa(self):
        casos = [
            ({"acao": True, "programa": "Agenda"}, "espera"),
            ({"urgente": True, "programa": "Energia"}, "espera"),
            ({"programa": "Discos"}, "saber"),
            ({"semPrazo": True, "programa": "Discos"}, "saber"),
            ({"semPrazo": True, "programa": "Novasce OS"}, "espera"),
            ({"semPrazo": True, "programa": "Tenancy", "entrada": "com.novasce.Tenancy"}, "espera"),
            ({"semPrazo": True, "programa": "x", "entrada": "comXnovasce.Falso"}, "saber"),
            ({"programa": "Novasce OS"}, "saber"),
        ]
        self.assertEqual(self.roda(f"{json.dumps([c for c, _ in casos])}.map(grupo)"), [g for _, g in casos])

    def test_o_aviso_vira_so_texto(self):
        casos = {
            '<?xml version="1.0"?><html>Leve o <a href="https://exemplo.invalid/x">orçamento</a> &amp; a <b>planta</b></html>': "Leve o orçamento & a planta",
            '<img src="https://exemplo.invalid/rastro.png" alt="foto"/>oi': "oi",
            '<img src="file:///etc/hostname"/>': "",
            "um<br/>dois<BR>três": "um\ndois\ntrês",
            "&lt;b&gt;não é negrito&lt;/b&gt;": "<b>não é negrito</b>",
            "&amp;lt;script&amp;gt;": "&lt;script&gt;",
            "a &#233; &#x41; &#0; &#99999999; b": "a é A &#99999999; b",
            "3 < 5 e 7 > 2": "3 < 5 e 7 > 2",
            "fatura\u202efdp.exe": "faturafdp.exe",
            "  muito   espaço \n\n\n fim ": "muito espaço\nfim",
            None: "",
        }
        self.assertEqual(self.roda(f"{json.dumps(list(casos))}.map(x => soTexto(x))"), list(casos.values()))
        self.assertEqual(self.roda('soTexto("é".repeat(700)).length'), 600)
        self.assertEqual(self.roda('soTexto("<b".repeat(9000)).length <= 600'), True)

    def test_icone_so_do_tema(self):
        casos = {"battery-low": "battery-low", "org.kde.dolphin": "org.kde.dolphin", "/etc/x.png": "", "file:///x": "", "https://exemplo.invalid/a.png": "", "image://x/y": "", "foto.png": "", "../x": "", "": "", None: ""}
        self.assertEqual(self.roda(f"{json.dumps(list(casos))}.map(icone)"), list(casos.values()))

    def test_silencio_acaba_as_8_do_dia_seguinte(self):
        hora = "(...d) => { const a = ateAmanha(new Date(...d)); return [a.getFullYear(), a.getMonth() + 1, a.getDate(), a.getHours(), a.getMinutes()] }"
        r = self.roda(f"[[2026,11,31,14,30],[2026,11,31,23,59],[2027,0,1,0,10],[2027,0,1,4,59],[2027,0,1,5,0],[2028,1,28,9,0]].map(d => ({hora})(...d))")
        self.assertEqual(r, [[2027, 1, 1, 8, 0], [2027, 1, 1, 8, 0], [2027, 1, 1, 8, 0], [2027, 1, 1, 8, 0], [2027, 1, 2, 8, 0], [2028, 2, 29, 8, 0]])
        # Na virada do horário de verão continua às 8h do relógio.
        self.assertEqual(self.roda(f"({hora})(2027, 2, 13, 20, 0)", "America/New_York"), [2027, 3, 14, 8, 0])

    def test_frase_do_silencio(self):
        agora = "new Date(2026, 11, 31, 14, 30)"
        r = self.roda(f"[new Date(2027,0,1,8), new Date(2026,11,31,18,30), new Date(2027,0,3,8), new Date(2027,11,31,14,30), new Date(2026,11,31,14,30), new Date(NaN), undefined].map(d => silencio(d, {agora}))")
        self.assertEqual(r, ["Em silêncio até amanhã, 8h", "Em silêncio até hoje, 18h30", "Em silêncio até 03/01/2027, 8h", "Em silêncio", "", "", ""])

    def test_silencio_que_venceu_com_a_maquina_desligada(self):
        agora, ate = "new Date(2027, 0, 1, 9, 0)", "new Date(2027, 0, 1, 8, 0)"
        meu = f"String({ate}.getTime())"
        casos = {
            f"{ate}, {meu}, true": True,
            f"{ate}, {meu}, false": False,  # o KDE já religou, ou quem calou foi a pessoa
            f"{ate}, '', true": False,  # não foi a gaveta
            f"new Date(2027, 0, 1, 7, 0), {meu}, true": False,  # a pessoa trocou pelo KDE
            f"new Date(2027, 0, 2, 8, 0), String(new Date(2027, 0, 2, 8, 0).getTime()), true": False,  # ainda vale
            f"undefined, {meu}, true": False,
            f"new Date(NaN), {meu}, true": False,
        }
        self.assertEqual(self.roda(f"[{','.join(f'somPreso({c}, {agora})' for c in casos)}]"), list(casos.values()))

    def test_quando_chegou(self):
        agora = "new Date(2027, 0, 2, 14, 30)"
        r = self.roda(f"[[2027,0,2,14,30],[2027,0,2,14,5],[2027,0,2,9,7],[2027,0,1,23,50],[2026,11,30,8,0]].map(d => quando(new Date(...d), {agora}))")
        self.assertEqual(r, ["agora", "há 25 min", "09:07", "ontem, 23:50", "30/12/2026"])


class Peca(unittest.TestCase):
    def test_o_que_vem_do_aviso_so_entra_como_texto(self):
        for f in (PECA / "ui").glob("*.qml"):
            texto = f.read_text(encoding="utf-8")
            self.assertIsNone(re.search(r"\b(RichText|StyledText|AutoText|MarkdownText|openUrlExternally|XMLHttpRequest|onLinkActivated)\b|\bImage \{|model\??\.(image|urls|hints)\b", texto), f.name)
            if f.name != "Letra.qml":
                self.assertIsNone(re.search(r"\bText \{", texto), f"{f.name}: use Letra, que é texto puro")
        self.assertIn("textFormat: Text.PlainText", (PECA / "ui/Letra.qml").read_text(encoding="utf-8"))
        self.assertNotRegex((PECA / "ui/Aviso.qml").read_text(encoding="utf-8"), r"(?<!soTexto\()(?<!icone\()um\.dado\?\.\w+")

    def test_nada_le_arquivo_nem_rede_dentro_do_painel(self):
        for f in PECA.rglob("*.qml"):
            self.assertNotRegex(f.read_text(encoding="utf-8"), r"plasma5support|DataSource|executable|StandardPaths|FolderListModel|WebSocket", f.name)

    def test_a_cor_e_a_letra_moram_na_pele(self):
        for f in (PECA / "ui").glob("*.qml"):
            if f.name != "Pele.qml":
                self.assertNotRegex(f.read_text(encoding="utf-8"), r"#[0-9a-fA-F]{6}|Inter Tight|Instrument Serif", f.name)


class Volta(unittest.TestCase):
    ANTES = "[Applications][x]\nSeen=true\n\n[DoNotDisturb]\nUntil=2026,1,2,3,4,5\nWhenFullscreen=false\n"
    ATE = (2027, 1, 1, 8, 0, 0, 0, 0, -1)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        casa = Path(tmp.name)
        for v, p in (("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "estado"), ("XDG_DATA_HOME", "dados")):
            os.environ[v] = str(casa / p)
        carrega = importlib.machinery.SourceFileLoader("cara", str(RAIZ / "system_files/usr/bin/novasce-cara"))
        self.c = importlib.util.module_from_spec(importlib.util.spec_from_loader("cara", carrega))
        carrega.exec_module(self.c)
        self.c.PECAS = SHARE
        self.config = casa / "config"
        self.config.mkdir()
        self.rc = self.config / "plasmanotifyrc"
        self.painel = self.config / self.c.INTEIROS[0]

    def cala(self, ate="2027,1,1,8,0,0"):
        """O que a gaveta grava ao ligar o silêncio."""
        texto = self.rc.read_text() if self.rc.exists() else "[DoNotDisturb]\n"
        texto = re.sub(r"^Until=.*\n", "", texto, flags=re.M).replace("[DoNotDisturb]\n", f"[DoNotDisturb]\nNotificationSoundsMuted=true\nUntil={ate}\n")
        self.rc.write_text(texto)
        self.painel.write_text(f"[Containments][2][Applets][9]\nplugin=com.novasce.avisos\n\n[Containments][2][Applets][9][Configuration][General]\nsilencio={int(time.mktime(self.ATE)) * 1000}\nvivo=1\n")

    def test_o_silencio_da_gaveta_sai_e_o_de_antes_volta(self):
        self.rc.write_text(self.ANTES)
        self.c.guarda()
        self.c.veste()
        self.assertEqual(self.rc.read_text(), self.ANTES, "ligar não mexe no não perturbe")
        self.cala()
        self.c.devolve()
        self.assertEqual(self.c.pega(self.c.secoes(self.rc.read_text()), "[DoNotDisturb]", "Until"), "Until=2026,1,2,3,4,5")
        self.assertIn("Seen=true", self.rc.read_text())

    def test_sem_nao_perturbe_antes_a_chave_some(self):
        self.c.guarda()
        self.cala()
        self.c.devolve()
        self.assertNotIn("Until", self.rc.read_text())

    def test_o_nao_perturbe_que_a_pessoa_pos_pelo_kde_fica(self):
        self.rc.write_text(self.ANTES)
        self.c.guarda()
        self.cala("2027,6,30,14,30,0")
        self.c.devolve()
        self.assertIn("Until=2027,6,30,14,30,0", self.rc.read_text())

    def test_com_a_mesa_aberta_o_silencio_sai_pela_porta_do_kde(self):
        for antes, fim in ((self.ANTES, ["2026,1,2,3,4,5"]), ("[DoNotDisturb]\nWhenFullscreen=false\n", ["--delete", ""])):
            self.rc.write_text(antes)
            self.c.guarda()
            self.cala()
            feito = []
            self.acalma(feito, "2026-12-31 22:00")
            self.assertEqual(feito, [("kwriteconfig6", "--notify", "--file", "plasmanotifyrc", "--group", "DoNotDisturb", "--key", "Until", *fim)])
            shutil.rmtree(self.c.ESTADO / "antes")

    def acalma(self, feito, agora):
        relogio = time.mktime(time.strptime(agora, "%Y-%m-%d %H:%M"))
        with mock.patch.object(self.c, "roda", lambda *a, **_: feito.append(a) or (0, "")), mock.patch.multiple(self.c.time, sleep=lambda _: None, time=lambda: relogio):
            self.c.acalma()

    def test_desligar_com_o_silencio_ja_vencido_religa_o_som_que_o_kde_calou(self):
        porta = ("kwriteconfig6", "--notify", "--file", "plasmanotifyrc", "--group", "DoNotDisturb", "--key", "Until")
        self.c.guarda()
        self.cala()
        # O KDE só religa quando vê o silêncio acabar: ele volta a valer por um instante, e então sai.
        feito = []
        self.acalma(feito, "2027-01-01 09:30")
        self.assertEqual(feito, [(*porta, "2027,1,1,9,31,0"), (*porta, "--delete", "")])
        # Sem a marca do KDE, quem calou foi a pessoa: nada de religar.
        self.rc.write_text(self.rc.read_text().replace("NotificationSoundsMuted=true\n", ""))
        feito = []
        self.acalma(feito, "2027-01-01 09:30")
        self.assertEqual(feito, [(*porta, "--delete", "")])

    def test_ao_lado_entra_e_sai_do_kwin(self):
        kwinrc, atalhos = self.config / "kwinrc", self.config / "kglobalshortcutsrc"
        antes = "[Plugins]\nblurEnabled=false\n"
        kwinrc.write_text(antes)
        meus = "[kwin]\nExpose=Ctrl+F9,Ctrl+F9,Janelas\n"
        self.c.guarda()
        self.c.veste()
        s = self.c.secoes(kwinrc.read_text())
        self.assertEqual(self.c.pega(s, "[Plugins]", "com.novasce.aoladoEnabled"), "com.novasce.aoladoEnabled=true")
        self.assertEqual(self.c.pega(s, "[Plugins]", "blurEnabled"), "blurEnabled=false")
        atalhos.write_text(meus + "novasce-ao-lado=none,none,x\nnovasce-separar=none,none,y\n")
        self.c.devolve()
        with mock.patch.object(self.c, "bus", lambda *a, **k: (1, "")):
            self.c.solta_atalhos_do_kwin()
        self.assertEqual(kwinrc.read_text(), antes)
        self.assertEqual(atalhos.read_text(), meus)

    def test_desligar_separa_as_janelas_antes_de_soltar_o_programa(self):
        c, feito = self.c, []
        c.guarda()
        anota = lambda nome, r=None: lambda *a, **k: feito.append(nome) or r
        with mock.patch.multiple(c, separa_janelas=anota("separa"), acalma=anota("acalma"), devolve=anota("devolve"), avisa_programas=anota("avisa"), solta_atalho=lambda: None,
                                 solta_atalhos_do_kwin=anota("solta"), tira_guardas=lambda: None, diga=lambda *a, **k: None, roda=lambda *a, **k: (0, "active")), mock.patch.object(c.time, "sleep", lambda _: None):
            c.desligar()
        self.assertEqual(feito, ["separa", "acalma", "devolve", "avisa", "solta"])

    def test_imagem_nova_refaz_a_mesa_de_quem_ja_tinha_ligado(self):
        c, feito = self.c, []
        c.guarda()
        with mock.patch.multiple(c, veste=lambda: feito.append("veste"), liga_guardas=lambda: feito.append("guardas"), avisa_programas=lambda: feito.append("avisa"), monta=lambda: feito.append("monta") or True):
            c.renova()
            c.renova()
            self.assertEqual(feito, ["veste", "guardas", "avisa", "monta"], "uma vez só por versão")
            os.replace(c.ESTADO / "antes", c.ESTADO / "ultima")
            c.guarda()  # desligou, voltou de imagem, ligou lá e recebeu a nova outra vez
            c.renova()
        self.assertEqual(len(feito), 8, "a marca não passa de uma ligada para a outra")


if __name__ == "__main__":
    unittest.main()
