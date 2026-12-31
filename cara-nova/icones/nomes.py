#!/usr/bin/python3 -I
"""Dá aos ícones da casa todos os nomes que o KDE pede. Roda na montagem da imagem e na instalação numa conta só.

  python3 -I cara-nova/icones/nomes.py TEMA [ICONES]      grava os atalhos em TEMA (a pasta novasce-cara-nova)
  python3 -I cara-nova/icones/nomes.py --conferir TEMA [ICONES]    só confere, e falha se algo ficou de fora

ICONES é a pasta onde está o Breeze da máquina (padrão /usr/share/icons). São três passos:

1. APELIDOS: o mesmo desenho com outro nome (folder-downloads é o folder-download).
2. Tipos de arquivo: cada tipo que o Breeze ou a máquina conhece ganha um dos desenhos, pelas REGRAS.
3. O que continua sendo do KDE. Antes de olhar o tema herdado, o KDE corta o nome no último hífen e procura de novo
   no nosso: preferences-system-network viraria o nosso preferences-system. Cada nome do Breeze que cairia assim num
   desenho com outro sentido ganha em kde/ um atalho para o do Breeze.

Os atalhos não vão para o git: dependem do Breeze da máquina, que muda a cada Aurora."""
import os
import re
import sys
from pathlib import Path

CONTEXTOS = ("places", "devices", "mimetypes", "status", "apps")
PASTAS = ("16", "22", "scalable", "48")
TAMANHOS_KDE = (16, 22, 24, 32, 48, 64)

APELIDOS = {
    "folder": "inode-directory inode-mount-point",
    "folder-documents": "folder-document folder-text folder-txt",
    "folder-pictures": "folder-picture folder-image folder-images folder-photo",
    "folder-download": "folder-downloads",
    "folder-music": "folder-sound folder-podcast",
    "folder-videos": "folder-video",
    "folder-cloud": "folder-gdrive folder-onedrive folder-dropbox folder-owncloud folder-nextcloud",
    "folder-network": "folder-remote network-workgroup",
    "folder-publicshare": "folder-public",
    "folder-favorites": "folder-bookmark folder-bookmarks",
    "folder-locked": "folder-encrypted",
    "folder-open-recent": "folder-recent",
    "user-home": "folder-home",
    "user-desktop": "folder-desktop desktop",
    "user-trash": "folder-trash",
    "drive-harddisk-root": "drive-harddisk-system",
    "media-optical": "drive-optical",
    "smartphone": "phone",
    "audio-headphones": "audio-headset",
    "network-wireless-connected-00": "network-wireless-signal-none network-wireless-acquiring",
    "network-wireless-connected-20": "network-wireless-connected-25",
    "network-wireless-connected-40": "network-wireless-signal-weak",
    "network-wireless-connected-60": "network-wireless-connected-50 network-wireless-signal-ok",
    "network-wireless-connected-80": "network-wireless-connected-75 network-wireless-signal-good",
    "network-wireless-connected-100": "network-wireless-signal-excellent network-wireless network-wireless-on",
    "network-wired-activated": "network-wired",
    "network-wired-disconnected": "network-wired-unavailable",
    "network-unavailable": "network-offline",
    "network-mobile-0": "network-mobile-available",
    "network-mobile-100": "network-mobile-on",
    "network-bluetooth": "bluetooth",
    "network-bluetooth-activated": "bluetooth-active network-wireless-bluetooth",
    "network-bluetooth-inactive": "bluetooth-disabled",
    "audio-volume-high-warning": "audio-volume-high-danger",
    "battery-000": "battery-empty",
    "battery-010": "battery-caution",
    "battery-020": "battery-low",
    "battery-060": "battery-good",
    "battery-100": "battery battery-full battery-full-charged",
    "battery-000-charging": "battery-empty-charging",
    "battery-010-charging": "battery-caution-charging",
    "battery-020-charging": "battery-low-charging",
    "battery-060-charging": "battery-good-charging",
    "battery-100-charging": "battery-full-charging",
    "notification-inactive": "notifications",
    "notifications-disabled": "notification-disabled",
    "x-office-calendar": "go-jump-today view-calendar-day",  # Modificados hoje e ontem, na lista de lugares
    "novasce-ajuda": "help-browser",
    "novasce-tenancy": "com.novasce.Tenancy",
    "system-file-manager": "org.kde.dolphin",       # na linha da cara nova ele já é "Arquivos"
    "preferences-system": "systemsettings",         # e este, "Ajustes"
    "unknown": "application-default-icon image-missing",
}

