import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { BoasVindasTela, oQueFaltaDizer, prazoCurto } from "./BoasVindas";
import * as ponte from "./ponte";
import { estadoDeTeste } from "./teste-dados";

vi.mock("./ponte");

const boas = { firstName: "Ana", area: { nome: "Comercial", dono: "Bia Exemplo", url: "https://t/area" }, primeiraTarefa: { titulo: "conhecer o produto por dentro", prazo: "2026-10-23T21:00:00Z", url: "https://t/tarefa" } };

describe("boas-vindas", () => {
  it("prazo vira dia da semana", () => {
    expect(prazoCurto("2026-10-23T15:00:00Z", new Date("2026-10-20T12:00:00Z"))).toBe("sexta");
    expect(prazoCurto("2026-12-01T15:00:00Z", new Date("2026-10-20T12:00:00Z"))).toBe("01/12");
  });

  it("a casa, a área e a primeira tarefa, com um botão principal só", async () => {
    const fim = vi.fn();
    vi.mocked(ponte.boasVindasVista).mockResolvedValue();
    render(<BoasVindasTela estado={{ ...estadoDeTeste, tela: "boas-vindas", antesDoPasso1: false, boasVindas: boas }} aoTerminar={fim} />);
    expect(screen.getByRole("heading")).toHaveTextContent("Que bom que você chegou, Ana.");
    expect(screen.getByText("A sua área: Comercial")).toBeInTheDocument();
    expect(screen.getByText(/^Conhecer o produto por dentro, prazo/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Ler o manual" }));
    expect(ponte.abrirTenancy).toHaveBeenCalledWith("/time/material");
    await userEvent.click(screen.getByRole("button", { name: "Abrir a tarefa" }));
    expect(ponte.abrirUrl).toHaveBeenCalledWith("https://t/tarefa");
    expect(document.querySelectorAll(".nv-botao--primario")).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Vamos para os passos" }));
    expect(ponte.boasVindasVista).toHaveBeenCalled();
    expect(fim).toHaveBeenCalled();
  });

  it("o que o Tenancy ainda não manda some e vira uma frase", () => {
    const com = (antesDoPasso1: boolean, b: Partial<typeof boas> | Record<string, null>) => oQueFaltaDizer({ ...estadoDeTeste, antesDoPasso1, boasVindas: { ...boas, ...b } });
    expect(com(false, {})).toBe("");
    expect(com(true, { area: null, primeiraTarefa: null })).toMatch(/depois que você entrar no Tenancy/);
    expect(com(false, { primeiraTarefa: null })).toBe("A sua primeira tarefa ainda não está no Tenancy.");
    expect(com(false, { area: null })).toBe("A sua área ainda não está no Tenancy.");
    render(<BoasVindasTela estado={{ ...estadoDeTeste, tela: "boas-vindas", boasVindas: { ...boas, area: null, primeiraTarefa: null } }} aoTerminar={() => {}} />);
    expect(screen.queryByText("A sua primeira tarefa")).toBeNull();
    expect(screen.getAllByRole("button")).toHaveLength(2);
  });
});
