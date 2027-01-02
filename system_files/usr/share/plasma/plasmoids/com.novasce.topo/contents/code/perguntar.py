"""A pergunta à IA, pela busca (docs/pedir-pela-busca.md). Só existe enquanto alguém pergunta.

Quem chama é o Pergunta.qml, pelo barramento da sessão (com.novasce.Pergunta), e só depois do toque da pessoa:
  Perguntar(texto)   começa; a anterior para
  Seguir(vez)        espera a próxima mudança e devolve um JSON; sem ninguém seguindo, tudo para
  Parar()            para e sai

A IA é o Claude Code que a pessoa já tem em ~/.local/bin, com a conta dela e SEM FERRAMENTA NENHUMA: quem separa a
ajuda, os nomes de arquivo e as tarefas é este programa. O texto vai pela entrada padrão. Nada se grava nem se anota."""
import ctypes
import datetime
import importlib.util
import json
import math
import os
import re
import signal
import subprocess
import sys
import threading
import time
import unicodedata
from pathlib import Path

AQUI = Path(__file__).resolve().parent
AJUDA = ("usr/share/novasce/ajuda/textos.json", "usr/share/novasce/ajuda/indice.json")
PRAZO = 90  # segundos, do toque ao fim
SEM_NINGUEM = 12  # segundos sem a busca perguntar: ela fechou ou caiu
MAIOR_PERGUNTA = 500  # letras
MAIOR_RESPOSTA = 4000
VAZIAS = set("a ao aos aquela aquele as com como da das de dela dele do dos e ela ele em entre era essa esse esta estao estas este estou eu foi"
             " neste nesta deste desta ha isso isto ja la mais me mesmo meu meus minha minhas muito na nao nas nem no nos num numa o onde os ou para pela pelo por"
             " posso pra preciso qual quais quando que quero queria se sem ser seu sua so sobre tem tenho ter um uma vai vou voce ficou fica"
             " computador faco fazer fiz mexi salvei coloquei guardei".split())
TIPOS = {"foto": "jpg jpeg png heic webp", "imagem": "jpg jpeg png svg webp", "planilha": "xlsx xls ods csv", "documento": "docx doc odt pdf",
         "apresentacao": "pptx ppt odp", "video": "mp4 mov mkv webm", "audio": "mp3 m4a ogg wav", "pdf": "pdf"}
DE_ARQUIVO = re.compile(r"\b(arquiv|past|document|fotos?\b|imagem|imagens|planilh|apresentac|videos?\b|audios?\b|pdfs?\b|salvei|baixei|guardei|mexi|download)")
DE_TAREFA = re.compile(r"\b(taref|cartao|cartoes|prazos?\b|venc|pendente|pendencia|atrasad|quadro\b)")

# O que houve e o que fazer, numa linha.
FALHAS = {
    "desligado": "Perguntar à IA está desligado. Ligue em Ajustes, na parte Conta",
    "comprida": "A pergunta ficou longa demais. Tente em menos palavras",
    "sem-internet": "Sem internet, a IA não responde. O resto da busca continua funcionando",
    "sem-ia": "O Claude não está instalado nesta conta. Abra o Começar para instalar",
    "sem-login": "O Claude está sem a sua conta. Abra o Terminal, escreva claude e entre nela",
    "limite": "A sua assinatura do Claude chegou ao limite. Tente de novo mais tarde",
    "sem-resposta": "O Claude não respondeu agora. Tente de novo daqui a pouco",
    "vazia": "A resposta veio vazia. Pergunte de novo, com outras palavras",
    "demorou": "A resposta demorou demais, e o pedido parou. Pergunte de novo",
    "antigo": "O Claude deste computador está antigo. Abra o Terminal e escreva claude update",
    "travas": "O Claude abriu com mais permissão do que a busca aceita, e o pedido parou",
    "nao-deu": "A pergunta não deu certo. Tente de novo",
}


def liso(s):
    return "".join(c for c in unicodedata.normalize("NFD", str(s)) if not unicodedata.combining(c)).lower()