# Tipo de arquivo > desenho. A primeira que casar vale. O nome chega em minúsculas, com o hífen no lugar da barra.
REGRAS = [(re.compile(r), d) for r, d in (
    (r"^inode-(directory|mount-point)$", "folder"),
    (r"markdown", "text-markdown"),
    (r"partial-download|torrent|nzb|metalink|kgetlist", "application-x-partial-download"),
    (r"pdf|postscript|viewps|xps|oxps", "application-pdf"),
    (r"epub|mobipocket|fb2|fictionbook|chm|djvu|comicbook|cb[rz7t]$|dvi$|audiobook", "application-epub+zip"),
    (r"spreadsheet|excel|csv|calc|gnumeric|quattro|applix-spread|tab-separated|lotus|\.xl|office\.xl", "x-office-spreadsheet"),
    (r"presentation|powerpoint|impress|slideshow|office\.(ppt|pot|dps)", "x-office-presentation"),
    (r"database|sqlite|ms-access|msaccess|kexi|dbf|dbase", "x-office-database"),
    (r"drawing|graphics|illustrator|svg|(?<!di)visio|xfig|dwg|dxf|dgn|\.draw|scribus|publisher|coreldraw|-(emf|wmf|eps|sif)$|tgif|qet", "x-office-drawing"),
    (r"wordprocess|msword|ms-word|opendocument\.text|sxw|writer|abiword|rtf|kword|wordperfect|office\.(doc|dot|wps)|lyx|applix-word|mswrite"
     r"|office-document|master-document|oasis-text|libreoffice-text|^odf$|formula|stardivision\.math|hwp|pages$|richtext|enriched", "x-office-document"),
    (r"^message|mbox|outlook|mail|rfc822", "message"),
    (r"calendar|ical", "x-office-calendar"),
    (r"vcard|contact|address-book|^text-directory|x-ldif", "x-office-contact"),
    (r"font", "font-x-generic"),
    (r"cd-image|iso9660-image|-iso$|disk-?image|raw-disk|qemu|-vdi|x-vhdx?-|vmdk|virtualbox|squashfs|-cue$|ms-wim|-rom$|macbinary", "application-x-cd-image"),
    (r"certificate|pkcs|pkix|-pem|pgp|x509|cryptography|encrypted|keygroup|keys$|kleopatra|pkpass|java-keystore", "application-certificate"),
    (r"rpm(?!-spec)|-deb$|debian|flatpak|snap$|appimage|android|java-archive|-jar$|xpinstall|openofficeorg\.extension|libreoffice-extension|xz-pkg", "package-x-generic"),
    (r"executable|msdownload|dosexec|sharedlib|x-object|x-desktop|ms-shortcut|x-core$|x-msi$|plugin", "application-x-executable"),
    (r"mpegurl", "audio-x-generic"),
    (r"html|mimearchive|webarchive|rss|atom|wml|url$|^uri-", "text-html"),
    (r"^image|photoshop|xcf|krita|dicom|opendocument\.image|blender", "image-x-generic"),
    (r"zip|rar$|7z|compress|(^|[-.+])tar|tarz|lzma|lz4|lzip|lzop|lrzip|zstd|-lha|-lhz|-arj|-arc|cpio|archive|-ace$|-zoo$|-ar$|-xz$|stuffit|cab-|-pak$|-tzo$", "application-x-archive"),
    (r"subrip|srt|-sami|-ssa$|-ass$|microdvd|subviewer|mpsub|vtt|sub$", "text-x-generic"),
    (r"^audio", "audio-x-generic"),
    (r"^video|matroska|flash|shockwave|mlt|realmedia|kdenlive|mplayer|^x-content-video", "video-x-generic"),
    (r"podcast|-cda$|audacity|-ogg$|playlist", "audio-x-generic"),
    (r"json|script|xml|yaml|toml|python|perl|ruby|php|java|sql|src$|hdr$|cmake|makefile|css|sass|less$|rust|x-go$|kotlin|lua|haskell|scala"
     r"|pascal|fortran|csharp|patch|diff|qml|awk|x-m4|x-tcl|docker|spec$|x-(la)?tex|bibtex|gdscript|godot|designer|relaxng|xsd|dtd|x-r$|swift|dart|julia"
     r"|groovy|vala|verilog|vhdl|x-po|gettext|linguist|x-ms-asm|asm|lilypond|kcsrc|theme|troff|erlang|elixir|lisp|scheme", "text-x-script"),
    (r"^text|x-zerosize|x-empty", "text-x-generic"),
)]

