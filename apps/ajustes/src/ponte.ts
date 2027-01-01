import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as falsa from "./ponte-falsa";
import type { EstadoAtualizacao, EstadoConta, EstadoLetra, EstadoRede, EstadoSom, Nivel, Parte, Troca } from "./tipos";

const f = import.meta.env.VITE_PONTE === "falsa";
const i = <T>(c: string, a?: Record<string, unknown>) => invoke<T>(c, a);

export const parteInicial = (): Promise<Parte> => (f ? falsa.parteInicial() : i("parte_inicial"));
/** Outra tela pediu uma parte com a janela já aberta. Devolve quem para de ouvir. */
export const aoPedirParte = (abrir: (p: Parte) => void): (() => void) => {
  if (f) return () => undefined;
  const p = listen<Parte>("ajustes://parte", (e) => abrir(e.payload));
  return () => void p.then((parar) => parar());
};
/** O serviço da casa avisou que a internet caiu ou voltou. */
export const aoMudarInternet = (f2: () => void): (() => void) => {
  if (f) return () => undefined;
  const p = listen("internet://mudou", f2);
  return () => void p.then((parar) => parar());
};
export const movimento = (): Promise<number> => (f ? falsa.um() : i("movimento"));

export const redeLer = (): Promise<EstadoRede> => (f ? falsa.redeLer() : i("rede_ler"));
export const redeProcurar = (): Promise<void> => (f ? falsa.nada() : i("rede_procurar"));
export const redeLigarWifi = (): Promise<void> => (f ? falsa.nada() : i("rede_ligar_wifi"));
export const redeTrocar = (id: string, senha: string | null): Promise<Troca> => (f ? falsa.redeTrocar(id, senha) : i("rede_trocar", { id, senha }));
export const redeDeixarNaMaquina = (): Promise<void> => (f ? falsa.nada() : i("rede_deixar_na_maquina"));

export const somLer = (): Promise<EstadoSom> => (f ? falsa.somLer() : i("som_ler"));
export const somVolume = (valor: number): Promise<void> => (f ? falsa.somVolume(valor) : i("som_volume", { valor }));
export const somCalar = (microfone: boolean, mudo: boolean): Promise<void> => (f ? falsa.somCalar(microfone, mudo) : i("som_calar", { microfone, mudo }));
export const somTrocar = (microfone: boolean, id: string): Promise<void> => (f ? falsa.somTrocar(microfone, id) : i("som_trocar", { microfone, id }));

export const letraLer = (): Promise<EstadoLetra> => (f ? falsa.letraLer() : i("letra_ler"));
export const letraMudar = (nivel: Nivel): Promise<EstadoLetra> => (f ? falsa.letraMudar(nivel) : i("letra_mudar", { nivel }));

export const contaLer = (): Promise<EstadoConta> => (f ? falsa.contaLer() : i("conta_ler"));
export const contaMeuDia = (ligado: boolean): Promise<void> => (f ? falsa.contaMeuDia(ligado) : i("conta_meu_dia", { ligado }));

export const atualizacaoLer = (): Promise<EstadoAtualizacao> => (f ? falsa.atualizacaoLer() : i("atualizacao_ler"));
export const reiniciar = (): Promise<void> => (f ? falsa.nada() : i("reiniciar"));
export const versaoAberto = (): Promise<string[]> => (f ? falsa.versaoAberto() : i("versao_aberto"));
export const versaoTrocar = (pedido: "voltar" | "ir"): Promise<void> => (f ? falsa.versaoTrocar() : i("versao_trocar", { pedido }));
export const versaoDeixar = (): Promise<void> => (f ? falsa.versaoDeixar() : i("versao_deixar"));
export const versaoSoltar = (): Promise<void> => (f ? falsa.versaoSoltar() : i("versao_soltar"));

export const abrirCompletos = (parte: Parte): Promise<void> => (f ? falsa.nada() : i("abrir_completos", { parte }));
export const abrirAtalhos = (): Promise<void> => (f ? falsa.nada() : i("abrir_atalhos"));
