import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import * as ponte from "./ponte";
import type { ItemPasta, Marca, Nota, Pasta } from "./tipos";

vi.mock("./ponte");

const NOTA = "reuniões/Pauta.md";
const item = (caminho: string, marca: Marca, ePasta = false): ItemPasta => ({ caminho, nome: caminho.split("/").pop()!, dentroDe: caminho.includes("/") ? caminho.split("/")[0]! : null, ePasta, marca });
const pasta = (frase: string, itens: ItemPasta[], extra: Partial<Pasta> = {}): Pasta => ({ existe: true, foraDaLista: 0, frase, itens, ...extra });
const BRAIN = pasta("Uma nota do Brain tem duas versões. Ela espera você, sem pressa.", [item(NOTA, "duas-versoes"), item("reuniões", "duas-versoes", true), item("Plano.md", "salvo")]);
const versao = (caminho: string, titulo: string, linha: string | null) => ({ caminho, hash: `h-${titulo}`, titulo, quando: new Date().setHours(14, 2, 0, 0), linha, falta: null, mais: 0, daParaLer: true });
const DUAS: Nota = { caminho: NOTA, versoes: [versao("reuniões/Pauta (meu).md", "A deste computador", "impressa"), versao(NOTA, "A do celular", "no computador")] };
const VISTAS = DUAS.versoes.map(({ caminho, hash }) => ({ caminho, hash }));

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(ponte.movimento).mockResolvedValue(1);
  vi.mocked(ponte.aoPedirPergunta).mockReturnValue(() => undefined);
  vi.mocked(ponte.perguntaInicial).mockResolvedValue(null);
  vi.mocked(ponte.pastaLer).mockResolvedValue(BRAIN);
  vi.mocked(ponte.notaLer).mockResolvedValue(DUAS);
  vi.mocked(ponte.notaEscolher).mockResolvedValue();
  vi.mocked(ponte.abrir).mockResolvedValue();
  vi.mocked(ponte.abrirComecar).mockResolvedValue();
});

const pe = () => screen.getByRole("contentinfo");
const linha = (nome: RegExp) => screen.findByRole("button", { name: nome });
const naPergunta = async () => {
  vi.mocked(ponte.perguntaInicial).mockResolvedValue(NOTA);
  const tela = render(<App />);
  await screen.findByRole("heading", { level: 2, name: "A do celular" });
  return tela;
};

