import { InternetAgora, type Internet } from "@novasce/ui";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DeVolta, resumo } from "./DeVolta";
import * as ponte from "./ponte";
import { estadoDeTeste, FORA, TEM } from "./teste-dados";
import type { EstadoTela } from "./tipos";

vi.mock("./ponte");

const salvo = { estado: "salvo" as const, quando: null, progresso: null, mensagem: null };
const estado: EstadoTela = {
  ...estadoDeTeste, tela: "de-volta", passosFeitos: 1, pessoa: { firstName: "Luan", name: "Luan", email: "luan@exemplo.com" },
  brainRepo: "luan-brain", githubLogin: "luan", googleConectado: true,
  espacos: [{ slug: "studio", nome: "Studio", descricao: "", estado: "trazido" }],
  sincronizar: { brain: salvo, documentos: { estado: "subindo", quando: null, progresso: 62, mensagem: null } },
};
const grupo = (nome: string) => within(screen.getByRole("region", { name: nome }));
const mostrar = (e: EstadoTela, escolherIa = () => {}, internet: Internet = TEM) => render(<InternetAgora.Provider value={internet}><DeVolta estado={e} atualizar={async () => e} escolherIa={escolherIa} /></InternetAgora.Provider>);

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(ponte.deVoltaConcluir).mockResolvedValue();
});

describe("de volta", () => {
  it("separa o que já voltou, o que está voltando e o que pede login", async () => {
    const escolher = vi.fn();
    mostrar(estado, escolher);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Que bom ter você de volta, Luan.");
    for (const t of ["Tenancy", "O seu brain", "Studio"]) expect(grupo("Já voltou").getByText(t)).toBeInTheDocument();
    expect(grupo("Está voltando").getByText("62%")).toBeInTheDocument();
    expect(grupo("Pede login de novo").getByText("Senhas")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Escolher: A sua IA" }));
    expect(escolher).toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Abrir a mesa" }));
    expect(ponte.deVoltaConcluir).toHaveBeenCalled();
    expect(ponte.fechar).toHaveBeenCalled();
  });

  it("sem número, diz o que está fazendo e não inventa barra", () => {
    mostrar({ ...estado, sincronizar: null });
    expect(grupo("Está voltando").getByText("trazendo do Google Drive")).toBeInTheDocument();
    expect(document.querySelector(".barra")).toBeNull();
  });

  it("entrar no GitHub traz o brain e os espaços; falha diz e deixa tentar", async () => {
    vi.mocked(ponte.githubIniciar).mockResolvedValue({ codigo: "4C2D-9KQX", url: "https://github.com/login/device", intervalo: 0.01 });
    vi.mocked(ponte.githubEsperar).mockRejectedValueOnce({ tipo: "recusado", mensagem: "O código venceu. Nada foi conectado." }).mockResolvedValue("pronto");
    vi.mocked(ponte.brainCriar).mockResolvedValue("ja-existia");
    mostrar({ ...estado, brainRepo: null, githubLogin: null, espacos: [{ ...estado.espacos[0], estado: "trazer" }] });
    await userEvent.click(screen.getByRole("button", { name: "Entrar: GitHub" }));
    expect(await screen.findByText("O código venceu. Nada foi conectado.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo: GitHub" }));
    await vi.waitFor(() => expect(ponte.espacosTrazer).toHaveBeenCalledWith(["studio"], false));
    expect(ponte.brainCriar).toHaveBeenCalledTimes(1);
  });

  it("reabrir com o brain faltando deixa trazer sem entrar de novo", async () => {
    vi.mocked(ponte.brainCriar).mockRejectedValue({ tipo: "sem-internet", mensagem: "A internet caiu." });
    mostrar({ ...estado, brainRepo: null });
    await userEvent.click(screen.getByRole("button", { name: "Trazer: O seu brain" }));
    expect(await grupo("Está voltando").findByText("A internet caiu.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tentar de novo: O seu brain" })).toBeInTheDocument();
    expect(ponte.githubIniciar).not.toHaveBeenCalled();
  });

  it("ensaio da troca: tudo o que é da pessoa aparece uma vez, e o que não volta sozinho está dito", async () => {
    mostrar({ ...estado, googleConectado: false, espacos: [...estado.espacos, { slug: "food", nome: "Food", descricao: "", estado: "trazer" }] });
    const onde = (texto: string) => ["Já voltou", "Está voltando", "Pede login de novo"].filter((g) => grupo(g).queryByText(texto));
    expect(onde("O seu brain")).toEqual(["Já voltou"]);
    expect(onde("Studio")).toEqual(["Já voltou"]);
    expect(onde("Food")).toEqual(["Está voltando"]);
    for (const t of ["Google", "A sua IA", "Senhas"]) expect(onde(t)).toEqual(["Pede login de novo"]);
    // O espaço que falta tem botão: a tela não promete que ele chega sozinho.
    expect(screen.getByRole("status")).toHaveTextContent("O que tem botão espera um toque seu.");
    const antiga = within(screen.getByRole("region", { name: "A máquina antiga" }));
    expect(antiga.getByText(/Downloads e o que ainda não tinha subido ficaram nela, e não voltam sozinhos/)).toBeInTheDocument();
    await userEvent.click(antiga.getByRole("button", { name: "Ver os seus computadores no Tenancy" }));
    expect(ponte.abrirTenancy).toHaveBeenCalledWith("/minha-conta");
  });

  it("sem internet, não diz que está trazendo nem cala sobre os espaços", () => {
    mostrar({ ...estado, espacos: [], sincronizar: null }, undefined, FORA);
    expect(grupo("Está voltando").getByText("sem internet para ver quais são os seus")).toBeInTheDocument();
    expect(grupo("Está voltando").getByText("sem internet. Continua sozinho quando ela voltar")).toBeInTheDocument();
    expect(screen.queryByText(/trazendo/)).toBeNull();
    expect(screen.getByRole("status")).toHaveTextContent("Sem internet agora. O que já voltou está aqui; o resto espera ela voltar.");
  });

  it("sem internet, não repete a frase do serviço de que os Documentos já estão aqui", () => {
    const mensagem = "Os Documentos estão neste computador e sobem quando a conexão voltar.";
    const comProblema = { ...estado, sincronizar: { brain: salvo, documentos: { ...salvo, estado: "problema" as const, mensagem } } };
    mostrar(comProblema, undefined, FORA);
    expect(screen.queryByText(mensagem)).toBeNull();
    expect(grupo("Está voltando").getByText("sem internet. Continua sozinho quando ela voltar")).toBeInTheDocument();
  });

  it("a cópia que ainda não começou não aparece como trazendo", () => {
    mostrar({ ...estado, sincronizar: { brain: salvo, documentos: { ...salvo, estado: "desligado" } } });
    expect(grupo("Está voltando").getByText("ainda não começou. Começa sozinho")).toBeInTheDocument();
  });

  it("a frase de baixo só promete o que segue sozinho", () => {
    const nada = { fora: false, trazendo: false, parado: false, voltando: false, login: false };
    expect(resumo({ ...nada, voltando: true })).toMatch(/chega sozinho/);
    for (const caso of [{ ...nada, fora: true, voltando: true }, { ...nada, trazendo: true, voltando: true }, nada, { ...nada, login: true }]) expect(resumo(caso)).not.toMatch(/chega sozinho/);
  });
});
