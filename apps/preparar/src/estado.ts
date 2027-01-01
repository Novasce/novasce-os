/** As quatro perguntas do Preparar esta máquina, e o fim. */
export type Papel = "notebook" | "autonoma" | "sede";
export type Passo = "papel" | "rede" | "registro" | "dono" | "pronto";
/** `id`: a pessoa veio da lista do time. Sem ele, foi digitada. */
export type Pessoa = { id: string | null; nome: string; email: string };

/** O nome e o e-mail da máquina que trabalha sozinha. `email` vazio: fica para depois. */
export type Conta = { nome: string; email: string };

/** O que o aplicativo devolve ao abrir (`comecar`, no comandos.rs). */
export type Inicio = {
  passo: Passo;
  registro: "aprovado" | "depois" | null;
  pessoa: Pessoa | null;
  refazendo: boolean;
  papel: Papel | null;
  contas: string[];
  nome: string;
  conta: { nome: string; email: string | null } | null;
};

/** Uma linha JSON do novasce-helper registrar. */
export type EventoDoHelper =
  | { evento: "codigo"; codigo: string; expiraEm: string }
  | { evento: "venceu" }
  | { evento: "aprovado"; maquina: string }
  | { evento: "negado" }
  | { evento: "expirado" }
  | { evento: "sem-modulo" }
  | { evento: "erro"; mensagem: string };

export type Registro =
  /** `trocou`: o código de antes venceu e outro veio sozinho. */
  | { tipo: "parado"; trocou: boolean }
  | { tipo: "esperando"; codigo: string; trocou: boolean }
  | { tipo: "aprovado" }
  | { tipo: "negado" }
  | { tipo: "expirado" }
  | { tipo: "sem-modulo" }
  | { tipo: "sem-internet" }
  | { tipo: "erro"; mensagem: string }
  | { tipo: "depois" };

export type Estado = {
  passo: Passo;
  papel: Papel | null;
  rede: string | null;
  registro: Registro;
  /** Quem estava escolhido quando a máquina parou, na pergunta 4. */
  pessoa: Pessoa | null;
  contas: string[];
  /** O número da máquina: o hostname. */
  nome: string;
  /** O nome que a pessoa deu à que trabalha sozinha, guardado ou ainda no campo. */
  conta: Conta;
  /** Na que trabalha sozinha, a pergunta 4 é o nome; a conta de uma pessoa se cria à parte. */
  criandoConta: boolean;
  /** O que ficou por fazer ao guardar o nome, para dizer no fim. */
  aviso: string | null;
  refazendo: boolean;
};

export type Acao =
  | { tipo: "papel-definido"; papel: Papel; nome: string }
  | { tipo: "rede-pronta"; rede: string }
  | { tipo: "voltar-a-rede" }
  | { tipo: "voltar-ao-papel" }
  | { tipo: "registro-iniciado" }
  | { tipo: "evento-do-registro"; evento: EventoDoHelper }
  | { tipo: "sem-internet" }
  | { tipo: "seguir-aprovada" }
  | { tipo: "registrar-depois" }
  | { tipo: "outra-pessoa" }
  | { tipo: "conta-criada"; login: string }
  | { tipo: "criar-conta"; conta: Conta }
  | { tipo: "voltar-ao-nome" }
  | { tipo: "nome-guardado"; conta: Conta; aviso: string | null }
  | { tipo: "concluir" };

const PARADO: Registro = { tipo: "parado", trocou: false };

export function estadoDe(inicio: Inicio): Estado {
  const { registro, conta, ...resto } = inicio;
  // A queda no meio da conta de uma pessoa volta a ela, e não ao nome.
  return { ...resto, conta: { nome: conta?.nome ?? "", email: conta?.email ?? "" }, criandoConta: inicio.pessoa !== null, aviso: null, rede: null, registro: registro ? { tipo: registro } : PARADO };
}

