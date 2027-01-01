import { useCallback, useEffect, useRef } from "react";
import { Botao, semRede, Titulo } from "@novasce/ui";
import { api, frase } from "../api";
import { formatarCodigo, type Acao, type Registro } from "../estado";

export type Leitura = {
  codigo: string | null;
  linha: string;
  tom: "ok" | "alerta" | "erro" | "neutro";
  acoes: Array<"outro-codigo" | "tentar" | "rede" | "depois">;
};

export function lerRegistro(registro: Registro): Leitura {
  switch (registro.tipo) {
    case "parado":
      return { codigo: null, linha: registro.trocou ? "O código venceu. Pedindo outro." : "Pedindo um código ao Tenancy.", tom: "neutro", acoes: [] };
    case "esperando":
      return {
        codigo: formatarCodigo(registro.codigo),
        linha: registro.trocou
          ? "O código de antes venceu, e este é o novo. Esperando a aprovação. Continua sozinho."
          : "Esperando a aprovação. Continua sozinho.",
        tom: "alerta",
        acoes: [],
      };
    case "aprovado":
      return { codigo: null, linha: "Aprovada.", tom: "ok", acoes: [] };
    case "negado":
      return { codigo: null, linha: "Quem administra recusou este código. Peça outro para tentar de novo.", tom: "erro", acoes: ["outro-codigo"] };
    case "expirado":
      return { codigo: null, linha: "Ninguém aprovou, e o código venceu. Peça outro quando alguém puder aprovar.", tom: "erro", acoes: ["outro-codigo"] };
    case "sem-modulo":
      return {
        codigo: null,
        linha: "O Tenancy ainda não recebe máquinas. Registre depois, quando o módulo estiver no ar. O resto segue agora.",
        tom: "alerta",
        acoes: ["depois", "tentar"],
      };
    case "sem-internet":
      return { codigo: null, linha: "Esta máquina está sem internet.", tom: "erro", acoes: ["tentar", "rede"] };
    case "erro":
      return { codigo: null, linha: `Não deu para falar com o Tenancy. ${registro.mensagem}`, tom: "erro", acoes: ["tentar", "rede", "depois"] };
    case "depois":
      return { codigo: null, linha: "O registro ficou para depois.", tom: "neutro", acoes: [] };
  }
}

/**
 * Logo depois de ligar, o Wi-Fi ainda está entrando: espera uns 20 segundos antes de dizer que não há. Com
 * rede ligada e sem resposta, espera uns 4, que o sistema pode estar conferindo, e o pedido tenta assim mesmo.
 */
async function esperarInternet(continua: () => boolean): Promise<boolean> {
  let ligada = 0;
  for (let vez = 0; vez < 10 && continua(); vez += 1) {
    if (vez > 0) await new Promise((r) => setTimeout(r, 2_000));
    const rede = await api.redeLer().catch(() => null);
    // Se o serviço de rede não responde, quem diz se deu é o próprio pedido.
    if (rede === null || rede.internet.tem) return true;
    ligada = semRede(rede.internet) ? 0 : ligada + 1;
    if (ligada === 3) return true;
  }
  return ligada > 0;
}

const MOSTRA_APROVADA_MS = 1_200;
const CONFERE_A_CADA_MS = 5_000;

type Props = { registro: Registro; refazendo: boolean; despachar: (acao: Acao) => void };

export function PassoRegistro({ registro, refazendo, despachar }: Props) {
  const iniciou = useRef(false);
  const aqui = useRef(true);

  const iniciar = useCallback(async () => {
    despachar({ tipo: "registro-iniciado" });
    // Quem voltou ao começo e ficou no mesmo papel já tem registro. Outro papel tira o de antes (o ajudante).
    if (!refazendo && (await api.jaRegistrada().catch(() => false))) {
      if (aqui.current) despachar({ tipo: "evento-do-registro", evento: { evento: "aprovado", maquina: "" } });
      return;
    }
    const internet = await esperarInternet(() => aqui.current);
    if (!aqui.current) return;
    if (!internet) return despachar({ tipo: "sem-internet" });
    try {
      await api.registrar();
    } catch (e) {
      despachar({ tipo: "evento-do-registro", evento: { evento: "erro", mensagem: frase(e) } });
    }
  }, [despachar, refazendo]);

  useEffect(() => {
    let ativo = true;
    let desligar: (() => void) | undefined;
    aqui.current = true;
    void api
      .aoRegistrar((evento) => despachar({ tipo: "evento-do-registro", evento }))
      .then((fn) => {
        if (!ativo) {
          fn();
          return;
        }
        desligar = fn;
        if (!iniciou.current) {
          iniciou.current = true;
          void iniciar();
        }
      });
    return () => {
      ativo = false;
      aqui.current = false;
      desligar?.();
    };
  }, [despachar, iniciar]);

  // "Aprovada." fica um instante na tela, e a próxima pergunta vem sozinha.
  const aprovada = registro.tipo === "aprovado";
  useEffect(() => {
    if (!aprovada) return;
    const relogio = setTimeout(() => despachar({ tipo: "seguir-aprovada" }), MOSTRA_APROVADA_MS);
    return () => clearTimeout(relogio);
  }, [aprovada, despachar]);

  // Fechou com um código na tela e abriu de novo: quem administra pode aprovar o de antes, que segue
  // esperando por trás. Na máquina que já tinha registro isso não diz nada.
  const confere = registro.tipo === "esperando" && !refazendo;
  useEffect(() => {
    if (!confere) return;
    const relogio = setInterval(() => {
      api
        .jaRegistrada()
        .then((sim) => sim && despachar({ tipo: "evento-do-registro", evento: { evento: "aprovado", maquina: "" } }))
        .catch(() => undefined);
    }, CONFERE_A_CADA_MS);
    return () => clearInterval(relogio);
  }, [confere, despachar]);

  const leitura = lerRegistro(registro);
  const tem = (acao: Leitura["acoes"][number]) => leitura.acoes.includes(acao);
  return (
    <section className="passo">
      <Titulo tamanho="grande">Este é o código.</Titulo>
      <p className="texto">
        Quem administra abre <b>Máquinas</b> no Tenancy e aprova. Vale por 10 minutos.
      </p>
      <p className="codigo" aria-live="polite">{leitura.codigo ?? " "}</p>
      <p className={`linha-estado linha-estado--${leitura.tom}`} aria-live="polite">
        <span className="ponto" aria-hidden="true" />
        {leitura.linha}
      </p>
      <div className="acoes acoes--meio">
        {tem("outro-codigo") && <Botao variante="primario" onClick={() => void iniciar()}>Pedir outro código</Botao>}
        {tem("tentar") && <Botao variante="primario" onClick={() => void iniciar()}>Tentar de novo</Botao>}
        {tem("rede") && <Botao onClick={() => despachar({ tipo: "voltar-a-rede" })}>Voltar para a rede</Botao>}
        {tem("depois") && <Botao onClick={() => despachar({ tipo: "registrar-depois" })}>Registrar depois</Botao>}
        <Botao disabled={aprovada} onClick={() => despachar({ tipo: "voltar-ao-papel" })}>Voltar ao começo</Botao>
      </div>
    </section>
  );
}
