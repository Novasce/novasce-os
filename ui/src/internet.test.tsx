import { act, render, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { desdeQuando, InternetAgora, linhaSemInternet, semRede, useInternet, useNaVolta, type Internet } from "./internet";

const dia = (d: number, h: number, m: number) => new Date(2026, 11, d, h, m).getTime();
const fora = (p: Partial<Internet> = {}): Internet => ({ tem: false, porque: "wifi-mudo", desde: null, desdeQueLigou: false, ...p });
const TEM: Internet = { tem: true, porque: null, desde: null, desdeQueLigou: false };

describe("desde quando falta internet", () => {
  const agora = dia(31, 15, 0);
  it.each([
    [dia(31, 14, 5), false, "Desde as 14:05."],
    [dia(31, 1, 20), false, "Desde a 01:20."],
    [dia(30, 23, 59), false, "Desde ontem, às 23:59."],
    [dia(28, 9, 0), false, "Desde 28/12, às 09:00."],
    [dia(31, 8, 2), true, "Desde que o computador ligou, às 08:02."],
    [dia(30, 0, 10), true, "Desde que o computador ligou, ontem, à 00:10."],
  ])("%#: %s", (ms, desdeQueLigou, frase) => {
    expect(desdeQuando(fora({ desde: ms / 1000, desdeQueLigou }), agora)).toBe(frase);
  });

  it("sem saber desde quando, não inventa", () => {
    expect(linhaSemInternet(fora(), agora)).toBe("O Wi-Fi está ligado, mas a rede não responde.");
  });

  it("Wi-Fi desligado, rede que não responde e rede que pede login são três frases", () => {
    const frases = (["wifi-desligado", "wifi-mudo", "pagina"] as const).map((porque) => linhaSemInternet(fora({ porque, desde: dia(31, 14, 5) / 1000 }), agora));
    expect(frases).toEqual([
      "Desde as 14:05. O Wi-Fi está desligado.",
      "Desde as 14:05. O Wi-Fi está ligado, mas a rede não responde.",
      "Desde as 14:05. A rede pede que você entre numa página. Abra o navegador para continuar.",
    ]);
    for (const f of frases) expect(f).not.toMatch(/[\u2014\u2013\u00b7]/);
  });
});

function Parte({ e, acao }: { e: boolean; acao: () => void }) {
  useNaVolta(e, acao);
  return null;
}
const tela = (i: Internet | null, e: boolean, acao: () => void) => <InternetAgora.Provider value={i}><Parte e={e} acao={acao} /></InternetAgora.Provider>;

describe("a volta", () => {
  it("ouve as mudanças, e a resposta atrasada não desfaz o aviso", async () => {
    let avisar: (i: Internet | null) => void = () => undefined;
    let responder: (i: Internet | null) => void = () => undefined;
    const parar = vi.fn();
    const ponte = { internet: () => new Promise<Internet | null>((r) => { responder = r; }), aoMudarInternet: (f: typeof avisar) => { avisar = f; return parar; } };
    const { result, unmount } = renderHook(() => useInternet(ponte));
    expect(result.current).toBeNull();
    act(() => avisar(fora()));
    await act(async () => responder(TEM));
    expect(result.current?.tem).toBe(false);
    unmount();
    expect(parar).toHaveBeenCalled();
  });

  it("faz sozinha uma vez por queda, e só se algo esperava", () => {
    const acao = vi.fn();
    const t = render(tela(TEM, true, acao));
    const rerender = ({ i, e }: { i: Internet; e: boolean }) => t.rerender(tela(i, e, acao));
    expect(acao).not.toHaveBeenCalled();
    rerender({ i: fora(), e: true });
    expect(acao).not.toHaveBeenCalled();
    rerender({ i: TEM, e: true });
    expect(acao).toHaveBeenCalledTimes(1);
    // Falhou de novo com a rede de pé: não insiste.
    rerender({ i: TEM, e: false });
    rerender({ i: TEM, e: true });
    expect(acao).toHaveBeenCalledTimes(1);
  });

  it("a rede que aparece já vale uma tentativa, e a internet que volta depois, outra", () => {
    const acao = vi.fn();
    const semNada = fora({ porque: "sem-rede" });
    const t = render(tela(semNada, true, acao));
    t.rerender(tela(fora(), true, acao));
    expect(acao).toHaveBeenCalledTimes(1);
    // Mudou só o motivo: não insiste.
    t.rerender(tela(fora({ porque: "pagina" }), true, acao));
    expect(acao).toHaveBeenCalledTimes(1);
    t.rerender(tela(TEM, true, acao));
    expect(acao).toHaveBeenCalledTimes(2);
  });

  it("só para de tentar sem rede nenhuma", () => {
    const para = (["wifi-desligado", "sem-rede", "wifi-mudo", "cabo-mudo", "rede-muda", "pagina"] as const).filter((porque) => semRede(fora({ porque })));
    expect(para).toEqual(["wifi-desligado", "sem-rede"]);
    expect(semRede(TEM) || semRede(null)).toBe(false);
  });

  it("a queda que passou antes de a falha aparecer também conta", () => {
    const acao = vi.fn();
    const t = render(tela(fora(), false, acao));
    const rerender = ({ i, e }: { i: Internet; e: boolean }) => t.rerender(tela(i, e, acao));
    rerender({ i: TEM, e: false });
    expect(acao).not.toHaveBeenCalled();
    rerender({ i: TEM, e: true });
    expect(acao).toHaveBeenCalledTimes(1);
  });
});
