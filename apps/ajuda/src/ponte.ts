import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Internet } from "@novasce/ui";
import * as falsa from "./ponte-falsa";
import type { Esqueci, Loja, MeusPedidos, Novidade, PreparoPedido, ResultadoPedido, TelaInicial } from "./tipos";

const f = import.meta.env.VITE_PONTE === "falsa";
const i = <T>(c: string, a?: Record<string, unknown>) => invoke<T>(c, a);

/** Tem internet? Nulo quando o serviço da máquina não respondeu. */
export const internet = (): Promise<Internet | null> => (f ? falsa.internet() : i("internet"));
export const aoMudarInternet = (mudou: (i: Internet | null) => void): (() => void) => {
  if (f) return falsa.aoMudarInternet(mudou);
  const p = listen<Internet | null>("internet://mudou", (e) => mudou(e.payload));
  return () => void p.then((parar) => parar());
};
export const telaInicial = (): Promise<TelaInicial> => (f ? falsa.telaInicial() : i("tela_inicial"));
export const prepararPedido = (): Promise<PreparoPedido> => (f ? falsa.prepararPedido() : i("preparar_pedido"));
/** `retrato` é o número do que a pessoa está vendo, ou nada quando ela tirou. */
export const enviarPedido = (texto: string, retrato: number | null): Promise<ResultadoPedido> => (f ? falsa.enviarPedido(texto) : i("enviar_pedido", { texto, retrato }));
export const tentarAgora = (id: string): Promise<ResultadoPedido> => (f ? falsa.guardado() : i("tentar_agora", { id }));
/** Sem `buscar`, só o que está na máquina: a lista aparece na hora. */
export const meusPedidos = (buscar: boolean): Promise<MeusPedidos> => (f ? falsa.meusPedidos() : i("meus_pedidos", { buscar }));
export const responderPedido = (id: string, resolveu: boolean, ate: string | null): Promise<void> => (f ? falsa.responderPedido(id, resolveu) : i("responder_pedido", { id, resolveu, ate }));
export const pedidoEEste = (id: string, ticketId: string): Promise<void> => (f ? falsa.nada() : i("pedido_e_este", { id, ticketId }));
export const mandarDeNovo = (id: string): Promise<ResultadoPedido> => (f ? falsa.guardado() : i("mandar_de_novo", { id }));
export const apagarPedido = (id: string): Promise<void> => (f ? falsa.nada() : i("apagar_pedido", { id }));
export const ditarIniciar = (): Promise<void> => (f ? falsa.nada() : i("ditar_iniciar"));
export const ditarNivel = (): Promise<number> => (f ? falsa.zero() : i("ditar_nivel"));
export const ditarParar = (): Promise<string> => (f ? falsa.ditado() : i("ditar_parar"));
export const loja = (): Promise<Loja> => (f ? falsa.loja() : i("loja"));
/** Volta logo: quem diz como a instalação vai é a `loja`. */
export const lojaInstalar = (id: string): Promise<void> => (f ? falsa.lojaInstalar(id) : i("loja_instalar", { id }));
export const lojaAbrir = (id: string): Promise<void> => (f ? falsa.nada() : i("loja_abrir", { id }));
export const lojaCompleta = (): Promise<void> => (f ? falsa.lojaCompleta() : i("loja_completa"));
export const nomeDaJanela = (nome: string): Promise<void> => (f ? falsa.nada() : i("nome_da_janela", { nome }));
export const esqueci = (): Promise<Esqueci> => (f ? falsa.esqueci() : i("esqueci"));
export const novidades = (): Promise<Novidade[]> => (f ? falsa.novidades() : i("novidades"));
export const abrirComecar = (): Promise<void> => (f ? falsa.nada() : i("abrir_comecar"));
export const abrirUrl = (url: string): Promise<void> => (f ? falsa.nada() : i("abrir_url", { url }));
export const fecharJanela = (): Promise<void> => (f ? falsa.nada() : i("fechar_janela", { rotulo: "central" }));
export const movimento = (): Promise<number> => (f ? falsa.um() : i("movimento"));
