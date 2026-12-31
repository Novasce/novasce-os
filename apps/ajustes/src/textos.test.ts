import { describe, expect, it } from "vitest";
import { linhaSemInternet, quando } from "./textos";
import type { EstadoRede } from "./tipos";

const dia = (d: number, h: number, m: number) => new Date(2026, 11, d, h, m).getTime();

describe("desde quando está sem internet", () => {
  it("hoje só a hora, ontem com o nome e antes com a data", () => {
    const agora = dia(31, 14, 0);
    expect(quando(dia(31, 8, 5), agora)).toBe("08:05");
    expect(quando(dia(30, 23, 59), agora)).toBe("ontem, 23:59");
    expect(quando(dia(28, 9, 0), agora)).toBe("28/12, 09:00");
  });

  it("sem saber desde quando, não inventa", () => {
    const r = { internet: "so-rede", semRedeDesde: null } as EstadoRede;
    expect(linhaSemInternet(r, null)).toBe("A rede está ligada, mas não chega à internet.");
    expect(linhaSemInternet(r, new Date().setHours(0, 1, 0, 0))).toBe("Desde 00:01. A rede está ligada, mas não chega à internet.");
  });
});
