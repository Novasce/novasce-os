import { InternetAgora } from "@novasce/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { oQueFalta, Passo3, rotuloTrazer } from "./Passo3";
import * as ponte from "./ponte";
import { estadoDeTeste, FORA, TEM } from "./teste-dados";
import type { EstadoTela } from "./tipos";

vi.mock("./ponte");

const inicio: EstadoTela = {
  ...estadoDeTeste, tela: "passo3", passosFeitos: 2,
  espacos: [
    { slug: "studio", nome: "Studio", descricao: "todo o time participa", estado: "trazer" },
    { slug: "food", nome: "Food", descricao: "não é do seu setor no Tenancy", estado: "fora" },
  ],
};

/** O que fica guardado na máquina, e o App que o lê. */
let guardado: EstadoTela;
function Casa({ aoTerminar = () => {} }: { aoTerminar?: () => void }) {
  const [estado, setEstado] = useState(guardado);
  return <Passo3 estado={estado} atualizar={async () => { setEstado(guardado); return guardado; }} aoTerminar={aoTerminar} />;
}
const botao = (name: string | RegExp) => screen.getByRole("button", { name });

beforeEach(() => {
  vi.resetAllMocks();
  guardado = inicio;
  vi.mocked(ponte.githubIniciar).mockResolvedValue({ codigo: "4C2D-9KQX", url: "https://github.com/login/device", intervalo: 0.01 });
  vi.mocked(ponte.githubEsperar).mockImplementation(async () => { guardado = { ...guardado, githubLogin: "luan" }; return "pronto"; });
  vi.mocked(ponte.brainCriar).mockImplementation(async () => { guardado = { ...guardado, brainRepo: "luan-brain" }; return "modelo"; });
  vi.mocked(ponte.espacosTrazer).mockImplementation(async () => { guardado = { ...guardado, espacos: guardado.espacos.map((e) => (e.estado === "trazer" ? { ...e, estado: "trazido" as const } : e)) }; });
  vi.mocked(ponte.espacosAgoraNao).mockResolvedValue();
});

