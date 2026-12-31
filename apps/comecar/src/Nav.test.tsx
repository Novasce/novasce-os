import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Nav } from "./Nav";
import { estadoDeTeste } from "./teste-dados";

const classe = (nome: string) => screen.getByText(nome).closest("li")!;

describe("as três marcas do alto", () => {
  it("a feita cheia, a de agora acesa, a que falta vazia", () => {
    render(<Nav estado={{ ...estadoDeTeste, passosFeitos: 1 }} tela="passo2" />);
    expect(screen.getAllByRole("listitem").map((l) => l.className)).toEqual(["feito", "agora", "falta"]);
    expect(classe("IA")).toHaveAttribute("aria-current", "step");
  });

  it("os espaços são parte do Brain", () => {
    render(<Nav estado={{ ...estadoDeTeste, passosFeitos: 2, ias: ["claude"] }} tela="espacos" />);
    expect(classe("Brain")).toHaveClass("agora");
  });

  it("quem ainda não tem IA segue, e a marca não diz que está feita", () => {
    render(<Nav estado={{ ...estadoDeTeste, passosFeitos: 3 }} tela="fim" />);
    expect(classe("IA")).toHaveClass("falta");
    expect(classe("IA")).toHaveTextContent("ficou para depois");
    expect(classe("Brain")).toHaveClass("feito");
  });
});
