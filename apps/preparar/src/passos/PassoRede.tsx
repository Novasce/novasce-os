import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { Botao, Campo, semRede, Titulo } from "@novasce/ui";
import { api, frase, type EstadoRede, type Rede } from "../api";

const SO_NA_CONTA = "A rede ficou só na sua conta: a máquina conecta depois que você entrar. Se quiser, siga assim mesmo.";

/** Na ordem em que a pessoa já viu: rede nova entra no fim, para nada trocar de lugar debaixo do ponteiro. */
export function naOrdemDeAntes(antes: Rede[], agora: Rede[]): Rede[] {
  const lugar = (r: Rede) => {
    const i = antes.findIndex((x) => x.id === r.id);
    return i < 0 ? antes.length : i;
  };
  return [...agora].sort((a, b) => lugar(a) - lugar(b));
}

export function situacaoDaRede(r: EstadoRede | null): { texto: string; tom: "ok" | "alerta" | "erro" | "neutro" } {
  if (!r) return { texto: "Conferindo a internet.", tom: "neutro" };
  const emUso = r.redes.find((x) => x.conectada)?.nome;
  if (r.internet.tem)
    return { texto: `Esta máquina já está na internet, ${r.cabo ? "pelo cabo" : emUso ? `pela rede ${emUso}` : "por outra ligação"}.`, tom: "ok" };
  if (semRede(r.internet)) return { texto: semLista(r) ?? "Escolha a rede e digite a senha.", tom: "neutro" };
  if (r.internet.porque === "pagina") return { texto: "Esta rede pede que você entre numa página. Abra o navegador, entre e volte aqui.", tom: "alerta" };
  return { texto: "A rede está ligada, mas a internet não respondeu. Escolha outra, ou continue assim mesmo.", tom: "alerta" };
}

function semLista(r: EstadoRede): string | null {
  switch (r.wifi) {
    case "sem-placa":
      return "Esta máquina não tem Wi-Fi. Ligue o cabo de rede.";
    case "travado":
      return "O Wi-Fi está desligado por uma tecla ou chave do computador. Ligue por ela, ou use o cabo.";
    case "desligado":
      return "O Wi-Fi está desligado.";
    case "ligado":
      return r.redes.length === 0 ? "Procurando as redes por perto." : null;
  }
}

function notaDaRede(r: Rede): string {
  if (r.conectada) return "Em uso";
  if (r.guardada) return "Senha já guardada";
  return { aberta: "Aberta, sem senha", senha: "Pede senha", outra: "Pede um cadastro: use outra ou o cabo" }[r.seguranca];
}