describe("passo 3", () => {
  it("um botão faz tudo, contando o andamento, com os espaços já marcados", async () => {
    let aprovar = () => {}, soltarBrain = () => {}, soltarEspacos = () => {};
    const pronto = vi.mocked(ponte.githubEsperar).getMockImplementation()!;
    const criar = vi.mocked(ponte.brainCriar).getMockImplementation()!, trazer = vi.mocked(ponte.espacosTrazer).getMockImplementation()!;
    vi.mocked(ponte.brainCriar).mockImplementation(async () => { await new Promise<void>((r) => (soltarBrain = r)); return criar(); });
    vi.mocked(ponte.espacosTrazer).mockImplementation(async (s, k) => { await new Promise<void>((r) => (soltarEspacos = r)); return trazer(s, k); });
    vi.mocked(ponte.githubEsperar).mockImplementation(async () => { await new Promise<void>((r) => (aprovar = r)); return pronto(); });
    const fim = vi.fn();
    render(<Casa aoTerminar={fim} />);
    expect(ponte.githubIniciar).not.toHaveBeenCalled();
    expect(botao(/Studio/)).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(botao("Conectar o GitHub e criar"));
    expect(await screen.findByText("4C2D-9KQX")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("1 de 3: esperando você aprovar no navegador.");
    await vi.waitFor(() => expect(ponte.githubEsperar).toHaveBeenCalled());
    aprovar();
    expect(await screen.findByText("2 de 3: criando o seu brain no GitHub e trazendo para cá.")).toBeInTheDocument();
    soltarBrain();
    expect(await screen.findByText("3 de 3: trazendo o Studio.")).toBeInTheDocument();
    soltarEspacos();
    expect(await screen.findByText("Feito. As suas notas estão na pasta Brain, e os espaços, na pasta Espaços.")).toBeInTheDocument();
    expect(ponte.espacosTrazer).toHaveBeenCalledWith(["studio"], false);
    expect(fim).not.toHaveBeenCalled();
    await userEvent.click(botao("Continuar"));
    expect(fim).toHaveBeenCalledTimes(1);
  });

  it("GitHub recusado: diz, e outro código termina o passo", async () => {
    vi.mocked(ponte.githubEsperar).mockRejectedValueOnce({ tipo: "recusado", mensagem: "A conexão foi recusada no GitHub. Nada foi conectado." });
    render(<Casa />);
    await userEvent.click(botao("Conectar o GitHub e criar"));
    expect(await screen.findByText("A conexão foi recusada no GitHub. Nada foi conectado.")).toBeInTheDocument();
    expect(ponte.brainCriar).not.toHaveBeenCalled();
    await userEvent.click(botao("Pedir outro código"));
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
  });

  it("rede que cai na aprovação: o código continua e o passo termina quando ela volta", async () => {
    vi.mocked(ponte.githubEsperar).mockRejectedValueOnce({ tipo: "sem-internet", mensagem: "Sem internet." });
    render(<Casa />);
    await userEvent.click(botao("Conectar o GitHub e criar"));
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(ponte.githubIniciar).toHaveBeenCalledTimes(1);
  });

  it("brain que não chegou: tentar de novo não pede o GitHub outra vez", async () => {
    vi.mocked(ponte.brainCriar).mockRejectedValueOnce({ tipo: "sem-internet", mensagem: "A internet caiu antes de o brain chegar a este computador." });
    render(<Casa />);
    await userEvent.click(botao("Conectar o GitHub e criar"));
    expect(await screen.findByText(/A internet caiu antes de o brain/)).toBeInTheDocument();
    await userEvent.click(botao("Tentar de novo"));
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(ponte.githubIniciar).toHaveBeenCalledTimes(1);
  });

  it("a internet cai ao criar o brain: na volta termina sozinho, sem pedir o GitHub de novo", async () => {
    vi.mocked(ponte.brainCriar).mockRejectedValueOnce({ tipo: "sem-internet", mensagem: "A internet caiu antes de o brain chegar a este computador. O que já foi feito está guardado." });
    const { rerender } = render(<InternetAgora.Provider value={TEM}><Casa /></InternetAgora.Provider>);
    await userEvent.click(botao("Conectar o GitHub e criar"));
    await screen.findByText(/A internet caiu antes de o brain/);
    rerender(<InternetAgora.Provider value={FORA}><Casa /></InternetAgora.Provider>);
    expect(await screen.findByText(/Continua sozinho quando ela voltar/)).toBeInTheDocument();
    expect(ponte.brainCriar).toHaveBeenCalledTimes(1);
    rerender(<InternetAgora.Provider value={TEM}><Casa /></InternetAgora.Provider>);
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(ponte.brainCriar).toHaveBeenCalledTimes(2);
    expect(ponte.githubIniciar).toHaveBeenCalledTimes(1);
  });

  it("espaço sem acesso: o brain fica, dá para tentar de novo ou seguir sem ele", async () => {
    vi.mocked(ponte.espacosTrazer).mockRejectedValue({ tipo: "sem-permissao", mensagem: "O Studio não veio: a sua conta do GitHub ainda não tem acesso a ele." });
    const fim = vi.fn();
    render(<Casa aoTerminar={fim} />);
    await userEvent.click(botao("Conectar o GitHub e criar"));
    expect(await screen.findByText(/O Studio não veio/)).toBeInTheDocument();
    await userEvent.click(botao("Tentar de novo"));
    await screen.findByText(/O Studio não veio/);
    expect(ponte.brainCriar).toHaveBeenCalledTimes(1);
    await userEvent.click(await screen.findByRole("button", { name: "Seguir sem os espaços" }));
    expect(ponte.espacosAgoraNao).toHaveBeenCalled();
    expect(fim).toHaveBeenCalled();
  });

  it("conexão do GitHub que não vale mais volta a pedir o código", async () => {
    guardado = { ...inicio, githubLogin: "luan" };
    vi.mocked(ponte.brainCriar).mockImplementationOnce(async () => { guardado = { ...guardado, githubLogin: null }; throw { tipo: "recusado", mensagem: "Conecte de novo." }; });
    render(<Casa />);
    await userEvent.click(botao("Criar o meu brain"));
    await userEvent.click(await screen.findByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByRole("button", { name: "Continuar" })).toBeInTheDocument();
    expect(ponte.githubIniciar).toHaveBeenCalledTimes(1);
  });

  it("o clique responde na hora e o segundo não repete nada", async () => {
    vi.mocked(ponte.githubEsperar).mockResolvedValue("pendente");
    render(<Passo3 estado={inicio} atualizar={() => new Promise(() => {})} aoTerminar={() => {}} />);
    await userEvent.dblClick(botao("Conectar o GitHub e criar"));
    expect(screen.getByRole("status")).toHaveTextContent("1 de 3: pedindo um código ao GitHub.");
    expect(botao("Conectar o GitHub e criar")).toHaveAttribute("aria-disabled", "true");
  });

  it("reabrir com o brain pronto só traz os espaços; desmarcar tudo segue sem eles", async () => {
    guardado = { ...inicio, tela: "espacos", githubLogin: "luan", brainRepo: "luan-brain" };
    render(<Casa />);
    expect(botao("Trazer os espaços")).toBeInTheDocument();
    await userEvent.click(botao(/todo o time participa/));
    await userEvent.click(botao("Continuar"));
    expect(await screen.findByText(/^Feito\./)).toBeInTheDocument();
    expect(ponte.espacosAgoraNao).toHaveBeenCalled();
    for (const f of [ponte.githubIniciar, ponte.brainCriar, ponte.espacosTrazer]) expect(f).not.toHaveBeenCalled();
  });

  it("sem OAuth App explica e oferece pular", async () => {
    guardado = { ...inicio, githubConfigurado: false };
    render(<Casa />);
    expect(screen.getByText("O GitHub ainda não foi ligado ao Novasce OS pela Novasce.")).toBeInTheDocument();
    await userEvent.click(botao("Pular por agora"));
    expect(ponte.fechar).toHaveBeenCalled();
  });

  it("o que falta sai do que já foi feito", () => {
    expect(oQueFalta(inicio, true)).toEqual(["conectar", "criar", "trazer"]);
    expect(oQueFalta({ ...inicio, githubLogin: "luan" }, false)).toEqual(["criar"]);
    expect([rotuloTrazer(2, true), rotuloTrazer(1, false), rotuloTrazer(0, true), rotuloTrazer(0, false)]).toEqual(["Trazer os espaços e o kit", "Trazer os espaços", "Trazer o kit", "Continuar"]);
  });
});
