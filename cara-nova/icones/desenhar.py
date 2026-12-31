#!/usr/bin/python3 -I
"""Os desenhos do tema de ícones da casa e quem os grava em SVG.

  python3 -I cara-nova/icones/desenhar.py          grava em system_files/usr/share/icons/novasce-cara-nova
  python3 -I cara-nova/icones/desenhar.py PASTA    grava em outra pasta (o teste compara com o que está no git)

Mesma família dos ícones de novasce/cara-nova/icones: grade de 24, traço de 1,35, pontas redondas, sem fundo.
Cada ícone tem dois desenhos: o de 24, que serve de 22 para cima, e um à parte para 16, na grade de 16 com traço
de 1, porque a 16 o de 24 embola. De 40 para cima, onde a pessoa olha as pastas, o de 24 sai com o traço mais fino:
o de 1,35 ficaria com quase 4 pixels e pesaria na tela.

As pastas têm um fundo verde bem claro de 23 para cima, para achar uma pasta de relance. É o verde da marca quase
transparente, e só ele: o estado continua na forma. Ele não usa as cores do esquema do KDE de propósito: no item
selecionado o KDE dá ao ColorScheme-Highlight a cor do traço, e no KDE 5 o ColorScheme-Accent não existe; nos dois
casos a pasta viraria um bloco cheio.

A 16 o traço é 1,01 e não 1: com 1 exato, o Qt usa um atalho que deixa a diagonal cinza de um lado só.

Um desenho é uma lista de caminhos separados por "|":
  M3 3h4      traço           ~M3 3h4    traço apagado (o nível que falta)
  *M3 3h4z    cheio           ~*M3 3h4z  cheio apagado
  +M3 3h4z    fundo claro, por baixo de tudo, só de 23 pixels para cima
Sinal não depende de cor: o que muda é a forma. A cor vem do esquema do KDE (ColorScheme-Text)."""
import math
import shutil
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent.parent
TEMA = "novasce-cara-nova"
APAGADO = ".3"


def n(v):
    return f"{v:.3f}".rstrip("0").rstrip(".")


def ponto(x, y, r):
    return f"*M{n(x - r)} {n(y)}a{n(r)} {n(r)} 0 1 0 {n(2 * r)} 0a{n(r)} {n(r)} 0 1 0 {n(-2 * r)} 0z"


def roda(x, y, r):
    return f"M{n(x - r)} {n(y)}a{n(r)} {n(r)} 0 1 0 {n(2 * r)} 0a{n(r)} {n(r)} 0 1 0 {n(-2 * r)} 0z"


def xis(x, y, r):
    return f"M{n(x - r)} {n(y - r)}l{n(2 * r)} {n(2 * r)}M{n(x + r)} {n(y - r)}l{n(-2 * r)} {n(2 * r)}"


def junta(*partes):
    return "|".join(p for p in partes if p)


def apaga(desenho):
    return "|".join("~" + p.lstrip("~") for p in desenho.split("|"))


# --- as bases que se repetem: pasta e folha -----------------------------------------------------------

PASTA = ("M3.5 19.5v-14h6l2 2h9v12z", "M1.5 13.5v-11h4l1.5 2h7.5v9z")
ABERTA = "M3.5 19.5l3-8h15l-3 8z"  # a frente da pasta aberta
FUNDO = 'fill="#00666C" fill-opacity=".145"'  # sobre o branco dá o #DAEAEB da cara nova
FOLHA = ("M5.5 3.5h9l4 4v13h-13zM14.5 3.5v4h4", "M3.5 14.5v-13h7l3 3v10zM10.5 1.5v3h3")
FOLHA_CURTA = ("M5.5 11.5v-8h9l4 4v4M14.5 3.5v4h4", "M3.5 7.5v-6h7l3 3v3M10.5 1.5v3h3")
NOTAS_16 = "M7.5 {0}.5v-4h3v4|*M6 {0}h2v2h-2zM9 {0}h2v2h-2z"  # música: duas notas em pixels inteiros


def na(base, grande, pequeno):
    return junta(base[0], grande), junta(base[1], pequeno)


# --- os sinais em níveis -------------------------------------------------------------------------------

def arcos(cx, cy, raios, acesos, canto=None):
    """O sinal do Wi-Fi: um ponto e quatro arcos. acesos vai de 0 (nenhum) a 5 (todos).
    canto: onde começa a marca de baixo, à direita; o arco que chegaria nela para antes."""
    p = [ponto(cx, cy, 1.25 if cx > 10 else 1)]
    for r in raios:
        g = 45
        while canto and g > 0 and cx + r * math.sin(math.radians(g)) > canto[0] and cy - r * math.cos(math.radians(g)) > canto[1]:
            g -= 1
        a, b = math.radians(45), math.radians(g)
        p.append(f"M{n(cx - r * math.sin(a))} {n(cy - r * math.cos(a))}A{n(r)} {n(r)} 0 0 1 {n(cx + r * math.sin(b))} {n(cy - r * math.cos(b))}")
    return junta(*(x if i < acesos else apaga(x) for i, x in enumerate(p)))


def wifi(acesos, marca=None):
    """marca: (desenho de 24, desenho de 16, canto de 24, canto de 16)."""
    m = marca or ("", "", None, None)
    return (junta(arcos(12, 18.5, (4, 7.5, 11, 14.5), acesos, m[2]), m[0]),
            junta(arcos(8, 13, (3, 5.5, 8, 10.5), acesos, m[3]), m[1]))


def barras(acesas):
    """O sinal do celular: cinco barras que sobem."""
    g = [f"M{n(3.5 + 4 * i)} 19.5v{n(-(2 + 3.25 * i))}" for i in range(5)]
    p = [f"M{n(1.5 + 3 * i)} 13.5v{n(-(1 + 2.5 * i))}" for i in range(5)]
    f = lambda t: junta(*(x if i < acesas else apaga(x) for i, x in enumerate(t)))
    return f(g), f(p)