def palavras(texto):
    return [p for p in re.findall(r"[a-z0-9]+", liso(texto)) if p not in VAZIAS and len(p) > 1]


def raiz(p):
    """O começo da palavra: "instalo" acha "instalar", e "tarefas" acha "tarefa"."""
    return p[:5] if len(p) > 5 else p


def assuntos(pergunta):
    """O que vale a pena juntar. A ajuda vai sempre; nome de arquivo e tarefa, só se a pergunta fala deles."""
    p = liso(pergunta)
    return {"arquivos": bool(DE_ARQUIVO.search(p)), "tarefas": bool(DE_TAREFA.search(p))}


def da_ajuda(pergunta, textos, quantos=5):
    """Os trechos da ajuda que têm as palavras da pergunta. Palavra rara vale mais, e no título vale o triplo."""
    raizes = {raiz(p) for p in palavras(pergunta)}
    itens = [(t, " " + " ".join(re.findall(r"[a-z0-9]+", liso(t["titulo"]))), " " + " ".join(re.findall(r"[a-z0-9]+", liso(t.get("texto") or t.get("trecho", ""))))) for t in textos]
    peso = {}
    for r in raizes:
        em = sum(f" {r}" in titulo + corpo for _, titulo, corpo in itens)
        peso[r] = math.log(1 + len(itens) / em) if em else 0
    notas = [(sum(peso[r] * ((3 if f" {r}" in titulo else 0) + (1 if f" {r}" in corpo else 0)) for r in raizes), n) for n, (_, titulo, corpo) in enumerate(itens)]
    melhor = max((x for x, _ in notas), default=0)
    bons = sorted((x for x in notas if x[0] > 0 and x[0] >= melhor / 3), key=lambda x: (-x[0], x[1]))[:quantos]
    return [{"titulo": textos[n]["titulo"], "texto": (textos[n].get("texto") or textos[n].get("trecho", ""))[:1500]} for _, n in bons]


def dos_arquivos(pergunta, lista, casa, quantos=12):
    """Nome, pasta e dia dos arquivos que combinam com a descrição. O formato da lista está no arquivos.py."""
    ditas = palavras(pergunta)
    dias = {p for p in ditas if p in ("hoje", "ontem")}
    tipos = {e for p in ditas for t, es in TIPOS.items() if p.startswith(raiz(t)) for e in es.split()}
    raizes = {raiz(p) for p in ditas if p not in dias and not DE_ARQUIVO.search(p)}
    achados = []
    for n, linha in enumerate(lista.splitlines()):
        campos = linha.split("\t", 3)
        if len(campos) < 4:
            continue
        nome = sum(f"\x01{r}" in campos[0] for r in raizes)
        resto = any(f"\x02{d}" in campos[0] for d in dias) + (campos[3].rsplit(".", 1)[-1].lower() in tipos)
        if nome or resto:
            achados.append((-nome, -resto, n, campos))
    achados.sort(key=lambda a: a[:3])
    # Achou pelo nome: quem só tem o dia ou o tipo certo não vai junto.
    if achados and achados[0][0]:
        achados = [a for a in achados if a[0]]
    saida = []
    for *_, (_, data, tipo, caminho) in achados[:quantos]:
        pasta = os.path.relpath(os.path.dirname(caminho), casa)
        saida.append({"nome": os.path.basename(caminho), "pasta": "pasta da pessoa" if pasta == "." else pasta, "tipo": "pasta" if tipo == "d" else "arquivo",
                      "mudou": time.strftime("%d/%m/%Y", time.localtime(int(data)))})
    return saida


def texto_para_a_ia(pergunta, material, agora=None):
    """Tudo num JSON, numa linha: nada do que veio de fora consegue sair das aspas.

    O @ vai escrito como \\u0040: no Claude Code, "@/caminho" no texto faz o programa ler aquele arquivo e mandá-lo junto,
    mesmo sem ferramentas. Um nome de arquivo ou um título de tarefa não pode pedir isso."""
    agora = agora or datetime.datetime.now()
    dia = "segunda terça quarta quinta sexta sábado domingo".split()[agora.weekday()]
    tudo = {"agora": f"{dia}, {agora:%d/%m/%Y, %H:%M}", "pergunta": pergunta, **material}
    return json.dumps(tudo, ensure_ascii=False).replace("@", "\\u0040") + "\n"


