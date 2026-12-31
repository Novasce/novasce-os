import { useNaVolta } from "@novasce/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import * as ponte from "./ponte";
import type { PreparoPedido } from "./tipos";

export type Fase = "escrevendo" | "ouvindo" | "enviando" | "chegou" | "guardado";

const VAZIO: PreparoPedido = { maquina: null, versao: null, conta: null, retrato: null };

/** O rascunho do pedido. Mora na Central: trocar de parte e voltar não apaga o que a pessoa escreveu. */
export function usePedido() {
  const [preparo, setPreparo] = useState<PreparoPedido | null>(null);
  const [texto, setTexto] = useState("");
  const [comRetrato, setComRetrato] = useState(true);
  const [fase, setFase] = useState<Fase>("escrevendo");
  const [aviso, setAviso] = useState("");
  const [numero, setNumero] = useState<string | null>(null);
  const [guardado, setGuardado] = useState<string | null>(null);
  const [tentando, setTentando] = useState(false);
  const vez = useRef(0);

  const preparar = useCallback(() => {
    const esta = (vez.current += 1);
    setPreparo(null);
    void ponte.prepararPedido().catch(() => VAZIO).then((p) => {
      if (vez.current === esta) setPreparo(p);
    });
  }, []);
  useEffect(preparar, [preparar]);

  const outro = useCallback(() => {
    setTexto("");
    setComRetrato(true);
    setAviso("");
    setFase("escrevendo");
  }, []);

  /** A Ajuda foi chamada de novo: retrato novo. O texto pela metade fica; o que a pessoa tirou, também. */
  const reabrir = useCallback(() => {
    if (fase === "enviando") return;
    if (fase === "chegou" || fase === "guardado") outro();
    preparar();
  }, [fase, outro, preparar]);

  const retrato = comRetrato ? (preparo?.retrato ?? null) : null;

  const mandar = async () => {
    setFase("enviando");
    setAviso("");
    try {
      const r = await ponte.enviarPedido(texto, retrato?.id ?? null);
      if (r.tipo === "recusado") {
        setFase("escrevendo");
        return setAviso(`O pedido não entrou. ${r.mensagem ?? ""}`.trim());
      }
      setNumero(r.numero);
      setGuardado(r.id);
      setFase(r.tipo === "enviado" ? "chegou" : "guardado");
      // O retrato já foi com este pedido: o próximo começa sem ele.
      preparar();
    } catch {
      setFase("escrevendo");
      setAviso("Não deu para mandar agora. Veja em Meus pedidos se ele ficou guardado antes de tentar de novo.");
    }
  };

  const tentar = async () => {
    if (!guardado) return;
    setTentando(true);
    setAviso("");
    const r = await ponte.tentarAgora(guardado).catch(() => null);
    setTentando(false);
    if (r?.tipo === "enviado") {
      setNumero(r.numero);
      setFase("chegou");
    } else if (r?.tipo === "recusado") setAviso(`O pedido não entrou. ${r.mensagem ?? ""}`.trim());
    else setAviso("Ainda não saiu. O pedido continua guardado e sai sozinho.");
  };

  // A barra manda o que está guardado logo que a internet volta. Aqui a tela descobre, e a frase some.
  useNaVolta(fase === "guardado" && !tentando, () => void tentar());

  const falar = async () => {
    setAviso("");
    if (fase !== "ouvindo") {
      return ponte.ditarIniciar().then(() => setFase("ouvindo"), (e) => setAviso(String(e)));
    }
    try {
      const t = await ponte.ditarParar();
      setTexto((x) => (x ? `${x} ${t}` : t));
    } catch (e) {
      setAviso(String(e));
    }
    setFase("escrevendo");
  };

  return { preparo, texto, setTexto, retrato, comRetrato, setComRetrato, fase, aviso, numero, tentando, mandar, tentar, falar, outro, reabrir };
}

export type PedidoEmCurso = ReturnType<typeof usePedido>;
