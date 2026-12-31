import { Botao, InternetAgora } from "@novasce/ui";
import { useContext, useState } from "react";
import { comVolta } from "./frases";
import * as ponte from "./ponte";
import { Estado, FichaAoLado, Passo } from "./Passo";
import type { EstadoTela } from "./tipos";
import { usarCodigo } from "./usarCodigo";

export function Passo1({ estado, atualizar, aoTerminar }: { estado: EstadoTela; atualizar: () => Promise<unknown>; aoTerminar: () => void }) {
  const { f, tentar } = usarCodigo(ponte.tenancyIniciar, ponte.tenancyEsperar, () => void atualizar());
  const [semNavegador, setSemNavegador] = useState(false);
  const internet = useContext(InternetAgora);
  const codigo = f.fase === "esperando" || f.fase === "erro" ? f.codigo : undefined;
  const semRede = (f.fase === "erro" && f.erro.tipo === "sem-internet") || (f.fase === "esperando" && f.semRede);

  const abrir = async (url: string) => {
    setSemNavegador(false);
    await ponte.abrirUrl(url).catch(() => setSemNavegador(true));
  };

  return (
    <Passo
      etiqueta="Passo 1 de 3"
      titulo="Entre no Tenancy"
      palavra="Tenancy"
      para="É onde ficam as suas tarefas, os chamados e o seu dia. Entrar liga este computador à sua conta."
      lado={<FichaAoLado id="tenancy" />}
      estado={
        f.fase === "pedindo" ? <Estado andando>Pedindo um código ao Tenancy.</Estado>
        : f.fase === "erro" ? <Estado tom="erro">{comVolta(f.erro, internet)}</Estado>
        : f.fase === "pronto" ? <Estado tom="ok">{estado.pessoa ? `Feito. Oi, ${estado.pessoa.firstName}.` : "Feito."}</Estado>
        : semRede ? <Estado tom="erro" andando>Sem internet. O código continua valendo, e o Começar segue sozinho quando ela voltar.</Estado>
        : semNavegador && codigo ? <Estado tom="erro">{`O navegador não abriu. Abra ${codigo.url} nele e digite o código.`}</Estado>
        : <Estado tom="alerta" andando>Esperando você aprovar no navegador.</Estado>
      }
      acoes={
        <>
          {f.fase === "pronto" ? <Botao variante="primario" onClick={aoTerminar}>Continuar</Botao>
          : f.fase === "erro" ? <Botao variante="primario" onClick={tentar}>{f.erro.tipo === "recusado" ? "Pedir outro código" : "Tentar de novo"}</Botao>
          : <Botao variante="primario" desligado={codigo ? undefined : "O código ainda está chegando."} onClick={() => codigo && void abrir(codigo.url)}>Entrar no Tenancy</Botao>}
          {semRede ? <Botao onClick={() => void ponte.abrirWifi()}>Abrir o Wi-Fi</Botao> : null}
        </>
      }
    >
      <ol className="como">
        <li>O botão abre o Tenancy no navegador. Entre com o seu e-mail da Novasce.</li>
        <li>Confira se o código é este e aprove. Nenhuma senha é digitada aqui.</li>
      </ol>
      <div className="caixa-codigo">
        {f.fase === "pronto" ? (
          <span><b>{estado.pessoa?.name}</b><br />{estado.pessoa?.email}</span>
        ) : codigo ? (
          <><span className="mono codigo">{codigo.codigo}</span><button type="button" className="link" onClick={() => void ponte.copiar(codigo.codigo)}>Copiar o código</button></>
        ) : (
          <span className="esqueleto codigo-vazio" />
        )}
      </div>
    </Passo>
  );
}
