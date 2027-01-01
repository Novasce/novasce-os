import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { PassoNome } from "./PassoNome";

vi.mock("../api", async (original) => ({
  ...(await original<typeof import("../api")>()),
  api: { quemCuida: vi.fn(), guardarNome: vi.fn() },
}));
const falso = vi.mocked(api);
const VAZIA = { nome: "", email: "" };

beforeEach(() => {
  vi.resetAllMocks();
  falso.quemCuida.mockResolvedValue({ cuida: { tipo: "ninguem" }, noTenancy: "novasce-autonoma-3f2a" });
  falso.guardarNome.mockResolvedValue(undefined);
});
const abrir = (conta = VAZIA, contas: string[] = []) => {
  const despachar = vi.fn();
  render(<PassoNome numero="novasce-autonoma-3f2a" conta={conta} contas={contas} despachar={despachar} />);
  return despachar;
};

describe("Que nome ela tem?", () => {
  it("o e-mail é opcional e o número da máquina fica à vista", async () => {
    const despachar = abrir();
    expect(screen.getByText("novasce-autonoma-3f2a")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Nome dela"), " Oficina ");
    await userEvent.click(screen.getByRole("button", { name: "Concluir" }));
    const conta = { nome: "Oficina", email: "" };
    expect(falso.guardarNome).toHaveBeenCalledWith(conta);
    await waitFor(() => expect(despachar).toHaveBeenCalledWith({ tipo: "nome-guardado", conta }));
  });

  it("quando não guarda, diz por quê, mantém o que foi digitado e deixa tentar de novo", async () => {
    falso.guardarNome.mockRejectedValueOnce({ tipo: "nao-deu", mensagem: "O nome ficou guardado, mas o autor do git não mudou. Tente de novo." });
    const despachar = abrir({ nome: "Oficina", email: "maquina@exemplo.com" });
    await userEvent.click(screen.getByRole("button", { name: "Concluir" }));
    expect(await screen.findByText(/o autor do git não mudou\. Tente de novo/)).toBeInTheDocument();
    expect(despachar).not.toHaveBeenCalled();
    expect(screen.getByLabelText("E-mail dela, se já tiver")).toHaveValue("maquina@exemplo.com");
    await userEvent.click(screen.getByRole("button", { name: "Concluir" }));
    await waitFor(() => expect(despachar).toHaveBeenCalled());
  });

  it("sem ninguém cuidando, diz onde escolher e não promete aviso", async () => {
    abrir();
    expect(await screen.findByText("Quem cuida dela: ninguém ainda. Escolha no Tenancy, em Máquinas.")).toBeInTheDocument();
    expect(screen.queryByText(/Recebe o aviso/)).toBeNull();
  });

  it("criar a conta de uma pessoa leva junto o que já foi digitado", async () => {
    const despachar = abrir(VAZIA, ["ana"]);
    await userEvent.type(screen.getByLabelText("Nome dela"), "Oficina");
    await userEvent.click(screen.getByRole("button", { name: "Criar outra conta" }));
    expect(despachar).toHaveBeenCalledWith({ tipo: "criar-conta", conta: { nome: "Oficina", email: "" } });
  });
});
