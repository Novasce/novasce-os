import { InternetAgora, type Internet } from "@novasce/ui";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { MeusPedidos as Lista } from "./MeusPedidos";
import * as ponte from "./ponte";
import type { MeuPedido } from "./tipos";
import { useRespostas } from "./useRespostas";

vi.mock("./ponte");

/** As respostas moram na Central: aqui, num lugar que não desmonta. */
const MeusPedidos = ({ pedirAjuda }: { pedirAjuda: () => void }) => <Lista pedirAjuda={pedirAjuda} respostas={useRespostas()} />;

const pedido = (p: Partial<MeuPedido>): MeuPedido => ({ id: "t1", numero: "#128", texto: "A impressora parou.", estado: "chegou", respostas: [], perguntar: false, perguntaAberta: false, ate: null, talvez: [], motivo: null, ...p });
const respondido = pedido({ estado: "respondido", perguntar: true, ate: "2026-12-30T11:00:00Z", respostas: [{ texto: "Tente imprimir de novo.", jaTentada: false }] });
const lista = (...pedidos: MeuPedido[]) => vi.mocked(ponte.meusPedidos).mockResolvedValue({ pedidos, emDia: true });
const clicar = async (nome: string | RegExp) => userEvent.click(await screen.findByRole("button", { name: nome }));

