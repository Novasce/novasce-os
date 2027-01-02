import type { Acesso, De, EstadoRede, Falha, Parte, Qual, Rede } from "./tipos";

export const NOME_DA_PARTE: Record<Parte, string> = { rede: "Rede", som: "Som", letra: "Letra", conta: "Conta", maquina: "A máquina", atualizacao: "Atualização", completos: "Completos" };

/** Cada linha tem no código o que a prova: `docs/sem-internet.md`. */
export function listasSemInternet(daSala: boolean): { continua: string[]; espera: string[] } {
  const continua = ["As notas e os documentos já baixados", "Falar em vez de digitar", "Os aplicativos instalados neste computador"];
  const espera = ["O Tenancy e a IA", "A cópia na nuvem", "O pedido de ajuda, que sai sozinho"];
  return daSala ? { continua: continua.slice(1), espera: [espera[0], espera[2]] } : { continua, espera };
}

/** O que o interruptor da pergunta à IA diz, ligado ou não: o que sai, para onde vai e de quem é a conta (docs/pedir-pela-busca.md). */
export const PERGUNTA_IA = [
  "Quando a busca não acha, ela oferece perguntar ao Claude. Nada sai antes do seu toque naquela linha.",
  "Vai para a Anthropic, que faz o Claude: o que você escreveu, trechos da ajuda da casa, a data e a versão do sistema. Se a pergunta falar de arquivos ou de tarefas, vão também o nome, a pasta e o dia dos arquivos, e o título, a situação e o dia das suas tarefas. O que há dentro dos arquivos não vai.",
  "Usa a sua assinatura do Claude e conta no limite dela.",
];

export const hora = (ms: number) => new Date(ms).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

export const semInternet = (r: EstadoRede | null) => r !== null && !r.internet.tem;

export function notaDaRede(r: Rede): string {
  if (r.conectada) return "Conectada";
  if (r.guardada) return "Senha já guardada";
  return { aberta: "Aberta, sem senha", senha: "Pede senha", outra: "Pede um cadastro" }[r.seguranca];
}

export const desatualizado = (em: number | null, f: Falha) => `${f.mensagem.split(". ")[0].replace(/\.$/, "")}. Aqui está o que valia às ${hora(em ?? Date.now())}.`;

export const DE_QUEM: Record<De, string> = { maquina: "Desta máquina", pessoa: "De uma pessoa", "nao-sei": "Não sei", ninguem: "Sem acesso" };

/** `serve`: para que ela usa. `para`: o que deixa de funcionar ao tirar. `fazer`: o que fazer quando não é dela. */
type TextoDoAcesso = { nome: string; serve: string; para?: string; fazer: string };
export const ACESSOS: Record<Qual, TextoDoAcesso> = {
  registro: { nome: "Registro no Tenancy", serve: "É por ele que o Tenancy conhece a máquina.", fazer: "Só sai no Tenancy, em Máquinas." },
  git: { nome: "Autor do git", serve: "O nome que vai no que ela grava.", para: "Ela para de gravar no git até ter nome e e-mail de novo.", fazer: "Guarde o nome e o e-mail dela aqui em cima." },
  "github-brain": { nome: "GitHub: notas", serve: "Uma chave que só lê as notas da casa, feita nesta máquina.", fazer: "Só sai no GitHub, nas chaves do repositório." },
  "github-agentes": { nome: "GitHub: agentes", serve: "Uma chave que só lê o programa dos agentes, feita nesta máquina.", fazer: "Só sai no GitHub, nas chaves do repositório." },
  claude: { nome: "Claude", serve: "Os agentes trabalham com ele.", para: "Os agentes param até alguém entrar no Claude de novo.", fazer: "Se for de uma pessoa, tire daqui. A conta dela continua." },
  codex: { nome: "Codex", serve: "Os agentes podem trabalhar com ele.", para: "O que usa o Codex para até alguém entrar de novo.", fazer: "Ele não diz de quem é. Na dúvida, tire e entre de novo." },
  email: { nome: "E-mail dos agentes", serve: "A caixa que os agentes leem.", fazer: "Só sai na conta do Google, apagando a senha de aplicativo." },
  drive: { nome: "Google Drive", serve: "Os arquivos que os agentes veem.", para: "Os agentes deixam de ver o Drive. Nada se apaga nele.", fazer: "Ele não diz de quem é. Na dúvida, tire e conecte de novo." },
  bitwarden: { nome: "Bitwarden", serve: "O cofre é de cada pessoa.", fazer: "Os agentes não precisam dele. Saia pelo próprio aplicativo." },
  tailscale: { nome: "Tailscale", serve: "É por onde se chega a ela de longe.", fazer: "Só sai no painel do Tailscale. Sem ele, ninguém chega de longe." },
};

/** Antes do segundo toque, com os agentes trabalhando. */
export const NO_MEIO = "Os agentes estão numa rodada, e ela pode parar.";

/** A linha de baixo de cada acesso. Nulo: ainda ninguém conferiu. */
export function notaDoAcesso(qual: Qual, a: Acesso | null): string {
  const t = ACESSOS[qual];
  if (a === null) return t.serve;
  if (a.de === "ninguem") return "Não há nada guardado nesta máquina.";
  const entrou = a.conta ? { git: `Sai como ${a.conta}.`, email: `A caixa é ${a.conta}.` }[qual as string] ?? `Entrou com ${a.conta}.` : "";
  return [entrou, a.de === "maquina" ? t.serve : t.fazer].filter(Boolean).join(" ");
}
