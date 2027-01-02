"""As tarefas do Tenancy para a busca. Só lê, pela rota que o aplicativo do Tenancy já usa (GET /tasks).

  tarefas.py            diz se há conta, sem usar a rede
  tarefas.py CONTRATO   procura (o termo vem codificado como em endereço)
  tarefas.py --minhas   as abertas desta pessoa, para a pergunta à IA: só título, situação e dia

Responde um JSON: {"estado": "...", "itens": [{"titulo", "situacao", "url"}]}. Estados: ok, sem-conta, trancado,
venceu, sem-acesso, sem-rede. A chave de acesso é a que o aplicativo do Tenancy guardou no cofre desta pessoa: ela
vai só ao endereço da configuração e nunca aparece na resposta, em erro ou em argumento."""
import base64
import datetime
import json
import os
import pwd
import stat
import sys
import time
import tomllib
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

QUANTAS = 3
POR_PAGINA, PAGINAS, PRAZO = 50, 4, 8.0  # o quanto do quadro se lê para achar as da pessoa; o prazo é em segundos
SITUACOES = {"BACKLOG": "Backlog", "FAZENDO": "Fazendo", "REVIEW": "Review", "FEITO": "Feito"}


class Parou(Exception):
    """O motivo de não haver tarefas, com o nome do estado."""


