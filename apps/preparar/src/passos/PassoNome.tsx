import { useEffect, useState, type FormEvent } from "react";
import { Botao, Campo, quemCuidaDela, Titulo, type Cuida } from "@novasce/ui";
import { api, frase } from "../api";
import type { Acao, Conta } from "../estado";

type Props = {
  /** O hostname: é a máquina, e não muda com o nome. */
  numero: string;
  /** O que já estava guardado ou digitado. */
  conta: Conta;
  contas: string[];
  despachar: (acao: Acao) => void;
};

/** A pergunta 4 da máquina que trabalha sozinha. */
export function PassoNome({ numero, conta, contas, despachar }: Props) {
  const [nome, setNome] = useState(conta.nome);
  const [email, setEmail] = useState(conta.email);
  const [cuida, setCuida] = useState<Cuida | null>(null);
  const [ocupado, setOcupado] = useState(false);
  const [erro, setErro] = useState("");
  const agora: Conta = { nome: nome.trim(), email: email.trim() };
  const pronto = agora.nome !== "" && !ocupado;

  useEffect(() => {
    api.quemCuida().then((q) => setCuida(q.cuida)).catch(() => setCuida({ tipo: "nao-sei" }));
  }, []);

  const guardar = async (e: FormEvent) => {
    e.preventDefault();
    if (!pronto) return;
    setOcupado(true);
    setErro("");
    try {
      const aviso = await api.guardarNome(agora);
      despachar({ tipo: "nome-guardado", conta: agora, aviso });
    } catch (falha) {
      setErro(frase(falha));
      setOcupado(false);
    }
  };

  return (
    <form className="passo" onSubmit={(e) => void guardar(e)}>
      <Titulo tamanho="grande" palavra="nome">Que nome ela tem?</Titulo>
      <p className="texto">O número é a máquina e não muda.</p>
      <div className="pessoa">
        <span>{numero}</span>
      </div>
      <div className="campos">
        <Campo rotulo="Nome dela" value={nome} maxLength={40} onChange={(e) => setNome(e.target.value)} autoComplete="off" />
        <Campo
          rotulo="E-mail dela, se já tiver"
          type="text"
          inputMode="email"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          autoComplete="off"
          mensagem="Dá para pôr depois, nos Ajustes."
        />
      </div>
      <div className="sobre-ela">
        <p className="texto">
          Quem cuida dela: {quemCuidaDela(cuida)}
          {/* Quem recebe é quem cuida das máquinas lá, e não quem cuida desta. */}
          {cuida?.tipo === "pessoa" || cuida?.tipo === "ninguem" ? " Se ela sumir, quem cuida das máquinas no Tenancy recebe o aviso." : ""}
        </p>
        <p className="texto">Conta própria: ela trabalha com o nome dela, não com o seu.</p>
      </div>
      <p className="aviso-erro" role="alert">{erro}</p>
      <div className="acoes">
        <Botao type="submit" variante="primario" disabled={!pronto}>Concluir</Botao>
        <Botao disabled={ocupado} onClick={() => despachar({ tipo: "criar-conta", conta: agora })}>
          {contas.length === 0 ? "Criar a conta de uma pessoa" : "Criar outra conta"}
        </Botao>
        <Botao disabled={ocupado} onClick={() => despachar({ tipo: "voltar-ao-papel" })}>Voltar ao começo</Botao>
      </div>
    </form>
  );
}