def so_texto(s):
    """Sem sinal de controle nem de trocar a direção da letra, e sem os enfeites do Markdown."""
    s = "".join(c for c in s if c == "\n" or unicodedata.category(c) not in ("Cc", "Cf", "Co", "Cs"))
    return re.sub(r"\*\*|__|`|^#+ ", "", s, flags=re.M)


def comando(ia):
    """Cada trava está na ajuda do Claude Code (`claude --help`). Opção que ele não conhece o faz parar, e nada sai."""
    return ["/usr/bin/setpriv", "--pdeathsig", "KILL", "--no-new-privs", str(ia), "--print",
            "--tools", "", "--restricted", "--safe-mode", "--strict-mcp-config", "--disallowedTools", "mcp__*",  # nenhuma ferramenta, de ninguém
            "--setting-sources", "", "--disable-slash-commands", "--permission-mode", "dontAsk", "--permission-prompts", "none", "--max-turns", "1",
            "--no-session-persistence", "--model", "sonnet", "--effort", "low",
            "--system-prompt-file", str(AQUI / "perguntar.regras.txt"), "--output-format", "stream-json", "--verbose", "--include-partial-messages"]


PASSAM = ("HOME", "USER", "LOGNAME", "LANG", "LC_ALL", "XDG_RUNTIME_DIR", "XDG_CONFIG_HOME", "CLAUDE_CONFIG_DIR", "HTTPS_PROXY", "https_proxy",
          "HTTP_PROXY", "http_proxy", "NO_PROXY", "no_proxy", "SSL_CERT_FILE", "NODE_EXTRA_CA_CERTS")


def ambiente(de):
    """Só o que ela precisa. Uma chave de API solta no ambiente cobraria de outro lugar que não a assinatura."""
    return {k: de[k] for k in PASSAM if k in de} | {
        "PATH": "/usr/bin:/bin", "CLAUDE_CODE_DISABLE_ATTACHMENTS": "1", "CLAUDE_CODE_DISABLE_CLAUDE_MDS": "1", "CLAUDE_CODE_SKIP_PROMPT_HISTORY": "1",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "DISABLE_AUTOUPDATER": "1", "CLAUDE_CODE_MAX_RETRIES": "2"}


class Parou(Exception):
    """O nome da falha, um dos de FALHAS."""


