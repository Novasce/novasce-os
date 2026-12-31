// A mesa da cara nova. Quem roda é o novasce-cara ligar, depois de guardar a mesa de antes.
for (const p of panels()) p.remove();
for (const d of desktops()) {
  for (const w of d.widgets()) w.remove();
  // Os arquivos da Área de trabalho continuam na pasta e em Arquivos; só não aparecem soltos no fundo.
  d.currentConfigGroup = ["General"];
  d.writeConfig("filterMode", 2);
  d.writeConfig("filterMimeTypes", ["all/all"]);
  d.writeConfig("filterPattern", "*");
  d.wallpaperPlugin = "com.novasce.frequencia";
}

const topo = new Panel();
topo.location = "top";
topo.height = 50; // de 52 para cima a bandeja do KDE quebra em duas linhas (Plasma 6.8)
topo.floating = false;
topo.hiding = "none";
topo.lengthMode = "fill";
topo.addWidget("com.novasce.topo").globalShortcut = "Meta+Space";

// Os sinais são os de verdade, os mesmos da mesa de hoje: a bandeja do KDE com os quatro da casa.
const bandeja = topo.addWidget("org.kde.plasma.systemtray");
bandeja.currentConfigGroup = ["General"];
bandeja.writeConfig("shownItems", ["novasce-0-atualizacao", "novasce-1-falar", "novasce-2-nuvem", "novasce-3-senhas", "novasce-4-ajuda"]);

const relogio = topo.addWidget("org.kde.plasma.digitalclock");
relogio.currentConfigGroup = ["Appearance"];
relogio.writeConfig("showDate", true);
relogio.writeConfig("dateDisplayFormat", 1); // ao lado da hora
relogio.writeConfig("dateFormat", "custom");
relogio.writeConfig("customDateFormat", "dddd, d");
relogio.writeConfig("autoFontAndSize", false);
relogio.writeConfig("fontFamily", "Inter Tight");
relogio.writeConfig("fontSize", 12);
relogio.writeConfig("fontWeight", 400);

const respiro = topo.addWidget("org.kde.plasma.panelspacer");
respiro.currentConfigGroup = ["General"];
respiro.writeConfig("expanding", false);
respiro.writeConfig("length", 20);

const linha = new Panel();
linha.location = "bottom";
linha.height = 112;
linha.floating = false;
linha.hiding = "none";
linha.lengthMode = "fill";
linha.addWidget("com.novasce.linha");
