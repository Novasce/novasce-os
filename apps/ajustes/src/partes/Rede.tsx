import { Botao, linhaSemInternet } from "@novasce/ui";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { useListaFirme, usePedido, type Leitura } from "../leitura";
import { Aviso, Moldura } from "../Moldura";
import * as ponte from "../ponte";
import { listasSemInternet, notaDaRede, semInternet } from "../textos";
import type { EstadoRede, Rede as UmaRede } from "../tipos";

const NENHUMA: UmaRede[] = [];
const ENTROU = {
  maquina: (nome: string) => `Conectado em ${nome}. A rede fica guardada na máquina.`,
  conta: (nome: string) => `Conectado em ${nome}. A rede fica guardada só na sua conta.`,
};

export function Rede({ leitura }: { leitura: Leitura<EstadoRede> }) {
  const pedido = usePedido("rede", leitura);
  const [digitando, setDigitando] = useState<string | null>(null);
  const r = leitura.dados;
  const sem = semInternet(r);

  const redes = useListaFirme(r?.redes ?? NENHUMA, digitando !== null);

  // A lista que já existe aparece na hora, e a procura nova vem por trás. No meio de uma troca, não.
  const trocando = pedido.fazendo !== null;
  useEffect(() => {
    if (trocando) return;
    const procurar = () => void (document.hidden || ponte.redeProcurar().catch(() => undefined));
    procurar();
    const relogio = setInterval(procurar, 15_000);
    return () => clearInterval(relogio);
  }, [trocando]);

  const trocar = async (rede: UmaRede, senha: string | null) => {
    const falha = await pedido.fazer(rede.id, async () => {
      const t = await ponte.redeTrocar(rede.id, senha);
      return ENTROU[t.daMaquina ? "maquina" : "conta"](t.nome);
    });
    // A senha guardada que não serve mais abre o campo ali mesmo.
    setDigitando(falha?.tipo === "senha" ? rede.id : null);
  };
  const escolher = (rede: UmaRede) => {
    if (r?.podeTrocar && rede.seguranca === "senha" && !rede.guardada) {
      pedido.limpar();
      setDigitando(rede.id);
    } else void trocar(rede, null);
  };

  return (
    <Moldura
      parte="rede"
      titulo={sem ? "Sem internet" : "A sua rede"}
      resumo={r ? (sem ? linhaSemInternet(r.internet) : resumoDaRede(r)) : "As redes por perto e a que está em uso."}
      leitura={leitura}
      pedido={pedido}
      semRede={r && !r.podeTrocar ? (r.daSala ? "A conta da Sala vê as redes. Quem troca é uma pessoa, na conta dela." : "Esta conta vê as redes. Quem troca é quem administra a máquina.") : null}
      esqueleto={5}
    >
      {r ? (
        <>
          {sem ? <SemInternet daSala={r.daSala} /> : null}
          <ListaDeRedes r={r} redes={redes} fazendo={pedido.fazendo} digitando={digitando} escolher={escolher} entrar={(rede, senha) => void trocar(rede, senha)} desistir={() => setDigitando(null)} pedido={pedido} />
        </>
      ) : null}
    </Moldura>
  );
}

function resumoDaRede(r: EstadoRede): string {
  if (r.cabo) return "O cabo de rede está ligado e na internet.";
  if (!r.podeTrocar) return "A rede em uso e as que estão por perto.";
  return "Escolha outra para trocar. Se ela não entrar, você volta para a de agora.";
}

function SemInternet({ daSala }: { daSala: boolean }) {
  const { continua, espera } = listasSemInternet(daSala);
  const lista = (titulo: string, itens: string[]) => (
    <section>
      <h2 className="etq">{titulo}</h2>
      <ul>{itens.map((i) => <li key={i}>{i}</li>)}</ul>
    </section>
  );
  return (
    <div className="sem-internet">
      {lista("Continua funcionando", continua)}
      {lista("Espera a volta", espera)}
    </div>
  );
}

type ListaProps = {
  r: EstadoRede;
  redes: UmaRede[];
  fazendo: string | null;
  digitando: string | null;
  escolher: (rede: UmaRede) => void;
  entrar: (rede: UmaRede, senha: string) => void;
  desistir: () => void;
  pedido: ReturnType<typeof usePedido>;
};