class Pergunta:
    """Uma pergunta, do toque à resposta. `mudou` é chamado a cada passo; `estado()` diz como está."""

    def __init__(self, texto, mudou=lambda: None, sistema=Path("/"), prazo=PRAZO, env=None):
        self.texto, self.mudou, self.sistema, self.prazo = texto.strip(), mudou, sistema, prazo
        self.env = dict(os.environ if env is None else env)
        self.casa = Path(self.env.get("HOME") or os.path.expanduser("~"))
        self.trava, self.parou, self.processo, self.demorou = threading.Lock(), threading.Event(), None, False
        self.vez, self.fazendo, self.resposta, self.fim, self.junto = 1, "Lendo a ajuda", "", "", ""

    def estado(self):
        with self.trava:
            return {"vez": self.vez, "fazendo": self.fazendo, "resposta": self.resposta, "fim": self.fim, "junto": self.junto}

    def diz(self, **novo):
        with self.trava:
            if self.fim:
                return
            for k, v in novo.items():
                setattr(self, k, v)
            self.vez += 1
        self.mudou()

    def para(self, fim="parada", fazendo="Parado"):
        """O estado muda antes de o processo cair: o que ele ainda disser já não conta."""
        self.parou.set()
        self.diz(fim=fim, fazendo=fazendo)
        self.mata()

    def mata(self):
        with self.trava:
            p = self.processo
        if p and p.poll() is None:
            for sinal, espera in ((signal.SIGTERM, 1), (signal.SIGKILL, 1)):
                try:
                    os.killpg(p.pid, sinal)
                    p.wait(espera)
                    break
                except subprocess.TimeoutExpired:
                    continue
                except (ProcessLookupError, PermissionError):
                    break

    def abre(self, argv, **mais):
        """Todo programa nasce num grupo só dele, que cai inteiro ao parar."""
        with self.trava:
            if self.parou.is_set():
                raise Parou("parada")
            self.processo = subprocess.Popen(argv, stdout=subprocess.PIPE, start_new_session=True, **mais)
            return self.processo

    def saida_de(self, *argv):
        p = self.abre(list(argv), stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=self.env)
        texto = p.communicate()[0].decode("utf-8", "replace")
        if self.parou.is_set():
            raise Parou("parada")
        return p.returncode, texto

    def roda(self):
        relogio = threading.Timer(self.prazo, lambda: self.para("demorou", FALHAS["demorou"]))
        relogio.daemon = True
        relogio.start()
        try:
            ia = self.pode()
            self.conversa(ia, texto_para_a_ia(self.texto, self.junta()))
        except Parou as p:
            self.diz(fim=str(p), fazendo=FALHAS.get(str(p), "Parado"))
        except Exception as e:  # sem o texto do erro: ele poderia trazer a pergunta para o registro do sistema
            print("perguntar:", type(e).__name__, file=sys.stderr)
            self.diz(fim="nao-deu", fazendo=FALHAS["nao-deu"])
        finally:
            relogio.cancel()
            self.mata()

    def pode(self):
        """O que se sabe antes de ler qualquer coisa. Devolve o programa da IA."""
        if not tarefas().pode_perguntar(self.casa, self.sistema, self.env):
            raise Parou("desligado")
        if not self.texto or len(self.texto) > MAIOR_PERGUNTA:
            raise Parou("comprida" if self.texto else "vazia")
        ia = self.casa / ".local/bin/claude"
        # O /usr/bin/claude da imagem instala o programa: nem por atalho ele roda daqui.
        if not os.access(ia, os.X_OK) or str(ia.resolve()).startswith(("/usr/bin/", "/bin/")):
            raise Parou("sem-ia")
        guardado = Path(self.env.get("CLAUDE_CONFIG_DIR") or self.casa / ".claude") / ".credentials.json"
        if not guardado.exists():
            raise Parou("sem-login")
        internet = self.sistema / "usr/libexec/novasce/novasce-internet"
        # Só sem rede nenhuma se deixa de tentar (docs/sem-internet.md).
        if internet.exists() and self.saida_de(str(internet), "agora")[0] == 1:
            raise Parou("sem-internet")
        return ia

    def junta(self):
        """Nesta ordem: a ajuda, os nomes de arquivo, as tarefas. O que foi junto aparece na tela, com a resposta."""
        material, contas = {}, []
        textos = next((json.loads(f.read_text(encoding="utf-8")) for f in (self.sistema / a for a in AJUDA) if f.exists()), [])
        material["ajuda"] = da_ajuda(self.texto, textos)
        if material["ajuda"]:
            contas.append(quantos(len(material["ajuda"]), "trecho da ajuda", "trechos da ajuda"))
        quer = assuntos(self.texto)
        if quer["arquivos"]:
            self.diz(fazendo="Olhando os nomes dos seus arquivos")
            material["arquivos"] = dos_arquivos(self.texto, self.saida_de("/usr/bin/python3", "-I", str(AQUI / "arquivos.py"))[1], self.casa)
            contas.append(quantos(len(material["arquivos"]), "nome de arquivo", "nomes de arquivo"))
        if quer["tarefas"]:
            self.diz(fazendo="Olhando as suas tarefas")
            # Quem tem a chave do Tenancy é o outro programa. Daqui para a IA só passam o título, a situação e o dia.
            try:
                r = json.loads(self.saida_de("/usr/bin/python3", "-I", str(AQUI / "tarefas.py"), "--minhas")[1])
            except ValueError:
                r = {"estado": "sem-rede"}
            if r["estado"] == "ok":
                material["tarefas"] = [{k: str(t.get(k, "")) for k in ("titulo", "situacao", "dia")} for t in r["itens"]]
                if r.get("faltam"):
                    material["aviso"] = "A lista de tarefas pode estar incompleta."
                contas.append(quantos(len(r["itens"]), "tarefa sua", "tarefas suas"))
            else:
                material["aviso"] = "As tarefas não puderam ser lidas agora. Diga isso à pessoa."
                contas.append("nenhuma tarefa, porque o Tenancy não abriu para a busca")
        self.diz(fazendo="Pensando na resposta", junto="Foi junto com a pergunta: " + (enumera(contas) if contas else "nada"))
        return material

    def conversa(self, ia, texto):
        with os.fdopen(os.memfd_create("erro"), "w+b") as erro:  # na memória: o que a IA reclamar não vira arquivo
            p = self.abre(comando(ia), stdin=subprocess.PIPE, stderr=erro, env=ambiente(self.env), cwd=AQUI)
            try:
                p.stdin.write(texto.encode())
                p.stdin.close()
            except BrokenPipeError:
                pass
            self.ouve(p, erro)

    def ouve(self, p, erro):
        with p.stdout:
            aberta, motivo, final = False, "", None
            for linha in p.stdout:
                try:
                    m = json.loads(linha)
                    tipo, sub, evento = m.get("type"), m.get("subtype"), m.get("event") or {}
                except (ValueError, AttributeError):
                    continue
                if self.parou.is_set():
                    raise Parou("parada")
                if tipo == "system" and sub == "init":
                    # A última palavra é do que ela diz que tem. Uma ferramenta que seja, e o pedido para aqui.
                    if m.get("tools") != [] or m.get("mcp_servers") != []:
                        raise Parou("travas")
                    aberta = True
                elif tipo == "system" and sub == "api_retry":
                    motivo = m.get("error") or ""
                    if motivo not in ("overloaded", "server_error", "unknown"):
                        raise Parou(falha_de(motivo))
                elif tipo == "stream_event":
                    bloco = (evento.get("content_block") or {}).get("type", "text")
                    if not aberta or bloco not in ("text", "thinking", "redacted_thinking"):
                        raise Parou("travas")
                    pedaco = evento.get("delta") or {}
                    if evento.get("type") == "content_block_delta" and pedaco.get("type") == "text_delta" and isinstance(pedaco.get("text"), str):
                        self.chega(pedaco["text"])
                elif tipo == "assistant":
                    motivo = m.get("error") or motivo
                elif tipo == "result":
                    final = m
                    break
            self.mata()
            if final is None:
                p.wait()
                erro.seek(0)
                raise Parou("antigo" if b"unknown option" in erro.read(4000) else "nao-deu")
            if final.get("is_error"):
                raise Parou(falha_de(motivo, final.get("api_error_status"), final.get("result")))
            if not self.resposta.strip() and isinstance(final.get("result"), str):
                self.chega(final["result"])
            if not self.resposta.strip():
                raise Parou("vazia")
            self.diz(fim="pronta", fazendo="Resposta da IA. Ela pode errar", resposta=self.resposta.strip())

    def chega(self, pedaco):
        inteira = self.resposta + pedaco
        self.diz(fazendo="Escrevendo a resposta", resposta=so_texto(inteira)[:MAIOR_RESPOSTA])


