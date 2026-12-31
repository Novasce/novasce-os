import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { partirTitulo, Titulo } from "./Titulo";

describe("Titulo", () => {
  it("põe a palavra escolhida no itálico e o texto continua inteiro", () => {
    const { container } = render(<Titulo palavra="papel">Qual é o papel desta máquina?</Titulo>);
    expect(screen.getByRole("heading", { level: 1, name: "Qual é o papel desta máquina?" })).toBeInTheDocument();
    expect([...container.querySelectorAll("em")].map((e) => e.textContent)).toEqual(["papel"]);
  });

  it("sem palavra, vale a última, com a pontuação de fora", () => {
    expect(partirTitulo("Esqueceu a senha?")).toEqual(["Esqueceu a ", "senha", "?"]);
    expect(partirTitulo("GitHub")).toEqual(["", "GitHub", ""]);
    expect(partirTitulo("Máquina pronta")).toEqual(["Máquina ", "pronta", ""]);
  });

  it("palavra que não está no título cai na última; título vazio não quebra", () => {
    expect(partirTitulo("Sem internet", "Wi-Fi")).toEqual(["Sem ", "internet", ""]);
    expect(partirTitulo("")).toEqual(["", "", ""]);
  });

  it("como rótulo, continua nomeando o campo", () => {
    render(<><Titulo como="label" htmlFor="c">O que aconteceu?</Titulo><textarea id="c" /></>);
    expect(screen.getByLabelText("O que aconteceu?")).toBeInTheDocument();
  });
});