# Nomes que podem cair no nosso desenho mais curto: o sentido é o mesmo, só some um detalhe.
MESMO_SENTIDO = re.compile(
    r"^(folder|drive-harddisk|drive-removable-media|media-flash|media-optical|computer-laptop|user-trash|user-home|user-desktop)-"
    r"|^(battery-\d+(-charging)?-profile|battery-(caution|empty|full|good|low)|network-mobile-\d+|network-wireless-connected-\d+|network-wired-activated)-"
    r"|^(audio-volume|microphone-sensitivity)-(muted|low|medium|high)-|^network-bluetooth-activated-|^(camera-photo|smartphone|phone)-")
SENTIDO_PROPRIO = {"folder-new", "folder-add", "folder-sync", "folder-stash"}  # ações: a pasta com um sinal que a nossa não tem
TOPO = "text application image audio inode video message model multipart x-content x-epoc".split()


def do_kde(raiz, quebrados=None):
    """{nome: {(contexto, tamanho): arquivo}} de um tema no arranjo do Breeze. Atalho que não leva a lugar nenhum fica
    de fora, e vai para a lista `quebrados`: um descuido do Breeze não pode parar a montagem da semana."""
    nomes = {}
    for f in sorted(raiz.glob("*/*/*.svg")):
        contexto, tamanho = f.parts[-3:-1]
        if "@" in tamanho:
            continue
        if f.exists():
            nomes.setdefault(f.stem, {})[contexto, tamanho] = f
        elif quebrados is not None:
            quebrados.append(f.relative_to(raiz))
    return nomes


def por_tamanho(arquivos):
    """{tamanho do nosso tema: arquivo do Breeze}. Se o Breeze só tem o nome em outros (96, 128, scalable), o mais próximo."""
    def numero(tamanho):
        return 16 if tamanho == "symbolic" else int(tamanho) if tamanho.isdigit() else max(TAMANHOS_KDE)
    tem = {}
    for (_, tamanho), f in arquivos.items():
        tem.setdefault(numero(tamanho), f)
    certos = {t: f for t, f in tem.items() if t in TAMANHOS_KDE}
    if certos:
        return certos
    de, para = min(((d, p) for d in tem for p in TAMANHOS_KDE), key=lambda x: (abs(x[0] - x[1]), x))
    return {para: tem[de]}


def acha(nome, temos):
    """O que o KDE acharia no nosso tema (KIconLoaderPrivate::findMatchingIcon), antes de olhar o herdado."""
    simbolico, generico = nome.endswith("-symbolic"), nome.endswith("-x-generic")
    while nome:
        if nome in temos:
            return nome
        if generico:
            return None
        if simbolico:
            nome = nome.removesuffix("-symbolic")
            if nome in temos:
                return nome
        corte = nome.rfind("-")
        if corte > 1:
            nome = nome[:corte].removesuffix("-x") + ("-symbolic" if simbolico else "")
        elif nome in TOPO:
            nome, generico = nome + "-x-generic", True
        else:
            return None
    return None


def desenho_do_tipo(nome, geral=""):
    for regra, desenho in REGRAS:
        if regra.search(nome.lower()):
            return desenho
    return geral or "application-octet-stream"


def tipos_da_maquina(mime):
    """{tipo com hífen: desenho geral que a máquina sugere}, do shared-mime-info."""
    def le(nome):
        f = mime / nome
        return f.read_text(encoding="utf-8").split() if f.exists() else []
    geral = dict(x.split(":", 1) for x in le("generic-icons") if ":" in x)
    return {t.replace("/", "-"): geral.get(t, "") for t in le("types") if t.split("/")[0] in ("application", "audio", "font", "image", "inode", "message", "model", "text", "video")}


