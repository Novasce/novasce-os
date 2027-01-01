import type { Internet } from "@novasce/ui";
import type { EstadoTela } from "./tipos";

/** Rede ligada, e a internet não responde à conferência do sistema. */
export const MUDA: Internet = { tem: false, porque: "wifi-mudo", desde: null, desdeQueLigou: false };
export const FORA: Internet = { ...MUDA, porque: "sem-rede" };
export const TEM: Internet = { ...FORA, tem: true, porque: null };

export const estadoDeTeste: EstadoTela = {
  tela: "passo1", passosFeitos: 0, pessoa: null, boasVindas: null, antesDoPasso1: true, espacos: [], kitDisponivel: false,
  extras: { nuvem: false, senhas: false, voz: false }, manha: true,
  descobertas: { falou: false, pediuAjuda: false, achouNota: false, trocouAtalho: false },
  ias: [], iasInstaladas: [], claudeLigado: false, githubConfigurado: true, githubLogin: null, brainRepo: null, movimento: 1, sincronizar: null, googleConectado: false, vozQualquerCampo: true,
};