def falha_de(motivo, codigo=None, texto=None):
    """Do nome que o Claude Code dá ao erro para o nosso. O texto dele é em inglês e não vai para a tela."""
    texto = texto if isinstance(texto, str) else ""
    if motivo in ("rate_limit", "billing_error") or codigo in (402, 429) or re.search(r"\blimit\b", texto):
        return "limite"
    if motivo in ("authentication_failed", "oauth_org_not_allowed", "account_on_hold") or codigo in (401, 403) or re.search(r"/login|not logged in", texto, re.I):
        return "sem-login"
    return "sem-resposta"


def quantos(n, um, varios):
    return f"{n} {um if n == 1 else varios}" if n else f"nenhum{'a' if um.startswith('tarefa') else ''} {um}"


def enumera(l):
    return l[0] if len(l) == 1 else ", ".join(l[:-1]) + " e " + l[-1]


def tarefas():
    spec = importlib.util.spec_from_file_location("tarefas", AQUI / "tarefas.py")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


NOME, CAMINHO = "com.novasce.Pergunta", "/com/novasce/Pergunta"
INTERFACE = f"""<node><interface name="{NOME}">
<method name="Perguntar"><arg name="texto" type="s" direction="in"/></method>
<method name="Seguir"><arg name="vez" type="u" direction="in"/><arg name="estado" type="s" direction="out"/></method>
<method name="Parar"/></interface></node>"""


