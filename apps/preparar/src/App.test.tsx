import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { api } from "./api";
import { ligarMaquina, NA_REDE, NO_CABO, SENHA_DA_REDE } from "./teste-maquina";

vi.mock("./api", async (original) => {
  const { api, frase } = await original<typeof import("./api")>();
  return { frase, api: Object.fromEntries(Object.keys(api).map((nome) => [nome, vi.fn()])) };
});

/** Pelo texto: o jsdom põe um espaço entre o itálico e a pontuação ao calcular o nome. */
const titulo = (texto: string) => screen.findByText((_, e) => e?.tagName === "H1" && e.textContent === texto, {}, { timeout: 3_000 });
const botao = (nome: string) => screen.getByRole("button", { name: nome });
const SENHA = "cata vento 7";
type Pessoa = ReturnType<typeof userEvent.setup>;

async function escolherPapel(pessoa: Pessoa, nome: string) {
  await titulo("Para que ela serve?");
  await pessoa.click(screen.getByRole("radio", { name: nome }));
  await pessoa.click(botao("Continuar"));
}

async function digitarAConta(pessoa: Pessoa) {
  await pessoa.type(screen.getByLabelText("Senha da pessoa"), SENHA);
  await pessoa.type(screen.getByLabelText("Repita a senha"), SENHA);
  await pessoa.click(botao("Criar a conta"));
}

describe("as quatro perguntas, do notebook apagado ao pronto", () => {
  it("de uma pessoa: papel, rede, código, dono e pronto, sem comando nenhum", async () => {
    const maquina = ligarMaquina();
    const pessoa = userEvent.setup();
    render(<App />);
    await escolherPapel(pessoa, "De uma pessoa");

    await titulo("Qual é a rede?");
    await pessoa.click(await screen.findByRole("radio", { name: "Rede Exemplo" }));
    await pessoa.type(screen.getByLabelText("Senha da rede"), SENHA_DA_REDE);
    await pessoa.click(botao("Conectar"));

    await titulo("Este é o código.");
    expect(await screen.findByText("R7M 2PX")).toBeInTheDocument();
    expect(screen.getByText("Esperando a aprovação. Continua sozinho.")).toBeInTheDocument();
    maquina.diz({ evento: "aprovado", maquina: "m1" });
    expect(await screen.findByText("Aprovada.")).toBeInTheDocument();

    await titulo("De quem ela é?");
    await pessoa.click(await screen.findByRole("radio", { name: /Ana Exemplo/ }));
    await digitarAConta(pessoa);
    await titulo("Tudo pronto");
    await waitFor(() => expect(botao("Reiniciar agora")).toBeEnabled());
    await pessoa.click(botao("Reiniciar agora"));
    expect(maquina.pedidos).toEqual(["papel notebook", "rede", "registrar", "time", "conta ana@exemplo.com", "concluir", "reiniciar"]);
    expect(vi.mocked(api.criarConta)).toHaveBeenCalledWith({ id: "u1", nome: "Ana Exemplo", email: "ana@exemplo.com" }, SENHA);
  });

  it("trabalha sozinha: o cabo pula a rede, a pergunta 4 é o nome e o fim fala do monitor", async () => {
    const maquina = ligarMaquina();
    maquina.rede = NO_CABO;
    const pessoa = userEvent.setup();
    render(<App />);
    await escolherPapel(pessoa, "Trabalha sozinha");
    await titulo("Este é o código.");
    expect(screen.getByText("✓ Rede: cabo")).toBeInTheDocument();
    await screen.findByText("R7M 2PX");
    maquina.diz({ evento: "aprovado", maquina: "m1" });
    await titulo("Que nome ela tem?");
    expect(screen.getByText("O número é a máquina e não muda.")).toBeInTheDocument();
    expect(await screen.findByText("Quem cuida dela: Ana Exemplo. Se ela sumir, quem cuida das máquinas no Tenancy recebe o aviso.")).toBeInTheDocument();
    expect(screen.getByText("Conta própria: ela trabalha com o nome dela, não com o seu.")).toBeInTheDocument();
    expect(botao("Concluir")).toBeDisabled();
    await pessoa.type(screen.getByLabelText("Nome dela"), "Oficina");
    await pessoa.click(botao("Concluir"));
    await titulo("Tudo pronto");
    expect(maquina.pedidos).toEqual(["papel autonoma", "registrar", "nome Oficina", "concluir"]);
    expect(screen.getByText("✓ Nome: Oficina")).toBeInTheDocument();
    expect(screen.getByText("Quando a tela de entrar aparecer, o monitor pode sair.")).toBeInTheDocument();
    expect(screen.getByText(/ela aparece como novasce-autonoma-3f2a\. Se ela sumir/)).toBeInTheDocument();
    expect(maquina.pedidos).not.toContain("sede");
  });

  it("fica na TV: concluir prepara a conta da Sala", async () => {
    const maquina = ligarMaquina({ passo: "dono", papel: "sede", registro: "aprovado", contas: ["ana"] });
    const pessoa = userEvent.setup();
    render(<App />);
    await titulo("Contas pessoais");
    expect(screen.getByText("Contas nesta máquina: ana.")).toBeInTheDocument();
    await pessoa.click(botao("Concluir"));
    await titulo("Tudo pronto");
    expect(maquina.pedidos).toEqual(["time", "sede", "concluir"]);
  });
});

