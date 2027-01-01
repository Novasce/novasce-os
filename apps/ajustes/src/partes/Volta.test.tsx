import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as ponte from "../ponte";
import type { EstadoAtualizacao, Volta } from "../tipos";
import { Atualizacao } from "./Atualizacao";

vi.mock("../ponte");

const ANTES: Volta = { situacao: "antes", outra: "2026.11.21.1", pedida: false, segurada: null, lembrar: false, prazo: false, contas: null, administra: true, avisos: [] };
const DE_VOLTA: Volta = { ...ANTES, situacao: "nova", outra: "2026.11.28.1", segurada: 3 };
const estado = (volta: Volta): EstadoAtualizacao => ({ atual: "2026.11.28.1", dias: 2, antiga: false, pronta: null, volta });

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(ponte.versaoAberto).mockResolvedValue([]);
  vi.mocked(ponte.versaoTrocar).mockResolvedValue();
  vi.mocked(ponte.versaoDeixar).mockResolvedValue();
  vi.mocked(ponte.versaoSoltar).mockResolvedValue();
});

const abrir = async (volta: Volta) => {
  vi.mocked(ponte.atualizacaoLer).mockResolvedValue(estado(volta));
  const tela = render(<Atualizacao semRede={false} />);
  await waitFor(() => expect(tela.container.querySelector(".outra")).toBeInTheDocument());
  return tela;
};
const botao = (name: string) => screen.getByRole("button", { name });
const botoes = () => within(document.querySelector(".escolhas") as HTMLElement).getAllByRole("button").map((b) => b.textContent);
const pe = () => screen.getByRole("contentinfo");