def bateria(nivel, carregando=False, dentro=("", "")):
    """nivel vai de 0 a 100. Carregando, o corpo encurta e o raio fica ao lado, sem cobrir o nível."""
    def cheio(x, y, larg, alt):
        w = larg * nivel / 100
        return f"*M{n(x)} {n(y)}h{n(w)}v{n(alt)}h{n(-w)}z" if nivel else ""
    if carregando:
        return (junta("M2.5 7.5h12v9h-12z", cheio(4.25, 9.25, 8.5, 5.5), "*M21 5.5l-4.5 7.25h2.75l-1.25 5.75 4.5-7.75h-2.75z"),
                junta("M1.5 4.5h8v7h-8z", cheio(3, 6, 5, 4), "*M14 3l-3.5 5.5h2l-1 4.5 3.5-6h-2z"))
    return (junta("M2.5 7.5h16v9h-16zM21.5 10.5v3", cheio(4.25, 9.25, 12.5, 5.5), dentro[0]),
            junta("M1.5 4.5h11v7h-11zM14.5 7v2", cheio(3, 6, 8, 4), dentro[1]))


FALANTE = ("M3.5 9.5v5h3l4 4v-13l-4 4z", "M1.5 6.5v3h2l3 3v-9l-3 3z")
ONDAS = (["M14 9.5q1.8 2.5 0 5", "M16.75 7.5q3.25 4.5 0 9", "M19.5 5.5q4.5 6.5 0 13"],
         ["M8.5 6.5q1.2 1.5 0 3", "M10.75 4.75q2.5 3.25 0 6.5", "M13 3q3.6 5 0 10"])
MIC = ("M12 3.5a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0v-5a3 3 0 0 1 3-3zM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v2.5",
       "M7.5 1.5a2 2 0 0 1 2 2v4a2 2 0 0 1-4 0v-4a2 2 0 0 1 2-2zM3.5 7.5a4 4 0 0 0 8 0M7.5 11.5v3")
MIC_LADO = ("M8.5 3.5a2.75 2.75 0 0 1 2.75 2.75v5.25a2.75 2.75 0 0 1-5.5 0v-5.25a2.75 2.75 0 0 1 2.75-2.75zM3 11.5a5.5 5.5 0 0 0 11 0M8.5 17v3.5",
            "M5.5 1.5a2 2 0 0 1 2 2v4a2 2 0 0 1-4 0v-4a2 2 0 0 1 2-2zM1.5 7.5a4 4 0 0 0 8 0M5.5 11.5v3")


def som(ondas, extra=("", "")):
    return tuple(junta(FALANTE[i], *ONDAS[i][:ondas], extra[i]) for i in (0, 1))


def mic(ondas, extra=("", "")):
    g = ["M16.5 6.5v5", "M19 4.5v9", "M21.5 2.5v13"]
    p = ["M11.5 5.5v2", "M13.5 3.5v6", "M15.5 1.5v10"]
    return junta(MIC_LADO[0], *g[:ondas], extra[0]), junta(MIC_LADO[1], *p[:ondas], extra[1])


# marcas do canto de baixo, à direita: desligado, atenção e VPN. Para o Wi-Fi vai junto onde cada uma começa
X_CANTO = (xis(19.5, 18.5, 2), xis(12.5, 12.5, 2), (16, 14), (9.5, 9))
AVISO_CANTO = ("M20.5 13.5v3.5|" + ponto(20.5, 20, .9), "M13.5 9.5v2|*M13 13h1v1h-1z", (18, 11), (11.5, 7.5))
CADEADO_CANTO = ("M16.5 17h5v4h-5zM17.5 17v-1.5a1.5 1.5 0 0 1 3 0v1.5", "M10.5 11.5h4v3h-4zM11.5 11.5v-1a1 1 0 0 1 2 0v1", (15, 12), (9.5, 8))
X_LADO = (xis(17.5, 12, 2.5), xis(12, 8, 2.5))
RUNA = ("M7.5 8l9 8-4.5 4V4l4.5 4-9 8", "M4.5 5l6 6.5-3 3v-13l3 3-6 6.5")
SINO = ("M5.5 17.5c1.5-1.5 1.5-3 1.5-6a5 5 0 0 1 10 0c0 3 0 4.5 1.5 6zM10.5 20.5h3",
        "M3.5 11.5c1-1 1-2 1-4a3.5 3.5 0 0 1 7 0c0 2 0 3 1 4zM7 13.5h2")
NUVEM = ("M7 18.5a4 4 0 0 1-.5-7.95a5.5 5.5 0 0 1 10.7-1.2a4.6 4.6 0 0 1-.2 9.15z",
         "M4.5 12.5a3 3 0 0 1-.3-5.98a4 4 0 0 1 7.7-.9a3.45 3.45 0 0 1-.4 6.88z")
CABO_AVISO = ("M8.5 3.5h7v5h-7zM3.5 15.5h6v5h-6zM12 8.5v3.5M6.5 15.5V12h11", "M5.5 1.5h4v3h-4zM1.5 10.5h4v3h-4zM7.5 4.5v3M3.5 10.5v-3h7")
CABO = ("M8.5 3.5h7v5h-7zM3.5 15.5h6v5h-6zM14.5 15.5h6v5h-6zM12 8.5v3.5M6.5 15.5V12h11v3.5",
        "M5.5 1.5h4v3h-4zM1.5 10.5h4v3h-4zM9.5 10.5h4v3h-4zM7.5 4.5v3M3.5 10.5v-3h8v3")