describe("quem escolheu o papel errado volta", () => {
  const voltar = (pessoa: Pessoa) => pessoa.click(botao("Voltar ao começo"));

  it("da rede: a primeira pergunta volta com o papel marcado, e o outro vale", async () => {
    const maquina = ligarMaquina();
    const pessoa = userEvent.setup();
    render(<App />);
    await escolherPapel(pessoa, "Fica na TV");
    await titulo("Qual é a rede?");
    await voltar(pessoa);
    await titulo("Para que ela serve?");
    expect(screen.getByRole("radio", { name: "Fica na TV" })).toBeChecked();
    expect(maquina.disco).toMatchObject({ passo: "papel", registro: null });
    await escolherPapel(pessoa, "De uma pessoa");
    await titulo("Qual é a rede?");
    expect(maquina.disco.papel).toBe("notebook");
  });

  it("do código: o de antes não segue para a pergunta 4, e outro é pedido com o papel certo", async () => {
    const maquina = ligarMaquina({ passo: "registro", papel: "sede" });
    maquina.rede = NO_CABO;
    const pessoa = userEvent.setup();
    render(<App />);
    await screen.findByText("R7M 2PX");
    await voltar(pessoa);
    await escolherPapel(pessoa, "De uma pessoa");
    await screen.findByText("R7M 2PX");
    expect(maquina.pedidos).toEqual(["registrar", "papel notebook", "registrar"]);
    maquina.diz({ evento: "aprovado", maquina: "m2" });
    await titulo("De quem ela é?");
  });

  it("das contas, já aprovada: outro papel pede outro código; o mesmo papel segue com o registro que tem", async () => {
    const maquina = ligarMaquina({ passo: "dono", papel: "sede", registro: "aprovado" });
    maquina.rede = NO_CABO;
    maquina.registrada = true;
    const pessoa = userEvent.setup();
    render(<App />);
    await titulo("Contas pessoais");
    await voltar(pessoa);
    await escolherPapel(pessoa, "Fica na TV");
    expect(await screen.findByText("Aprovada.")).toBeInTheDocument();
    await titulo("Contas pessoais");
    expect(maquina.pedidos).not.toContain("registrar");

    await voltar(pessoa);
    await escolherPapel(pessoa, "De uma pessoa");
    await screen.findByText("R7M 2PX");
    expect(maquina.disco).toMatchObject({ papel: "notebook", passo: "registro", registro: null });
  });
});

