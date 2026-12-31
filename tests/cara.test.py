"""Testa o que o novasce-cara faz com os arquivos da pessoa: guardar, vestir e devolver. Roda no macOS e no Linux."""
import importlib.machinery
import importlib.util
import os
import re
import shutil
import sys
import tempfile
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
        arquivos += [f for p in self.c.SHARE for f in (SHARE / p).rglob("*") if f.suffix in (".qml", ".js", ".json", ".theme")]
        arquivos += (RAIZ / "cara-nova/icones").glob("*.py")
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


if __name__ == "__main__":
    unittest.main()