AVIAO = ("M12 2.5c1 0 1.5 1.2 1.5 2.5v4.25l7 4.25v2l-7-2v4l2.5 1.75v1.5l-4-1-4 1v-1.5l2.5-1.75v-4l-7 2v-2l7-4.25V5c0-1.3.5-2.5 1.5-2.5z",
         "*M8 1c.8 0 1 .8 1 1.7v3.3l6 3.5v1.5l-6-1.5v3l1.5 1.2v1.3l-2.5-.7-2.5.7v-1.3l1.5-1.2v-3l-6 1.5v-1.5l6-3.5v-3.3c0-.9.2-1.7 1-1.7z")

# nome do ícone: (pasta do tema, nome na folha, desenho de 24, desenho de 16)
D = {}


def poe(contexto, nome, rotulo, desenho):
    assert nome not in D, nome
    grande, pequeno = desenho
    if nome.split("-")[0] == "folder":
        grande = junta(grande, "+" + (ABERTA if ABERTA in grande else PASTA[0]))
    D[nome] = (contexto, rotulo, grande, pequeno)


MONITOR_16 = "M1.5 2.5h13v9h-13zM6.5 11.5v3M9.5 11.5v3M4.5 14.5h7"

# --- pastas e lugares ----------------------------------------------------------------------------------
P = "places"
poe(P, "folder", "Pasta", PASTA)
poe(P, "folder-open", "Pasta aberta", ("M3.5 19.5v-14h6l2 2h7v4|" + ABERTA, "M1.5 13.5v-11h4l1.5 2h5.5v2|M1.5 13.5l2-7h11l-2 7z"))
poe(P, "folder-documents", "Documentos", na(PASTA, "M8.5 11.5h7M8.5 14.5h4", "M5.5 7.5h5M5.5 10.5h3"))
poe(P, "folder-pictures", "Imagens", na(PASTA, "M7.5 16.5l3-4 2.25 2.75 1.5-1.5 2.25 2.75|" + ponto(15, 11, 1), "M4.5 11.5l3-3 2 2 1-1 2 2|*M10 6h2v2h-2z"))
poe(P, "folder-download", "Downloads", na(PASTA, "M12 10v6.5M9 13.5l3 3 3-3", "M8.5 6.5v5M6.5 9.5l2 2 2-2"))
poe(P, "folder-music", "Música", na(PASTA, "M11 15.5v-5.5l4-1v5.5|" + ponto(9.75, 15.5, 1.4) + "|" + ponto(13.75, 14.5, 1.4), NOTAS_16.format(10)))
poe(P, "folder-videos", "Vídeos", na(PASTA, "M10 10.25v6.5l5-3.25z", "*M7 6v6l4.5-3z"))
poe(P, "folder-novasce-brain", "Brain", na(PASTA, "M7 13.5c1.4 0 1.4-3 2.5-3s1.3 6 2.5 6 1.4-5 2.5-5 1.1 2 2.5 2", "M4 9.5h.5l2-3 2 5 2-3h1.5"))
poe(P, "folder-novasce-espacos", "Espaços", na(PASTA, "M8.5 9.5h2.75v2.75h-2.75zM13.5 9.5h2.75v2.75h-2.75zM8.5 14.5h2.75v2.75h-2.75zM13.5 14.5h2.75v2.75h-2.75z", "*M6 6h2v2h-2zM9 6h2v2h-2zM6 9h2v2h-2zM9 9h2v2h-2z"))
poe(P, "folder-cloud", "Nuvem", na(PASTA, "M9.25 16.5a2 2 0 0 1-.1-4a3 3 0 0 1 5.8-.5a2.3 2.3 0 0 1-.2 4.5z", "M6 11.5a1.5 1.5 0 0 1 0-3a2.25 2.25 0 0 1 4.3-.5a1.8 1.8 0 0 1-.3 3.5z"))
poe(P, "folder-network", "Rede", na(PASTA, "M12 10.5v4M8.5 16.5v-2h7v2|" + "|".join(ponto(x, y, 1.2) for x, y in ((12, 10.25), (8.5, 16.5), (15.5, 16.5))), "M5.5 9.5v-1h6v1|*M7 6h3v2h-3zM4 10h3v2h-3zM10 10h3v2h-3z"))
poe(P, "folder-publicshare", "Público", na(PASTA, "M12 16.5v-6.5M9 13l3-3 3 3", "M8.5 11.5v-5M6.5 8.5l2-2 2 2"))
poe(P, "folder-templates", "Modelos", na(PASTA, "M8.5 12v-2h2M13.5 10h2v2M15.5 15v2h-2M10.5 17h-2v-2", "M6.5 7.5v-1h1M9.5 6.5h1v1M10.5 10.5v1h-1M7.5 11.5h-1v-1"))
poe(P, "folder-favorites", "Favoritos", na(PASTA, "M12 9.75l1.2 2.5 2.7.35-2 1.9.5 2.7-2.4-1.3-2.4 1.3.5-2.7-2-1.9 2.7-.35z", "*M8 5.9l1 2.2 2.4.25-1.8 1.6.55 2.35-2.15-1.25-2.15 1.25.55-2.35-1.8-1.6 2.4-.25z"))
poe(P, "folder-locked", "Trancada", na(PASTA, "M8.5 13h7v4h-7zM10 13v-1.25a2 2 0 0 1 4 0v1.25", "M6.5 8.5h4v3h-4zM7.5 8.5v-1a1 1 0 0 1 2 0v1"))
poe(P, "folder-open-recent", "Lugares recentes", na(PASTA, roda(12, 13.5, 3.5) + "M12 11.75v1.75h1.5", roda(8.5, 9, 3) + "M8.5 7.5v1.5h1"))
poe(P, "document-open-recent", "Arquivos recentes", (roda(12, 12, 8.5) + "M12 7v5l3.5 2", roda(8, 8, 6.5) + "M7.5 4.5v4h3"))
poe(P, "user-home", "Início", ("M3.5 11l8.5-7.5 8.5 7.5M5.5 9.5v11h13v-11M9.5 20.5v-6h5v6", "M1.5 7.5l6.5-6 6.5 6M3.5 6v8.5h9v-8.5M6.5 14.5v-4h3v4"))
poe(P, "user-desktop", "Área de trabalho", ("M3.5 4.5h17v12h-17zM8.5 20.5h7M12 16.5v4M6.5 13.5h4", MONITOR_16 + "M4.5 9.5h3"))
LIXO = ("M4.5 6.5h15M9 6.5v-3h6v3M6.5 6.5l1 14h9l1-14", "M2.5 4.5h11M6.5 4.5v-2h3v2M3.5 4.5l1 10h7l1-10")
poe(P, "user-trash", "Lixeira", LIXO)
poe(P, "user-trash-full", "Lixeira com coisas", (junta(LIXO[0], "M10.25 10.5l.25 6M13.75 10.5l-.25 6"), junta(LIXO[1], "M6.5 7.5v4M9.5 7.5v4")))
poe(P, "tag", "Etiqueta", ("M3.5 3.5h8l9 9-8 8-9-9z|" + ponto(7.75, 7.75, 1.2), "M1.5 1.5h6l7 7-6 6-7-7z|" + ponto(4.75, 4.75, 1)))