def enderecos(casa, sistema=Path("/")):
    """A API e o site: o da imagem, a troca da máquina e, por último, o do aplicativo do Tenancy nesta conta."""
    api = web = ""
    for arq in ("usr/share/novasce/config.toml", "etc/novasce/config.toml"):
        try:
            c = tomllib.loads((sistema / arq).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        api, web = c.get("tenancy_api", api), c.get("tenancy_web", web)
    try:
        c = json.loads((casa / ".config/novasce/tenancy.json").read_text(encoding="utf-8"))
        api, web = c.get("api") or api, c.get("web") or web
    except (OSError, ValueError, AttributeError):
        pass
    for e in (api, web):
        u = urllib.parse.urlsplit(e)
        if u.scheme != "https" and not (u.scheme == "http" and u.hostname in ("127.0.0.1", "localhost")):
            raise Parou("sem-conta")
    return api.rstrip("/"), web.rstrip("/")


def do_cofre():
    """A chave no cofre do sistema. Cofre trancado não abre janela pedindo senha: a busca só diz que está trancado."""
    try:
        from gi.repository import Gio, GLib
        bus = Gio.bus_get_sync(Gio.BusType.SESSION)

        def chama(objeto, interface, metodo, args):
            return bus.call_sync("org.freedesktop.secrets", objeto, "org.freedesktop.Secret." + interface, metodo, args, None, 0, 2500, None).unpack()

        raiz = "/org/freedesktop/secrets"
        abertos, trancados = chama(raiz, "Service", "SearchItems", GLib.Variant("(a{ss})", ({"service": "novasce", "account": "tenancy-sessao"},)))
        if not abertos:
            if trancados:
                raise Parou("trancado")
            return None
        _, sessao = chama(raiz, "Service", "OpenSession", GLib.Variant("(sv)", ("plain", GLib.Variant("s", ""))))
        return bytes(chama(abertos[0], "Item", "GetSecret", GLib.Variant("(o)", (sessao,)))[0][2]).decode().strip()
    except (ImportError, UnicodeDecodeError):
        return None
    except Exception as e:  # GLib.Error: sem cofre nesta sessão
        if isinstance(e, Parou):
            raise
        return None


def da_reserva(casa):
    """Sem cofre, o aplicativo guarda num arquivo só da pessoa. Aberto a outros, não se lê."""
    arq = casa / ".local/state/novasce/tenancy-sessao"
    try:
        if stat.S_IMODE(arq.stat().st_mode) & 0o077:
            return None
        return arq.read_text(encoding="utf-8").strip()
    except (OSError, UnicodeDecodeError):
        return None


def pode_perguntar(casa, sistema=Path("/"), env=os.environ):
    """A pessoa ligou a pergunta à IA nos Ajustes? Não existe na conta da Sala, na dos agentes nem na que trabalha sozinha."""
    config = env.get("XDG_CONFIG_HOME", "")
    config = Path(config) if config.startswith("/") else casa / ".config"
    try:
        if json.loads((config / "novasce/preferencias.json").read_text(encoding="utf-8")).get("perguntaIa") is not True:
            return False
        papel = (sistema / "etc/novasce/papel").read_text(encoding="utf-8").strip()
    except (OSError, ValueError, AttributeError):
        return False
    sala = "sede"
    for arq in ("usr/share/novasce/apps.toml", "etc/novasce/apps.toml"):
        try:
            sala = tomllib.loads((sistema / arq).read_text(encoding="utf-8")).get("sede", {}).get("conta", sala)
        except (OSError, ValueError, AttributeError):
            continue
    return papel in ("sede", "notebook") and pwd.getpwuid(os.getuid()).pw_name not in (sala, "sede", "agentes")


def confere(chave, agora):
    if not chave or not chave.isascii() or not chave.isprintable():
        raise Parou("sem-conta")
    try:
        meio = chave.split(".")[1]
        prazo = json.loads(base64.urlsafe_b64decode(meio + "=" * (-len(meio) % 4))).get("exp")
    except (IndexError, ValueError, AttributeError):
        prazo = None
    if isinstance(prazo, (int, float)) and prazo <= agora:
        raise Parou("venceu")
    return chave


class SemDesvio(urllib.request.HTTPRedirectHandler):
    """A chave não segue desvio para outro endereço."""

    def redirect_request(self, *_):
        return None


def pede(api, chave, termo, pagina=1):
    """Com termo, procura. Sem termo, uma página do quadro, da mexida por último para trás."""
    busca = {"search": termo[:120]} if termo else {}
    q = urllib.parse.urlencode({**busca, "page": pagina, "pageSize": 20 if termo else POR_PAGINA, "sort": "atualizada", "dir": "desc", "semRegua": 1})
    pedido = urllib.request.Request(f"{api}/tasks?{q}", headers={"Authorization": f"Bearer {chave}", "X-Linha": "todas", "Accept": "application/json"})
    try:
        with urllib.request.build_opener(SemDesvio).open(pedido, timeout=5) as r:
            return json.loads(r.read(2_000_000))
    except urllib.error.HTTPError as e:
        raise Parou({401: "venceu", 403: "sem-acesso"}.get(e.code, "sem-rede")) from None
    except (OSError, ValueError):
        raise Parou("sem-rede") from None


def liso(s):
    return "".join(c for c in unicodedata.normalize("NFD", s) if not unicodedata.combining(c)).lower()


def arruma(resposta, termo, web):
    """O título com o termo vem antes de quem só tem o termo na descrição, e o que está aberto antes do feito."""
    lista = resposta.get("data") if isinstance(resposta, dict) else None
    if not isinstance(lista, list):
        raise Parou("sem-rede")
    boas = [t for t in lista if isinstance(t, dict) and isinstance(t.get("id"), str) and isinstance(t.get("title"), str)]
    boas.sort(key=lambda t: (liso(termo) not in liso(t["title"]), t.get("status") == "FEITO"))
    return [{"titulo": " ".join(t["title"].split()), "situacao": SITUACOES.get(t.get("status"), ""),
             "url": f"{web}/tarefas/{urllib.parse.quote(t['id'], safe='')}"} for t in boas[:QUANTAS]]


def dono_da(chave):
    """O código da pessoa, que vem escrito na própria chave."""
    try:
        meio = chave.split(".")[1]
        return json.loads(base64.urlsafe_b64decode(meio + "=" * (-len(meio) % 4))).get("sub") or None
    except (IndexError, ValueError, AttributeError):
        return None


def dia(quando):
    try:
        return datetime.datetime.fromisoformat(quando).astimezone().strftime("%d/%m/%Y")
    except (TypeError, ValueError):
        return "sem dia"


def minhas(api, chave):
    """As abertas desta pessoa. Sem saber de quem é a tarefa, ela fica de fora: a dos outros não vai para a IA."""
    eu, fim, itens, faltam = dono_da(chave), time.monotonic() + PRAZO, [], True
    for pagina in range(1, PAGINAS + 1):
        resposta = pede(api, chave, "", pagina)
        lista = resposta.get("data") if isinstance(resposta, dict) else None
        if not isinstance(lista, list):
            raise Parou("sem-rede")
        itens += [{"titulo": " ".join(t["title"].split())[:200], "situacao": SITUACOES[t["status"]], "dia": dia(t.get("dueAt"))} for t in lista
                  if isinstance(t, dict) and isinstance(t.get("title"), str) and eu and t.get("assigneeId") == eu and t.get("status") in SITUACOES and t["status"] != "FEITO"]
        if len(lista) < POR_PAGINA:
            faltam = False
            break
        if time.monotonic() > fim:
            break
    return {"estado": "ok" if eu else "sem-acesso", "itens": itens[:40], "faltam": faltam or len(itens) > 40}


def main(args, casa=None):
    casa = casa or Path(os.path.expanduser("~"))
    try:
        api, web = enderecos(casa)
        chave = confere(do_cofre() or da_reserva(casa), time.time())
        if args == ["--minhas"]:
            return minhas(api, chave)
        termo = urllib.parse.unquote(args[0]).strip() if args else ""
        return {"estado": "ok", "itens": arruma(pede(api, chave, termo), termo, web) if termo else []}
    except Parou as p:
        return {"estado": str(p), "itens": []}


if __name__ == "__main__":
    r = main(sys.argv[1:])
    if not sys.argv[1:] and pode_perguntar(Path(os.path.expanduser("~"))):
        r["perguntar"] = True  # só na abertura da busca, e só para quem ligou
    print(json.dumps(r))
