import { InternetAgora, type Internet } from "@novasce/ui";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Central } from "./Central";
import * as ponte from "./ponte";
import type { MeuPedido } from "./tipos";

vi.mock("./ponte");

describe("Central de ajuda", () => {
  beforeEach(() => {
    vi.mocked(ponte.novidades).mockResolvedValue([{ versao: "1.0.4", linha: "O Começar ficou mais curto e a impressora da sede aparece sozinha." }]);
    vi.mocked(ponte.loja).mockResolvedValue({ rede: true, aplicativos: [] });
    vi.mocked(ponte.prepararPedido).mockResolvedValue({ maquina: "Notebook de teste", versao: "1", conta: null, retrato: null });
    vi.mocked(ponte.meusPedidos).mockResolvedValue({ pedidos: [], emDia: true });
  });

  it("Nesta tela segue o app aberto, com o texto do canvas", async () => {
    render(<Central inicial={{ modo: "central", tela: "comecar", detalhe: null }} />);
    expect(screen.getByText("Nesta tela: Começar")).toBeInTheDocument();
    expect(screen.getByRole("heading")).toHaveTextContent("O Começar liga a sua conta do Tenancy, a sua IA e o seu brain.");
    expect(await screen.findByText(/O Começar ficou mais curto/)).toBeInTheDocument();
  });

  it("tem quatro partes, e diz em qual a pessoa está", async () => {
    render(<Central inicial={{ modo: "central", tela: "geral", detalhe: null }} />);
    const partes = within(screen.getByRole("navigation"));
    expect(partes.getAllByRole("button").map((b) => b.textContent)).toEqual(["Nesta tela", "Guias", "Pedir ajuda", "Meus pedidos"]);
    expect(partes.getByRole("button", { current: "page" })).toHaveTextContent("Nesta tela");
    await userEvent.click(partes.getByRole("button", { name: "Meus pedidos" }));
    expect(partes.getByRole("button", { current: "page" })).toHaveTextContent("Meus pedidos");
    expect(await screen.findByText(/Nenhum pedido por aqui/)).toBeInTheDocument();
  });

  it("guia abre a régua no lugar e volta", async () => {
    render(<Central inicial={{ modo: "central", tela: "geral", detalhe: null }} />);
    await userEvent.click(screen.getByRole("button", { name: "Guias" }));
    await userEvent.click(screen.getByRole("button", { name: "Primeiro dia" }));
    expect(screen.getAllByText("O que fazer").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Onde clicar").length).toBeGreaterThan(0);
    expect(screen.getAllByText("O que deve aparecer").length).toBeGreaterThan(0);
    await userEvent.click(screen.getByRole("button", { name: "Voltar" }));
    expect(screen.getByRole("heading", { name: "Guias" })).toBeInTheDocument();
  });

  it("busca acha a ficha, abre os cinco campos e volta para a busca", async () => {
    render(<Central inicial={{ modo: "central", tela: "geral", detalhe: null }} />);
    await userEvent.type(screen.getByLabelText("Buscar na ajuda"), "obsidian");
    await userEvent.click(screen.getAllByRole("button", { name: /^Obsidian/ })[0]);
    expect(screen.getByText("Para que serve")).toBeInTheDocument();
    expect(screen.getByText("Precisa instalar?")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Voltar" }));
    expect(screen.getAllByRole("button", { name: /^Obsidian/ }).length).toBeGreaterThan(0);
  });

  it("trocar de parte não apaga o pedido pela metade", async () => {
    render(<Central inicial={{ modo: "pedir", tela: "geral", detalhe: null }} />);
    await userEvent.type(screen.getByLabelText("O que aconteceu?"), "A impressora");
    await userEvent.click(screen.getByRole("button", { name: "Guias" }));
    await userEvent.click(screen.getByRole("button", { name: "Pedir ajuda" }));
    expect(screen.getByLabelText("O que aconteceu?")).toHaveValue("A impressora");
  });

  const FORA: Internet = { tem: false, porque: "sem-rede", desde: null, desdeQueLigou: false };
  const PEDIDO: MeuPedido = { id: "t1", numero: "#128", texto: "A impressora parou.", estado: "respondido", respostas: [], perguntar: true, perguntaAberta: false, ate: "2026-12-30T11:00:00Z", talvez: [], motivo: null };
  const com = (i: Internet) => <InternetAgora.Provider value={i}><Central inicial={{ modo: "central", tela: "geral", detalhe: null }} /></InternetAgora.Provider>;
  const irPara = (nome: string) => fireEvent.click(within(screen.getByRole("navigation")).getByRole("button", { name: nome }));
  const ESPERA = "Sem internet. A sua resposta sai quando ela voltar, com esta janela aberta.";

  it("a resposta que espera a internet não se perde ao ir para outra parte da Ajuda", async () => {
    vi.mocked(ponte.meusPedidos).mockResolvedValue({ pedidos: [PEDIDO], emDia: false });
    vi.mocked(ponte.responderPedido).mockReset().mockRejectedValueOnce("Sem internet. Toque de novo quando ela voltar.");
    const { rerender } = render(com(FORA));
    irPara("Meus pedidos");
    fireEvent.click(await screen.findByRole("button", { name: "Ainda não" }));
    expect(await screen.findByText(ESPERA)).toBeInTheDocument();
    irPara("Guias");
    irPara("Meus pedidos");
    expect(await screen.findByText(ESPERA)).toBeInTheDocument();
    irPara("Guias");
    vi.mocked(ponte.responderPedido).mockResolvedValue(undefined);
    rerender(com({ ...FORA, tem: true, porque: null }));
    await waitFor(() => expect(ponte.responderPedido).toHaveBeenCalledTimes(2));
    expect(ponte.responderPedido).toHaveBeenLastCalledWith("t1", false, "2026-12-30T11:00:00Z");
    irPara("Meus pedidos");
    await screen.findByText("A impressora parou.");
    expect(screen.queryByText(ESPERA)).toBeNull();
  });

  it("com rede ligada e sem resposta, a que espera tenta de minuto em minuto; recusada, a lista diz", async () => {
    vi.useFakeTimers();
    try {
      vi.mocked(ponte.meusPedidos).mockResolvedValue({ pedidos: [PEDIDO], emDia: false });
      vi.mocked(ponte.responderPedido).mockReset().mockRejectedValue("Sem internet. Toque de novo quando ela voltar.");
      render(com({ ...FORA, porque: "wifi-mudo" }));
      irPara("Meus pedidos");
      await act(() => vi.advanceTimersByTimeAsync(0));
      fireEvent.click(screen.getByRole("button", { name: "Resolveu" }));
      await act(() => vi.advanceTimersByTimeAsync(0));
      irPara("Guias");
      await act(() => vi.advanceTimersByTimeAsync(60_000));
      expect(ponte.responderPedido).toHaveBeenCalledTimes(2);
      vi.mocked(ponte.responderPedido).mockRejectedValue("A Novasce não recebeu. Este chamado já fechou.");
      await act(() => vi.advanceTimersByTimeAsync(60_000));
      expect(ponte.responderPedido).toHaveBeenCalledTimes(3);
      irPara("Meus pedidos");
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(screen.getByText("A Novasce não recebeu. Este chamado já fechou.")).toBeInTheDocument();
      await act(() => vi.advanceTimersByTimeAsync(120_000));
      expect(ponte.responderPedido).toHaveBeenCalledTimes(3);
    } finally {
      vi.useRealTimers();
    }
  });

  it("chamada de novo pelo sinal da barra, vai para a parte pedida com retrato novo", async () => {
    vi.mocked(ponte.prepararPedido).mockClear();
    const { rerender } = render(<Central inicial={{ modo: "central", tela: "geral", detalhe: null }} />);
    rerender(<Central inicial={{ modo: "pedir", tela: "geral", detalhe: null }} />);
    expect(await screen.findByLabelText("O que aconteceu?")).toBeInTheDocument();
    expect(ponte.prepararPedido).toHaveBeenCalledTimes(2);
  });

  it("abre direto num detalhe pedido pela linha de comando", () => {
    render(<Central inicial={{ modo: "detalhe", tela: "geral", detalhe: "ficha:drive" }} />);
    expect(screen.getByRole("heading", { level: 2 })).toHaveTextContent("Arquivos na nuvem");
  });

  it.each([["loja", "Loja", "Escolhidos pela casa"], ["senhas", "Senhas", "As suas e as do time"]] as const)("%s abre direto, com o nome dela na janela, e pela coluna", async (modo, nome, titulo) => {
    const { unmount } = render(<Central inicial={{ modo, tela: "geral", detalhe: null }} />);
    expect(screen.getByRole("heading", { level: 2 })).toHaveTextContent(titulo);
    expect(ponte.nomeDaJanela).toHaveBeenLastCalledWith(nome);
    expect(screen.getByRole("button", { current: "page" })).toHaveTextContent(nome);
    await userEvent.click(screen.getByRole("button", { name: "Voltar" }));
    expect(ponte.nomeDaJanela).toHaveBeenLastCalledWith("Ajuda");
    unmount();
    render(<Central inicial={{ modo: "central", tela: "geral", detalhe: null }} />);
    await userEvent.click(screen.getByRole("button", { name: nome }));
    expect(screen.getByRole("heading", { level: 2 })).toHaveTextContent(titulo);
  });
});