V = "devices"
poe(V, "drive-harddisk", "Disco", ("M3.5 13.5l3-8h11l3 8v5h-17zM3.5 13.5h17M14.5 16h3", "M1.5 8.5l2-5h9l2 5v4h-13zM1.5 8.5h13M10 10.5h2"))
poe(V, "drive-harddisk-root", "Disco do sistema", ("M3.5 13.5l3-8h11l3 8v5h-17zM3.5 13.5h17M14.5 16h3|" + ponto(7, 16, 1), "M1.5 8.5l2-5h9l2 5v4h-13zM1.5 8.5h13M10 10.5h2|" + ponto(4.5, 10.5, .9)))
poe(V, "drive-removable-media", "Pendrive", ("M7.5 9.5h9v11h-9zM9.5 9.5v-6h5v6M12 14v3", "M4.5 6.5h7v8h-7zM5.5 6.5v-5h5v5M8 9.5v2"))
poe(V, "media-flash", "Cartão", ("M6.5 3.5h7.5l3.5 3.5v13.5h-11zM9.5 6.5v3M12 6.5v3", "M3.5 1.5h6l3 3v10h-9zM5.5 4v2M7.5 4v2"))
poe(V, "media-optical", "Disco óptico", (roda(12, 12, 8.5) + roda(12, 12, 2.5), roda(8, 8, 6.5) + roda(8, 8, 1.75)))
poe(V, "computer", "Computador", ("M3.5 4.5h17v12h-17zM8.5 20.5h7M12 16.5v4", MONITOR_16))
poe(V, "computer-laptop", "Notebook", ("M5.5 5.5h13v10h-13zM2.5 18.5h19", "M3.5 3.5h9v7h-9zM1.5 12.5h13"))
poe(V, "smartphone", "Celular", ("M7.5 2.5h9v19h-9zM11 18.5h2", "M4.5 1.5h7v13h-7zM7.5 12.5h1"))
poe(V, "camera-photo", "Câmera", ("M3.5 7.5h4l1.5-2.5h6l1.5 2.5h4v11h-17z" + roda(12, 13, 3), "M1.5 4.5h3l1-2h5l1 2h3v8h-13z" + roda(8, 8.5, 2)))
poe(V, "audio-headphones", "Fone", ("M4.5 15.5v-3.5a7.5 7.5 0 0 1 15 0v3.5M4.5 13.5h3v6h-3zM16.5 13.5h3v6h-3z", "M2.5 10.5v-2.5a5.5 5.5 0 0 1 11 0v2.5M2.5 9.5h2v4h-2zM11.5 9.5h2v4h-2z"))
poe(V, "audio-input-microphone", "Microfone", MIC)

# --- arquivos ------------------------------------------------------------------------------------------
M = "mimetypes"
poe(M, "text-x-generic", "Texto", na(FOLHA, "M8.5 11.5h7M8.5 14.5h7M8.5 17.5h4", "M5.5 7.5h5M5.5 9.5h5M5.5 11.5h3"))
poe(M, "x-office-document", "Documento", na(FOLHA, "*M8 7.25h3.5v3.5h-3.5z|M8.5 13.5h7M8.5 16.5h7", "*M5 4h3v3h-3z|M5.5 9.5h5M5.5 11.5h5"))
poe(M, "x-office-spreadsheet", "Planilha", na(FOLHA, "M8.5 10.5h7v7h-7zM8.5 14h7M12 10.5v7", "M5.5 6.5h6v6h-6zM5.5 9.5h6M8.5 6.5v6"))
poe(M, "x-office-presentation", "Apresentação", na(FOLHA, "M7.5 10.5h9M8.5 10.5v5h7v-5M12 15.5v2", "M5 6.5h7M5.5 6.5v4h6v-4M8.5 10.5v2"))
poe(M, "application-pdf", "PDF", na(FOLHA_CURTA, "M4.5 20.5v-6h1.75a1.75 1.75 0 0 1 0 3.5h-1.75M10.25 14.5h1a2.75 2.75 0 0 1 2.75 2.75v.5a2.75 2.75 0 0 1-2.75 2.75h-1zM17 20.5v-6h3M17 17.5h2.5",
                                     "M3.5 14.5v-5h2v3h-2M7.5 9.5h1l1 1v3l-1 1h-1zM11.5 14.5v-5h2.5M11.5 11.5h1.5"))