describe("as quatro pastas", () => {
  it("cada item diz o seu estado, e embaixo fica uma frase", async () => {
    render(<App />);
    expect(await linha(/Plano\.md/)).toHaveTextContent("Salvo");
    expect(pe()).toHaveTextContent(BRAIN.frase);
    for (const [nome, frase] of [["Espaços", "Os espaços estão no GitHub."], ["Documentos", "Subindo 1 arquivo."], ["Downloads", "Downloads não vai para a nuvem."]] as const) {
      vi.mocked(ponte.pastaLer).mockResolvedValue(pasta(frase, [item("x", "so-aqui")]));
      await userEvent.click(screen.getByRole("button", { name: nome }));
      expect(await within(pe()).findByText(frase)).toBeInTheDocument();
      expect(screen.queryByText("Plano.md")).toBeNull();
    }
    expect(vi.mocked(ponte.pastaLer).mock.calls.map((c) => c[0])).toEqual(["brain", "espacos", "documentos", "downloads"]);
  });

  it("tocar num item mostra em Arquivos; só a nota com duas versões abre a pergunta", async () => {
    render(<App />);
    await userEvent.click(await linha(/Plano\.md/));
    await userEvent.click(await linha(/^reuniões/));
    expect(vi.mocked(ponte.abrir).mock.calls).toEqual([["brain", ["Plano.md"]], ["brain", ["reuniões"]]]);
    await userEvent.click(await linha(/Pauta\.md/));
    expect(await screen.findByRole("heading", { level: 1 })).toHaveTextContent("Qual fica?");
  });

  it("documento com duas versões abre em Arquivos, e não na pergunta do brain", async () => {
    render(<App />);
    await linha(/Plano/);
    vi.mocked(ponte.pastaLer).mockResolvedValue(pasta("f", [item("rel.pdf", "duas-versoes")]));
    await userEvent.click(screen.getByRole("button", { name: "Documentos" }));
    await userEvent.click(await linha(/rel\.pdf/));
    expect(ponte.abrir).toHaveBeenCalledWith("documentos", ["rel.pdf"]);
    expect(ponte.notaLer).not.toHaveBeenCalled();
  });

  it("sem resposta não diz Salvo: mostra a falha e deixa tentar de novo", async () => {
    vi.mocked(ponte.pastaLer).mockRejectedValueOnce({ tipo: "nao-deu", mensagem: "Não respondeu." });
    render(<App />);
    expect(await screen.findByText("Não respondeu.")).toBeInTheDocument();
    expect(pe()).toHaveTextContent("Não sei o que está salvo agora.");
    expect(screen.queryByText("Salvo")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    expect(await linha(/Plano\.md/)).toBeInTheDocument();
  });

  it("a leitura que falha depois de uma boa tira a frase de antes", async () => {
    render(<App />);
    await linha(/Plano/);
    vi.mocked(ponte.pastaLer).mockRejectedValue({ tipo: "nao-deu", mensagem: "Caiu." });
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(await within(pe()).findByText("Não sei o que está salvo agora.")).toBeInTheDocument();
  });

  it("sem brain, a tela leva ao Começar", async () => {
    vi.mocked(ponte.pastaLer).mockResolvedValue(pasta("O brain ainda não foi criado. Abra o Começar.", [], { existe: false }));
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Abrir o Começar" }));
    expect(ponte.abrirComecar).toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Abrir a pasta" })).toBeDisabled();
  });
});

describe("Qual fica?", () => {
  it("um toque escolhe, com o que a tela mostrava, e a lista volta dizendo o que ficou", async () => {
    await naPergunta();
    expect(pe()).toHaveTextContent("A outra continua no histórico do brain.");
    expect(screen.getAllByText("Mudou às 14:02")).toHaveLength(2);
    await userEvent.click(screen.getByRole("button", { name: "Fica a do celular" }));
    expect(ponte.notaEscolher).toHaveBeenCalledWith(NOTA, VISTAS, { tipo: "fica", caminho: NOTA });
    expect(await within(pe()).findByText("Pronto. Ficou a do celular. A outra continua no histórico do brain.")).toBeInTheDocument();
  });

  it("as duas viram duas notas", async () => {
    await naPergunta();
    await userEvent.click(screen.getByRole("button", { name: "As duas" }));
    expect(ponte.notaEscolher).toHaveBeenCalledWith(NOTA, VISTAS, { tipo: "todas" });
    expect(await within(pe()).findByText("Pronto. As duas viram duas notas, lado a lado.")).toBeInTheDocument();
  });

  it("dois toques seguidos são uma escolha só", async () => {
    let soltar = () => undefined as void;
    vi.mocked(ponte.notaEscolher).mockReturnValue(new Promise((r) => { soltar = () => r(); }));
    await naPergunta();
    await userEvent.click(screen.getByRole("button", { name: "Fica a deste computador" }));
    await userEvent.click(screen.getByRole("button", { name: "Fica a do celular" }));
    await userEvent.click(screen.getByRole("button", { name: "As duas" }));
    expect(ponte.notaEscolher).toHaveBeenCalledTimes(1);
    await act(async () => soltar());
  });

  it("se a nota mudou enquanto a pessoa escolhia, a tela diz, lê de novo e a próxima escolha vale", async () => {
    vi.mocked(ponte.notaEscolher).mockRejectedValueOnce({ tipo: "mudou", mensagem: "A nota mudou agora há pouco." });
    await naPergunta();
    const nova: Nota = { ...DUAS, versoes: [DUAS.versoes[0]!, { ...DUAS.versoes[1]!, hash: "novo", linha: "na sala" }] };
    vi.mocked(ponte.notaLer).mockResolvedValue(nova);
    await userEvent.click(screen.getByRole("button", { name: "Fica a do celular" }));
    expect(await within(pe()).findByText("A nota mudou agora há pouco.")).toBeInTheDocument();
    expect(await screen.findByText("na sala")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Fica a do celular" }));
    expect(vi.mocked(ponte.notaEscolher).mock.calls[1]![1][1]).toEqual({ caminho: NOTA, hash: "novo" });
  });

  it("o texto da nota é só texto", async () => {
    const maldosa = '<img src=x onerror="alert(1)"> [clique](javascript:alert(1)) https://exemplo.invalid $(reboot)';
    vi.mocked(ponte.notaLer).mockResolvedValue({ ...DUAS, versoes: [versao(NOTA, "A do celular", maldosa), DUAS.versoes[0]!] });
    const { container } = await naPergunta();
    expect(screen.getByText(maldosa)).toBeInTheDocument();
    expect(container.querySelectorAll("a, img, script, iframe")).toHaveLength(0);
  });

  it("três versões aparecem as três", async () => {
    vi.mocked(ponte.notaLer).mockResolvedValue({ ...DUAS, versoes: [...DUAS.versoes, { ...versao("c.md", "A da sede", null), falta: "quarta" }] });
    await naPergunta();
    expect(screen.getAllByRole("button", { name: /^Fica / })).toHaveLength(3);
    expect(screen.getByRole("button", { name: "As três" })).toBeInTheDocument();
    expect(screen.getByText("Nesta falta a linha").nextSibling).toHaveTextContent("quarta");
    expect(pe()).toHaveTextContent("As outras continuam no histórico do brain.");
  });

  it("resolvida em outro lugar, volta para a lista; decidir depois não mexe em nada", async () => {
    vi.mocked(ponte.notaLer).mockResolvedValue(null);
    vi.mocked(ponte.perguntaInicial).mockResolvedValue(NOTA);
    const tela = render(<App />);
    expect(await screen.findByText("Esta nota já tem uma versão só.")).toBeInTheDocument();
    expect(await linha(/Plano/)).toBeInTheDocument();
    tela.unmount();
    vi.mocked(ponte.notaLer).mockResolvedValue(DUAS);
    await naPergunta();
    await userEvent.click(screen.getByRole("button", { name: "Decidir depois" }));
    expect(await linha(/Plano/)).toBeInTheDocument();
    expect(ponte.notaEscolher).not.toHaveBeenCalled();
  });

  it("o sinal da barra leva à pergunta com a janela já aberta", async () => {
    let tocar = () => undefined as void;
    vi.mocked(ponte.aoPedirPergunta).mockImplementation((f) => { tocar = f; return () => undefined; });
    render(<App />);
    await userEvent.click(screen.getByRole("button", { name: "Downloads" }));
    vi.mocked(ponte.perguntaInicial).mockResolvedValue(NOTA);
    act(() => tocar());
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Qual fica?"));
    expect(screen.getByRole("button", { name: "Brain" })).toHaveAttribute("aria-current", "page");
  });
});
