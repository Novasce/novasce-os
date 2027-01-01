/** Quem cuida da máquina que trabalha sozinha, como o Tenancy diz (`quem_cuida`, no novasce-ajustes). */
export type Cuida = { tipo: "pessoa"; nome: string } | { tipo: "ninguem" | "sem-registro" | "sem-rede" | "nao-sei" };
export type QuemCuida = { cuida: Cuida; noTenancy: string | null };

const SEM_PESSOA: Record<Exclude<Cuida["tipo"], "pessoa">, string> = {
  ninguem: "ninguém ainda. Escolha no Tenancy, em Máquinas.",
  "sem-registro": "ninguém ainda. Ela precisa do registro no Tenancy primeiro.",
  "sem-rede": "sem internet para perguntar ao Tenancy.",
  "nao-sei": "o Tenancy não respondeu.",
};

/** O que vem depois de "Quem cuida dela:". Nulo: ainda perguntando. */
export function quemCuidaDela(c: Cuida | null): string {
  if (c === null) return "perguntando ao Tenancy.";
  return c.tipo === "pessoa" ? `${c.nome}.` : SEM_PESSOA[c.tipo];
}
