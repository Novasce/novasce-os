#!/usr/bin/python3
"""A folha com todos os ícones da casa a 16, 22, 32 e 64 pixels, com o nome embaixo.

  python3 cara-nova/icones/folha.py folha.png [escala]     escala 2 (padrão) mostra como numa tela 2x; 1, numa tela 1x

Precisa do PySide6 (pip install pyside6-essentials): é o desenhista de SVG do Qt, o mesmo do KDE."""
import importlib.util
import os
import sys
from pathlib import Path

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtCore import QByteArray, QRectF, Qt  # noqa: E402
from PySide6.QtGui import QColor, QFont, QFontDatabase, QFontMetricsF, QGuiApplication, QImage, QPainter  # noqa: E402
from PySide6.QtSvg import QSvgRenderer  # noqa: E402

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
spec = importlib.util.spec_from_file_location("desenhar", AQUI / "desenhar.py")
desenhar = importlib.util.module_from_spec(spec)
sys.dont_write_bytecode = True
spec.loader.exec_module(desenhar)

TAMANHOS = ((16, 16), (22, 22), (32, 24), (64, 24))  # pixels na tela, desenho usado
PRETO, CHUMBO, VERDE = QColor("#060808"), QColor("#3A4245"), QColor("#00666C")
GRUPOS = (("places", "Pastas e lugares"), ("devices", "Discos e aparelhos"), ("mimetypes", "Arquivos"), ("status", "Sinais da barra"), ("apps", "Aplicativos"))
COLUNAS, LARG, ALT, MARGEM = 7, 190, 106, 56


def principal(saida, escala):
    app = QGuiApplication(sys.argv[:1])  # noqa: F841
    for f in (RAIZ / "system_files/usr/share/fonts/novasce-cara-nova").glob("*.ttf"):
        QFontDatabase.addApplicationFont(str(f))

    def letra(px, familia="Inter Tight", italico=False):
        f = QFont(familia)
        f.setPixelSize(px)
        f.setItalic(italico)
        return f

    alt = 150 + sum(56 + ALT * -(-sum(d[0] == g for d in desenhar.D.values()) // COLUNAS) for g, _ in GRUPOS) + 40
    img = QImage((MARGEM * 2 + COLUNAS * LARG) * escala, alt * escala, QImage.Format.Format_RGB32)
    img.setDevicePixelRatio(escala)
    img.fill(Qt.GlobalColor.white)
    p = QPainter(img)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    x = MARGEM
    for texto, fonte in (("Os ícones da ", letra(44)), ("casa", letra(47, "Instrument Serif", True))):
        p.setFont(fonte)
        p.setPen(PRETO)
        p.drawText(QRectF(x, 38, 900, 60), Qt.AlignmentFlag.AlignVCenter, texto)
        x += QFontMetricsF(fonte).horizontalAdvance(texto)
    p.setFont(letra(15))
    p.setPen(CHUMBO)
    p.drawText(QRectF(MARGEM, 98, 1200, 24), Qt.AlignmentFlag.AlignVCenter, f"{len(desenhar.D)} desenhos, cada um a 16, 22, 32 e 64 pixels, numa tela {escala}x")
    y = 150
    for grupo, titulo in GRUPOS:
        p.setPen(VERDE)
        p.setFont(letra(20))
        p.drawText(QRectF(MARGEM, y, 600, 36), Qt.AlignmentFlag.AlignVCenter, titulo)
        y += 48
        for i, (contexto, rotulo, grande, pequeno) in enumerate(d for d in desenhar.D.values() if d[0] == grupo):
            cx, cy = MARGEM + (i % COLUNAS) * LARG, y + (i // COLUNAS) * ALT
            px = cx
            for tam, base in TAMANHOS:
                r = QSvgRenderer(QByteArray(desenhar.svg(pequeno if base == 16 else grande, base).encode()))
                assert r.isValid(), rotulo
                r.render(p, QRectF(px, cy + 64 - tam, tam, tam))
                px += tam + 10
            p.setPen(CHUMBO)
            p.setFont(letra(13))
            p.drawText(QRectF(cx, cy + 68, LARG - 8, 20), Qt.AlignmentFlag.AlignVCenter, rotulo)
        y += ALT * -(-sum(d[0] == grupo for d in desenhar.D.values()) // COLUNAS) + 8
    p.end()
    img.save(saida)


if __name__ == "__main__":
    principal(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 2)
