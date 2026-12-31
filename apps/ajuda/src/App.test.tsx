import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import * as ponte from "./ponte";

vi.mock("./ponte");
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

describe("a janela da Ajuda", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(ponte.movimento).mockResolvedValue(1);
    vi.mocked(ponte.internet).mockResolvedValue(null);
    vi.mocked(ponte.novidades).mockResolvedValue([]);
    vi.mocked(ponte.prepararPedido).mockResolvedValue({ maquina: null, versao: null, conta: null, retrato: null });
  });

  it("carregando diz que está carregando; se não abrir, diz o que não se perdeu e deixa tentar", async () => {
    vi.mocked(ponte.telaInicial).mockRejectedValueOnce("x").mockResolvedValue({ modo: "central", tela: "comecar", detalhe: null });
    render(<App />);
    expect(screen.getByRole("status", { name: "Carregando a Ajuda" })).toBeInTheDocument();
    expect(await screen.findByRole("heading")).toHaveTextContent("Nada do que você fez se perdeu.");
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByRole("navigation", { name: "Partes da ajuda" })).toBeInTheDocument();
  });
});
