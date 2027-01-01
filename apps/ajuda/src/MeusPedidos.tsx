import { Botao, InternetAgora, semRede, Titulo, useNaVolta } from "@novasce/ui";
import { useCallback, useContext, useEffect, useRef, useState } from "react";
import * as ponte from "./ponte";
import type { EstadoPedido, MeuPedido, MeusPedidos as Lista } from "./tipos";
import type { Respostas } from "./useRespostas";

const NOME: Record<EstadoPedido, string> = {
  chegou: "Chegou",
  "espera-rede": "Espera a rede",
  respondido: "Respondido",
  resolvido: "Resolvido",
  reaberto: "Reaberto",
  conferir: "Confira se chegou",
  recusado: "Não entrou",
};

const LINHA: Partial<Record<EstadoPedido, string>> = {
  chegou: "A resposta volta aqui e nos avisos.",
  "espera-rede": "Está guardado nesta máquina e sai sozinho quando a internet voltar.",
  reaberto: "A Novasce já sabe que não resolveu, e o que foi tentado. A resposta nova aparece aqui.",
};

const UM_MINUTO = 60_000;
const ESPERA = "Sem internet. A sua resposta sai quando ela voltar, com esta janela aberta.";
const NAO_SAIU = "Ainda não saiu. O pedido continua guardado e sai sozinho.";

type Fazer = (o: string, acao: () => Promise<string | void>) => void;

function Acoes({ p, ocupado, fazer, respostas }: { p: MeuPedido; ocupado: boolean; fazer: Fazer; respostas: Respostas }) {
  const parado = ocupado ? "Um instante." : undefined;
  const mandar = (acao: Promise<{ tipo: string; mensagem: string | null }>) =>
    acao.then((r) => (r.tipo === "guardado" ? NAO_SAIU : r.tipo === "recusado" ? `O pedido não entrou. ${r.mensagem ?? ""}`.trim() : undefined));
  if (p.perguntar)
    return (
      <>
        <span className="pergunta">Isso resolveu?</span>
        <Botao tamanho="pequeno" variante="primario" desligado={parado} onClick={() => fazer("Mandando a sua resposta", async () => void (await respostas.responder(p, true)))}>Resolveu</Botao>
        <Botao tamanho="pequeno" desligado={parado} onClick={() => fazer("Mandando a sua resposta", async () => void (await respostas.responder(p, false)))}>Ainda não</Botao>
      </>
    );
  if (p.estado === "espera-rede") return <Botao tamanho="pequeno" desligado={parado} onClick={() => fazer("Tentando mandar", () => mandar(ponte.tentarAgora(p.id)))}>Tentar agora</Botao>;
  if (p.estado === "conferir")
    return (
      <>
        {p.talvez.map((t) => (
          <Botao key={t.ticketId} tamanho="pequeno" desligado={parado} onClick={() => fazer("Anotando", () => ponte.pedidoEEste(p.id, t.ticketId))}>{`É este: ${[t.numero, t.titulo].filter(Boolean).join(" ")}`}</Botao>
        ))}
        <Botao tamanho="pequeno" desligado={parado} onClick={() => fazer("Mandando de novo", () => mandar(ponte.mandarDeNovo(p.id)))}>Não chegou, mandar de novo</Botao>
        {p.talvez.length === 0 ? <Botao tamanho="pequeno" desligado={parado} onClick={() => fazer("Tirando da lista", () => ponte.apagarPedido(p.id))}>Já chegou, tirar daqui</Botao> : null}
      </>
    );
  if (p.estado === "recusado")
    return (
      <>
        <Botao tamanho="pequeno" desligado={parado} onClick={() => fazer("Mandando de novo", () => mandar(ponte.mandarDeNovo(p.id)))}>Mandar de novo</Botao>
        <Botao tamanho="pequeno" desligado={parado} onClick={() => fazer("Apagando", () => ponte.apagarPedido(p.id))}>Apagar</Botao>
      </>
    );
  return null;
}

