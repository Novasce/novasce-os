import { Botao } from "@novasce/ui";
import { Moldura } from "../Moldura";
import { usePedido, type Leitura } from "../leitura";
import * as ponte from "../ponte";

const PRONTA: Leitura<true> = { dados: true, falha: null, em: null, reler: async () => undefined, segurar: () => undefined };

export function Completos({ semRede }: { semRede: boolean }) {
  const pedido = usePedido("completos", PRONTA);
  return (
    <Moldura parte="completos" titulo="Os ajustes completos" resumo="Tudo o que o computador deixa mudar, no painel do KDE." leitura={PRONTA} pedido={pedido} semRede={semRede ? "Sem internet. O painel abre do mesmo jeito." : null} esqueleto={0} completos={false}>
      <div className="aviso">
        <p>Telas, teclado, mouse, impressoras, Bluetooth, atalhos e o resto ficam lá.</p>
        <Botao variante="primario" onClick={() => void pedido.fazer("abrir", () => ponte.abrirCompletos("completos"))}>Abrir os ajustes completos</Botao>
      </div>
    </Moldura>
  );
}
