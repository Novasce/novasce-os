import { InternetAgora, semRede, useNaVolta } from "@novasce/ui";
import { useContext, useEffect, useRef, useState } from "react";
import * as ponte from "./ponte";
import type { MeuPedido } from "./tipos";

type Resposta = { resolveu: boolean; ate: string | null };
/** `erro`: por que não saiu. Com `espera`, ela sai sozinha. */
type Pendente = { resposta: Resposta; erro: string; espera: boolean };

const UM_MINUTO = 60_000;

/**
 * As respostas a "Isso resolveu?" que ainda não saíram. Moram na janela, e não na lista: ir para outra parte
 * da Ajuda desmonta a lista, e a resposta continua esperando a internet.
 */
export function useRespostas() {
  const [pendentes, setPendentes] = useState<Record<string, Pendente>>({});
  /** Muda quando uma que esperava saiu ou foi recusada: a lista à vista se atualiza. */
  const [saidas, setSaidas] = useState(0);
  const mandando = useRef(new Set<string>());

  /** O erro, ou nada quando saiu. */
  const mandar = async (id: string, resposta: Resposta): Promise<string> => {
    if (mandando.current.has(id)) return "";
    mandando.current.add(id);
    const erro = await ponte.responderPedido(id, resposta.resolveu, resposta.ate).then(() => "", (e) => String(e));
    mandando.current.delete(id);
    setPendentes(({ [id]: _, ...outras }) => (erro ? { ...outras, [id]: { resposta, erro, espera: erro.startsWith("Sem internet") } } : outras));
    return erro;
  };

  const esperando = Object.entries(pendentes).filter(([, p]) => p.espera);
  const mandarAsQueEsperam = async () => {
    const erros = await Promise.all(esperando.map(([id, p]) => mandar(id, p.resposta)));
    if (erros.some((e) => !e.startsWith("Sem internet"))) setSaidas((n) => n + 1);
  };
  useNaVolta(esperando.length > 0, () => void mandarAsQueEsperam());

  // Com rede ligada e sem resposta, o aviso da volta pode nunca vir: a rede barra só a conferência do sistema.
  const internet = useContext(InternetAgora);
  const tentar = esperando.length > 0 && internet?.tem === false && !semRede(internet);
  const ultima = useRef(mandarAsQueEsperam);
  ultima.current = mandarAsQueEsperam;
  useEffect(() => {
    if (!tentar) return;
    const relogio = setInterval(() => void ultima.current(), UM_MINUTO);
    return () => clearInterval(relogio);
  }, [tentar]);

  return {
    saidas,
    pendente: (id: string): Pendente | undefined => pendentes[id],
    responder: (p: MeuPedido, resolveu: boolean) => mandar(p.id, { resolveu, ate: p.ate }),
  };
}

export type Respostas = ReturnType<typeof useRespostas>;
