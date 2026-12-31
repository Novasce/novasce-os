import type { Recomendado } from "../tipos";

/** O nome e o para que serve de cada um. Quem diz o que pode ser instalado é o `apps.toml` da imagem; o teste confere que as duas listas são a mesma. */
export const RECOMENDADOS: Recomendado[] = [
  { id: "zoom", nome: "Zoom", descricao: "Para reunião com cliente que usa Zoom.", flatpak: "us.zoom.Zoom", ficha: "zoom" },
  { id: "obs", nome: "OBS", descricao: "Gravar a tela para explicar algo ao cliente.", flatpak: "com.obsproject.Studio", ficha: "obs" },
  { id: "gimp", nome: "GIMP", descricao: "Ajustar uma imagem rápida.", flatpak: "org.gimp.GIMP", ficha: "gimp" },
  { id: "libreoffice", nome: "LibreOffice", descricao: "Documentos, planilhas e apresentações.", flatpak: "org.libreoffice.LibreOffice", ficha: "libreoffice" },
  { id: "thunderbird", nome: "Thunderbird", descricao: "O e-mail da Novasce no computador.", flatpak: "org.mozilla.Thunderbird", ficha: "thunderbird" },
  { id: "bitwarden", nome: "Bitwarden", descricao: "As senhas que são só suas.", flatpak: "com.bitwarden.desktop", ficha: "bitwarden" },
];