/** Desligar: a janela some e só o que foi para o disco sobra. */
describe("desligar em cada pergunta e ligar de novo", () => {
  const ligar = (inicio: Parameters<typeof ligarMaquina>[0]) => {
    const maquina = ligarMaquina(inicio);
    maquina.rede = NA_REDE;
    const tela = render(<App />);
    return { maquina, desligarELigar: () => { tela.unmount(); render(<App />); } };
  };

  it("pergunta 1: volta a ela", async () => {
    const { maquina, desligarELigar } = ligar({});
    const pessoa = userEvent.setup();
    await titulo("Para que ela serve?");
    await pessoa.click(screen.getByRole("radio", { name: "Fica na TV" }));
    desligarELigar();
    await titulo("Para que ela serve?");
    expect(maquina.pedidos).toEqual([]);
  });

  it("pergunta 2: volta à rede sem perguntar o papel de novo", async () => {
    const { maquina, desligarELigar } = ligar({});
    await escolherPapel(userEvent.setup(), "De uma pessoa");
    await titulo("Qual é a rede?");
    desligarELigar();
    await titulo("Qual é a rede?");
    expect(screen.getByText("✓ De uma pessoa")).toBeInTheDocument();
    expect(maquina.pedidos).toEqual(["papel notebook"]);
  });

  it("pergunta 3: volta com um código novo, e a aprovação do código de antes também vale", async () => {
    const { maquina, desligarELigar } = ligar({ passo: "registro", papel: "notebook" });
    await screen.findByText("R7M 2PX");
    desligarELigar();
    await screen.findByText("R7M 2PX");
    expect(maquina.pedidos).toEqual(["registrar", "registrar"]);
    maquina.registrada = true;
    expect(await screen.findByText("Aprovada.", {}, { timeout: 7_000 })).toBeInTheDocument();
    // Desligar com "Aprovada." na tela não pede outro código: fica anotado.
    expect(maquina.disco.registro).toBe("aprovado");
  }, 10_000);

  it("pergunta 4: volta a ela, e com a pessoa escolhida só falta a senha", async () => {
    const { maquina, desligarELigar } = ligar({ passo: "dono", papel: "notebook", registro: "aprovado" });
    await titulo("De quem ela é?");
    // A queda veio com a conta nascendo: a pessoa já estava anotada.
    maquina.disco.pessoa = { id: "u1", nome: "Ana Exemplo", email: "ana@exemplo.com" };
    desligarELigar();
    expect(await screen.findByText("Ana Exemplo")).toBeInTheDocument();
    expect(screen.getByText("A máquina parou antes de terminar a conta. Falta a pessoa digitar a senha dela.")).toBeInTheDocument();
    await digitarAConta(userEvent.setup());
    await titulo("Tudo pronto");
    // A lista do time não se busca de novo: depois do dono, o Tenancy não a abre mais.
    expect(maquina.pedidos).toEqual(["time", "conta ana@exemplo.com", "concluir"]);
  });

  it("a trava que o git largou não prende o Concluir, e o fim diz o que ficou por fazer", async () => {
    const { maquina } = ligar({ passo: "dono", papel: "autonoma", registro: "aprovado" });
    maquina.avisoDoGit = "O nome ficou guardado, mas o autor do git não mudou.";
    await titulo("Que nome ela tem?");
    await userEvent.type(screen.getByLabelText("Nome dela"), "Oficina");
    await userEvent.click(botao("Concluir"));
    await titulo("Tudo pronto");
    expect(screen.getByText("O nome ficou guardado, mas o autor do git não mudou.")).toBeInTheDocument();
    expect(maquina.pedidos).toEqual(["nome Oficina", "concluir"]);
  });

  it("pergunta 4 da que trabalha sozinha: volta ao nome, já com o que foi guardado", async () => {
    const { maquina, desligarELigar } = ligar({ passo: "dono", papel: "autonoma", registro: "aprovado" });
    const pessoa = userEvent.setup();
    await titulo("Que nome ela tem?");
    await pessoa.type(screen.getByLabelText("Nome dela"), "Oficina");
    await pessoa.type(screen.getByLabelText("E-mail dela, se já tiver"), "maquina@exemplo.com");
    // O nome chegou ao disco, e a queda veio antes de a tela seguir.
    maquina.disco.conta = { nome: "Oficina", email: "maquina@exemplo.com" };
    desligarELigar();
    await titulo("Que nome ela tem?");
    expect(screen.getByLabelText("Nome dela")).toHaveValue("Oficina");
    await pessoa.click(botao("Concluir"));
    await titulo("Tudo pronto");
    expect(maquina.pedidos).toEqual(["nome Oficina maquina@exemplo.com", "concluir"]);
  });

  it("tudo pronto: volta a ele, e só reinicia depois de marcar a máquina", async () => {
    const { maquina, desligarELigar } = ligar({ passo: "pronto", papel: "notebook", registro: "aprovado", contas: ["ana"] });
    await titulo("Tudo pronto");
    vi.mocked(api.concluir).mockRejectedValueOnce("A senha de administrador não foi aceita, ou o pedido foi cancelado.");
    desligarELigar();
    await screen.findByText(/A senha de administrador não foi aceita/);
    expect(screen.queryByRole("button", { name: "Reiniciar agora" })).toBeNull();
    await userEvent.setup().click(botao("Tentar de novo"));
    await waitFor(() => expect(botao("Reiniciar agora")).toBeEnabled());
    expect(maquina.pedidos).not.toContain("reiniciar");
  });
});
