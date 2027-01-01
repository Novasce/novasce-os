import { vi } from "vitest";
import type { Internet } from "@novasce/ui";
import { api, type EstadoRede, type Rede } from "./api";
import type { EventoDoHelper, Inicio } from "./estado";

export const REDES: Rede[] = [
  { id: "a", nome: "Rede Exemplo", sinal: 82, seguranca: "senha", conectada: false, guardada: false },
  { id: "b", nome: "Visitas Exemplo", sinal: 41, seguranca: "aberta", conectada: false, guardada: false },
  { id: "c", nome: "Empresa Exemplo", sinal: 41, seguranca: "outra", conectada: false, guardada: false },
];
const TEM: Internet = { tem: true, porque: null, desde: null, desdeQueLigou: false };
/** Rede ligada, e a internet não responde à conferência do sistema. */
export const MUDA: Internet = { ...TEM, tem: false, porque: "wifi-mudo" };
export const SEM_REDE: EstadoRede = { internet: { ...TEM, tem: false, porque: "sem-rede" }, cabo: false, wifi: "ligado", redes: REDES, soDaConta: false, podeTrocar: true, daSala: false };
export const NA_REDE: EstadoRede = { ...SEM_REDE, internet: TEM, redes: REDES.map((r) => ({ ...r, conectada: r.id === "a", guardada: r.id === "a" })) };
export const NO_CABO: EstadoRede = { ...SEM_REDE, internet: TEM, cabo: true };

export const SENHA_DA_REDE = "senha da rede 1";
const ANA = { id: "u1", name: "Ana Exemplo", email: "ana@exemplo.com", role: "DEV" };

/**
 * A máquina de mentira por trás da tela. O que está em `disco` sobrevive a "desligar"; a ordem do que foi
 * pedido fica em `pedidos`. O `api` precisa estar trocado por `vi.fn()` no teste.
 */
export function ligarMaquina(antes: Partial<Inicio> = {}) {
  const disco: Inicio = { passo: "papel", registro: null, pessoa: null, refazendo: false, papel: null, contas: [], nome: "novasce", conta: null, ...antes };
  const falso = vi.mocked(api);
  const pedidos: string[] = [];
  const maquina = {
    disco,
    pedidos,
    rede: SEM_REDE as EstadoRede,
    registrada: false,
    /** O que volta ao guardar o nome quando o git não aceita. */
    avisoDoGit: null as string | null,
    ouvinte: undefined as ((e: EventoDoHelper) => void) | undefined,
    diz: (e: EventoDoHelper) => maquina.ouvinte?.(e),
  };
  const anota = <T,>(nome: string, f: () => T) => async () => {
    pedidos.push(nome);
    return f();
  };
  vi.resetAllMocks();
  falso.comecar.mockImplementation(async () => structuredClone(disco));
  falso.avancar.mockImplementation(async (passo, registro) => void Object.assign(disco, { passo, registro }));
  falso.trocarPessoa.mockImplementation(async () => void (disco.pessoa = null));
  falso.placaDeVideo.mockResolvedValue({ nvidia: null, nvidiaAntiga: false, varianteDaImagem: "padrao" });
  falso.redeLer.mockImplementation(async () => structuredClone(maquina.rede));
  falso.redeProcurar.mockResolvedValue(undefined);
  falso.redeLigarWifi.mockResolvedValue(undefined);
  falso.redeDeixarNaMaquina.mockImplementation(anota("guardar-rede", () => undefined));
  falso.redeTrocar.mockImplementation(async (id, senha) => {
    pedidos.push("rede");
    if (id === "a" && senha !== SENHA_DA_REDE) throw { tipo: "senha", mensagem: "A senha de Rede Exemplo não serviu. Você continua sem Wi-Fi." };
    maquina.rede = NA_REDE;
    return { nome: REDES.find((r) => r.id === id)!.nome, daMaquina: id === "a" };
  });
  falso.definirPapel.mockImplementation(async (papel) => {
    pedidos.push(`papel ${papel}`);
    // Como o ajudante: outro papel tira o registro do papel de antes.
    if (disco.papel !== null && disco.papel !== papel) maquina.registrada = false;
    disco.papel = papel;
    return (disco.nome = `novasce-${papel}-3f2a`);
  });
  falso.aoRegistrar.mockImplementation(async (f) => {
    maquina.ouvinte = f;
    return () => {};
  });
  falso.registrar.mockImplementation(async () => {
    pedidos.push("registrar");
    maquina.diz({ evento: "codigo", codigo: "R7M2PX", expiraEm: "" });
  });
  falso.jaRegistrada.mockImplementation(async () => maquina.registrada);
  falso.listarTime.mockImplementation(anota("time", () => [ANA]));
  falso.criarConta.mockImplementation(async (pessoa) => {
    pedidos.push(`conta ${pessoa.email}`);
    disco.pessoa = null;
    disco.contas.push("ana");
    return "ana";
  });
  falso.quemCuida.mockResolvedValue({ cuida: { tipo: "pessoa", nome: "Ana Exemplo" }, noTenancy: "novasce-autonoma-3f2a" });
  falso.guardarNome.mockImplementation(async (conta) => {
    pedidos.push(`nome ${conta.nome} ${conta.email}`.trim());
    disco.conta = { nome: conta.nome, email: conta.email || null };
    return maquina.avisoDoGit;
  });
  falso.prepararSede.mockImplementation(anota("sede", () => undefined));
  falso.concluir.mockImplementation(anota("concluir", () => undefined));
  falso.reiniciar.mockImplementation(anota("reiniciar", () => undefined));
  falso.fechar.mockResolvedValue(undefined);
  return maquina;
}
