import { InternetAgora } from "@novasce/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Passo2 } from "./Passo2";
import * as ponte from "./ponte";
import { estadoDeTeste, FORA, TEM } from "./teste-dados";

vi.mock("./ponte");

const botao = (name: string | RegExp) => screen.getByRole("button", { name });

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(ponte.iaInstalar).mockResolvedValue();
  vi.mocked(ponte.iaAbrirWeb).mockResolvedValue();
  vi.mocked(ponte.iaConcluir).mockResolvedValue();
});

describe("passo 2", () => {
  it("só instala depois de marcar, e diz antes o que vai acontecer", async () => {
    render(<Passo2 estado={estadoDeTeste} aoTerminar={() => {}} />);
    expect(botao("Instalar e entrar")).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(botao(/^Codex \(OpenAI\)/));
    expect(screen.getByRole("status")).toHaveTextContent("O botão instala o Codex e abre o login no navegador.");
    expect(botao("Instalar e entrar")).not.toHaveAttribute("aria-disabled");
  });

  it("instala uma por vez, com o andamento, e guarda a escolha antes", async () => {
    const soltas: Array<() => void> = [];
    vi.mocked(ponte.iaInstalar).mockImplementation(() => new Promise<void>((r) => soltas.push(r)));
    const fim = vi.fn();
    render(<Passo2 estado={estadoDeTeste} aoTerminar={fim} />);
    await userEvent.click(botao(/^Codex/));
    await userEvent.click(botao(/^Claude/));
    await userEvent.click(botao("Instalar e entrar"));
    expect(ponte.iaEscolher).toHaveBeenCalledWith(["claude", "chatgpt"]);
    expect(await screen.findByText("1 de 2: Claude. Baixando e instalando.")).toBeInTheDocument();
    expect(soltas).toHaveLength(1);
    soltas[0]();
    expect(await screen.findByText("2 de 2: Codex. Baixando e instalando.")).toBeInTheDocument();
    soltas[1]();
    expect(await screen.findByText("Feito. Entre com a sua conta no navegador que abriu: Claude e Codex.")).toBeInTheDocument();
    expect(vi.mocked(ponte.iaAbrirWeb).mock.calls).toEqual([["claude"], ["chatgpt"]]);
    await userEvent.click(botao("Continuar"));
    expect(ponte.iaConcluir).toHaveBeenCalledWith(["claude", "chatgpt"]);
    expect(fim).toHaveBeenCalled();
  });

  it("instalação que não terminou: diz, conta o que já está pronto e recomeça só do que falta", async () => {
    vi.mocked(ponte.iaInstalar).mockResolvedValueOnce().mockRejectedValueOnce({ tipo: "recusado", mensagem: "O Codex não terminou de instalar. Tente de novo." });
    render(<Passo2 estado={estadoDeTeste} aoTerminar={() => {}} />);
    await userEvent.click(botao(/^Claude/));
    await userEvent.click(botao(/^Codex/));
    await userEvent.click(botao("Instalar e entrar"));
    expect(await screen.findByText("O Codex não terminou de instalar. Tente de novo. Já pronto: Claude.")).toBeInTheDocument();
    await userEvent.click(botao("Tentar de novo"));
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(vi.mocked(ponte.iaInstalar).mock.calls).toEqual([["claude"], ["chatgpt"], ["chatgpt"]]);
  });

  it("a internet cai no meio: diz, espera sem insistir, e na volta termina sozinha só o que falta", async () => {
    vi.mocked(ponte.iaInstalar).mockResolvedValueOnce().mockRejectedValueOnce({ tipo: "sem-internet", mensagem: "A internet caiu e o Codex não terminou de instalar. Nada do que você fez se perdeu." });
    const tela = (i: typeof FORA) => <InternetAgora.Provider value={i}><Passo2 estado={estadoDeTeste} aoTerminar={() => {}} /></InternetAgora.Provider>;
    const { rerender } = render(tela(TEM));
    await userEvent.click(botao(/^Claude/));
    await userEvent.click(botao(/^Codex/));
    await userEvent.click(botao("Instalar e entrar"));
    expect(await screen.findByText(/^A internet caiu e o Codex não terminou de instalar\. Nada do que você fez se perdeu\. Já pronto: Claude\./)).toBeInTheDocument();
    rerender(tela(FORA));
    expect(screen.getByText(/Continua sozinho quando ela voltar/)).toBeInTheDocument();
    expect(ponte.iaInstalar).toHaveBeenCalledTimes(2);
    rerender(tela(TEM));
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(screen.queryByText(/A internet caiu/)).toBeNull();
    expect(vi.mocked(ponte.iaInstalar).mock.calls).toEqual([["claude"], ["chatgpt"], ["chatgpt"]]);
  });

  it("reabrir no meio traz as marcadas e não instala de novo a que já está pronta", async () => {
    render(<Passo2 estado={{ ...estadoDeTeste, ias: ["claude", "gemini"], iasInstaladas: ["claude"] }} aoTerminar={() => {}} />);
    expect(botao(/^Claude/)).toHaveAttribute("aria-pressed", "true");
    expect(botao(/^Claude/)).toHaveTextContent("Instalada");
    await userEvent.click(botao("Instalar e entrar"));
    await screen.findByRole("button", { name: "Continuar" });
    expect(vi.mocked(ponte.iaInstalar).mock.calls).toEqual([["gemini"]]);
  });

  it("login que não abre não desfaz a instalação", async () => {
    vi.mocked(ponte.iaAbrirWeb).mockRejectedValueOnce({ tipo: "recusado", mensagem: "x" });
    render(<Passo2 estado={estadoDeTeste} aoTerminar={() => {}} />);
    await userEvent.click(botao(/^Claude/));
    await userEvent.click(botao("Instalar e entrar"));
    expect(await screen.findByText("Instalado, mas o login não abriu no navegador: Claude.")).toBeInTheDocument();
    await userEvent.click(botao("Abrir o login de novo"));
    expect(await screen.findByText(/^Feito\. Entre com a sua conta/)).toBeInTheDocument();
  });

  it("ainda não tenho IA segue sem travar", async () => {
    const fim = vi.fn();
    render(<Passo2 estado={estadoDeTeste} aoTerminar={fim} />);
    await userEvent.click(botao("Ainda não tenho IA"));
    expect(ponte.iaConcluir).toHaveBeenCalledWith([]);
    expect(fim).toHaveBeenCalled();
  });
});
