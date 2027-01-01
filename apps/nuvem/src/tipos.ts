export const PASTAS = ["brain", "espacos", "documentos", "downloads"] as const;
export type Qual = (typeof PASTAS)[number];

export type Falha = { tipo: "ocupado" | "mudou" | "senha" | "nao-deu"; mensagem: string };

export type Marca = "duas-versoes" | "so-aqui" | "nao-sei" | "espera-rede" | "subindo" | "salvo";
export type ItemPasta = { caminho: string; nome: string; dentroDe: string | null; ePasta: boolean; marca: Marca };
export type Pasta = { existe: boolean; itens: ItemPasta[]; foraDaLista: number; frase: string };

export type Versao = {
  caminho: string;
  hash: string;
  titulo: string;
  quando: number | null;
  linha: string | null;
  falta: string | null;
  mais: number;
  daParaLer: boolean;
};
export type Nota = { caminho: string; versoes: Versao[] };
export type Vista = Pick<Versao, "caminho" | "hash">;
export type Escolha = { tipo: "fica"; caminho: string } | { tipo: "todas" };
