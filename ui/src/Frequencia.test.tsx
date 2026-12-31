import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Frequencia, ritmo } from "./Frequencia";
import { semPontoDoMeio } from "./texto";

describe("Frequencia", () => {
  it("acorda, passa e descansa em seis segundos e meio", () => {
    expect(ritmo(0)).toBe(1);
    expect(ritmo(4000)).toBe(1);
    expect(ritmo(5250)).toBeCloseTo(0.25);
    expect(ritmo(6500)).toBe(0);
    expect(ritmo(60_000)).toBe(0);
  });

  it("é enfeite para o leitor de tela e, sem WebGL, fica em branco sem quebrar", () => {
    const { container } = render(<Frequencia className="lugar" />);
    expect(container.querySelector(".nv-frequencia.lugar")).toHaveAttribute("aria-hidden", "true");
    expect(container.querySelector("canvas")).toHaveAttribute("data-estado", "sem-desenho");
  });
});

describe("semPontoDoMeio", () => {
  it("troca o separador por vírgula", () => {
    expect(semPontoDoMeio("Novasce OS 1.0.3 \u00b7 atualizado hoje \u00b7 disco cifrado")).toBe("Novasce OS 1.0.3, atualizado hoje, disco cifrado");
  });
});