function ListaDeRedes({ r, redes, fazendo, digitando, escolher, entrar, desistir, pedido }: ListaProps) {
  if (r.wifi === "sem-placa") return <Aviso texto={r.cabo ? "Este computador usa a rede pelo cabo. Ele não tem Wi-Fi." : "Este computador não tem Wi-Fi. Ligue o cabo de rede."} />;
  if (r.wifi === "travado") return <Aviso texto="O Wi-Fi está desligado por uma tecla ou chave do computador. Ligue por ela." />;
  if (r.wifi === "desligado")
    return (
      <Aviso texto="Com o Wi-Fi ligado, as redes por perto aparecem aqui.">
        <Botao variante="primario" onClick={() => void pedido.fazer("ligar", async () => { await ponte.redeLigarWifi(); })}>Ligar o Wi-Fi</Botao>
      </Aviso>
    );
  if (redes.length === 0)
    return (
      <Aviso texto="Nenhuma rede por perto. As que aparecerem ficam nesta lista: chegue mais perto do roteador.">
        <Botao onClick={() => void pedido.fazer("procurar", async () => { await ponte.redeProcurar(); })}>Procurar de novo</Botao>
      </Aviso>
    );
  return (
    <ul className="linhas" aria-label="Redes por perto">
      {redes.map((rede) => (
        <li key={rede.id} className={`linha ${rede.conectada ? "em-uso" : ""}`}>
          {digitando === rede.id ? (
            <Senha rede={rede} ocupado={fazendo === rede.id} entrar={(s) => entrar(rede, s)} desistir={desistir} />
          ) : rede.conectada ? (
            <div className="linha-dentro">
              <Miolo rede={rede} nota={r.soDaConta ? "Conectada, só na sua conta" : "Conectada"} />
              {r.soDaConta && rede.seguranca === "senha" ? (
                <Botao tamanho="pequeno" onClick={() => void pedido.fazer("guardar", async () => { await ponte.redeDeixarNaMaquina(); return "A rede agora é da máquina: ela conecta antes de alguém entrar."; })}>Guardar na máquina</Botao>
              ) : null}
            </div>
          ) : (
            <button type="button" className="linha-dentro" aria-busy={fazendo === rede.id || undefined} onClick={() => escolher(rede)}>
              <Miolo rede={rede} nota={fazendo === rede.id ? "Conectando" : notaDaRede(rede)} />
            </button>
          )}
        </li>
      ))}
    </ul>
  );
}

function Miolo({ rede, nota }: { rede: UmaRede; nota: string }) {
  return (
    <>
      <Sinal valor={rede.sinal} />
      <span className="nome">{rede.nome}</span>
      <span className="nota-linha">{nota}</span>
    </>
  );
}

/** O campo da senha ocupa a mesma linha da rede. A senha some da memória da tela ao sair dela. */
function Senha({ rede, ocupado, entrar, desistir }: { rede: UmaRede; ocupado: boolean; entrar: (s: string) => void; desistir: () => void }) {
  const [senha, setSenha] = useState("");
  const [ver, setVer] = useState(false);
  const campo = useRef<HTMLInputElement>(null);
  useEffect(() => campo.current?.focus({ preventScroll: true }), []);
  const mandar = (e: FormEvent) => {
    e.preventDefault();
    if (!ocupado && senha) entrar(senha);
  };
  return (
    <form className="linha-dentro senha" onSubmit={mandar} onKeyDown={(e) => { if (e.key === "Escape" && !ocupado) desistir(); }}>
      <Sinal valor={rede.sinal} />
      <span className="nome">{rede.nome}</span>
      <input ref={campo} type={ver ? "text" : "password"} aria-label={`Senha de ${rede.nome}`} placeholder="Senha da rede" autoComplete="off" spellCheck={false} readOnly={ocupado} value={senha} onChange={(e) => setSenha(e.target.value)} />
      <label className="ver"><input type="checkbox" checked={ver} onChange={(e) => setVer(e.target.checked)} />Ver</label>
      <Botao tamanho="pequeno" variante="primario" type="submit" className="entrar" aria-busy={ocupado || undefined} desligado={!senha ? "Digite a senha da rede" : undefined}>{ocupado ? "Conectando" : "Conectar"}</Botao>
      <Botao tamanho="pequeno" desligado={ocupado ? "Espere a resposta da rede" : undefined} onClick={desistir}>Cancelar</Botao>
    </form>
  );
}

function Sinal({ valor }: { valor: number }) {
  const cheias = Math.max(1, Math.ceil(valor / 25));
  return (
    <svg className="sinal" viewBox="0 0 18 14" role="img" aria-label={`Sinal ${cheias} de 4`}>
      {[0, 1, 2, 3].map((n) => <rect key={n} className={n < cheias ? "cheia" : ""} x={n * 5} y={10 - n * 3.3} width="3" height={4 + n * 3.3} />)}
    </svg>
  );
}