describe("voltar à versão de antes", () => {
  it("leva dois toques, e o primeiro lugar vira o Deixar como está", async () => {
    await abrir(ANTES);
    expect(screen.getByText("2026.11.21.1, guardada nesta máquina. Os seus arquivos não mudam.")).toBeInTheDocument();
    expect(botoes()).toEqual(["Voltar"]);
    await userEvent.click(botao("Voltar"));
    expect(screen.getByText("A máquina reinicia na versão de antes. Leva alguns minutos.")).toBeInTheDocument();
    expect(botoes()).toEqual(["Deixar como está", "Voltar e reiniciar"]);
    expect(botao("Deixar como está")).toHaveFocus();
    expect(ponte.versaoTrocar).not.toHaveBeenCalled();
    await waitFor(() => expect(botao("Voltar e reiniciar")).not.toHaveAttribute("aria-disabled"));
    await userEvent.click(botao("Voltar e reiniciar"));
    expect(ponte.versaoTrocar).toHaveBeenCalledExactlyOnceWith("voltar");
  });

  it("Deixar como está, antes de pedir, não chama nada", async () => {
    await abrir(ANTES);
    await userEvent.click(botao("Voltar"));
    await userEvent.click(botao("Deixar como está"));
    expect(botoes()).toEqual(["Voltar"]);
    expect(ponte.versaoDeixar).not.toHaveBeenCalled();
  });

  it("quem não administra não vê o botão e sabe por quê", async () => {
    await abrir({ ...ANTES, administra: false });
    expect(screen.getByText("Só quem administra a máquina vê o botão Voltar.")).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("sem outra versão guardada não há para onde voltar", async () => {
    await abrir({ ...ANTES, situacao: "nenhuma", outra: null });
    expect(screen.getByText("Nenhuma outra guardada nesta máquina.")).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("diz o que muda junto antes do segundo toque", async () => {
    await abrir({ ...ANTES, avisos: ["Ela não tem a cara nova: a mesa volta à de antes."] });
    expect(screen.queryByText(/cara nova/)).toBeNull();
    await userEvent.click(botao("Voltar"));
    expect(screen.getByText(/cara nova/)).toBeInTheDocument();
  });

  it("com algo aberto, diz tudo o que está aberto e o segundo toque não anda", async () => {
    const aberto = ["A conta de bia está aberta por trás.", "Um arquivo seu está subindo para a nuvem."];
    vi.mocked(ponte.versaoAberto).mockResolvedValue(aberto);
    await abrir(ANTES);
    await userEvent.click(botao("Voltar"));
    for (const a of aberto) expect(await screen.findByText(a)).toBeInTheDocument();
    expect(botao("Voltar e reiniciar")).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(botao("Voltar e reiniciar"));
    expect(ponte.versaoTrocar).not.toHaveBeenCalled();
  });

  it("enquanto não sabe o que está aberto, também não anda", async () => {
    vi.mocked(ponte.versaoAberto).mockReturnValue(new Promise(() => undefined));
    await abrir(ANTES);
    await userEvent.click(botao("Voltar"));
    expect(botao("Voltar e reiniciar")).toHaveAttribute("title", "Conferindo o que está aberto");
  });

  it("falha no meio vira uma frase, e a tela volta ao começo", async () => {
    vi.mocked(ponte.versaoTrocar).mockRejectedValue({ tipo: "nao-deu", mensagem: "Faltou espaço no disco. A máquina continua como estava." });
    await abrir(ANTES);
    await userEvent.click(botao("Voltar"));
    await waitFor(() => expect(botao("Voltar e reiniciar")).not.toHaveAttribute("aria-disabled"));
    await userEvent.click(botao("Voltar e reiniciar"));
    expect(await within(pe()).findByText(/Faltou espaço no disco/)).toBeInTheDocument();
    expect(botoes()).toEqual(["Voltar"]);
  });

  it("com a volta já pedida, a tela diz, e Deixar como está a desfaz uma vez", async () => {
    await abrir({ ...ANTES, pedida: true });
    expect(screen.getByText("A troca já está pedida: a 2026.11.21.1 entra quando a máquina reiniciar.")).toBeInTheDocument();
    expect(botoes()).toEqual(["Deixar como está", "Voltar e reiniciar"]);
    vi.mocked(ponte.atualizacaoLer).mockResolvedValue(estado(ANTES));
    await userEvent.click(botao("Deixar como está"));
    expect(ponte.versaoDeixar).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(botoes()).toEqual(["Voltar"]));
  });
});

describe("depois de voltar", () => {
  it("o título muda, a nova não volta sozinha e dois toques levam a ela", async () => {
    await abrir(DE_VOLTA);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("De volta à anterior");
    expect(document.querySelector("h1 em")).toHaveTextContent("anterior");
    expect(screen.getByText(/A nova não volta sozinha\. Quem administra decide quando\./)).toBeInTheDocument();
    expect(screen.getByText("Há 3 dias")).toBeInTheDocument();
    await userEvent.click(botao("Ir para a nova"));
    await waitFor(() => expect(botao("Ir e reiniciar")).not.toHaveAttribute("aria-disabled"));
    await userEvent.click(botao("Ir e reiniciar"));
    expect(ponte.versaoTrocar).toHaveBeenCalledWith("ir");
  });

  it("voltar a buscar solta a busca sem reiniciar", async () => {
    await abrir(DE_VOLTA);
    await userEvent.click(botao("Voltar a buscar"));
    expect(ponte.versaoSoltar).toHaveBeenCalledTimes(1);
    expect(ponte.versaoTrocar).not.toHaveBeenCalled();
  });

  it("depois de 14 dias a tela lembra, também para quem não administra", async () => {
    await abrir({ ...DE_VOLTA, segurada: 16, lembrar: true, administra: false });
    expect(screen.getByText("Há 16 dias")).toBeInTheDocument();
    expect(screen.getByText(/muito tempo sem atualização de segurança/)).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("quem voltou pelo terminal não lê que a nova está segurada", async () => {
    await abrir({ ...DE_VOLTA, segurada: null });
    expect(screen.queryByText(/não volta sozinha/)).toBeNull();
    expect(screen.getByText(/A busca automática pode trazê-la de volta/)).toBeInTheDocument();
  });

  it("na máquina sem ninguém para lembrar, diz que a busca volta sozinha no prazo", async () => {
    await abrir({ ...DE_VOLTA, prazo: true });
    expect(screen.getByText(/No 14º dia, a busca por versão nova volta sozinha\./)).toBeInTheDocument();
    expect(screen.queryByText(/não volta sozinha/)).toBeNull();
  });

  it("ligada por fora dos Ajustes, diz o que houve e que contas valem, antes e depois do primeiro toque", async () => {
    const contas = "Ela ligou sem trazer as contas e as senhas. Valem as da 2026.11.28.1, e nada daqui vai por cima delas.";
    await abrir({ ...DE_VOLTA, contas });
    expect(screen.getByText(contas)).toBeInTheDocument();
    expect(screen.getByText(/com as contas e as senhas daqui/)).toBeInTheDocument();
    await userEvent.click(botao("Ir para a nova"));
    expect(screen.getByText(contas)).toBeInTheDocument();
  });

  it("nenhum texto usa travessão nem ponto do meio", async () => {
    for (const v of [ANTES, DE_VOLTA, { ...DE_VOLTA, lembrar: true }, { ...DE_VOLTA, prazo: true, contas: "x" }, { ...ANTES, pedida: true }]) {
      const tela = await abrir(v);
      expect(tela.container.textContent).not.toMatch(/[\u2014\u2013\u00b7]/);
      tela.unmount();
    }
  });
});
