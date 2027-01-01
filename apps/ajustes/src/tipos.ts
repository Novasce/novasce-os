import type { Internet } from "@novasce/ui";

export const PARTES = ["rede", "som", "letra", "conta", "atualizacao", "completos"] as const;
export type Parte = (typeof PARTES)[number];

export type Falha = { tipo: "sem-permissao" | "sem-servico" | "senha" | "nao-deu"; mensagem: string };

export type Rede = { id: string; nome: string; sinal: number; seguranca: "aberta" | "senha" | "outra"; conectada: boolean; guardada: boolean };
export type EstadoRede = {
  internet: Internet;
  cabo: boolean;
  wifi: "ligado" | "desligado" | "travado" | "sem-placa";
  redes: Rede[];
  soDaConta: boolean;
  podeTrocar: boolean;
  /** A conta da Sala, que não é de ninguém: não tem notas, documentos nem cópia na nuvem. */
  daSala: boolean;
};
export type Troca = { nome: string; daMaquina: boolean };

export type Aparelho = { id: string; nome: string; emUso: boolean; ligado: boolean };
export type EstadoSom = {
  volume: number;
  mudo: boolean;
  microfoneMudo: boolean;
  saidas: Aparelho[];
  microfones: Aparelho[];
  atalho: string | null;
  falaEmQualquerCampo: boolean;
};

export type Nivel = "normal" | "maior" | "bem-maior";
export type EstadoLetra = { nivel: Nivel; telas: number; atrasadas: number };

export type EstadoConta = { nome: string; usuario: string; administra: boolean; daSala: boolean; meuDia: boolean };

export type EstadoAtualizacao = {
  atual: string | null;
  dias: number | null;
  antiga: boolean;
  pronta: { versao: string; importante: boolean; muda: string; custo: string } | null;
  volta: Volta;
};

/** A outra versão guardada na máquina: a de antes, ou a nova depois de uma volta. */
export type Volta = {
  situacao: "nenhuma" | "antes" | "nova";
  outra: string | null;
  /** Já pedida: entra no próximo reinício. */
  pedida: boolean;
  /** Há quantos dias a busca por versão nova está segurada. */
  segurada: number | null;
  lembrar: boolean;
  administra: boolean;
  avisos: string[];
};
