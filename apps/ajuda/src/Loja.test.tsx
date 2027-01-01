import { RECOMENDADOS } from "@novasce/ajuda";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Loja } from "./Loja";
import * as ponte from "./ponte";
import { Senhas } from "./Senhas";
import type { AplicativoDaLoja, Loja as Visao } from "./tipos";

vi.mock("./ponte");

const ZOOM = "us.zoom.Zoom";
const BITWARDEN = "com.bitwarden.desktop";
/** A máquina de mentira: o que ela responde a cada pergunta da tela. */
const maquina = (mudou: Record<string, Partial<AplicativoDaLoja>> = {}, rede = true): Visao => ({
  rede,
  aplicativos: RECOMENDADOS.map(({ flatpak: id }) => ({ id, estado: "disponivel", motivo: null, ...mudou[id] })),
});
const responde = (...respostas: Visao[]) => {
  const m = vi.mocked(ponte.loja).mockReset();
  respostas.slice(0, -1).forEach((r) => m.mockResolvedValueOnce(r));
  m.mockResolvedValue(respostas[respostas.length - 1]);
};
const abrirLoja = () => render(<Loja voltar={() => {}} abrirFicha={() => {}} />);
const botao = (nome: string) => screen.findByRole("button", { name: nome });

beforeEach(() => {
  for (const f of [ponte.lojaInstalar, ponte.lojaAbrir, ponte.lojaCompleta, ponte.abrirUrl]) vi.mocked(f).mockReset().mockResolvedValue();
});
afterEach(() => vi.useRealTimers());

describe("Loja: os escolhidos pela casa", () => {
  it("uma linha por aplicativo, com para que serve e um botão", async () => {
    responde(maquina({ "org.libreoffice.LibreOffice": { estado: "instalado" } }));
    abrirLoja();
    expect(await botao("Abrir: LibreOffice")).toBeInTheDocument();
    expect(screen.getByRole("heading")).toHaveTextContent("Escolhidos pela casa");
    expect(screen.getByText("Entram só na sua conta. Não pedem senha de administrador.")).toBeInTheDocument();
    expect(screen.getAllByRole("listitem")).toHaveLength(RECOMENDADOS.length);
    for (const r of RECOMENDADOS) expect(screen.getByText(r.descricao)).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /^Instalar: / })).toHaveLength(RECOMENDADOS.length - 1);
  });

  it("dois toques: instalar e abrir", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    responde(maquina(), maquina({ [ZOOM]: { estado: "instalando" } }), maquina({ [ZOOM]: { estado: "instalado" } }));
    abrirLoja();
    await userEvent.click(await botao("Instalar: Zoom"));
    expect(ponte.lojaInstalar).toHaveBeenCalledExactlyOnceWith(ZOOM);
    const instalando = await botao("Instalando: Zoom");
    expect(instalando).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Pode fechar esta janela: a instalação continua.")).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(2000));
    expect(screen.getByText("Instalado, só na sua conta.")).toBeInTheDocument();
    await userEvent.click(await botao("Abrir: Zoom"));
    expect(ponte.lojaAbrir).toHaveBeenCalledExactlyOnceWith(ZOOM);
    expect(await screen.findByText("Abrindo o Zoom.")).toBeInTheDocument();
  });

  it("janela fechada no meio e aberta de novo: continua dizendo que instala", async () => {
    responde(maquina({ [ZOOM]: { estado: "instalando" } }));
    abrirLoja().unmount();
    abrirLoja();
    expect(await botao("Instalando: Zoom")).toBeInTheDocument();
    expect(ponte.lojaInstalar).not.toHaveBeenCalled();
  });

  it("sem internet, o botão diz isso, não instala, e volta sozinho quando ela volta", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    responde(maquina({ [BITWARDEN]: { estado: "instalado" } }, false), maquina({ [BITWARDEN]: { estado: "instalado" } }));
    abrirLoja();
    await userEvent.click(await botao("Sem internet: Zoom"));
    expect(ponte.lojaInstalar).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Abrir: Bitwarden" })).not.toHaveAttribute("aria-disabled");
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(await botao("Instalar: Zoom")).toBeInTheDocument();
  });

  it.each([
    ["rede", true, "A internet caiu antes de o Zoom chegar. Toque em Instalar de novo.", "Instalar: Zoom"],
    ["rede", false, "A internet caiu antes de o Zoom chegar. Toque em Instalar quando ela voltar.", "Sem internet: Zoom"],
    ["espaco", true, "Falta espaço para o Zoom. Apague o que não usa e toque em Instalar de novo.", "Instalar: Zoom"],
    ["outro", true, "O Zoom não foi instalado. Toque em Instalar de novo ou peça ajuda.", "Instalar: Zoom"],
  ] as const)("parou por %s (rede: %s): uma frase e uma saída", async (motivo, rede, frase, saida) => {
    responde(maquina({ [ZOOM]: { motivo } }, rede));
    abrirLoja();
    expect(await screen.findByText(frase)).toBeInTheDocument();
    expect(await botao(saida)).toBeInTheDocument();
  });

  it("já estava instalado por outro caminho: o toque vira Abrir, sem erro", async () => {
    responde(maquina(), maquina({ [ZOOM]: { estado: "instalado" } }));
    abrirLoja();
    await userEvent.click(await botao("Instalar: Zoom"));
    expect(await botao("Abrir: Zoom")).toBeInTheDocument();
    expect(screen.getByText("Instalado, só na sua conta.")).toBeInTheDocument();
  });

  it("não abriu porque saiu do computador: diz isso e oferece instalar", async () => {
    responde(maquina({ [ZOOM]: { estado: "instalado" } }), maquina());
    vi.mocked(ponte.lojaAbrir).mockRejectedValue("");
    abrirLoja();
    await userEvent.click(await botao("Abrir: Zoom"));
    expect(await screen.findByText("O Zoom não está mais neste computador. Toque em Instalar.")).toBeInTheDocument();
    expect(await botao("Instalar: Zoom")).toBeInTheDocument();
  });

  it("Ver todos os aplicativos abre a loja completa, e diz quando ela não abre", async () => {
    responde(maquina());
    vi.mocked(ponte.lojaCompleta).mockRejectedValue("nenhuma loja instalada");
    abrirLoja();
    await userEvent.click(await botao("Ver todos os aplicativos"));
    expect(await screen.findByText("A loja completa não abriu neste computador. Peça ajuda dizendo o nome do aplicativo.")).toBeInTheDocument();
  });
});

