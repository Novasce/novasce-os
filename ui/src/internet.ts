import { createContext, useContext, useEffect, useRef, useState } from "react";

/** O que o serviço `novasce-internet` responde. As frases saem daqui para todas as janelas. */
export type Internet = {
  tem: boolean;
  porque: "wifi-desligado" | "sem-rede" | "wifi-mudo" | "cabo-mudo" | "rede-muda" | "pagina" | null;
  /** Segundos de 1970. Nulo: ninguém viu a queda, e a tela não diz hora nenhuma. */
  desde: number | null;
  /** `desde` é quando o computador ligou, e não quando a rede caiu. */
  desdeQueLigou: boolean;
};

/**
 * Não há por onde sair: Wi-Fi desligado ou rede nenhuma. Só aqui se para de tentar. Com rede ligada e sem
 * resposta, a tela avisa e o trabalho segue: o sistema confere um endereço só, e a rede pode barrar esse.
 */
export const semRede = (i: Internet | null | undefined): boolean => i?.tem === false && (i.porque === "wifi-desligado" || i.porque === "sem-rede");

const MOTIVO: Record<NonNullable<Internet["porque"]>, string> = {
  "wifi-desligado": "O Wi-Fi está desligado.",
  "sem-rede": "Nenhuma rede está conectada.",
  "wifi-mudo": "O Wi-Fi está ligado, mas a rede não responde.",
  "cabo-mudo": "O cabo está ligado, mas a rede não responde.",
  "rede-muda": "A rede está ligada, mas não responde.",
  pagina: "A rede pede que você entre numa página. Abra o navegador para continuar.",
};

const DIA = 86_400_000;
const dias = (ms: number, agora: number) => Math.round((new Date(agora).setHours(0, 0, 0, 0) - new Date(ms).setHours(0, 0, 0, 0)) / DIA);

/** "as 14:05", "a 01:20": antes das duas, a hora é uma só. */
function hora(ms: number, crase = false): string {
  const d = new Date(ms);
  const a = crase ? "à" : "a";
  return `${a}${d.getHours() < 2 ? "" : "s"} ${d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })}`;
}

/** "Desde as 14:05.", "Desde ontem, às 14:05." ou "Desde que o computador ligou, às 08:02.". */
export function desdeQuando(i: Internet, agora = Date.now()): string {
  if (i.desde === null) return "";
  const ms = i.desde * 1000;
  const n = dias(ms, agora);
  const dia = n <= 0 ? "" : n === 1 ? "ontem" : new Date(ms).toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" });
  if (i.desdeQueLigou) return `Desde que o computador ligou, ${dia ? `${dia}, ` : ""}${hora(ms, true)}.`;
  return dia ? `Desde ${dia}, ${hora(ms, true)}.` : `Desde ${hora(ms)}.`;
}

/** A linha inteira: desde quando e por quê. */
export function linhaSemInternet(i: Internet, agora = Date.now()): string {
  return [desdeQuando(i, agora), i.porque ? MOTIVO[i.porque] : ""].filter(Boolean).join(" ");
}

export type PonteDaInternet = {
  internet: () => Promise<Internet | null>;
  /** Avisa a cada mudança. Devolve quem para de ouvir. */
  aoMudarInternet: (f: (i: Internet | null) => void) => () => void;
};

/** O estado de agora, sempre em dia. Nulo enquanto não se sabe. Quem ouve o sistema é o serviço: a tela não pergunta de novo. */
export function useInternet(ponte: PonteDaInternet): Internet | null {
  const [i, setI] = useState<Internet | null>(null);
  const ref = useRef(ponte);
  useEffect(() => {
    let avisou = false;
    const parar = ref.current.aoMudarInternet((n) => {
      avisou = true;
      setI(n);
    });
    // O aviso que chegou enquanto a pergunta andava vale mais que a resposta dela.
    void ref.current.internet().then((n) => { if (!avisou) setI(n); }, () => undefined);
    return parar;
  }, []);
  return i;
}

/** A janela põe aqui o estado; cada parte dela lê com `useContext`. Nulo: não se sabe. */
export const InternetAgora = createContext<Internet | null>(null);

/**
 * Faz `acao` sozinha quando a internet volta, ou quando aparece uma rede depois de não haver nenhuma, se
 * havia algo esperando. Uma vez por melhora: se falhar de novo com a rede de pé, quem decide é a pessoa.
 * Vale também para a queda que já tinha passado quando a falha apareceu.
 */
export function useNaVolta(esperando: boolean, acao: () => void): void {
  const i = useContext(InternetAgora);
  /** Até onde a rede caiu desde a última vez: 0 sem rede, 1 rede sem resposta, 2 internet. */
  const pior = useRef(2);
  const ultima = useRef(acao);
  ultima.current = acao;
  const nivel = i ? (i.tem ? 2 : semRede(i) ? 0 : 1) : null;
  useEffect(() => {
    if (nivel === null) return;
    if (nivel <= pior.current) pior.current = nivel;
    else if (esperando) {
      pior.current = nivel;
      ultima.current();
    }
  }, [nivel, esperando]);
}
