import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { CAMINHO_DA_CHAVE, Fim } from "./Fim";
import * as ponte from "./ponte";
import { estadoDeTeste } from "./teste-dados";

vi.mock("./ponte");

const estado = { ...estadoDeTeste, tela: "fim" as const, passosFeitos: 3, ias: ["claude"], iasInstaladas: ["claude"], descobertas: { falou: true, pediuAjuda: false, achouNota: false, trocouAtalho: false } };
const nada = async () => null;
const ligar = (nome: string) => screen.getByRole("button", { name: `Ligar: ${nome}` });

beforeEach(() => {
  vi.resetAllMocks();
  for (const f of [ponte.googleConectar, ponte.abrirBitwarden, ponte.vozTestar, ponte.iaLigarTenancy]) vi.mocked(f).mockResolvedValue();
});

describe("fim do Começar", () => {
  it("quatro opcionais, cada um com o seu Ligar, a IA por último, e um botão principal", async () => {
    render(<Fim estado={estado} atualizar={nada} escolherIa={() => {}} />);
    expect(screen.getByRole("heading")).toHaveTextContent("Pronto. É sua.");
    expect(screen.getAllByRole("button", { name: /^Ligar: / }).map((b) => b.getAttribute("aria-label"))).toEqual(["Ligar: Documentos na nuvem", "Ligar: As suas senhas", "Ligar: Falar em vez de digitar", "Ligar: A IA dentro do Tenancy"]);
    expect(document.querySelectorAll(".nv-botao--primario")).toHaveLength(1);
    expect(screen.getByText(/Falou pela primeira vez/)).toBeInTheDocument();
    expect(ponte.fimVisto).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole("button", { name: "Abrir a mesa" }));
    expect(ponte.fechar).toHaveBeenCalled();
  });

  it("cada Ligar chama o que promete e diz o que houve", async () => {
    render(<Fim estado={estado} atualizar={nada} escolherIa={() => {}} />);
    await userEvent.click(ligar("Falar em vez de digitar"));
    expect(await screen.findByText("Pode testar: fale na janela que abriu.")).toBeInTheDocument();
    await userEvent.click(ligar("As suas senhas"));
    expect(await screen.findByText("O Bitwarden abriu. Crie a sua conta nele.")).toBeInTheDocument();
  });

  it("Google que falha diz e deixa tentar de novo", async () => {
    vi.mocked(ponte.googleConectar).mockRejectedValueOnce({ tipo: "recusado", mensagem: "O Google não devolveu a autorização. Nada foi conectado." });
    render(<Fim estado={estado} atualizar={nada} escolherIa={() => {}} />);
    await userEvent.click(ligar("Documentos na nuvem"));
    expect(await screen.findByText("O Google não devolveu a autorização. Nada foi conectado.")).toBeInTheDocument();
    await userEvent.click(ligar("Documentos na nuvem"));
    expect(await screen.findByText("Ligado.")).toBeInTheDocument();
  });

  it("ligar o Claude: a chave não aparece na tela, some quando liga e fica se falhar", async () => {
    vi.mocked(ponte.iaLigarTenancy).mockRejectedValueOnce({ tipo: "recusado", mensagem: "A IA não foi ligada ao Tenancy." });
    render(<Fim estado={estado} atualizar={nada} escolherIa={() => {}} />);
    await userEvent.click(ligar("A IA dentro do Tenancy"));
    await userEvent.click(screen.getByRole("button", { name: "Criar a chave no Tenancy" }));
    expect(CAMINHO_DA_CHAVE).toBe("/ia?tab=chaves");
    expect(ponte.abrirTenancy).toHaveBeenCalledWith("/ia?tab=chaves");
    const campo = screen.getByLabelText("Chave de IA do Tenancy");
    expect(campo).toHaveAttribute("type", "password");
    await userEvent.type(campo, "chave-de-teste");
    await userEvent.click(screen.getByRole("button", { name: "Ligar o Claude" }));
    expect(await screen.findByText("A IA não foi ligada ao Tenancy.")).toBeInTheDocument();
    expect(campo).toHaveValue("chave-de-teste");
    await userEvent.click(screen.getByRole("button", { name: "Ligar o Claude" }));
    expect(await screen.findByText("Ligado. O Claude já enxerga o seu Tenancy.")).toBeInTheDocument();
    expect(ponte.iaLigarTenancy).toHaveBeenLastCalledWith("claude", "chave-de-teste");
    expect(campo).toHaveValue("");
  });

  it("sem o Claude instalado, o Ligar leva à escolha da IA", async () => {
    const escolher = vi.fn();
    render(<Fim estado={{ ...estado, ias: [], iasInstaladas: [] }} atualizar={nada} escolherIa={escolher} />);
    await userEvent.click(ligar("A IA dentro do Tenancy"));
    expect(escolher).toHaveBeenCalled();
  });

  it("reabrir mostra o que já está ligado", () => {
    render(<Fim estado={{ ...estado, googleConectado: true, claudeLigado: true }} atualizar={nada} escolherIa={() => {}} />);
    expect(screen.getAllByText("Ligado.")).toHaveLength(2);
    expect(ligar("Documentos na nuvem")).toHaveAttribute("aria-disabled", "true");
  });

  it("Meu dia vem marcado e desliga", async () => {
    render(<Fim estado={estado} atualizar={nada} escolherIa={() => {}} />);
    const caixa = screen.getByRole("checkbox", { name: /Abrir o Meu dia ao chegar de manhã/ });
    expect(caixa).toBeChecked();
    await userEvent.click(caixa);
    expect(ponte.manhaDefinir).toHaveBeenCalledWith(false);
  });
});
