import { InternetAgora, type Internet } from "@novasce/ui";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PedirAjuda, vaiJunto } from "./PedirAjuda";
import * as ponte from "./ponte";
import type { PreparoPedido } from "./tipos";
import { usePedido } from "./usePedido";

vi.mock("./ponte");

const PREPARO: PreparoPedido = { maquina: "Notebook de teste", versao: "2026.12.30.1", conta: null, retrato: { id: 7, imagem: "data:image/png;base64,AA==" } };
const enviado = { tipo: "enviado", numero: "#128", mensagem: null, id: null } as const;
const guardado = { tipo: "guardado", numero: null, mensagem: null, id: "a1" } as const;

const FORA: Internet = { tem: false, porque: "wifi-mudo", desde: null, desdeQueLigou: false };
const TEM: Internet = { ...FORA, tem: true, porque: null };

const verPedidos = vi.fn();
let reabrir = () => {};
function Tela() {
  const pedido = usePedido();
  reabrir = pedido.reabrir;
  return <PedirAjuda pedido={pedido} verPedidos={verPedidos} />;
}

const mandar = () => screen.getByRole("button", { name: "Mandar" });
const retrato = () => screen.queryByRole("img", { name: /O retrato desta tela/ });

const com = (i: Internet | null) => <InternetAgora.Provider value={i}><Tela /></InternetAgora.Provider>;
async function escrever(texto = "A impressora não aparece.", i: Internet | null = null) {
  const tela = render(com(i));
  await screen.findByText(/^Vai junto/);
  await userEvent.type(screen.getByLabelText("O que aconteceu?"), texto);
  return tela;
}

