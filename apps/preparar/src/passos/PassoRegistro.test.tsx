import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "../App";
import { api } from "../api";
import { ligarMaquina, MUDA, NA_REDE, SEM_REDE } from "../teste-maquina";

vi.mock("../api", async (original) => {
  const { api, frase } = await original<typeof import("../api")>();
  return { frase, api: Object.fromEntries(Object.keys(api).map((nome) => [nome, vi.fn()])) };
});

const passar = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

describe("o código", () => {
  let maquina: ReturnType<typeof ligarMaquina>;
  beforeEach(() => {
    vi.useFakeTimers();
    maquina = ligarMaquina({ passo: "registro", papel: "notebook" });
    maquina.rede = NA_REDE;
  });
  afterEach(() => vi.useRealTimers());

  it("vencido, troca sozinho e a tela diz, sem outro pedido ao ajudante", async () => {
    render(<App />);
    await passar(0);
    expect(screen.getByText("R7M 2PX")).toBeInTheDocument();
    act(() => maquina.diz({ evento: "venceu" }));
    expect(screen.getByText("O código venceu. Pedindo outro.")).toBeInTheDocument();
    expect(screen.queryByText("R7M 2PX")).toBeNull();
    act(() => maquina.diz({ evento: "codigo", codigo: "K4T9WB", expiraEm: "" }));
    expect(screen.getByText("K4T 9WB")).toBeInTheDocument();
    expect(screen.getByText(/O código de antes venceu, e este é o novo/)).toBeInTheDocument();
    expect(maquina.pedidos).toEqual(["registrar"]);
  });

  it("recusado, a tela diz e deixa pedir outro", async () => {
    render(<App />);
    await passar(0);
    act(() => maquina.diz({ evento: "negado" }));
    expect(screen.getByText(/Quem administra recusou este código/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Pedir outro código" }));
    await passar(0);
    expect(screen.getByText("R7M 2PX")).toBeInTheDocument();
    expect(maquina.pedidos).toEqual(["registrar", "registrar"]);
  });

  it("logo depois de ligar, espera o Wi-Fi entrar antes de pedir o código", async () => {
    maquina.rede = SEM_REDE;
    render(<App />);
    await passar(4_000);
    expect(maquina.pedidos).toEqual([]);
    maquina.rede = NA_REDE;
    await passar(2_000);
    expect(screen.getByText("R7M 2PX")).toBeInTheDocument();
  });

  it("sem internet de verdade, diz e deixa voltar para a rede", async () => {
    maquina.rede = SEM_REDE;
    render(<App />);
    // De 2 em 2 segundos, como a tela pergunta.
    for (let vez = 0; vez < 10; vez += 1) await passar(2_000);
    expect(screen.getByText("Esta máquina está sem internet.")).toBeInTheDocument();
    expect(maquina.pedidos).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Voltar para a rede" }));
    await passar(0);
    expect(screen.getByRole("heading", { name: /^Qual é a rede/ })).toBeInTheDocument();
    expect(maquina.disco.passo).toBe("rede");
  });

  it("rede ligada que o sistema diz não responder: pede o código assim mesmo, e a falha deixa registrar depois", async () => {
    maquina.rede = { ...NA_REDE, internet: MUDA };
    vi.mocked(api.registrar).mockRejectedValueOnce("A resposta não chegou.");
    render(<App />);
    for (let vez = 0; vez < 4; vez += 1) await passar(2_000);
    expect(screen.queryByText("Esta máquina está sem internet.")).toBeNull();
    expect(screen.getByRole("button", { name: "Registrar depois" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    for (let vez = 0; vez < 4; vez += 1) await passar(2_000);
    expect(screen.getByText("R7M 2PX")).toBeInTheDocument();
  });

  it("na máquina que já tinha registro, o antigo não conta como aprovação", async () => {
    maquina.disco.refazendo = true;
    maquina.registrada = true;
    render(<App />);
    await passar(11_000);
    expect(vi.mocked(api.jaRegistrada)).not.toHaveBeenCalled();
    expect(screen.getByText("R7M 2PX")).toBeInTheDocument();
  });
});
