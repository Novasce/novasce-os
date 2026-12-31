"""Testa o que o novasce-cara faz com os arquivos da pessoa: guardar, vestir e devolver. Roda no macOS e no Linux."""
import importlib.machinery
import importlib.util
import os
import re
import sys
import tempfile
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
            self.assertIn("WallpaperPluginId=com.novasce.frequencia", conf)
            self.assertIn("saudacao=false", conf)
            self.assertIn("[Autologin]", conf)
            self.assertEqual(c.entrada("ligar"), 0, "ligar de novo não guarda a cara nova como se fosse a de antes")
            self.assertFalse(self.le("kwinrc") and "kwin4_decoration_qml_novasce" in self.le("kwinrc"), "a entrada não mexe na conta de quem roda")
            self.assertEqual(c.entrada("desligar"), 0)
        self.assertEqual((c.ENTRADA_CONFIG / "kdeglobals").read_text(), antes)
        self.assertEqual((c.ENTRADA_ETC / "plasmalogin.conf").read_text(), principal)
        self.assertFalse(c.ENTRADA_CHAVE.exists())
        self.assertEqual(len(refeito), 2)
        self.assertEqual(c.CONFIG, self.config, "a casa de quem roda volta a ser a de antes")

    def test_texto_de_tela_sem_travessao_nem_ponto_do_meio(self):
        arquivos = [RAIZ / "system_files/usr/bin/novasce-cara", RAIZ / "cara-nova/instalar.sh"]
        arquivos += [f for p in self.c.SHARE for f in (SHARE / p).rglob("*") if f.suffix in (".qml", ".js", ".json")]
        for f in arquivos:
            self.assertIsNone(re.search("[\u2014\u00b7]", f.read_text(encoding="utf-8")), f)


if __name__ == "__main__":
    unittest.main()