describe("Pedir ajuda", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(ponte.prepararPedido).mockResolvedValue(PREPARO);
  });

  it("diz em uma linha o que vai junto, e o botão só acende com uma frase", async () => {
    render(<Tela />);
    expect(await screen.findByText("Vai junto: o nome desta máquina (Notebook de teste) e a versão (2026.12.30.1). Nada além disso.")).toBeInTheDocument();
    expect(screen.getByText("Tire se tiver algo particular aberto.")).toBeInTheDocument();
    expect(mandar()).toHaveAttribute("aria-disabled", "true");
    await userEvent.type(screen.getByLabelText("O que aconteceu?"), "   ");
    expect(mandar()).toHaveAttribute("aria-disabled", "true");
    await userEvent.type(screen.getByLabelText("O que aconteceu?"), "Travou.");
    expect(mandar()).not.toHaveAttribute("aria-disabled");
  });

  it("pela conta da máquina, diz também a conta, porque ela vai", () => {
    expect(vaiJunto({ ...PREPARO, conta: "exemplo" })).toBe("Vai junto: o nome desta máquina (Notebook de teste), a versão (2026.12.30.1) e a conta em uso (exemplo). Nada além disso.");
    expect(vaiJunto({ ...PREPARO, conta: "" })).toBe("Vai junto: o nome desta máquina (Notebook de teste), a versão (2026.12.30.1) e a conta em uso. Nada além disso.");
    expect(vaiJunto({ ...PREPARO, maquina: null })).toBe("Vai junto: a versão (2026.12.30.1). Nada além disso.");
  });

  it("enquanto o retrato não aparece, não manda: a pessoa ainda não viu o que vai", async () => {
    let chegar: (p: PreparoPedido) => void = () => {};
    vi.mocked(ponte.prepararPedido).mockReturnValue(new Promise((r) => { chegar = r; }));
    render(<Tela />);
    await userEvent.type(screen.getByLabelText("O que aconteceu?"), "Travou.");
    await userEvent.click(mandar());
    expect(ponte.enviarPedido).not.toHaveBeenCalled();
    chegar(PREPARO);
    await waitFor(() => expect(mandar()).not.toHaveAttribute("aria-disabled"));
    expect(retrato()).toBeInTheDocument();
  });

  it("manda com o número do retrato que está na tela e mostra que chegou, sem fechar", async () => {
    vi.mocked(ponte.enviarPedido).mockResolvedValue(enviado);
    await escrever();
    await userEvent.click(mandar());
    expect(ponte.enviarPedido).toHaveBeenCalledWith("A impressora não aparece.", 7);
    expect(await screen.findByRole("heading", { name: "Chegou na Novasce." })).toBeInTheDocument();
    expect(screen.getByText("A resposta volta aqui e nos avisos. Pode fechar.")).toBeInTheDocument();
    expect(screen.getByText("Pedido #128")).toBeInTheDocument();
    expect(ponte.fecharJanela).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Ver meus pedidos" }));
    expect(verPedidos).toHaveBeenCalled();
  });

  it("tirar o retrato é um toque: some da tela e não vai", async () => {
    vi.mocked(ponte.enviarPedido).mockResolvedValue(enviado);
    await escrever();
    await userEvent.click(screen.getByRole("button", { name: "Tirar" }));
    expect(retrato()).toBeNull();
    await userEvent.click(mandar());
    expect(ponte.enviarPedido).toHaveBeenCalledWith("A impressora não aparece.", null);
  });

  it("ver grande mostra o retrato inteiro, e fecha com Esc", async () => {
    await escrever();
    await userEvent.click(screen.getByRole("button", { name: "Ver grande" }));
    expect(screen.getByRole("dialog", { name: "O retrato desta tela" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("só diz que chegou depois da resposta", async () => {
    let responder: (r: typeof enviado) => void = () => {};
    vi.mocked(ponte.enviarPedido).mockReturnValue(new Promise((r) => { responder = r; }));
    await escrever();
    await userEvent.click(mandar());
    await userEvent.click(mandar());
    expect(ponte.enviarPedido).toHaveBeenCalledTimes(1);
    expect(screen.getByText("Mandando para a Novasce")).toBeInTheDocument();
    expect(screen.queryByText(/Chegou/)).toBeNull();
    responder(enviado);
    expect(await screen.findByRole("heading", { name: "Chegou na Novasce." })).toBeInTheDocument();
  });

  it("recusado ou com erro: o texto fica, e a linha diz por quê", async () => {
    vi.mocked(ponte.enviarPedido).mockResolvedValueOnce({ tipo: "recusado", numero: null, mensagem: "Texto comprido demais.", id: null }).mockRejectedValueOnce(new Error("x"));
    await escrever();
    await userEvent.click(mandar());
    expect(await screen.findByText("O pedido não entrou. Texto comprido demais.")).toBeInTheDocument();
    expect(screen.getByLabelText("O que aconteceu?")).toHaveValue("A impressora não aparece.");
    await userEvent.click(mandar());
    expect(await screen.findByText(/Veja em Meus pedidos/)).toBeInTheDocument();
  });

  it("sem internet: ficou guardado, e o Tentar agora responde na linha reservada", async () => {
    vi.mocked(ponte.enviarPedido).mockResolvedValue(guardado);
    vi.mocked(ponte.tentarAgora).mockResolvedValueOnce(guardado).mockRejectedValueOnce(new Error("x")).mockResolvedValueOnce(enviado);
    await escrever(undefined, FORA);
    await userEvent.click(mandar());
    expect(await screen.findByRole("heading")).toHaveTextContent("Ficou guardado.");
    expect(screen.getByText("Sem internet")).toBeInTheDocument();
    expect(screen.getByText("O pedido espera nesta máquina e sai sozinho quando ela voltar.")).toBeInTheDocument();
    const linha = document.querySelector(".status")!;
    expect(linha).toHaveTextContent("");
    const tentar = () => userEvent.click(screen.getByRole("button", { name: "Tentar agora" }));
    for (let i = 0; i < 2; i += 1) {
      await tentar();
      await waitFor(() => expect(linha).toHaveTextContent("Ainda não saiu. O pedido continua guardado e sai sozinho."));
    }
    expect(ponte.tentarAgora).toHaveBeenCalledWith("a1");
    await tentar();
    expect(await screen.findByRole("heading", { name: "Chegou na Novasce." })).toBeInTheDocument();
  });

  it("a internet volta: o recibo passa a Chegou sem ninguém tocar", async () => {
    vi.mocked(ponte.enviarPedido).mockResolvedValue(guardado);
    vi.mocked(ponte.tentarAgora).mockResolvedValue(enviado);
    const { rerender } = await escrever(undefined, FORA);
    await userEvent.click(mandar());
    expect(await screen.findByText("Sem internet")).toBeInTheDocument();
    expect(ponte.tentarAgora).not.toHaveBeenCalled();
    rerender(com(TEM));
    expect(await screen.findByRole("heading", { name: "Chegou na Novasce." })).toBeInTheDocument();
    expect(screen.queryByText("Sem internet")).toBeNull();
  });

  it("guardado com a internet de pé não culpa a internet", async () => {
    vi.mocked(ponte.enviarPedido).mockResolvedValue(guardado);
    await escrever(undefined, TEM);
    await userEvent.click(mandar());
    expect(await screen.findByText("O Tenancy não respondeu")).toBeInTheDocument();
    expect(screen.queryByText("Sem internet")).toBeNull();
  });

  it("chamada de novo: retrato novo, texto pela metade fica, e o que a pessoa tirou continua fora", async () => {
    await escrever("Pela metade");
    await userEvent.click(screen.getByRole("button", { name: "Tirar" }));
    vi.mocked(ponte.prepararPedido).mockResolvedValue({ ...PREPARO, retrato: { id: 8, imagem: "data:image/png;base64,BB==" } });
    reabrir();
    await waitFor(() => expect(ponte.prepararPedido).toHaveBeenCalledTimes(2));
    expect(screen.getByLabelText("O que aconteceu?")).toHaveValue("Pela metade");
    expect(retrato()).toBeNull();
    await userEvent.click(await screen.findByRole("button", { name: "Pôr de volta" }));
    vi.mocked(ponte.enviarPedido).mockResolvedValue(enviado);
    await userEvent.click(mandar());
    expect(ponte.enviarPedido).toHaveBeenCalledWith("Pela metade", 8);
  });

  it("falar acrescenta o texto ditado", async () => {
    vi.mocked(ponte.ditarIniciar).mockResolvedValue(undefined);
    vi.mocked(ponte.ditarParar).mockResolvedValue("Não imprime.");
    render(<Tela />);
    await screen.findByText(/^Vai junto/);
    await userEvent.click(screen.getByRole("button", { name: "Falar" }));
    await userEvent.click(await screen.findByRole("button", { name: "Parar e escrever" }));
    await waitFor(() => expect(screen.getByLabelText("O que aconteceu?")).toHaveValue("Não imprime."));
  });
});