export function PassoRede({ aoConectar, aoVoltar }: { aoConectar: (rede: string) => void; aoVoltar?: () => void }) {
  const [rede, setRede] = useState<EstadoRede | null>(null);
  const [idEscolhida, setIdEscolhida] = useState<string | null>(null);
  const [senha, setSenha] = useState("");
  const [ocupado, setOcupado] = useState(false);
  const [erro, setErro] = useState("");
  const [semServico, setSemServico] = useState("");
  /** A senha guardada não serviu: a pessoa digita outra. */
  const [pedeSenha, setPedeSenha] = useState(false);
  const [soNaConta, setSoNaConta] = useState(false);
  const vistas = useRef<Rede[]>([]);
  const seguiu = useRef(false);

  const seguir = useCallback(
    (nome: string) => {
      if (seguiu.current) return;
      seguiu.current = true;
      aoConectar(nome);
    },
    [aoConectar],
  );

  const ler = useCallback(async (): Promise<EstadoRede | null> => {
    try {
      const r = await api.redeLer();
      r.redes = naOrdemDeAntes(vistas.current, r.redes);
      vistas.current = r.redes;
      setRede(r);
      setSemServico("");
      return r;
    } catch (e) {
      setSemServico(frase(e));
      return null;
    }
  }, []);

  // No meio de uma conexão a tela não lê nem procura: não há o que mostrar.
  useEffect(() => {
    if (ocupado) return;
    const procurar = () => void api.redeProcurar().catch(() => undefined);
    void ler();
    procurar();
    const leitura = setInterval(() => void ler(), 3_000);
    const procura = setInterval(procurar, 15_000);
    return () => {
      clearInterval(leitura);
      clearInterval(procura);
    };
  }, [ler, ocupado]);

  // Cabo ligado e com internet: não há o que perguntar.
  const peloCabo = rede?.cabo === true && rede.internet.tem;
  useEffect(() => {
    if (peloCabo) seguir("cabo");
  }, [peloCabo, seguir]);

  const redes = rede?.redes ?? [];
  const escolhida = redes.find((r) => r.id === idEscolhida && !r.conectada) ?? null;
  const precisaDeSenha = escolhida?.seguranca === "senha" && (!escolhida.guardada || pedeSenha);
  const emUso = redes.find((r) => r.conectada);

  async function conectar(alvo: Rede) {
    setOcupado(true);
    setErro("");
    try {
      const troca = await api.redeTrocar(alvo.id, precisaDeSenha ? senha : null);
      setSenha("");
      setPedeSenha(false);
      setIdEscolhida(null);
      setSoNaConta(!troca.daMaquina);
      // O sistema leva um instante para conferir a internet da rede nova.
      for (let vez = 0; troca.daMaquina && vez < 8; vez += 1) {
        if ((await ler())?.internet.tem) return seguir(troca.nome);
        await new Promise((r) => setTimeout(r, 1_000));
      }
    } catch (e) {
      setErro(frase(e));
      setPedeSenha(Boolean(e && typeof e === "object" && "tipo" in e && e.tipo === "senha"));
    } finally {
      setOcupado(false);
    }
  }

  async function continuar() {
    // Rede que é só desta conta: a máquina ficaria sem ela até alguém entrar.
    if (rede?.soDaConta && !soNaConta) {
      setOcupado(true);
      try {
        await api.redeDeixarNaMaquina();
      } catch {
        setSoNaConta(true);
        return;
      } finally {
        setOcupado(false);
      }
    }
    seguir(emUso?.nome ?? "internet");
  }

  async function ligarWifi() {
    setErro("");
    await api.redeLigarWifi().catch((e) => setErro(frase(e)));
    await ler();
  }

  function linhaDeEstado(): ReturnType<typeof situacaoDaRede> {
    if (ocupado) return { texto: escolhida ? `Conectando em ${escolhida.nome}.` : "Conferindo a internet.", tom: "neutro" };
    if (semServico) return { texto: semServico, tom: "erro" };
    if (soNaConta) return { texto: SO_NA_CONTA, tom: "alerta" };
    return situacaoDaRede(rede);
  }

  function mandar(e: FormEvent) {
    e.preventDefault();
    if (ocupado) return;
    if (escolhida) void conectar(escolhida);
    else void continuar();
  }

  const situacao = linhaDeEstado();
  const nadaPorPerto = rede && semLista(rede);
  // Rede ligada e sem resposta não prende ninguém aqui: a rede pode barrar só a conferência do sistema.
  const podeIr = escolhida ? !precisaDeSenha || senha !== "" : rede !== null && !semRede(rede.internet);
  return (
    <form className="passo" onSubmit={mandar}>
      <Titulo tamanho="grande">Qual é a rede?</Titulo>
      <p className="texto">A senha fica só nesta máquina.</p>
      <p className={`linha-estado linha-estado--${situacao.tom}`} aria-live="polite">
        <span className="ponto" aria-hidden="true" />
        {situacao.texto}
      </p>
      <div className="redes" role="radiogroup" aria-label="Redes por perto">
        {nadaPorPerto ? (
          <div className="redes__vazia">
            <p className="texto texto--apagado">{nadaPorPerto}</p>
            {rede.wifi === "desligado" && <Botao onClick={() => void ligarWifi()}>Ligar o Wi-Fi</Botao>}
          </div>
        ) : (
          redes.map((r) => (
            <button
              key={r.id}
              type="button"
              role="radio"
              aria-checked={idEscolhida ? idEscolhida === r.id : r.conectada}
              aria-label={r.nome}
              className="cartao-escolha"
              disabled={ocupado || (r.seguranca === "outra" && !r.guardada)}
              onClick={() => {
                setIdEscolhida(r.id);
                setSenha("");
                setErro("");
                setPedeSenha(false);
                setSoNaConta(false);
              }}
            >
              <b>{r.nome}</b>
              <span>
                {notaDaRede(r)}, sinal {Math.max(1, Math.ceil(r.sinal / 25))} de 4
              </span>
            </button>
          ))
        )}
      </div>
      <Campo
        rotulo="Senha da rede"
        type="password"
        value={senha}
        disabled={!precisaDeSenha || ocupado}
        onChange={(e) => setSenha(e.target.value)}
        mensagem={erro}
        erro={erro !== ""}
        autoComplete="off"
      />
      <div className="acoes">
        <Botao type="submit" variante="primario" disabled={ocupado || !podeIr}>
          {escolhida ? "Conectar" : "Continuar"}
        </Botao>
        <Botao disabled={ocupado} onClick={aoVoltar}>Voltar ao começo</Botao>
      </div>
    </form>
  );
}