def liga(tema, icones, mime=Path("/usr/share/mime")):
    """Refaz os atalhos do zero. Devolve (desenhos, apelidos, tipos, devolvidos ao KDE)."""
    for f in tema.glob("*/*/*.svg"):
        if f.is_symlink():
            f.unlink()
    onde = {f.stem: f.parts[-3] for f in tema.glob("*/scalable/*.svg")}
    desenhos = dict(onde)
    if not desenhos:
        raise SystemExit(f"Nenhum desenho em {tema}")
    quebrados = []
    breeze = do_kde(icones / "breeze", quebrados)
    if not breeze:
        raise SystemExit(f"Não achei o Breeze em {icones}: o tema da casa herda dele")
    for f in quebrados:
        print(f"pulado, atalho quebrado no Breeze: {f}")

    def apelida(novo, desenho):
        if novo in onde:
            return 0
        for p in PASTAS:
            (tema / desenhos[desenho] / p / f"{novo}.svg").symlink_to(f"{desenho}.svg")
        onde[novo] = desenhos[desenho]
        return 1

    apelidos = sum(apelida(a, d) for d, lista in APELIDOS.items() for a in lista.split())
    tipos = {n: "" for n, onde_esta in breeze.items() if any(c == "mimetypes" for c, _ in onde_esta) and not n.startswith("preferences-")}
    tipos |= tipos_da_maquina(mime)
    tipos.pop("none", None)
    feitos = sum(apelida(n, desenho_do_tipo(n, g if g in desenhos else "")) for n, g in sorted(tipos.items()))

    devolvidos = engolidos(onde, breeze)
    for t in TAMANHOS_KDE:
        (tema / "kde" / str(t)).mkdir(parents=True, exist_ok=True)
    for t in (16, 22):
        for e in (2, 3):
            escalada = tema / f"kde/{t}@{e}x"
            if not escalada.is_symlink():
                escalada.symlink_to(str(t))
    irmaos = icones.resolve() == tema.resolve().parent
    for nome in devolvidos:
        for tamanho, f in por_tamanho(breeze[nome]).items():
            atalho = tema / "kde" / str(tamanho) / f"{nome}.svg"
            if not atalho.is_symlink():
                atalho.symlink_to(Path("../../..", *f.parts[-4:]) if irmaos else f)
    return len(desenhos), apelidos, feitos, len(devolvidos)


def engolidos(temos, breeze):
    """Os nomes do Breeze que cairiam num desenho nosso com outro sentido."""
    fora = []
    for nome, onde_esta in sorted(breeze.items()):
        achado = acha(nome, temos)
        if achado in (None, nome, nome.removesuffix("-symbolic")):
            continue
        if MESMO_SENTIDO.search(nome) and nome.removesuffix("-symbolic") not in SENTIDO_PROPRIO:
            continue
        fora.append(nome)
    return fora


def confere(tema, icones):
    """Diz o que está errado no tema já ligado; lista vazia é tudo certo."""
    erros = []
    temos = {f.stem for f in tema.glob("*/*/*.svg")}
    breeze = do_kde(icones / "breeze")
    erros += [f"cai no desenho errado: {n} vira {acha(n, temos)}" for n in engolidos(temos, breeze)]
    erros += [f"atalho quebrado: {f.relative_to(tema)}" for f in tema.rglob("*") if f.is_symlink() and not f.exists()]
    for c in CONTEXTOS:
        por_pasta = [{f.stem for f in (tema / c / p).glob("*.svg")} for p in PASTAS]
        if por_pasta[0] != por_pasta[1] or por_pasta[1] != por_pasta[2]:
            erros.append(f"os três tamanhos de {c} não têm os mesmos nomes")
    declaradas = set(re.findall(r"^\[(.+/.+)\]$", (tema / "index.theme").read_text(encoding="utf-8"), re.M))
    existem = {f"{p.parent.name}/{p.name}" for p in tema.glob("*/*") if p.is_dir()}
    erros += [f"pasta fora do index.theme ou sem existir: {p}" for p in sorted(declaradas ^ existem)]
    for tipo in {n for n, o in breeze.items() if any(c == "mimetypes" for c, _ in o)} - temos:
        if not tipo.startswith("preferences-") and tipo != "none":
            erros.append(f"tipo de arquivo sem desenho: {tipo}")
    return erros


def principal(args):
    conferir = args[:1] == ["--conferir"]
    args = args[1:] if conferir else args
    if not 1 <= len(args) <= 2:
        print(__doc__)
        return 2
    tema = Path(args[0])
    icones = Path(args[1] if len(args) == 2 else "/usr/share/icons")
    if conferir:
        erros = confere(tema, icones)
        print(*(erros or ["Os ícones da casa estão ligados e nada do KDE ficou de fora."]), sep="\n")
        return 1 if erros else 0
    d, a, t, k = liga(tema, icones)
    print(f"{d} desenhos, {a} apelidos, {t} tipos de arquivo e {k} nomes que continuam do KDE")
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
