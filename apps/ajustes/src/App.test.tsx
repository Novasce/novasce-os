import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import * as ponte from "./ponte";
import type { EstadoAtualizacao, EstadoRede, EstadoSom, Falha, Parte } from "./tipos";

vi.mock("./ponte");

const REDE: EstadoRede = {
  internet: { tem: true, porque: null, desde: null, desdeQueLigou: false }, cabo: false, wifi: "ligado", soDaConta: false, podeTrocar: true, daSala: false,
  redes: [
    { id: "a", nome: "Casa", sinal: 80, seguranca: "senha", conectada: true, guardada: true },
    { id: "b", nome: "Escritório", sinal: 60, seguranca: "senha", conectada: false, guardada: true },
    { id: "c", nome: "Vizinho", sinal: 40, seguranca: "senha", conectada: false, guardada: false },
  ],
};
const SOM: EstadoSom = {
  volume: 40, mudo: false, microfoneMudo: false, atalho: "Super + Espaço", falaEmQualquerCampo: true,
  saidas: [{ id: "caixa", nome: "Caixa", emUso: true, ligado: true }, { id: "tv", nome: "TV", emUso: false, ligado: false }],
  microfones: [],
};
const VERSAO: EstadoAtualizacao = { atual: "2026.12.20.1", dias: 8, antiga: false, volta: { situacao: "antes", outra: "2026.12.13.1", pedida: false, segurada: null, lembrar: false, prazo: false, contas: null, administra: false, avisos: [] }, pronta: { versao: "2026.12.28.1", importante: true, muda: "Acha a impressora sozinho.", custo: "Leva 2 minutos." } };
const falha = (tipo: Falha["tipo"], mensagem: string): Falha => ({ tipo, mensagem });

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(ponte.movimento).mockResolvedValue(1);
  vi.mocked(ponte.aoPedirParte).mockReturnValue(() => undefined);
  vi.mocked(ponte.aoMudarInternet).mockReturnValue(() => undefined);
  vi.mocked(ponte.redeLer).mockResolvedValue(REDE);
  vi.mocked(ponte.redeProcurar).mockResolvedValue();
  vi.mocked(ponte.somLer).mockResolvedValue(SOM);
  vi.mocked(ponte.letraLer).mockResolvedValue({ nivel: "normal", telas: 1, atrasadas: 0 });
  vi.mocked(ponte.contaLer).mockResolvedValue({ nome: "Ana Exemplo", usuario: "ana", administra: false, daSala: false, meuDia: true, perguntaIa: null });
  vi.mocked(ponte.atualizacaoLer).mockResolvedValue(VERSAO);
  vi.mocked(ponte.abrirCompletos).mockResolvedValue();
  vi.mocked(ponte.trabalhaSozinha).mockResolvedValue(false);
});

const abrir = async (parte: Parte) => {
  vi.mocked(ponte.parteInicial).mockResolvedValue(parte);
  const tela = render(<App />);
  await waitFor(() => expect(tela.container.querySelector(".parte")).toBeInTheDocument());
  return tela;
};
const titulo = () => screen.getByRole("heading", { level: 1 });
const pe = () => screen.getByRole("contentinfo");