describe("Senhas: a porta das suas e das do time", () => {
  it("abre cada uma no lugar dela, e não tem campo onde caiba uma senha", async () => {
    responde(maquina({ [BITWARDEN]: { estado: "instalado" } }));
    const { container } = render(<Senhas voltar={() => {}} />);
    await userEvent.click(await botao("Abrir: Bitwarden"));
    expect(ponte.lojaAbrir).toHaveBeenCalledExactlyOnceWith(BITWARDEN);
    await userEvent.click(await botao("Abrir: Cofre do Tenancy"));
    expect(ponte.abrirUrl).toHaveBeenCalledExactlyOnceWith("/cofre");
    expect(await screen.findByText("Abrindo o Cofre do Tenancy.")).toBeInTheDocument();
    expect(container.querySelector("input, textarea")).toBeNull();
  });

  it("sem o Bitwarden, o botão instala", async () => {
    responde(maquina(), maquina({ [BITWARDEN]: { estado: "instalando" } }));
    render(<Senhas voltar={() => {}} />);
    await userEvent.click(await botao("Instalar: Bitwarden"));
    expect(ponte.lojaInstalar).toHaveBeenCalledExactlyOnceWith(BITWARDEN);
    expect(await botao("Instalando: Bitwarden")).toBeInTheDocument();
  });

  it("sem internet, o Bitwarden abre e o Cofre espera", async () => {
    responde(maquina({ [BITWARDEN]: { estado: "instalado" } }, false));
    render(<Senhas voltar={() => {}} />);
    await userEvent.click(await botao("Sem internet: Cofre do Tenancy"));
    expect(ponte.abrirUrl).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Abrir: Bitwarden" })).toBeInTheDocument();
  });
});
