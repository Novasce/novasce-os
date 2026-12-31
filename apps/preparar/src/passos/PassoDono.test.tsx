import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { lerSenha, PassoDono } from "./PassoDono";

vi.mock("../api", async (original) => ({
  ...(await original<typeof import("../api")>()),
  api: { listarTime: vi.fn(), criarConta: vi.fn(), prepararSede: vi.fn(), trocarPessoa: vi.fn() },
}));

const falso = vi.mocked(api);
const SENHA = "cata vento 7";

async function digitarSenha(pessoa: ReturnType<typeof userEvent.setup>, senha = SENHA, repetida = senha) {
  await pessoa.type(screen.getByLabelText("Senha da pessoa"), senha);
  await pessoa.type(screen.getByLabelText("Repita a senha"), repetida);
}

beforeEach(() => {
  vi.resetAllMocks();
  falso.listarTime.mockResolvedValue([{ id: "u1", name: "Ana Exemplo", email: "ana@exemplo.com", role: "DEV" }]);
  falso.criarConta.mockResolvedValue("ana");
  falso.prepararSede.mockResolvedValue(undefined);
});

describe("De quem é", () => {
  it("no notebook, escolhe da lista, cria a conta e grava o dono", async () => {
    const despachar = vi.fn();
    const pessoa = userEvent.setup();
    render(<PassoDono papel="notebook" registrado pessoaDeAntes={null} contas={[]} despachar={despachar} />);
    await pessoa.click(await screen.findByRole("radio", { name: /Ana Exemplo/ }));
    await digitarSenha(pessoa);
    await pessoa.click(screen.getByRole("button", { name: "Criar a conta" }));
    expect(falso.criarConta).toHaveBeenCalledWith({ id: "u1", nome: "Ana Exemplo", email: "ana@exemplo.com" }, SENHA);
    await waitFor(() => expect(despachar).toHaveBeenCalledWith({ tipo: "conta-criada", login: "ana" }));
  });

  it("na TV, a conta não tem dono e Concluir prepara a conta Sede", async () => {
    const despachar = vi.fn();
    const pessoa = userEvent.setup();
    render(<PassoDono papel="sede" registrado pessoaDeAntes={null} contas={["bia"]} despachar={despachar} />);
    expect(screen.getByText("Contas nesta máquina: bia.")).toBeInTheDocument();
    await pessoa.click(await screen.findByRole("radio", { name: /Ana Exemplo/ }));
    await digitarSenha(pessoa);
    await pessoa.click(screen.getByRole("button", { name: "Criar a conta" }));
    expect(falso.criarConta).toHaveBeenCalledWith({ id: null, nome: "Ana Exemplo", email: "ana@exemplo.com" }, SENHA);
    // Depois de criar, a senha some da tela.
    await waitFor(() => expect(screen.getByLabelText("Senha da pessoa")).toHaveValue(""));
    await waitFor(() => expect(despachar).toHaveBeenCalledWith({ tipo: "conta-criada", login: "ana" }));
    await pessoa.click(screen.getByRole("button", { name: "Concluir" }));
    expect(falso.prepararSede).toHaveBeenCalled();
    await waitFor(() => expect(despachar).toHaveBeenCalledWith({ tipo: "concluir" }));
  });

  it("sem a senha, ou com as duas diferentes, não cria a conta", async () => {
    const pessoa = userEvent.setup();
    render(<PassoDono papel="sede" registrado pessoaDeAntes={null} contas={[]} despachar={vi.fn()} />);
    await pessoa.click(await screen.findByRole("radio", { name: /Ana Exemplo/ }));
    const criar = screen.getByRole("button", { name: "Criar a conta" });
    expect(criar).toBeDisabled();
    await digitarSenha(pessoa, SENHA, "outra senha");
    expect(criar).toBeDisabled();
    expect(screen.getByText("As duas senhas não batem.")).toBeInTheDocument();
    expect(screen.getByLabelText("Senha da pessoa")).toHaveAttribute("type", "password");
  });

  it("a senha pede o mínimo e as duas iguais", () => {
    expect(lerSenha("", "")).toEqual({ pronta: false, aviso: "" });
    expect(lerSenha("1234567", "1234567").pronta).toBe(false);
    expect(lerSenha("12345678", "12345678")).toEqual({ pronta: true, aviso: "" });
    expect(lerSenha("12345678", "1234")).toEqual({ pronta: false, aviso: "As duas senhas não batem." });
  });

  it("com a pessoa de antes, só falta a senha; se for outra, volta a perguntar", async () => {
    const despachar = vi.fn();
    const pessoa = userEvent.setup();
    const ana = { id: "u1", nome: "Ana Exemplo", email: "ana@exemplo.com" };
    render(<PassoDono papel="notebook" registrado pessoaDeAntes={ana} contas={[]} despachar={despachar} />);
    expect(screen.queryByRole("radio")).toBeNull();
    expect(falso.listarTime).not.toHaveBeenCalled();
    await digitarSenha(pessoa);
    await pessoa.click(screen.getByRole("button", { name: "Criar a conta" }));
    expect(falso.criarConta).toHaveBeenCalledWith(ana, SENHA);
    await pessoa.click(screen.getByRole("button", { name: "É outra pessoa" }));
    await waitFor(() => expect(despachar).toHaveBeenCalledWith({ tipo: "outra-pessoa" }));
    expect(falso.trocarPessoa).toHaveBeenCalled();
  });

  it("a máquina de uma pessoa só segue sem criar conta quando já existe uma", async () => {
    const { rerender } = render(<PassoDono papel="notebook" registrado={false} pessoaDeAntes={null} contas={[]} despachar={vi.fn()} />);
    expect(screen.queryByRole("button", { name: "Seguir sem criar outra" })).toBeNull();
    rerender(<PassoDono papel="notebook" registrado={false} pessoaDeAntes={null} contas={["ana"]} despachar={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Seguir sem criar outra" })).toBeEnabled();
  });

  it("sem registro, pede nome e e-mail", () => {
    render(<PassoDono papel="notebook" registrado={false} pessoaDeAntes={null} contas={[]} despachar={vi.fn()} />);
    expect(screen.getByLabelText("Nome completo")).toBeInTheDocument();
    expect(falso.listarTime).not.toHaveBeenCalled();
  });
});
