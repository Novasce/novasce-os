import { useEffect, useState, type FormEvent } from "react";
import { Botao, Campo, Titulo } from "@novasce/ui";
import { api, frase, type MembroDoTime } from "../api";
import type { Acao, Papel, Pessoa } from "../estado";

type Props = {
  papel: Papel;
  registrado: boolean;
  /** Quem estava escolhido quando a máquina parou no meio da conta: só falta a senha. */
  pessoaDeAntes: Pessoa | null;
  contas: string[];
  despachar: (acao: Acao) => void;
};

export const SENHA_MINIMA = 8;

/** A senha da pessoa e a repetição: pronta quando tem o mínimo e as duas batem. */
export function lerSenha(senha: string, repetida: string): { pronta: boolean; aviso: string } {
  const naoBatem = repetida !== "" && repetida !== senha;
  return {
    pronta: senha.length >= SENHA_MINIMA && senha === repetida,
    aviso: naoBatem ? "As duas senhas não batem." : "",
  };
}

export function PassoDono({ papel, registrado, pessoaDeAntes, contas, despachar }: Props) {
  // Com a pessoa já escolhida, a lista não se busca: ela pede a senha de administrador e não muda nada.
  const buscar = registrado && pessoaDeAntes === null;
  const [time, setTime] = useState<MembroDoTime[] | null>(null);
  const [avisoDoTime, setAvisoDoTime] = useState("");
  const [escolhido, setEscolhido] = useState<string | null>(null);
  const [nome, setNome] = useState("");
  const [email, setEmail] = useState("");
  const [senha, setSenha] = useState("");
  const [repetida, setRepetida] = useState("");
  const [ocupado, setOcupado] = useState(false);
  const [erro, setErro] = useState("");

  useEffect(() => {
    if (!buscar) return;
    api
      .listarTime()
      .then(setTime)
      .catch((e) => {
        setAvisoDoTime(frase(e));
        setTime([]);
      });
  }, [buscar]);

  const carregando = buscar && time === null;
  const lista = (buscar && time) || [];
  const pelaLista = lista.length > 0;
  const deUmaPessoa = papel === "notebook";
  const daLista = lista.find((p) => p.id === escolhido);
  const digitada: Pessoa | null = nome.trim() !== "" && email.includes("@") ? { id: null, nome: nome.trim(), email: email.trim() } : null;
  // Só a máquina de uma pessoa tem dono no Tenancy.
  const pessoa: Pessoa | null =
    pessoaDeAntes ??
    (pelaLista ? (daLista ? { id: deUmaPessoa ? daLista.id : null, nome: daLista.name, email: daLista.email } : null) : carregando ? null : digitada);
  const leituraDaSenha = lerSenha(senha, repetida);
  const pronto = pessoa !== null && leituraDaSenha.pronta;
  // Na máquina de uma pessoa, a conta é a resposta. Se ela já existe, dá para seguir sem criar outra.
  const podeConcluir = !deUmaPessoa || (contas.length > 0 && !pessoaDeAntes);

  function limpar() {
    setEscolhido(null);
    setNome("");
    setEmail("");
    setSenha("");
    setRepetida("");
  }

  async function fazer(acao: () => Promise<void>) {
    setOcupado(true);
    setErro("");
    try {
      await acao();
    } catch (e) {
      setErro(frase(e));
    } finally {
      setOcupado(false);
    }
  }

  const criar = (e: FormEvent) => {
    e.preventDefault();
    if (!pessoa || !pronto || ocupado) return;
    void fazer(async () => {
      const login = await api.criarConta(pessoa, senha);
      limpar();
      despachar({ tipo: "conta-criada", login });
    });
  };

  const concluir = () =>
    fazer(async () => {
      if (papel === "sede") await api.prepararSede();
      despachar({ tipo: "concluir" });
    });

  const outraPessoa = () =>
    fazer(async () => {
      await api.trocarPessoa();
      limpar();
      despachar({ tipo: "outra-pessoa" });
    });

  const peca = papel !== "sede" ? "" : "Se mais alguém entra nesta máquina, crie a conta agora. Se não, conclua. ";
  const explicacao = pessoaDeAntes
    ? "A máquina parou antes de terminar a conta. Falta a pessoa digitar a senha dela."
    : pelaLista
      ? "Escolha a pessoa e peça para ela digitar a senha dela. A conta já entra com essa senha."
      : "Digite o nome e o e-mail da pessoa e peça para ela digitar a senha dela. A conta já entra com essa senha.";

  return (
    <form className="passo" onSubmit={criar}>
      {deUmaPessoa ? <Titulo tamanho="grande" palavra="quem">De quem ela é?</Titulo> : <Titulo tamanho="grande">Contas pessoais</Titulo>}
      <p className="texto">{peca}{explicacao}</p>
      {avisoDoTime && (
        <p className="linha-estado linha-estado--alerta">
          <span className="ponto" aria-hidden="true" />
          {avisoDoTime}
        </p>
      )}
      {pessoaDeAntes ? (
        <div className="pessoa">
          <b>{pessoaDeAntes.nome}</b>
          <span>{pessoaDeAntes.email}</span>
        </div>
      ) : carregando ? (
        <p className="texto texto--apagado">Buscando a lista do time.</p>
      ) : pelaLista ? (
        <div className="time" role="radiogroup" aria-label="Pessoa do time">
          {lista.map((p) => (
            <button
              key={p.id}
              type="button"
              role="radio"
              aria-checked={escolhido === p.id}
              aria-label={`${p.name}, ${p.email}`}
              className="cartao-escolha"
              onClick={() => setEscolhido(p.id)}
            >
              <b>{p.name}</b>
              <span>{p.email}</span>
            </button>
          ))}
        </div>
      ) : (
        <div className="campos">
          <Campo rotulo="Nome completo" value={nome} onChange={(e) => setNome(e.target.value)} autoComplete="off" />
          <Campo rotulo="E-mail da Novasce" type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="off" />
        </div>
      )}
      <div className="campos">
        <Campo
          rotulo="Senha da pessoa"
          type="password"
          value={senha}
          onChange={(e) => setSenha(e.target.value)}
          autoComplete="new-password"
          mensagem={`Pelo menos ${SENHA_MINIMA} caracteres. Só a pessoa sabe.`}
        />
        <Campo
          rotulo="Repita a senha"
          type="password"
          value={repetida}
          onChange={(e) => setRepetida(e.target.value)}
          autoComplete="new-password"
          mensagem={leituraDaSenha.aviso}
          erro={leituraDaSenha.aviso !== ""}
        />
      </div>
      {podeConcluir && (
        <p className="texto texto--apagado">
          {contas.length === 0 ? "Nenhuma conta pessoal nesta máquina ainda." : `Contas nesta máquina: ${contas.join(", ")}.`}
        </p>
      )}
      <p className="aviso-erro" role="alert">{erro}</p>
      <div className="acoes">
        <Botao type="submit" variante="primario" disabled={!pronto || ocupado}>
          Criar a conta
        </Botao>
        {papel === "autonoma" ? (
          <Botao disabled={ocupado} onClick={() => despachar({ tipo: "voltar-ao-nome" })}>Voltar ao nome</Botao>
        ) : podeConcluir && (
          <Botao disabled={ocupado} onClick={() => void concluir()}>
            {deUmaPessoa ? "Seguir sem criar outra" : "Concluir"}
          </Botao>
        )}
        {pessoaDeAntes && (
          <Botao disabled={ocupado} onClick={() => void outraPessoa()}>
            É outra pessoa
          </Botao>
        )}
        <Botao disabled={ocupado} onClick={() => despachar({ tipo: "voltar-ao-papel" })}>
          Voltar ao começo
        </Botao>
      </div>
    </form>
  );
}
