import { describe, expect, it } from "vitest";
import { desatualizado, listasSemInternet } from "./textos";

describe("sem internet", () => {
  it("a conta da Sala não promete notas nem cópia na nuvem", () => {
    expect(listasSemInternet(false)).toEqual({
      continua: ["As notas e os documentos já baixados", "Falar em vez de digitar", "Os aplicativos instalados neste computador"],
      espera: ["O Tenancy e a IA", "A cópia na nuvem", "O pedido de ajuda, que sai sozinho"],
    });
    expect(JSON.stringify(listasSemInternet(true))).not.toMatch(/notas|nuvem/);
  });
});

it("dado antigo: só a primeira frase da falha, para caber na linha de baixo", () => {
  const f = { tipo: "sem-servico" as const, mensagem: "O som não respondeu. O volume ficou como estava. Tente de novo." };
  expect(desatualizado(new Date(2026, 11, 31, 14, 5).getTime(), f)).toBe("O som não respondeu. Aqui está o que valia às 14:05.");
});