describe("Meus pedidos", () => {
  beforeEach(() => vi.resetAllMocks());

  it("cada pedido mostra o seu estado", async () => {
    lista(
      pedido({ id: "1", numero: null, estado: "espera-rede" }),
      pedido({ id: "2", estado: "chegou" }),
      pedido({ id: "3", estado: "respondido" }),
      pedido({ id: "4", estado: "resolvido" }),
      pedido({ id: "5", estado: "reaberto" }),
    );
    render(<MeusPedidos pedirAjuda={() => {}} />);
    const itens = await screen.findAllByRole("listitem");
    expect(itens.map((i) => i.querySelector(".pedido-estado")?.textContent)).toEqual(["Espera a rede", "Chegou", "Respondido", "Resolvido", "Reaberto"]);
  });

  it("Resolveu: manda até onde a pessoa leu e o pedido fica resolvido", async () => {
    lista(respondido);
    render(<MeusPedidos pedirAjuda={() => {}} />);
    expect(await screen.findByText("Isso resolveu?")).toBeInTheDocument();
    expect(screen.getByText("Tente imprimir de novo.")).toBeInTheDocument();
    vi.mocked(ponte.responderPedido).mockImplementation(async () => { lista(pedido({ estado: "resolvido" })); });
    await clicar("Resolveu");
    expect(ponte.responderPedido).toHaveBeenCalledWith("t1", true, "2026-12-30T11:00:00Z");
    expect(await screen.findByText("Resolvido")).toBeInTheDocument();
    expect(screen.queryByText("Isso resolveu?")).toBeNull();
  });

  it("Ainda não: reabre com o que já foi tentado", async () => {
    lista(respondido);
    render(<MeusPedidos pedirAjuda={() => {}} />);
    vi.mocked(ponte.responderPedido).mockImplementation(async () => { lista({ ...respondido, estado: "reaberto", perguntar: false, respostas: [{ texto: "Tente imprimir de novo.", jaTentada: true }] }); });
    await clicar("Ainda não");
    expect(ponte.responderPedido).toHaveBeenCalledWith("t1", false, "2026-12-30T11:00:00Z");
    expect(await screen.findByText("Reaberto")).toBeInTheDocument();
    expect(screen.getByText("Já foi tentado:").closest("p")).toHaveTextContent("Já foi tentado: Tente imprimir de novo.");
  });

  it("sem internet na resposta: o estado não muda e a linha diz o que fazer", async () => {
    lista(respondido);
    vi.mocked(ponte.responderPedido).mockRejectedValue("Sem internet. Toque de novo quando ela voltar.");
    render(<MeusPedidos pedirAjuda={() => {}} />);
    await clicar("Ainda não");
    expect(await screen.findByText("Sem internet. Toque de novo quando ela voltar.")).toBeInTheDocument();
    expect(screen.getByText("Respondido")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ainda não" })).not.toHaveAttribute("aria-disabled");
  });

  it("a internet volta: a resposta sai sozinha e a lista se atualiza; no meio, nada bate na rede", async () => {
    const FORA: Internet = { tem: false, porque: "wifi-mudo", desde: null, desdeQueLigou: false };
    const com = (i: Internet) => <InternetAgora.Provider value={i}><MeusPedidos pedirAjuda={() => {}} /></InternetAgora.Provider>;
    vi.mocked(ponte.meusPedidos).mockResolvedValue({ pedidos: [respondido], emDia: false });
    vi.mocked(ponte.responderPedido).mockRejectedValueOnce("Sem internet. Toque de novo quando ela voltar.");
    const { rerender } = render(com(FORA));
    await clicar("Resolveu");
    expect(await screen.findByText("Sem internet. A sua resposta sai quando ela voltar, com esta janela aberta.")).toBeInTheDocument();
    expect(screen.getByText(/^Sem internet\. Esta é a última lista/)).toBeInTheDocument();
    vi.mocked(ponte.responderPedido).mockImplementation(async () => { lista(pedido({ estado: "resolvido" })); });
    rerender(com({ ...FORA, tem: true, porque: null }));
    expect(await screen.findByText("Resolvido")).toBeInTheDocument();
    expect(vi.mocked(ponte.responderPedido).mock.calls).toEqual([["t1", true, "2026-12-30T11:00:00Z"], ["t1", true, "2026-12-30T11:00:00Z"]]);
    expect(screen.queryByText(/Sem internet/)).toBeNull();
  });

  it("enquanto responde, os dois botões esperam", async () => {
    lista(respondido);
    vi.mocked(ponte.responderPedido).mockReturnValue(new Promise(() => {}));
    render(<MeusPedidos pedirAjuda={() => {}} />);
    await clicar("Resolveu");
    await clicar("Ainda não");
    expect(ponte.responderPedido).toHaveBeenCalledTimes(1);
    expect(screen.getByText("Mandando a sua resposta")).toBeInTheDocument();
  });

  it("a lista da máquina aparece na hora, e a do Tenancy toma o lugar", async () => {
    let chegar: () => void = () => {};
    vi.mocked(ponte.meusPedidos).mockImplementation((buscar) => buscar ? new Promise((r) => { chegar = () => r({ pedidos: [respondido], emDia: true }); }) : Promise.resolve({ pedidos: [pedido({})], emDia: false }));
    render(<MeusPedidos pedirAjuda={() => {}} />);
    expect(await screen.findByText("Chegou")).toBeInTheDocument();
    expect(screen.getByText("Procurando respostas")).toBeInTheDocument();
    chegar();
    expect(await screen.findByText("Respondido")).toBeInTheDocument();
    expect(screen.queryByText(/última lista/)).toBeNull();
  });

  it("a cada minuto procura resposta nova, e o pedido guardado passa a Chegou", async () => {
    vi.useFakeTimers();
    try {
      lista(pedido({ estado: "espera-rede" }));
      render(<MeusPedidos pedirAjuda={() => {}} />);
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(screen.getByText("Espera a rede")).toBeInTheDocument();
      lista(pedido({ estado: "chegou" }));
      await act(() => vi.advanceTimersByTimeAsync(60_000));
      expect(screen.getByText("Chegou")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([["sem-rede", 0], ["wifi-mudo", 1]] as const)("a cada minuto, com %s, busca %i vez", async (porque, vezes) => {
    vi.useFakeTimers();
    try {
      lista(pedido({}));
      render(<InternetAgora.Provider value={{ tem: false, porque, desde: null, desdeQueLigou: false }}><MeusPedidos pedirAjuda={() => {}} /></InternetAgora.Provider>);
      await act(() => vi.advanceTimersByTimeAsync(0));
      const antes = vi.mocked(ponte.meusPedidos).mock.calls.length;
      await act(() => vi.advanceTimersByTimeAsync(60_000));
      expect(vi.mocked(ponte.meusPedidos).mock.calls.length - antes).toBe(vezes);
    } finally {
      vi.useRealTimers();
    }
  });

  it("na dúvida se chegou, a pessoa diz qual é ou manda de novo", async () => {
    lista(pedido({ id: "a2", numero: null, estado: "conferir", talvez: [{ ticketId: "t9", numero: "#9", titulo: "Impressora" }] }));
    vi.mocked(ponte.pedidoEEste).mockResolvedValue(undefined);
    vi.mocked(ponte.mandarDeNovo).mockResolvedValue({ tipo: "guardado", numero: null, mensagem: null, id: "a2" });
    render(<MeusPedidos pedirAjuda={() => {}} />);
    await clicar("É este: #9 Impressora");
    expect(ponte.pedidoEEste).toHaveBeenCalledWith("a2", "t9");
    await waitFor(() => expect(screen.getByRole("button", { name: /mandar de novo/ })).not.toHaveAttribute("aria-disabled"));
    await clicar(/mandar de novo/);
    expect(ponte.mandarDeNovo).toHaveBeenCalledWith("a2");
    expect(await screen.findByText("Ainda não saiu. O pedido continua guardado e sai sozinho.")).toBeInTheDocument();
  });

  it("recusado fica à vista, com o motivo, até a pessoa mandar de novo ou apagar", async () => {
    lista(pedido({ id: "a3", numero: null, estado: "recusado", motivo: "Texto comprido demais." }));
    vi.mocked(ponte.apagarPedido).mockResolvedValue(undefined);
    render(<MeusPedidos pedirAjuda={() => {}} />);
    const item = await screen.findByRole("listitem");
    expect(within(item).getByText("O Tenancy não aceitou este pedido. Texto comprido demais.")).toBeInTheDocument();
    await clicar("Apagar");
    expect(ponte.apagarPedido).toHaveBeenCalledWith("a3");
  });

  it("sem nenhum pedido, leva a Pedir ajuda; sem buscar, avisa que a lista é a última", async () => {
    vi.mocked(ponte.meusPedidos).mockRejectedValue(new Error("x"));
    const pedir = vi.fn();
    render(<MeusPedidos pedirAjuda={pedir} />);
    expect(await screen.findByText(/última lista/)).toBeInTheDocument();
    await clicar("Pedir ajuda");
    expect(pedir).toHaveBeenCalled();
  });
});