poe(M, "image-x-generic", "Imagem", ("M3.5 4.5h17v15h-17zM3.5 16.5l5.5-6 4.5 5 2.5-2.5 4.5 4.5|" + ponto(15.75, 8.75, 1.35), "M1.5 2.5h13v11h-13zM1.5 11.5l4-4.5 3.5 4 2-2 3.5 3.5|" + ponto(10.75, 5.75, 1)))
poe(M, "video-x-generic", "Vídeo", ("M3.5 4.5h17v15h-17zM10 8.5v7l5.5-3.5z", "M1.5 2.5h13v11h-13z|*M6.5 5v6l4.5-3z"))
poe(M, "audio-x-generic", "Áudio", na(FOLHA, "M11.5 16.5v-6l4-1v5.5|" + ponto(10, 16.5, 1.6) + "|" + ponto(14, 15, 1.6), NOTAS_16.format(11)))
poe(M, "application-x-archive", "Compactado", na(("M5.5 3.5h13v17h-13z", "M3.5 1.5h9v13h-9z"), "M10.5 5h1.5M12 7h1.5M10.5 9h1.5M12 11h1.5M10.5 13.5h3v3.5h-3z", "M7 2.5h1M8 4.5h1M7 6.5h1M8 8.5h1M6.5 10.5h3v2h-3z"))
poe(M, "text-x-script", "Código", na(FOLHA, "M10 11l-2.5 3 2.5 3M14 11l2.5 3-2.5 3", "M7.5 7.5l-2 2 2 2M9.5 7.5l2 2-2 2"))
poe(M, "text-markdown", "Nota", ("M4.5 4.5h15v10l-5 5h-10zM19.5 14.5h-5v5M8 8.5h8M8 12h4", "M2.5 2.5h11v7l-4 4h-7zM13.5 9.5h-4v4M5 5.5h6M5 7.5h3"))
poe(M, "application-octet-stream", "Desconhecido", na(FOLHA, "M9.75 12a2.25 2.25 0 1 1 3.35 1.95c-.75.45-1.1.8-1.1 1.55|" + ponto(12, 17.9, .9), "M6.5 7.5l1-1h2l1 1v1l-2 1.5v.5|*M8 12h1v1h-1z"))
poe(M, "text-html", "Página da web", ("M3.5 4.5h17v15h-17zM3.5 8.5h17M6 6.5h.01M8.5 6.5h.01M8 12.5h8M8 15.5h5", "M1.5 2.5h13v11h-13zM1.5 5.5h13M3.5 4h.01M5.5 4h.01M4.5 8.5h7M4.5 10.5h4"))
poe(M, "font-x-generic", "Letra", na(FOLHA, "M8.5 17.5l3.5-7.5 3.5 7.5M9.75 15h4.5", "M5.5 12.5l3-6 3 6M6.5 10.5h4"))
poe(M, "application-x-cd-image", "Imagem de disco", na(FOLHA, roda(12, 14, 3.5) + "|" + ponto(12, 14, .9), roda(8.5, 9.5, 3) + "|*M8 9h1v1h-1z"))
poe(M, "x-office-database", "Banco de dados", ("M4.5 6.5a7.5 3 0 1 0 15 0a7.5 3 0 1 0-15 0zM4.5 6.5v11a7.5 3 0 0 0 15 0v-11M4.5 12a7.5 3 0 0 0 15 0", "M2.5 4a5.5 2.25 0 1 0 11 0a5.5 2.25 0 1 0-11 0zM2.5 4v8a5.5 2.25 0 0 0 11 0v-8M2.5 8a5.5 2.25 0 0 0 11 0"))
poe(M, "application-x-executable", "Programa", ("M3.5 4.5h17v15h-17zM7 9l3 3-3 3M12.5 15.5h4.5", "M1.5 2.5h13v11h-13zM4.5 5.5l2 2-2 2M8.5 10.5h3"))
poe(M, "package-x-generic", "Pacote", ("M3.5 7.5l8.5-4 8.5 4v9l-8.5 4-8.5-4zM3.5 7.5l8.5 4 8.5-4M12 11.5v9", "M2.5 4.5l6-3 6 3v7l-6 3-6-3zM2.5 4.5l6 3 6-3M8.5 7.5v7"))
poe(M, "application-certificate", "Chave", ("M12.5 12l8-8M17 7.5l2.5 2.5M14.75 9.75l1.5 1.5" + roda(8.5, 15.5, 5), "M8.5 7.5l6-6M11.5 4.5l2 2" + roda(5.5, 10.5, 4)))
poe(M, "x-office-calendar", "Calendário", ("M3.5 5.5h17v15h-17zM3.5 9.5h17M8.5 3v4.5M15.5 3v4.5|" + "|".join(ponto(x, y, .9) for x, y in ((8, 13), (12, 13), (16, 13), (8, 17), (12, 17))), "M1.5 3.5h13v11h-13zM1.5 6.5h13M4.5 1.5v3M11.5 1.5v3|*M4 8h2v2h-2zM7 8h2v2h-2zM10 8h2v2h-2zM4 11h2v2h-2zM7 11h2v2h-2z"))
poe(M, "x-office-contact", "Contato", (roda(12, 8, 4) + "M4.5 20.5c.5-4.5 3.5-6 7.5-6s7 1.5 7.5 6", roda(8, 5, 3) + "M2.5 14.5c.5-3.5 2.5-4.5 5.5-4.5s5 1 5.5 4.5"))
poe(M, "message", "E-mail", ("M3.5 5.5h17v13h-17zM3.5 6.5l8.5 7 8.5-7", "M1.5 3.5h13v9h-13zM1.5 4l6.5 5.5 6.5-5.5"))
poe(M, "application-epub+zip", "Livro", ("M12 6.5c-2-1.5-5-2-8.5-2v13c3.5 0 6.5.5 8.5 2 2-1.5 5-2 8.5-2v-13c-3.5 0-6.5.5-8.5 2zM12 6.5v13", "M8.5 4c-1.5-1-3-1.5-6-1.5v9.5c3 0 4.5.5 6 1.5 1.5-1 3-1.5 6-1.5v-9.5c-3 0-4.5.5-6 1.5zM8.5 4v9.5"))
poe(M, "x-office-drawing", "Desenho", ("M6.5 17.5c0-7 4-11 11-11|M3.5 16.5h4v4h-4zM16.5 3.5h4v4h-4zM4 6.5h8.5|" + ponto(4, 6.5, 1.2), "M3.5 10.5c0-4 2.5-7 7-7|M1.5 10.5h4v4h-4zM10.5 1.5h4v4h-4zM3 3.5h3|*M1 2.5h2v2h-2z"))
poe(M, "application-x-partial-download", "Baixando", na(FOLHA, "M12 10v7.5M9 14.5l3 3 3-3", "M8.5 7v5.5M6.5 10.5l2 2 2-2"))