function Pedido({ p, recarregar, respostas }: { p: MeuPedido; recarregar: () => Promise<void>; respostas: Respostas }) {
  const [fazendo, setFazendo] = useState("");
  const [erro, setErro] = useState("");
  const sem = useContext(InternetAgora)?.tem === false;
  const fazer: Fazer = (o, acao) => {
    setFazendo(o);
    setErro("");
    void acao()
      .then((m) => m ?? "", (e) => String(e))
      .then(async (m) => {
        await recarregar();
        setErro(m);
        setFazendo("");
      });
  };
  const pendente = p.perguntar ? respostas.pendente(p.id) : undefined;
  const falha = pendente ? (pendente.espera && sem ? ESPERA : pendente.erro) : erro;
  const linha =
    p.estado === "conferir" ? "A internet caiu na hora de mandar, e este pedido pode já ter chegado."
    : p.estado === "recusado" ? `O Tenancy não aceitou este pedido. ${p.motivo ?? ""}`.trim()
    : p.perguntaAberta ? "Responda no Tenancy, ou em Pedir ajuda dizendo o número do pedido."
    : LINHA[p.estado];
  const temAcao = p.perguntar || ["espera-rede", "conferir", "recusado"].includes(p.estado);
  return (
    <li className="cartao pedido" data-estado={p.estado}>
      <div className="pedido-alto">
        <b>{p.texto}</b>
        <span className="pedido-estado">{NOME[p.estado]}</span>
      </div>
      {p.numero ? <span className="etq">Pedido {p.numero}</span> : null}
      {p.respostas.map((r, n) => (
        <p key={n} className="nota">{r.jaTentada ? <span className="etq">Já foi tentado: </span> : null}{r.texto}</p>
      ))}
      {linha ? <p className="resumo">{linha}</p> : null}
      {temAcao ? (
        <>
          <div className="pedido-acoes"><Acoes p={p} ocupado={Boolean(fazendo)} fazer={fazer} respostas={respostas} /></div>
          <span className={`status ${falha ? "alerta" : ""}`} aria-live="polite">{fazendo || falha}</span>
        </>
      ) : null}
    </li>
  );
}

export function MeusPedidos({ pedirAjuda, respostas }: { pedirAjuda: () => void; respostas: Respostas }) {
  const [lista, setLista] = useState<Lista | null>(null);
  const [buscou, setBuscou] = useState(false);
  const vez = useRef(0);
  const sem = useContext(InternetAgora)?.tem === false;
  const parada = semRede(useContext(InternetAgora));
  const falta = useRef(parada);
  falta.current = parada;

  const recarregar = useCallback(async () => {
    const esta = (vez.current += 1);
    const l = await ponte.meusPedidos(true).catch(() => null);
    // A resposta de uma busca velha não passa por cima do que a pessoa acabou de fazer.
    if (vez.current !== esta) return;
    setLista((antes) => l ?? (antes ? { ...antes, emDia: false } : { pedidos: [], emDia: false }));
    setBuscou(true);
  }, []);

  useEffect(() => {
    // Primeiro o que está na máquina, na hora; a busca no Tenancy chega depois e vale mais.
    void ponte.meusPedidos(false).then((l) => setLista((antes) => antes ?? l), () => undefined);
    void recarregar();
    const relogio = setInterval(() => { if (!document.hidden && !falta.current) void recarregar(); }, UM_MINUTO);
    return () => {
      clearInterval(relogio);
      vez.current += 1;
    };
  }, [recarregar]);
  useNaVolta(true, () => void recarregar());
  const { saidas } = respostas;
  const vistas = useRef(saidas);
  useEffect(() => {
    if (vistas.current === saidas) return;
    vistas.current = saidas;
    void recarregar();
  }, [saidas, recarregar]);

  return (
    <section className="meus">
      <Titulo palavra="pedidos">Meus pedidos</Titulo>
      <span className={`status ${buscou && !lista?.emDia ? "alerta" : ""}`} aria-live="polite">
        {!buscou ? "Procurando respostas" : !lista?.emDia ? sem ? "Sem internet. Esta é a última lista que chegou, e ela se atualiza sozinha na volta." : "Não deu para buscar agora. Esta é a última lista que chegou." : ""}
      </span>
      {lista && lista.pedidos.length > 0 ? (
        <ul className="lista-pedidos">{lista.pedidos.map((p) => <Pedido key={p.id} p={p} recarregar={recarregar} respostas={respostas} />)}</ul>
      ) : buscou ? (
        <>
          <p className="resumo">Nenhum pedido por aqui. Quando você pedir ajuda, ele aparece nesta lista com a resposta.</p>
          <div><Botao variante="primario" onClick={pedirAjuda}>Pedir ajuda</Botao></div>
        </>
      ) : null}
    </section>
  );
}
