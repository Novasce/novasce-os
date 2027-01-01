import { readFileSync } from "node:fs";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api, type EstadoRede } from "../api";
import { ligarMaquina, MUDA, NA_REDE, NO_CABO, REDES, SEM_REDE, SENHA_DA_REDE } from "../teste-maquina";
import { naOrdemDeAntes, PassoRede, situacaoDaRede } from "./PassoRede";

vi.mock("../api", async (original) => {
  const { api, frase } = await original<typeof import("../api")>();
  return { frase, api: Object.fromEntries(Object.keys(api).map((nome) => [nome, vi.fn()])) };
});

let maquina: ReturnType<typeof ligarMaquina>;
const conectou = vi.fn();
beforeEach(() => {
  maquina = ligarMaquina();
});

async function escolher(nome: string) {
  const pessoa = userEvent.setup();
  await pessoa.click(await screen.findByRole("radio", { name: nome }));
  return pessoa;
}

/** O que a máquina manda de verdade: o `tests/contrato.rs` do novasce-ajustes confere que é esta a forma. */
const DA_MAQUINA: EstadoRede = JSON.parse(readFileSync("../../rust/crates/novasce-ajustes/tests/estado-rede.json", "utf-8"));

describe("a rede", () => {
  it("entende a resposta da máquina na forma em que ela vem", async () => {
    maquina.rede = DA_MAQUINA;
    render(<PassoRede aoConectar={conectou} />);
    await screen.findByText("Esta máquina já está na internet, pela rede Rede Exemplo.");
    await userEvent.setup().click(screen.getByRole("button", { name: "Continuar" }));
    await waitFor(() => expect(conectou).toHaveBeenCalledWith("Rede Exemplo"));
  });

  it("com o cabo na internet, a pergunta passa sozinha", async () => {
    maquina.rede = NO_CABO;
    render(<PassoRede aoConectar={conectou} />);
    await waitFor(() => expect(conectou).toHaveBeenCalledWith("cabo"));
    expect(conectou).toHaveBeenCalledTimes(1);
  });

  it("cabo ligado sem internet não passa", async () => {
    maquina.rede = { ...NO_CABO, internet: MUDA };
    render(<PassoRede aoConectar={conectou} />);
    expect(await screen.findByText(/a internet não respondeu/)).toBeInTheDocument();
    expect(conectou).not.toHaveBeenCalled();
  });

  it("rede ligada que o sistema diz não responder avisa, e a pessoa segue se quiser", async () => {
    maquina.rede = { ...NA_REDE, internet: MUDA };
    render(<PassoRede aoConectar={conectou} />);
    await screen.findByText("A rede está ligada, mas a internet não respondeu. Escolha outra, ou continue assim mesmo.");
    expect(conectou).not.toHaveBeenCalled();
    await userEvent.setup().click(screen.getByRole("button", { name: "Continuar" }));
    await waitFor(() => expect(conectou).toHaveBeenCalledWith("Rede Exemplo"));
  });

  it("sem rede nenhuma não há como continuar", async () => {
    maquina.rede = SEM_REDE;
    render(<PassoRede aoConectar={conectou} />);
    await screen.findByText("Escolha a rede e digite a senha.");
    expect(screen.getByRole("button", { name: "Continuar" })).toBeDisabled();
  });

  it("senha errada fica na pergunta, diz por quê, e a certa segue", async () => {
    render(<PassoRede aoConectar={conectou} />);
    const pessoa = await escolher("Rede Exemplo");
    const campo = screen.getByLabelText("Senha da rede");
    expect(campo).toHaveAttribute("type", "password");
    await pessoa.type(campo, "outra senha");
    await pessoa.click(screen.getByRole("button", { name: "Conectar" }));
    expect(await screen.findByText(/A senha de Rede Exemplo não serviu/)).toBeInTheDocument();
    expect(conectou).not.toHaveBeenCalled();
    await pessoa.clear(campo);
    // Enter vale como o botão.
    await pessoa.type(campo, `${SENHA_DA_REDE}{Enter}`);
    await waitFor(() => expect(conectou).toHaveBeenCalledWith("Rede Exemplo"));
  });

  it("a senha guardada que não serve mais abre o campo", async () => {
    maquina.rede = { ...SEM_REDE, redes: [{ ...REDES[0], guardada: true }] };
    render(<PassoRede aoConectar={conectou} />);
    const pessoa = await escolher("Rede Exemplo");
    expect(screen.getByLabelText("Senha da rede")).toBeDisabled();
    await pessoa.click(screen.getByRole("button", { name: "Conectar" }));
    await waitFor(() => expect(screen.getByLabelText("Senha da rede")).toBeEnabled());
    expect(vi.mocked(api.redeTrocar)).toHaveBeenCalledWith("a", null);
  });

  it("a rede que ficou só na conta avisa antes de seguir", async () => {
    render(<PassoRede aoConectar={conectou} />);
    const pessoa = await escolher("Visitas Exemplo");
    await pessoa.click(screen.getByRole("button", { name: "Conectar" }));
    expect(await screen.findByText(/A rede ficou só na sua conta/)).toBeInTheDocument();
    expect(conectou).not.toHaveBeenCalled();
    await waitFor(() => expect(screen.getByRole("button", { name: "Continuar" })).toBeEnabled());
    await pessoa.click(screen.getByRole("button", { name: "Continuar" }));
    await waitFor(() => expect(conectou).toHaveBeenCalledWith("Rede Exemplo"));
  });

  it("já conectada, passa a rede para a máquina e segue", async () => {
    maquina.rede = { ...NA_REDE, soDaConta: true };
    render(<PassoRede aoConectar={conectou} />);
    await screen.findByText("Esta máquina já está na internet, pela rede Rede Exemplo.");
    await userEvent.setup().click(screen.getByRole("button", { name: "Continuar" }));
    await waitFor(() => expect(conectou).toHaveBeenCalledWith("Rede Exemplo"));
    expect(maquina.pedidos).toEqual(["guardar-rede"]);
  });

  it("rede que pede cadastro não se escolhe, e cada falta de Wi-Fi tem a sua frase", async () => {
    render(<PassoRede aoConectar={conectou} />);
    expect(await screen.findByRole("radio", { name: "Empresa Exemplo" })).toBeDisabled();
    const frase = (wifi: typeof SEM_REDE.wifi) => situacaoDaRede({ ...SEM_REDE, wifi, redes: [] }).texto;
    expect(new Set((["ligado", "desligado", "travado", "sem-placa"] as const).map(frase)).size).toBe(4);
  });

  it("a lista não troca de lugar quando outra rede aparece", () => {
    const nova = { ...REDES[0], id: "z", nome: "Nova" };
    expect(naOrdemDeAntes(REDES, [nova, REDES[2], REDES[0], REDES[1]]).map((r) => r.id)).toEqual(["a", "b", "c", "z"]);
  });
});