# --- sinais da barra -----------------------------------------------------------------------------------
S = "status"
for i, (nivel, rotulo) in enumerate((("00", "sem sinal"), ("20", "20"), ("40", "40"), ("60", "60"), ("80", "80"), ("100", "100"))):
    poe(S, f"network-wireless-connected-{nivel}", f"Wi-Fi {rotulo}", wifi(i))
    if i:
        poe(S, f"network-wireless-connected-{nivel}-limited", f"Wi-Fi {rotulo} sem internet", wifi(i, AVISO_CANTO))
        poe(S, f"network-wireless-connected-{nivel}-locked", f"Wi-Fi {rotulo} com VPN", wifi(i, CADEADO_CANTO))
poe(S, "network-wireless-disconnected", "Wi-Fi desligado", wifi(0, X_CANTO))
poe(S, "network-wireless-hotspot", "Internet dividida", (ponto(12, 12, 1.5) + "|M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.5 5.5a9.2 9.2 0 0 0 0 13M18.5 5.5a9.2 9.2 0 0 1 0 13", ponto(8, 8, 1.1) + "|M5.5 5.5a3.5 3.5 0 0 0 0 5M10.5 5.5a3.5 3.5 0 0 1 0 5M3.25 3.25a6.7 6.7 0 0 0 0 9.5M12.75 3.25a6.7 6.7 0 0 1 0 9.5"))
poe(S, "network-wired-activated", "Cabo", CABO)
poe(S, "network-wired-activated-limited", "Cabo sem internet", (junta(CABO_AVISO[0], "M18 14.5v3|" + ponto(18, 20, .9)), junta(CABO_AVISO[1], "M11.5 9.5v2|*M11 13h1v1h-1z")))
poe(S, "network-wired-activated-locked", "Cabo com VPN", (junta(CABO_AVISO[0], "M14.5 16.5h6v4h-6zM15.75 16.5v-1.5a1.75 1.75 0 0 1 3.5 0v1.5"), junta(CABO_AVISO[1], "M9.5 10.5h4v3h-4zM10.5 10.5v-.5a1 1 0 0 1 2 0v.5")))
poe(S, "network-wired-disconnected", "Cabo desligado", (junta(CABO_AVISO[0], xis(17.5, 18, 2.25)), junta(CABO_AVISO[1], xis(11.5, 12.5, 2))))
poe(S, "network-flightmode-on", "Modo avião", AVIAO)
poe(S, "network-unavailable", "Sem rede", ("M20.2 10a8.5 8.5 0 1 0-6.7 10.3M3.5 12h10M12 3.5c-4.5 5-4.5 12 0 17M12 3.5c2 2.2 3.1 4.9 3.3 7.5|" + xis(18.5, 17, 2.5), "M14 6.2a6 6 0 1 0-6.2 8.3M2.5 8.5h5M8.5 2.5c-3.3 3.7-3.3 8 0 11.5M8.5 2.5c1.3 1.5 2 2.7 2.3 4|" + xis(12.5, 11.5, 2)))
for i, nivel in enumerate(("0", "20", "40", "60", "80", "100")):
    poe(S, f"network-mobile-{nivel}", f"Celular {nivel}", barras(i))
poe(S, "audio-volume-muted", "Mudo", som(0, X_LADO))
poe(S, "audio-volume-low", "Som baixo", som(1))
poe(S, "audio-volume-medium", "Som médio", som(2))
poe(S, "audio-volume-high", "Som alto", som(3))
poe(S, "audio-volume-high-warning", "Som acima do limite", som(1, ("M18.5 6.5v7.5|" + ponto(18.5, 17.5, .95), "M12.5 3.5v5.5|" + ponto(12.5, 11.75, .75))))
poe(S, "microphone-sensitivity-muted", "Microfone mudo", mic(0, (xis(18.5, 9, 2.25), xis(13.5, 4.5, 2))))
poe(S, "microphone-sensitivity-low", "Microfone baixo", mic(1))
poe(S, "microphone-sensitivity-medium", "Microfone médio", mic(2))
poe(S, "microphone-sensitivity-high", "Microfone alto", mic(3))
poe(S, "network-bluetooth", "Bluetooth", RUNA)
poe(S, "network-bluetooth-activated", "Bluetooth em uso", (junta(RUNA[0], ponto(4, 12, 1.2), ponto(20, 12, 1.2)), junta(RUNA[1], "*M1 7h2v2h-2zM12 7h2v2h-2z")))
poe(S, "network-bluetooth-inactive", "Bluetooth desligado", (junta(apaga(RUNA[0]), xis(19.5, 18.5, 2)), junta(apaga(RUNA[1]), X_CANTO[1])))
for nivel in range(0, 101, 10):
    dentro = ("M10.5 9.75v2.5|" + ponto(10.5, 14.3, .8), "M6.5 6.5v1|*M6 9h1v1h-1z") if nivel == 0 else ("", "")
    poe(S, f"battery-{nivel:03d}", f"Bateria {nivel}", bateria(nivel, dentro=dentro))
