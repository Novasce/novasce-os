import type { Internet, QuemCuida } from "@novasce/ui";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Conta, EventoDoHelper, Inicio, Papel, Passo, Pessoa } from "./estado";

/** `nvidiaAntiga`: placa de antes da Turing (Kepler, Maxwell, Pascal), que o driver aberto da NVIDIA não aceita. */
export type PlacaDeVideo = { nvidia: string | null; nvidiaAntiga: boolean; varianteDaImagem: "nvidia" | "padrao" };
export type MembroDoTime = { id: string; name: string; email: string; role: string };

/** A rede como o novasce-ajustes a descreve (rede.rs), a mesma dos Ajustes. */
export type Rede = { id: string; nome: string; sinal: number; seguranca: "aberta" | "senha" | "outra"; conectada: boolean; guardada: boolean };
export type EstadoRede = {
  internet: Internet;
  cabo: boolean;
  wifi: "ligado" | "desligado" | "travado" | "sem-placa";
  redes: Rede[];
  soDaConta: boolean;
  podeTrocar: boolean;
  daSala: boolean;
};
export type Troca = { nome: string; daMaquina: boolean };

/** Tudo que a tela pede ao sistema. Cada função é um comando do src-tauri/src/comandos.rs. */
export const api = {
  comecar: () => invoke<Inicio>("comecar"),
  avancar: (passo: Passo, registro: Inicio["registro"]) => invoke<void>("avancar", { passo, registro }),
  trocarPessoa: () => invoke<void>("trocar_pessoa"),
  placaDeVideo: () => invoke<PlacaDeVideo>("placa_de_video"),
  redeLer: () => invoke<EstadoRede>("rede_ler"),
  redeProcurar: () => invoke<void>("rede_procurar"),
  redeLigarWifi: () => invoke<void>("rede_ligar_wifi"),
  redeTrocar: (id: string, senha: string | null) => invoke<Troca>("rede_trocar", { id, senha }),
  redeDeixarNaMaquina: () => invoke<void>("rede_deixar_na_maquina"),
  definirPapel: (papel: Papel) => invoke<string>("definir_papel", { papel }),
  registrar: () => invoke<void>("registrar"),
  jaRegistrada: () => invoke<boolean>("ja_registrada"),
  aoRegistrar: (ouvinte: (evento: EventoDoHelper) => void): Promise<UnlistenFn> =>
    listen<EventoDoHelper>("registro", (evento) => ouvinte(evento.payload)),
  listarTime: () => invoke<MembroDoTime[]>("listar_time"),
  criarConta: (pessoa: Pessoa, senha: string) => invoke<string>("criar_conta", { pessoa, senha }),
  quemCuida: () => invoke<QuemCuida>("quem_cuida"),
  /** O que volta é o aviso de que só o autor do git não mudou. Nulo: deu tudo certo. */
  guardarNome: (conta: Conta) => invoke<string | null>("guardar_nome", conta),
  prepararSede: () => invoke<void>("preparar_sede"),
  concluir: () => invoke<void>("concluir"),
  reiniciar: () => invoke<void>("reiniciar"),
  fechar: () => invoke<void>("fechar"),
};

/** A frase da falha: o ajudante manda texto, e a rede manda `{ tipo, mensagem }`. */
export function frase(e: unknown): string {
  return e && typeof e === "object" && "mensagem" in e ? String(e.mensagem) : String(e);
}