describe("a janela", () => {
  it("abre na parte pedida, e outra tela pode levar a outra parte", async () => {
    let pedir: (p: Parte) => void = () => undefined;
    vi.mocked(ponte.aoPedirParte).mockImplementation((f) => { pedir = f; return () => undefined; });
    await abrir("som");
    expect(titulo()).toHaveTextContent("O som");
    act(() => pedir("letra"));
    expect(titulo()).toHaveTextContent("O tamanho da letra");
    expect(screen.getByRole("button", { name: "Letra" })).toHaveAttribute("aria-current", "page");
  });

  const LER = { som: "somLer", letra: "letraLer", conta: "contaLer", atualizacao: "atualizacaoLer" } as const;
  it.each(Object.entries(LER) as [Parte, (typeof LER)["som"]][])("%s: carregando, erro com nova tentativa e dado antigo dito como antigo", async (parte, ler) => {
    const bom = await vi.mocked(ponte[ler]).getMockImplementation()!();
    vi.mocked(ponte[ler]).mockReset().mockReturnValueOnce(new Promise(() => undefined)).mockRejectedValue(falha("sem-servico", "Não respondeu."));
    const { container } = await abrir(parte);
    expect(screen.getByRole("status", { name: "Carregando" })).toBeInTheDocument();
    expect(container.querySelector(".parte")).toHaveAttribute("aria-busy", "true");
    // A janela que volta para a frente lê de novo quando não há leitura no caminho.
    (container.ownerDocument.defaultView as Window).dispatchEvent(new Event("focus"));
    expect(ponte[ler]).toHaveBeenCalledTimes(1);

    act(() => screen.getByRole("button", { name: "Completos" }).click());
    act(() => screen.getByRole("button", { name: { som: "Som", letra: "Letra", conta: "Conta", atualizacao: "Atualização" }[parte as keyof typeof LER] }).click());
    expect(await screen.findByText("Não respondeu.")).toBeInTheDocument();
    vi.mocked(ponte[ler]).mockResolvedValueOnce(bom);
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    await waitFor(() => expect(container.querySelector(".aviso")).toBeNull());
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(await within(pe()).findByText(/Aqui está o que valia às/)).toBeInTheDocument();
  });

  it("sem o serviço de rede, a Rede diz e deixa tentar de novo", async () => {
    vi.mocked(ponte.redeLer).mockRejectedValueOnce(falha("sem-servico", "O serviço de rede não respondeu."));
    await abrir("rede");
    expect(await screen.findByText("O serviço de rede não respondeu.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByText("Conectada")).toBeInTheDocument();
  });

  it("nenhum texto usa travessão nem ponto do meio", async () => {
    const { container } = await abrir("rede");
    for (const nome of ["Rede", "Som", "Letra", "Conta", "Atualização", "Completos"]) {
      await userEvent.click(screen.getByRole("button", { name: nome }));
      await waitFor(() => expect(container.querySelector(".parte")).toHaveAttribute("aria-busy", "false"));
      expect(container.textContent).not.toMatch(/[\u2014\u2013\u00b7]/);
    }
  });
});

describe("Rede", () => {
  it("rede nova pede a senha na própria linha e diz que ficou na máquina", async () => {
    vi.mocked(ponte.redeTrocar).mockResolvedValue({ nome: "Vizinho", daMaquina: true });
    await abrir("rede");
    await userEvent.click(await screen.findByRole("button", { name: /Vizinho/ }));
    expect(ponte.redeTrocar).not.toHaveBeenCalled();
    const campo = screen.getByLabelText("Senha de Vizinho");
    expect(campo).toHaveFocus();
    expect(campo).toHaveAttribute("type", "password");
    await userEvent.type(campo, "exemplo123{Enter}");
    expect(ponte.redeTrocar).toHaveBeenCalledWith("c", "exemplo123");
    expect(await screen.findByText(/A rede fica guardada na máquina/)).toBeInTheDocument();
    expect(screen.queryByLabelText("Senha de Vizinho")).toBeNull();
  });

  it("senha errada mantém o campo aberto e diz para onde voltou", async () => {
    vi.mocked(ponte.redeTrocar).mockRejectedValue(falha("senha", "A senha de Vizinho não serviu. Você voltou para Casa."));
    await abrir("rede");
    await userEvent.click(await screen.findByRole("button", { name: /Vizinho/ }));
    await userEvent.type(screen.getByLabelText("Senha de Vizinho"), "errada123{Enter}");
    expect(await within(pe()).findByText(/Você voltou para Casa/)).toBeInTheDocument();
    expect(screen.getByLabelText("Senha de Vizinho")).toBeInTheDocument();
  });

  it("guardada troca num toque, e a tela não lê a rede no meio da troca", async () => {
    let acabar: (t: { nome: string; daMaquina: boolean }) => void = () => undefined;
    vi.mocked(ponte.redeTrocar).mockReturnValue(new Promise((r) => { acabar = r; }));
    await abrir("rede");
    await userEvent.click(await screen.findByRole("button", { name: /Escritório/ }));
    expect(ponte.redeTrocar).toHaveBeenCalledWith("b", null);
    expect(screen.getByText("Conectando")).toBeInTheDocument();
    const lidas = vi.mocked(ponte.redeLer).mock.calls.length;
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(ponte.redeLer).toHaveBeenCalledTimes(lidas);
    await act(async () => acabar({ nome: "Escritório", daMaquina: false }));
    expect(await screen.findByText(/guardada só na sua conta/)).toBeInTheDocument();
    expect(vi.mocked(ponte.redeLer).mock.calls.length).toBeGreaterThan(lidas);
  });

  it("a lista não troca de lugar quando o sinal muda, e para enquanto a pessoa digita", async () => {
    const nomes = () => Array.from(document.querySelectorAll(".linha .nome"), (e) => e.textContent);
    const [casa, escritorio, vizinho] = REDE.redes;
    const chegou = { ...vizinho, id: "z", nome: "Nova", sinal: 99 };
    await abrir("rede");
    await screen.findByText("Casa");
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, redes: [casa, chegou, vizinho, escritorio] });
    act(() => void window.dispatchEvent(new Event("focus")));
    await waitFor(() => expect(nomes()).toEqual(["Casa", "Escritório", "Vizinho", "Nova"]));
    await userEvent.click(screen.getByRole("button", { name: /Vizinho/ }));
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, redes: [casa] });
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(nomes()).toEqual(["Casa", "Escritório", "Vizinho", "Nova"]);
    await userEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    await waitFor(() => expect(nomes()).toEqual(["Casa"]));
  });

  it("o que o sistema não deixa a conta fazer vira uma frase e abre o painel completo", async () => {
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, podeTrocar: false });
    vi.mocked(ponte.redeTrocar).mockRejectedValue(falha("sem-permissao", "Esta conta não troca a rede por aqui."));
    await abrir("rede");
    await userEvent.click(await screen.findByRole("button", { name: /Vizinho/ }));
    expect(await within(pe()).findByText("Esta conta não troca a rede por aqui.")).toBeInTheDocument();
    expect(ponte.abrirCompletos).toHaveBeenCalledWith("rede");
  });

  const FORA: EstadoRede = { ...REDE, internet: { tem: false, porque: "wifi-mudo", desde: new Date().setHours(0, 5, 0, 0) / 1000, desdeQueLigou: false } };

  it("sem internet mostra desde quando, o que continua e o que espera", async () => {
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...FORA, redes: [] });
    await abrir("rede");
    expect(await screen.findByText("Desde a 00:05. O Wi-Fi está ligado, mas a rede não responde.")).toBeInTheDocument();
    expect(titulo()).toHaveTextContent("Sem internet");
    expect(screen.getByText("Falar em vez de digitar")).toBeInTheDocument();
    expect(screen.getByText("O pedido de ajuda, que sai sozinho")).toBeInTheDocument();
    expect(screen.getByText(/Nenhuma rede por perto/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Letra" }));
    expect(await screen.findByText(/O tamanho da letra muda do mesmo jeito/)).toBeInTheDocument();
  });

  it("a internet volta e a frase some na hora do aviso, sem ninguém tocar em nada", async () => {
    let avisar = () => undefined as void;
    vi.mocked(ponte.aoMudarInternet).mockImplementation((f) => { avisar = f; return () => undefined; });
    vi.mocked(ponte.redeLer).mockResolvedValue(FORA);
    await abrir("rede");
    await waitFor(() => expect(titulo()).toHaveTextContent("Sem internet"));
    vi.mocked(ponte.redeLer).mockResolvedValue(REDE);
    act(() => avisar());
    await waitFor(() => expect(titulo()).toHaveTextContent("A sua rede"));
    expect(screen.queryByText("Espera a volta")).toBeNull();
  });

  it("quem não troca a rede fica sabendo quem troca", async () => {
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, podeTrocar: false });
    const tela = await abrir("rede");
    expect(await within(pe()).findByText(/quem administra a máquina/)).toBeInTheDocument();
    tela.unmount();
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...FORA, podeTrocar: false, daSala: true });
    await abrir("rede");
    expect(await within(pe()).findByText(/uma pessoa, na conta dela/)).toBeInTheDocument();
    expect(screen.queryByText("A cópia na nuvem")).toBeNull();
  });

  it("Wi-Fi desligado oferece ligar; computador sem placa, não", async () => {
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, wifi: "desligado", redes: [] });
    vi.mocked(ponte.redeLigarWifi).mockResolvedValue();
    const tela = await abrir("rede");
    await userEvent.click(await screen.findByRole("button", { name: "Ligar o Wi-Fi" }));
    expect(ponte.redeLigarWifi).toHaveBeenCalled();
    tela.unmount();
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, wifi: "sem-placa", cabo: true, redes: [] });
    await abrir("rede");
    expect(await screen.findByText(/Ele não tem Wi-Fi/)).toBeInTheDocument();
  });

  it("rede que ficou só na conta pode ir para a máquina", async () => {
    vi.mocked(ponte.redeLer).mockResolvedValue({ ...REDE, soDaConta: true });
    vi.mocked(ponte.redeDeixarNaMaquina).mockResolvedValue();
    await abrir("rede");
    await userEvent.click(await screen.findByRole("button", { name: "Guardar na máquina" }));
    expect(await screen.findByText(/A rede agora é da máquina/)).toBeInTheDocument();
  });
});