for nivel in range(0, 101, 10):
    poe(S, f"battery-{nivel:03d}-charging", f"Bateria {nivel} carregando", bateria(nivel, True))
poe(S, "battery-missing", "Sem bateria", bateria(0, dentro=(xis(10.5, 12, 2), xis(7, 8, 1.5))))
poe(S, "notification-inactive", "Avisos", SINO)
poe(S, "notification-active", "Aviso novo", (junta("M5.5 17.5c1.5-1.5 1.5-3 1.5-6a5 5 0 0 1 5-5M17 12c0 2.5 0 4 1.5 5.5h-13M10.5 20.5h3", ponto(17.25, 6.75, 2.5)), junta("M3.5 11.5c1-1 1-2 1-4a3.5 3.5 0 0 1 3.5-3.5M11.5 8.5c0 1.5 0 2 1 3h-9M7 13.5h2", ponto(11.75, 4.25, 2))))
poe(S, "notifications-disabled", "Não perturbe", (junta("M5.5 17.5c1.5-1.5 1.5-3 1.5-6a5 5 0 0 1 5-5M17 12.5c0 2 0 3.5 1.5 5h-13M10.5 20.5h3", xis(17.5, 6.5, 2.25)), junta("M3.5 11.5c1-1 1-2 1-4a3.5 3.5 0 0 1 3.5-3.5M11.5 8.5c0 1.5 0 2 1 3h-9M7 13.5h2", xis(12.5, 3.5, 2))))

# --- aplicativos ---------------------------------------------------------------------------------------
A = "apps"
AJUDA = (roda(12, 12, 8.5) + "M9.5 9.75a2.5 2.5 0 1 1 3.7 2.2c-.85.5-1.2.95-1.2 1.8|" + ponto(12, 16.5, .95), roda(8.5, 8.5, 6) + "M6.5 6.5l1-1h2l1 1v1l-2 1.5v.5|*M8 11h1v1h-1z")
poe(A, "novasce-preparar", "Preparar", ("M3.5 4.5h17v12h-17zM8.5 20.5h7M12 16.5v4M9 10.5l2.25 2.25 4-4.25", MONITOR_16 + "M5.5 6.5l2 2 3-3"))
poe(A, "novasce-ajuda", "Ajuda", AJUDA)
poe(A, "novasce-falar", "Voz", (junta(MIC[0], "M2.5 9v4M21.5 9v4"), junta(MIC[1], "M1.5 5.5v2M13.5 5.5v2")))
poe(A, "novasce-nuvem", "Nuvem", NUVEM)
poe(A, "novasce-nuvem-ok", "Nuvem em dia", (junta(NUVEM[0], "M9 13.5l2.25 2.25 4-4.25"), junta(NUVEM[1], "M5.5 8.5l2 2 3-3")))
poe(A, "novasce-nuvem-problema", "Nuvem parada", (junta(NUVEM[0], "M12 9.5v3.5|" + ponto(12, 15.75, .9)), junta(NUVEM[1], "M7.5 6.5v1.5|*M7 10h1v1h-1z")))
poe(A, "novasce-senhas", "Senhas", ("M11.5 11.5h10M18.5 11.5v3.5M15.5 11.5v2.5" + roda(7, 11.5, 4.5), "M7.5 7.5h7M12.5 7.5v3M10.5 7.5v2" + roda(4.5, 7.5, 3)))
poe(A, "novasce-loja", "Loja", ("M5 8.5h14l1 12h-16zM8.5 11.5v-4a3.5 3.5 0 0 1 7 0v4", "M2.5 5.5h11l1 9h-13zM5.5 7.5v-3a2.5 2.5 0 0 1 5 0v3"))
poe(A, "novasce-tenancy", "Tenancy", ("M3.5 4.5h4v15h-4zM9.5 4.5h4v8.5h-4zM15.5 4.5h4v11.5h-4z", "M1.5 2.5h3v11h-3zM6.5 2.5h3v6h-3zM11.5 2.5h3v8h-3z"))
poe(A, "system-file-manager", "Arquivos", PASTA)
poe(A, "preferences-system", "Ajustes", ("M3 7.5h8.5M16.5 7.5h4.5M3 16.5h4.5M12.5 16.5h8.5" + roda(14, 7.5, 2.5) + roda(10, 16.5, 2.5), "M1.5 4.5h6M11.5 4.5h3M1.5 11.5h3M8.5 11.5h6" + roda(9.5, 4.5, 2) + roda(6.5, 11.5, 2)))
poe(A, "utilities-terminal", "Terminal", D["application-x-executable"][2:])
poe(A, "accessories-calculator", "Calculadora", ("M5.5 3.5h13v17h-13zM8.5 6.5h7v3h-7z|" + "|".join(ponto(x, y, .95) for y in (13, 17) for x in (8.75, 12, 15.25)), "M3.5 1.5h10v13h-10zM6.5 4.5h4|*" + "".join(f"M{x} {y}h1v1h-1z" for y in (7, 9, 11) for x in (6, 8, 10))))
poe(A, "accessories-text-editor", "Editor de texto", ("M18.5 12v8.5h-13v-17h8M8.5 16.5h6M10.5 13l.5-2.5 7.5-7.5 2 2-7.5 7.5z", "M12.5 8.5v6h-9v-13h5M5.5 11.5h4M6.5 9.5v-2l6-6 2 2-6 6z"))
poe(A, "internet-web-browser", "Internet", (roda(12, 12, 8.5) + "M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17", roda(8.5, 8.5, 6) + "M2.5 8.5h12M8.5 2.5c3.5 3.7 3.5 8.3 0 12M8.5 2.5c-3.5 3.7-3.5 8.3 0 12"))
poe(A, "internet-mail", "Correio", D["message"][2:])
poe(A, "utilities-system-monitor", "Monitor do sistema", ("M3.5 4.5h17v15h-17zM5.5 13h3l2-5 3 8 2-5 1 2h2", "M1.5 2.5h13v11h-13zM3.5 8.5h2l1.5-3 2 5 1.5-2h2"))
poe(A, "unknown", "Sem ícone", ("M7.5 3.5h9a4 4 0 0 1 4 4v9a4 4 0 0 1-4 4h-9a4 4 0 0 1-4-4v-9a4 4 0 0 1 4-4z" + roda(12, 12, 2.5), "M4.5 1.5h7a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3h-7a3 3 0 0 1-3-3v-7a3 3 0 0 1 3-3z" + roda(8, 8, 1.75)))


