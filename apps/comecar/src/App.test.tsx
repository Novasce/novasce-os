import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import * as ponte from "./ponte";
import { estadoDeTeste } from "./teste-dados";
import type { EstadoTela, Tela } from "./tipos";

vi.mock("./ponte");

const pessoa = { firstName: "Luan", name: "Luan Exemplo", email: "luan@exemplo.com" };

describe("App", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(ponte.tenancyIniciar).mockResolvedValue({ codigo: "ABCD-EFGH", url: "https://t/os/entrar", intervalo: 0.01 });
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pendente");
    vi.mocked(ponte.internet).mockResolvedValue(null);
  });

  const pontos: [string, Tela, Partial<EstadoTela>, string][] = [
    ["pessoa nova", "boas-vindas", { boasVindas: { firstName: "Luan", area: null, primeiraTarefa: null } }, "Que bom que você chegou, Luan."],
    ["antes de entrar", "passo1", {}, "Entre no Tenancy"],
    ["no meio da instalação", "passo2", { passosFeitos: 1, pessoa, ias: ["claude", "chatgpt"], iasInstaladas: ["claude"] }, "Qual IA você já assina?"],
    ["com o GitHub conectado e sem brain", "passo3", { passosFeitos: 2, pessoa, ias: ["claude"], githubLogin: "luan" }, "O seu brain"],
    ["com o brain pronto e sem os espaços", "espacos", { passosFeitos: 2, pessoa, ias: ["claude"], githubLogin: "luan", brainRepo: "luan-brain" }, "O seu brain"],
    ["de volta", "de-volta", { passosFeitos: 1, pessoa }, "Que bom ter você de volta, Luan."],
    ["no fim", "fim", { passosFeitos: 3, pessoa, ias: ["claude"], githubLogin: "luan", brainRepo: "luan-brain" }, "Pronto. É sua."],
  ];
  it.each(pontos)("reabrir %s volta ao mesmo passo e nada se refaz sozinho", async (_, tela, resto, titulo) => {
    vi.mocked(ponte.estado).mockResolvedValue({ ...estadoDeTeste, tela, ...resto });
    render(<App />);
    expect(await screen.findByRole("heading", { level: 1 })).toHaveTextContent(titulo);
    if (tela !== "passo1") expect(ponte.tenancyIniciar).not.toHaveBeenCalled();
    for (const f of [ponte.iaInstalar, ponte.iaAbrirWeb, ponte.githubIniciar, ponte.brainCriar, ponte.espacosTrazer, ponte.googleConectar]) expect(f).not.toHaveBeenCalled();
  });

  it("aprovar no navegador e voltar à janela mostra o Feito; só o botão leva ao passo seguinte", async () => {
    vi.mocked(ponte.estado).mockResolvedValue(estadoDeTeste);
    render(<App />);
    expect(await screen.findByText("Esperando você aprovar no navegador.")).toBeInTheDocument();
    vi.mocked(ponte.estado).mockResolvedValue({ ...estadoDeTeste, tela: "passo2", passosFeitos: 1, pessoa });
    vi.mocked(ponte.tenancyEsperar).mockResolvedValue("pronto");
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(await screen.findByText("Feito. Oi, Luan.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Entre no Tenancy");
    await userEvent.click(screen.getByRole("button", { name: "Continuar" }));
    expect(await screen.findByText("Qual IA você já", { exact: false })).toBeInTheDocument();
  });

  it("aplica menos movimento vindo do KDE", async () => {
    vi.mocked(ponte.estado).mockResolvedValue({ ...estadoDeTeste, movimento: 0 });
    render(<App />);
    await screen.findByRole("heading", { level: 1 });
    expect(document.documentElement.dataset.movimento).toBe("reduzido");
  });

  it("erro ao carregar diz o que não aconteceu e deixa tentar de novo", async () => {
    vi.mocked(ponte.estado).mockRejectedValueOnce({ tipo: "sem-servico", mensagem: "x" });
    render(<App />);
    expect(await screen.findByRole("heading")).toHaveTextContent("O Começar não carregou. Nada do que você já fez se perdeu.");
    vi.mocked(ponte.estado).mockResolvedValue(estadoDeTeste);
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByText("Esperando você aprovar no navegador.")).toBeInTheDocument();
  });
});
