export type TelaInicial = { modo: "central" | "pedir" | "loja" | "senhas" | "esqueci" | "detalhe"; tela: string; detalhe: string | null };
export type Novidade = { versao: string; linha: string };
/** `conta` só vem quando o pedido sai pela máquina, que anota de que conta ele veio. */
export type PreparoPedido = { maquina: string | null; versao: string | null; conta: string | null; retrato: { id: number; imagem: string } | null };
export type ResultadoPedido = { tipo: "enviado" | "guardado" | "recusado"; numero: string | null; mensagem: string | null; id: string | null };
export type EstadoPedido = "chegou" | "espera-rede" | "respondido" | "resolvido" | "reaberto" | "conferir" | "recusado";
export type MeuPedido = {
  id: string;
  numero: string | null;
  texto: string;
  estado: EstadoPedido;
  respostas: { texto: string; jaTentada: boolean }[];
  perguntar: boolean;
  perguntaAberta: boolean;
  ate: string | null;
  talvez: { ticketId: string; numero: string | null; titulo: string }[];
  motivo: string | null;
};
export type MeusPedidos = { pedidos: MeuPedido[]; emDia: boolean };
export type Esqueci = { svg: string; titulo: string; linha: string };
export type MotivoDaLoja = "rede" | "espaco" | "outro";
export type AplicativoDaLoja = { id: string; estado: "disponivel" | "instalando" | "instalado"; motivo: MotivoDaLoja | null };
export type Loja = { rede: boolean; aplicativos: AplicativoDaLoja[] };