describe("Som, Letra, Conta e Atualização", () => {
  it("saída que não troca volta marcada na de antes, com a frase", async () => {
    vi.mocked(ponte.somTrocar).mockRejectedValue(falha("nao-deu", "A saída não trocou. Ficou a de antes."));
    await abrir("som");
    await userEvent.click(await screen.findByRole("radio", { name: /TV/ }));
    expect(ponte.somTrocar).toHaveBeenCalledWith(false, "tv");
    expect(await screen.findByText("A saída não trocou. Ficou a de antes.")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Caixa" })).toBeChecked();
    expect(screen.getByText(/Nenhum microfone/)).toBeInTheDocument();
  });

  it("o atalho de falar só aparece, com o caminho para trocar", async () => {
    vi.mocked(ponte.abrirAtalhos).mockResolvedValue();
    await abrir("som");
    expect(await screen.findByText("Super + Espaço")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Trocar o atalho" }));
    expect(ponte.abrirAtalhos).toHaveBeenCalled();
  });

  it("a letra muda num toque e a tela nova se acerta", async () => {
    vi.mocked(ponte.letraLer).mockResolvedValue({ nivel: "maior", telas: 2, atrasadas: 1 });
    vi.mocked(ponte.letraMudar).mockResolvedValue({ nivel: "maior", telas: 2, atrasadas: 0 });
    await abrir("letra");
    await userEvent.click(await screen.findByRole("button", { name: "Acertar as telas" }));
    expect(ponte.letraMudar).toHaveBeenLastCalledWith("maior");
    await userEvent.click(screen.getByRole("radio", { name: /Bem maior/ }));
    expect(ponte.letraMudar).toHaveBeenLastCalledWith("bem-maior");
  });

  it("a pergunta à IA só aparece onde existe, vem desligada e diz o que sai, para onde e de quem é a conta", async () => {
    await abrir("conta");
    await screen.findByText("Ana Exemplo");
    expect(screen.queryByText(/IA/)).toBeNull();
    act(() => screen.getByRole("button", { name: "Som" }).click());
    vi.mocked(ponte.contaLer).mockResolvedValue({ nome: "Ana Exemplo", usuario: "ana", administra: false, daSala: false, meuDia: true, perguntaIa: false });
    vi.mocked(ponte.contaPerguntaIa).mockResolvedValue();
    act(() => screen.getByRole("button", { name: "Conta" }).click());
    const caixa = await screen.findByRole("checkbox", { name: /Perguntar à IA/ });
    expect(caixa).not.toBeChecked();
    expect(caixa).toHaveAccessibleDescription(/Nada sai antes do seu toque.*Vai para a Anthropic.*o que você escreveu.*não vai.*sua assinatura do Claude/);
    await userEvent.click(caixa);
    expect(ponte.contaPerguntaIa).toHaveBeenCalledWith(true);
    expect(await within(pe()).findByText(/próxima vez que você abrir a busca/)).toBeInTheDocument();
  });

  it("o Meu dia desliga na conta da pessoa e não existe na da Sala", async () => {
    vi.mocked(ponte.contaMeuDia).mockResolvedValue();
    const tela = await abrir("conta");
    expect(await screen.findByText("Ana Exemplo")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("checkbox", { name: /Meu dia/ }));
    expect(ponte.contaMeuDia).toHaveBeenCalledWith(false);
    tela.unmount();
    vi.mocked(ponte.contaLer).mockResolvedValue({ nome: "Sede", usuario: "sede", administra: false, daSala: true, meuDia: true, perguntaIa: null });
    await abrir("conta");
    expect(await screen.findByRole("checkbox", { name: /Meu dia/ })).toBeDisabled();
  });

  it("reiniciar pede um segundo toque, e o primeiro lugar vira o Agora não", async () => {
    vi.mocked(ponte.reiniciar).mockResolvedValue();
    await abrir("atualizacao");
    await userEvent.click(await screen.findByRole("button", { name: "Reiniciar agora" }));
    expect(ponte.reiniciar).not.toHaveBeenCalled();
    const botoes = within(document.querySelector(".botoes") as HTMLElement).getAllByRole("button");
    expect(botoes.map((b) => b.textContent)).toEqual(["Agora não", "Sim, reiniciar"]);
    await userEvent.click(botoes[0]);
    await userEvent.click(screen.getByRole("button", { name: "Reiniciar agora" }));
    await userEvent.click(screen.getByRole("button", { name: "Sim, reiniciar" }));
    expect(ponte.reiniciar).toHaveBeenCalledTimes(1);
  });

  it("com outra conta aberta não reinicia, diz por quê, e o botão continua lá", async () => {
    const motivo = "A conta de luan está aberta por trás. Reiniciar fecharia os apps dessa pessoa.";
    vi.mocked(ponte.reiniciar).mockRejectedValue({ tipo: "nao-deu", mensagem: motivo });
    await abrir("atualizacao");
    await userEvent.click(await screen.findByRole("button", { name: "Reiniciar agora" }));
    await userEvent.click(screen.getByRole("button", { name: "Sim, reiniciar" }));
    expect(await screen.findByText(motivo)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Reiniciar agora" })).toBeEnabled();
  });
});
