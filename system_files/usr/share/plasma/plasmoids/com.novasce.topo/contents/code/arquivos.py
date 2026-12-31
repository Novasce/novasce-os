"""A lista de arquivos e pastas da pessoa, para a busca. Só nomes e datas: nada é aberto nem sai da máquina.

Quem chama é o Busca.qml, ao abrir. Uma linha por item, do mais novo para o mais velho:
  <marcas das palavras> TAB <data, em segundos> TAB <d ou f> TAB <caminho>
Cada palavra do nome vem depois de \\x01, sem acento e em minúscula: procurar "\\x01contr" acha pelo começo da palavra.
"\\x02hoje" e "\\x02ontem" marcam o dia em que o arquivo mudou."""
import datetime
import os
import re
import sys
import time
import unicodedata

LIMITE = 60000  # os mais novos; a lista fica na memória da mesa enquanto a busca está aberta
PRAZO = 3.0  # segundos: numa pasta sem fim, vale o que já foi lido, das pastas de cima para as de baixo
PULA = {"node_modules", "__pycache__", "target", "venv", "site-packages"}
DA_REDE = {"nfs", "nfs4", "cifs", "smb3", "davfs", "9p", "afs", "ceph"}


def liso(s):
    s = unicodedata.normalize("NFD", s)
    return re.sub(r"[^a-z0-9]+", " ", "".join(c for c in s if not unicodedata.combining(c)).lower()).strip()


def montagens_de_rede(texto):
    """Pasta de rede não se lê: sem internet, ela trava quem pergunta."""
    r = set()
    for linha in texto.splitlines():
        partes = linha.split(" ")
        if len(partes) > 2 and (partes[2] in DA_REDE or partes[2].startswith("fuse.")):
            r.add(re.sub(r"\\([0-7]{3})", lambda m: chr(int(m.group(1), 8)), partes[1]))
    return r


def varre(casa, pula=frozenset(), prazo=PRAZO):
    """(data, tipo, caminho) de tudo que não é escondido, uma camada de pastas por vez."""
    fim, achados, camada = time.monotonic() + prazo, [], [casa]
    while camada:
        proxima = []
        for pasta in camada:
            if time.monotonic() > fim:
                return achados
            try:
                with os.scandir(pasta) as itens:
                    for e in itens:
                        if e.name[0] == "." or e.name in PULA or e.path in pula:
                            continue
                        try:
                            e.path.encode()  # nome que não é UTF-8 não vira endereço
                            eh_pasta = e.is_dir(follow_symlinks=False)
                            data = e.stat(follow_symlinks=False).st_mtime
                        except (OSError, UnicodeEncodeError):
                            continue
                        if re.search(r"[\x00-\x1f]", e.name):
                            continue
                        achados.append((int(data), "d" if eh_pasta else "f", e.path))
                        if eh_pasta:
                            proxima.append(e.path)
            except OSError:
                continue
        camada = proxima
    return achados


def linhas(achados, hoje):
    meia_noite = lambda d: time.mktime(d.timetuple())
    ontem, agora, amanha = (meia_noite(hoje + datetime.timedelta(days=n)) for n in (-1, 0, 1))
    for data, tipo, caminho in sorted(achados, reverse=True)[:LIMITE]:
        palavras = liso(os.path.basename(caminho)).split()
        dias = {p for p in palavras if p in ("hoje", "ontem")}
        if ontem <= data < amanha:
            dias.add("hoje" if data >= agora else "ontem")
        yield "".join(f"\x02{d}" for d in sorted(dias)) + "".join(f"\x01{p}" for p in palavras) + f"\t{data}\t{tipo}\t{caminho}"


if __name__ == "__main__":
    try:
        with open("/proc/self/mounts", encoding="utf-8", errors="replace") as f:
            rede = montagens_de_rede(f.read())
    except OSError:
        rede = set()
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stdout.write("\n".join(linhas(varre(os.path.expanduser("~"), rede), datetime.date.today())) + "\n")