def servir():
    """O programa no barramento. Sai quando a resposta foi entregue, quando mandam parar ou quando ninguém mais segue."""
    from gi.repository import Gio, GLib
    laco, bus = GLib.MainLoop(), Gio.bus_get_sync(Gio.BusType.SESSION)
    agora = {"pergunta": None, "dono": None, "espera": None, "vigia": 0, "visto": time.monotonic()}

    def entrega(de_qualquer_jeito=False):
        p, e = agora["pergunta"], agora["espera"]
        if p and e:
            estado = p.estado()
            if estado["vez"] > e[1] or de_qualquer_jeito:
                agora["espera"] = None
                e[0].return_value(GLib.Variant("(s)", (json.dumps(estado, ensure_ascii=False),)))
                if estado["fim"]:
                    GLib.timeout_add(50, sai)
        return False

    def para():
        if agora["pergunta"]:
            agora["pergunta"].para()
            agora["pergunta"] = None
        if agora["espera"]:
            agora["espera"][0].return_dbus_error(NOME + ".Parada", "")
            agora["espera"] = None

    def sai(*_):
        para()
        laco.quit()
        return False

    def chamada(_con, quem, _caminho, _interface, metodo, args, resposta):
        agora["visto"] = time.monotonic()
        if metodo == "Perguntar":
            para()
            if agora["vigia"]:
                Gio.bus_unwatch_name(agora["vigia"])
            agora["dono"] = quem
            agora["vigia"] = Gio.bus_watch_name_on_connection(bus, quem, 0, None, sai)  # a mesa caiu: a pergunta cai junto
            p = agora["pergunta"] = Pergunta(args[0], lambda: GLib.idle_add(entrega))
            threading.Thread(target=p.roda, daemon=True).start()
            resposta.return_value(None)
        elif quem != agora["dono"]:
            resposta.return_dbus_error(NOME + ".DeOutro", "")
        elif metodo == "Parar":
            resposta.return_value(None)
            GLib.idle_add(sai)
        elif agora["pergunta"] is None or agora["espera"]:
            resposta.return_dbus_error(NOME + ".Parada", "")
        else:
            agora["espera"] = (resposta, args[0])
            entrega()

    def confere():
        if agora["espera"] and time.monotonic() - agora["visto"] > SEM_NINGUEM / 2:
            entrega(True)  # nada mudou, mas a busca precisa saber que ainda estou aqui, e eu que ela está
        elif not agora["espera"] and time.monotonic() - agora["visto"] > SEM_NINGUEM:
            sai()
        return True

    bus.register_object(CAMINHO, Gio.DBusNodeInfo.new_for_xml(INTERFACE).interfaces[0], chamada, None, None)
    if bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName", GLib.Variant("(su)", (NOME, 4)), None, 0, -1, None).unpack()[0] != 1:
        return 1
    GLib.timeout_add(1000, confere)
    GLib.unix_signal_add(GLib.PRIORITY_HIGH, signal.SIGTERM, sai)
    laco.run()
    return 0


if __name__ == "__main__":
    ctypes.CDLL(None).prctl(4, 0, 0, 0, 0)  # PR_SET_DUMPABLE: se cair, a memória não vira arquivo de falha
    sys.exit(servir())
