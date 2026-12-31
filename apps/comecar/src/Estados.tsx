import { Botao, Frequencia, Titulo } from "@novasce/ui";

/** A mesma moldura dos passos, vazia: quando o passo chega, nada muda de lugar. */
export function Carregando() {
  return (
    <div className="janela-comecar" aria-busy="true" aria-label="Carregando o Começar">
      <header className="topo" />
      <main className="conteudo">
        <div className="passo">
          <div className="passo-corpo"><div className="esqueleto" style={{ height: 36, width: "60%" }} /><div className="esqueleto" style={{ height: 180 }} /></div>
          <div className="lado"><div className="esqueleto" style={{ height: 300 }} /></div>
        </div>
      </main>
    </div>
  );
}

export function ErroCarregar({ tentar }: { tentar: () => void }) {
  return (
    <div className="janela-erro">
      <section className="estado-centro">
        <Titulo palavra="carregou">O Começar não carregou. Nada do que você já fez se perdeu.</Titulo>
        <p>O serviço da máquina não respondeu. Tente de novo; se continuar, peça ajuda pelo ponto de interrogação da barra.</p>
        <Botao variante="primario" onClick={tentar}>Tentar de novo</Botao>
      </section>
      <Frequencia className="onda-erro" />
    </div>
  );
}