# --- gravar --------------------------------------------------------------------------------------------

def svg(desenho, tamanho):
    """tamanho: 16, 22, 24 ou 48. O de 22 é o de 24 sem a margem: uma unidade vira um pixel inteiro. O de 48 é o de 24
    com o traço fino."""
    quadro, lado, traco = {16: ("0 0 16 16", 16, "1.01"), 22: ("1 1 22 22", 22, "1.35"), 24: ("0 0 24 24", 24, "1.35"), 48: ("0 0 24 24", 48, "1")}[tamanho]
    grupos = {}
    for p in desenho.split("|"):
        if p.startswith("+"):
            continue
        apagado = p.startswith("~")
        p = p.lstrip("~")
        cheio = p.startswith("*")
        grupos.setdefault((apagado, cheio), []).append(p.lstrip("*"))
    fundo = "".join(p[1:] for p in desenho.split("|") if p.startswith("+")) if tamanho > 22 else ""
    corpo = f'<path {FUNDO} stroke="none" d="{fundo}"/>' if fundo else ""
    for (apagado, cheio), ds in grupos.items():
        tipo = "fill" if cheio else "stroke"
        a = ' fill="currentColor" stroke="none"' if cheio else ""
        a += f' {tipo}-opacity="{APAGADO}"' if apagado else ""
        corpo += f'<path{a} d="{"".join(ds)}"/>'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{lado}" height="{lado}" viewBox="{quadro}">'
            '<style type="text/css" id="current-color-scheme">.ColorScheme-Text{color:#060808}</style>'
            f'<g class="ColorScheme-Text" fill="none" stroke="currentColor" stroke-width="{traco}" stroke-linecap="round" stroke-linejoin="round">{corpo}</g></svg>\n')


CONTEXTOS = {"places": "Places", "devices": "Devices", "mimetypes": "MimeTypes", "status": "Status", "apps": "Applications"}
DO_KDE = (16, 22, 24, 32, 48, 64)  # onde o nomes.py põe os nomes que têm de continuar sendo os do KDE


def indice():
    soltas, escaladas = [], []
    for c, contexto in CONTEXTOS.items():
        for t in (16, 22):
            soltas.append((f"{c}/{t}", f"Size={t}\nContext={contexto}\nType=Fixed"))
            escaladas += [(f"{c}/{t}@{e}x", f"Size={t}\nScale={e}\nContext={contexto}\nType=Fixed") for e in (2, 3)]
        soltas.append((f"{c}/scalable", f"Size=32\nMinSize=23\nMaxSize=39\nContext={contexto}\nType=Scalable"))
        soltas.append((f"{c}/48", f"Size=48\nMinSize=40\nMaxSize=512\nContext={contexto}\nType=Scalable"))
    for t in DO_KDE:
        soltas.append((f"kde/{t}", f"Size={t}\nContext=Actions\nType=Fixed"))
        if t < 24:
            escaladas += [(f"kde/{t}@{e}x", f"Size={t}\nScale={e}\nContext=Actions\nType=Fixed") for e in (2, 3)]
    lista = lambda x: ",".join(nome for nome, _ in x)
    cabeca = f"""[Icon Theme]
Name=Novasce, cara nova
Comment=Os ícones da casa: pastas, arquivos, sinais e aplicativos. O que falta vem do Breeze
Inherits=breeze,hicolor
Example=folder
FollowsColorScheme=true
DesktopDefault=48
DesktopSizes=16,22,32,48,64,128,256
ToolbarDefault=22
ToolbarSizes=16,22,32,48
MainToolbarDefault=22
MainToolbarSizes=16,22,32,48
SmallDefault=16
SmallSizes=16,22,32,48
PanelDefault=48
PanelSizes=16,22,32,48,64,128,256
DialogDefault=32
DialogSizes=16,22,32,48,64,128,256
Directories={lista(soltas)}
ScaledDirectories={lista(escaladas)}
"""
    return cabeca + "".join(f"\n[{nome}]\n{corpo}\n" for nome, corpo in soltas + escaladas)


def grava(destino):
    if destino.exists():
        shutil.rmtree(destino)
    for nome, (contexto, _, grande, pequeno) in D.items():
        for pasta, desenho, t in (("16", pequeno, 16), ("22", grande, 22), ("scalable", grande, 24), ("48", grande, 48)):
            alvo = destino / contexto / pasta / f"{nome}.svg"
            alvo.parent.mkdir(parents=True, exist_ok=True)
            alvo.write_text(svg(desenho, t), encoding="utf-8")
    for c in CONTEXTOS:
        for t in (16, 22):
            for e in (2, 3):
                (destino / c / f"{t}@{e}x").symlink_to(str(t))
    (destino / "index.theme").write_text(indice(), encoding="utf-8")


if __name__ == "__main__":
    destino = Path(sys.argv[1]) if len(sys.argv) > 1 else RAIZ / "system_files/usr/share/icons" / TEMA
    grava(destino)
    print(f"{len(D)} desenhos em {destino}")