export function reduzir(estado: Estado, acao: Acao): Estado {
  switch (acao.tipo) {
    case "papel-definido":
      return { ...estado, papel: acao.papel, nome: acao.nome, passo: "rede" };
    case "rede-pronta":
      return { ...estado, rede: acao.rede, passo: "registro" };
    case "voltar-a-rede":
      return { ...estado, registro: PARADO, passo: "rede" };
    // O registro não vai junto: se ele ainda serve para o papel escolhido, a própria máquina diz.
    case "voltar-ao-papel":
      return { ...estado, registro: PARADO, criandoConta: false, passo: "papel" };
    case "registro-iniciado":
      return { ...estado, registro: PARADO };
    case "evento-do-registro":
      return { ...estado, registro: depoisDoEvento(estado.registro, acao.evento) };
    case "sem-internet":
      return { ...estado, registro: { tipo: "sem-internet" } };
    case "seguir-aprovada":
      return { ...estado, passo: "dono" };
    case "registrar-depois":
      return { ...estado, registro: { tipo: "depois" }, passo: "dono" };
    case "outra-pessoa":
      return { ...estado, pessoa: null };
    case "conta-criada":
      return { ...estado, pessoa: null, criandoConta: false, contas: [...estado.contas, acao.login], passo: estado.papel === "notebook" ? "pronto" : "dono" };
    case "criar-conta":
      return { ...estado, conta: acao.conta, criandoConta: true };
    case "voltar-ao-nome":
      return { ...estado, criandoConta: false };
    case "nome-guardado":
      return { ...estado, conta: acao.conta, aviso: acao.aviso, passo: "pronto" };
    case "concluir":
      return { ...estado, passo: "pronto" };
  }
}

function depoisDoEvento(antes: Registro, evento: EventoDoHelper): Registro {
  // Aprovada é o fim: o que um pedido antigo ainda disser não desfaz.
  if (antes.tipo === "aprovado") return antes;
  switch (evento.evento) {
    case "codigo":
      return { tipo: "esperando", codigo: evento.codigo, trocou: antes.tipo === "parado" && antes.trocou };
    case "venceu":
      return { tipo: "parado", trocou: true };
    case "erro":
      return { tipo: "erro", mensagem: evento.mensagem };
    default:
      return { tipo: evento.evento };
  }
}

/** O que fica anotado para voltar à mesma pergunta depois de desligar. */
export function anotacao({ passo, registro }: Estado): { passo: Passo; registro: Inicio["registro"] } {
  return { passo, registro: registro.tipo === "aprovado" || registro.tipo === "depois" ? registro.tipo : null };
}

/** "R7M2PX" vira "R7M 2PX". */
export function formatarCodigo(codigo: string): string {
  return codigo.length === 6 ? `${codigo.slice(0, 3)} ${codigo.slice(3)}` : codigo;
}

export const NOME_DO_PAPEL: Record<Papel, string> = {
  notebook: "De uma pessoa",
  autonoma: "Trabalha sozinha",
  sede: "Fica na TV",
};

export type ItemDaLateral = { passo: Passo; texto: string; situacao: "feito" | "agora" | "falta" };

const ORDEM: Passo[] = ["papel", "rede", "registro", "dono"];

export function lateral(estado: Estado): ItemDaLateral[] {
  const atual = estado.passo === "pronto" ? ORDEM.length : ORDEM.indexOf(estado.passo);
  const deUmaPessoa = estado.papel === "notebook";
  const itens: Record<Passo, { nome: string; feito: string }> = {
    papel: { nome: "Para que serve", feito: estado.papel ? NOME_DO_PAPEL[estado.papel] : "" },
    rede: { nome: "Rede", feito: estado.rede ? `Rede: ${estado.rede}` : "Rede" },
    registro: { nome: "Código", feito: estado.registro.tipo === "depois" ? "Código: depois" : "Aprovada" },
    dono:
      estado.papel === "autonoma"
        ? { nome: "Nome", feito: `Nome: ${estado.conta.nome}` }
        : {
            nome: estado.papel === null || deUmaPessoa ? "De quem é" : "Contas pessoais",
            feito: deUmaPessoa ? `De quem é: ${estado.contas.at(-1) ?? ""}` : `Contas pessoais: ${estado.contas.length}`,
          },
    pronto: { nome: "", feito: "" },
  };
  return ORDEM.map((passo, i) =>
    i < atual
      ? { passo, texto: `✓ ${itens[passo].feito}`, situacao: "feito" }
      : { passo, texto: `${i + 1}. ${itens[passo].nome}`, situacao: i === atual ? "agora" : "falta" },
  );
}
