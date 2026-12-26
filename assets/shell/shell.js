// MDVIEW — casca da janela: barra, abas, favoritos, árvore de arquivos, índice, tela inicial, splash, Sobre, aviso e arrastar.
// Sem dependências. Roda offline. O Rust é dono do estado; esta página só desenha e envia comandos (window.ipc.postMessage).
(function () {
  "use strict";

  // ---------- Textos (pt padrão, en). Todo texto visível da casca sai daqui. ----------
  var DICT = {
    pt: {
      skip: "Pular para o conteúdo",
      brandName: "MDView by Andreunix",
      open: "Abrir",
      openTitle: "Abrir arquivo (Ctrl+O)",
      backTitle: "Voltar (Alt+←)",
      forwardTitle: "Avançar (Alt+→)",
      theme: "Tema",
      theme_andreunix: "Andreunix",
      theme_light: "Claro",
      theme_dark: "Escuro",
      themeTitle: "Trocar tema (Andreunix, claro, escuro)",
      help: "Sobre",
      helpTitle: "Sobre e atalhos (F1)",
      coffee: "Buy Me a Coffee",
      coffeeTitle: "Apoiar o projeto (abre no navegador)",
      tabsLabel: "Abas",
      tabHome: "Início",
      tabNew: "Nova aba (Ctrl+T)",
      tabClose: "Fechar aba",
      favTitle: "Favoritar arquivo (Ctrl+D)",
      favTitleOn: "Tirar dos favoritos (Ctrl+D)",
      favsTitle: "Favoritos",
      favsEmpty: "Nenhum favorito ainda. Abra um arquivo e clique na estrela da barra (ou Ctrl+D) para deixá-lo aqui, sempre à mão.",
      favsEmptyShort: "Nenhum favorito ainda.",
      favsRemove: "Remover dos favoritos",
      menuRecents: "Recentes e favoritos",
      menuEmpty: "Nenhum arquivo aberto ainda.",
      filesLabel: "Arquivos",
      filesTitle: "Mostrar ou ocultar arquivos (Ctrl+B)",
      treeTitle: "Arquivos",
      treeOpenFolder: "Abrir pasta",
      treeHide: "Ocultar arquivos",
      treeNoFolder: "Nenhuma pasta aberta. Escolha uma pasta para ver aqui os arquivos Markdown dela.",
      treeNoFiles: "Nenhum arquivo .md nesta pasta.",
      treeTruncated: "Lista cortada: a pasta tem mais arquivos do que a lista mostra.",
      tocLabel: "Índice",
      tocTitle: "Mostrar ou ocultar índice (Ctrl+\\)",
      dropTitle: "Solte arquivos .md ou uma pasta",
      splashBenefit: "Leia Markdown de forma rápida e bonita, offline.",
      welcomeTitle: "MDView by Andreunix",
      welcomeBenefit: "Leia seus arquivos Markdown de forma rápida e bonita, direto no seu computador, sem depender da internet.",
      welcomeFor: "Feito para quem escreve, estuda ou documenta em Markdown: READMEs, notas, manuais e relatórios.",
      openFile: "Abrir um arquivo (Ctrl+O)",
      openFolder: "Abrir uma pasta",
      dropHint: "Arraste arquivos .md para cá",
      recentsTitle: "Recentes",
      clearRecents: "Limpar histórico",
      recentsEmpty: "Nenhum arquivo aberto ainda.",
      nextStep: "Próximo passo",
      emptyStep1: "Clique em \"Abrir um arquivo\" ou pressione Ctrl+O e escolha um arquivo .md.",
      emptyStep2: "Ou arraste arquivos .md para esta janela.",
      emptyStep3: "Os arquivos que você abrir aparecem aqui, em Recentes.",
      community: "MDView é gratuito, feito para a comunidade e continua evoluindo com o apoio de quem usa.",
      ytLabel: "Canal no YouTube: @INOVEWARE ↗",
      missing: "não encontrado",
      aboutVersion: "Versão",
      aboutPurpose: "Visualizador de Markdown para Windows: abre, mostra e organiza seus documentos com leitura confortável, e funciona offline.",
      shortcutsTitle: "Atalhos",
      sc_open: "Abrir arquivo",
      sc_newtab: "Aba nova",
      sc_closetab: "Fechar aba",
      sc_switch: "Trocar de aba",
      sc_back: "Voltar e avançar",
      sc_find: "Localizar no documento",
      sc_findfolder: "Buscar na pasta",
      sc_files: "Mostrar ou ocultar arquivos",
      sc_toc: "Mostrar ou ocultar índice",
      sc_fav: "Favoritar arquivo",
      sc_export: "Exportar HTML",
      sc_print: "Imprimir ou salvar em PDF",
      sc_present: "Apresentação",
      sc_help: "Esta ajuda",
      linksTitle: "Links",
      linkCoffee: "Apoiar com um café ↗",
      linkYt: "Canal no YouTube: @INOVEWARE ↗",
      creditsLabel: "Créditos: andreunix",
      fontsNote: "Fontes de terceiros: Space Grotesk, Plus Jakarta Sans e JetBrains Mono, sob a licença SIL Open Font License (OFL).",
      langTitle: "Idioma",
      close: "Fechar",
      toastBlocked: "Só arquivos Markdown e links da web abrem aqui",
      exportLabel: "Exportar HTML",
      exportTitle: "Exportar HTML (Ctrl+E)",
      printLabel: "Imprimir / PDF",
      printTitle: "Imprimir ou salvar em PDF (Ctrl+P)",
      searchBtnTitle: "Buscar na pasta (Ctrl+Shift+F)",
      searchLabel: "Buscar",
      searchTitle: "Buscar na pasta",
      searchPlaceholder: "Buscar nos arquivos .md da pasta",
      searchClose: "Fechar busca (Esc)",
      searchResults: "Resultados da busca",
      searchHint: "Digite para buscar em todos os arquivos .md da pasta.",
      searchBusy: "Buscando…",
      searchNone: "Nenhum resultado para “{q}”.",
      searchCountOne: "1 resultado",
      searchCountMany: "{n} resultados",
      searchTruncated: "Só os primeiros resultados aparecem: refine a busca para ver outros.",
      searchLine: "linha {n}",
      searchNoFolder: "Abra um arquivo ou uma pasta para buscar.",
      presentBtnTitle: "Apresentação (F5)",
      presentLabel: "Apresentar",
      presentTitle: "Apresentação",
      presentHint: "Esc sai",
      presentClose: "Sair da apresentação (Esc)",
      presentNoDoc: "Abra um documento para apresentar.",
      presentEmpty: "Este documento não tem conteúdo para apresentar.",
      presentEnded: "Apresentação encerrada: o documento mudou.",
      libsFail: "Não foi possível carregar o desenho de fórmulas e diagramas. O texto original continua visível."
    },
    en: {
      skip: "Skip to content",
      brandName: "MDView by Andreunix",
      open: "Open",
      openTitle: "Open file (Ctrl+O)",
      backTitle: "Back (Alt+←)",
      forwardTitle: "Forward (Alt+→)",
      theme: "Theme",
      theme_andreunix: "Andreunix",
      theme_light: "Light",
      theme_dark: "Dark",
      themeTitle: "Change theme (Andreunix, light, dark)",
      help: "About",
      helpTitle: "About and shortcuts (F1)",
      coffee: "Buy Me a Coffee",
      coffeeTitle: "Support the project (opens in browser)",
      tabsLabel: "Tabs",
      tabHome: "Home",
      tabNew: "New tab (Ctrl+T)",
      tabClose: "Close tab",
      favTitle: "Favorite file (Ctrl+D)",
      favTitleOn: "Remove from favorites (Ctrl+D)",
      favsTitle: "Favorites",
      favsEmpty: "No favorites yet. Open a file and click the star in the toolbar (or press Ctrl+D) to keep it here, always at hand.",
      favsEmptyShort: "No favorites yet.",
      favsRemove: "Remove from favorites",
      menuRecents: "Recent and favorites",
      menuEmpty: "No file opened yet.",
      filesLabel: "Files",
      filesTitle: "Show or hide files (Ctrl+B)",
      treeTitle: "Files",
      treeOpenFolder: "Open folder",
      treeHide: "Hide files",
      treeNoFolder: "No folder open. Pick one to see its Markdown files here.",
      treeNoFiles: "No .md files in this folder.",
      treeTruncated: "List cut short: the folder has more files than the list shows.",
      tocLabel: "Outline",
      tocTitle: "Show or hide outline (Ctrl+\\)",
      dropTitle: "Drop .md files or a folder",
      splashBenefit: "Read Markdown quickly and beautifully, offline.",
      welcomeTitle: "MDView by Andreunix",
      welcomeBenefit: "Read your Markdown files quickly and beautifully, right on your computer, without needing the internet.",
      welcomeFor: "Made for anyone who writes, studies or documents in Markdown: READMEs, notes, manuals and reports.",
      openFile: "Open a file (Ctrl+O)",
      openFolder: "Open a folder",
      dropHint: "Drag .md files here",
      recentsTitle: "Recent",
      clearRecents: "Clear history",
      recentsEmpty: "No file opened yet.",
      nextStep: "Next step",
      emptyStep1: "Click \"Open a file\" or press Ctrl+O and pick a .md file.",
      emptyStep2: "Or drag .md files into this window.",
      emptyStep3: "Files you open will show up here, under Recent.",
      community: "MDView is free, made for the community, and keeps evolving with the support of its users.",
      ytLabel: "YouTube channel: @INOVEWARE ↗",
      missing: "not found",
      aboutVersion: "Version",
      aboutPurpose: "Markdown viewer for Windows: opens, shows and organizes your documents with comfortable reading, and works offline.",
      shortcutsTitle: "Shortcuts",
      sc_open: "Open file",
      sc_newtab: "New tab",
      sc_closetab: "Close tab",
      sc_switch: "Switch tab",
      sc_back: "Back and forward",
      sc_find: "Find in document",
      sc_findfolder: "Search folder",
      sc_files: "Show or hide files",
      sc_toc: "Show or hide outline",
      sc_fav: "Favorite file",
      sc_export: "Export HTML",
      sc_print: "Print or save as PDF",
      sc_present: "Presentation",
      sc_help: "This help",
      linksTitle: "Links",
      linkCoffee: "Buy me a coffee ↗",
      linkYt: "YouTube channel: @INOVEWARE ↗",
      creditsLabel: "Credits: andreunix",
      fontsNote: "Third-party fonts: Space Grotesk, Plus Jakarta Sans and JetBrains Mono, under the SIL Open Font License (OFL).",
      langTitle: "Language",
      close: "Close",
      toastBlocked: "Only Markdown files and web links open here",
      exportLabel: "Export HTML",
      exportTitle: "Export HTML (Ctrl+E)",
      printLabel: "Print / PDF",
      printTitle: "Print or save as PDF (Ctrl+P)",
      searchBtnTitle: "Search folder (Ctrl+Shift+F)",
      searchLabel: "Search",
      searchTitle: "Search folder",
      searchPlaceholder: "Search the .md files in the folder",
      searchClose: "Close search (Esc)",
      searchResults: "Search results",
      searchHint: "Type to search every .md file in the folder.",
      searchBusy: "Searching…",
      searchNone: "No results for “{q}”.",
      searchCountOne: "1 result",
      searchCountMany: "{n} results",
      searchTruncated: "Only the first results are shown. Refine the search to see more.",
      searchLine: "line {n}",
      searchNoFolder: "Open a file or a folder to search.",
      presentBtnTitle: "Presentation (F5)",
      presentLabel: "Present",
      presentTitle: "Presentation",
      presentHint: "Esc exits",
      presentClose: "Exit presentation (Esc)",
      presentNoDoc: "Open a document to present.",
      presentEmpty: "This document has no content to present.",
      presentEnded: "Presentation ended: the document changed.",
      libsFail: "Could not load the formula and diagram engine. The original text stays visible."
    }
  };

  var THEMES = ["andreunix", "light", "dark"];
  var SVG_NS = "http://www.w3.org/2000/svg";
  var STAR_D = "M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9 6.8 19.6l1-5.8-4.3-4.1 5.9-.9z";
  var mqToc = window.matchMedia("(max-width: 1099px)");   // índice vira gaveta
  var mqTree = window.matchMedia("(max-width: 899px)");   // árvore vira gaveta

  var lang = "pt";
  var theme = "andreunix";
  var state = null;        // último onState recebido do Rust
  var current = null;      // {tabId, path} da página exibida agora
  var memo = {};           // tabId -> {path, y}: rolagem guardada para voltar à aba
  var toastTimer = null;
  var restoreFocusTo = null;
  var tocDrawer = false;   // índice como gaveta em telas < 1100 px (local, não persiste)
  var menuOpen = false;    // menu "Recentes"
  var tabEls = {};         // id -> elemento da aba (reaproveitado entre onState)
  var lastActiveTab = null;
  var expanded = Object.create(null);  // pasta (caminho relativo) -> aberta?
  var treeRootSeen = null;
  var treeSig = null;
  var lastActiveRel = null;
  var layoutEl = null;
  var welcomeEl = null;
  var dlg = null;
  var E = {};              // elementos da casca, preenchidos em init()
  var libFailShown = false;  // o aviso de falha das libs (KaTeX/Mermaid) aparece uma vez por sessão
  var treeDrawer = false;    // árvore como gaveta abaixo de 900 px (local da sessão: não grava a preferência treeOpen)
  var searchOpen = false;    // painel Buscar na pasta
  var searchTimer = null;    // debounce de 250 ms antes de pedir a busca
  var searchItems = [];      // resultados mostrados: {path, rel, line, snippet, ordinal, query}
  var searchActive = -1;     // resultado destacado (teclado ou mouse)
  var searchPrev = null;     // foco de antes do painel, para devolver ao fechar
  var pres = null;           // apresentação em curso (ver openPresent)
  var presentPending = false; // esperando o documento terminar de desenhar (fórmulas e diagramas)

  function $(id) { return document.getElementById(id); }

  function t(key) {
    var d = DICT[lang] || DICT.pt;
    if (d[key] !== undefined) return d[key];
    return DICT.pt[key] !== undefined ? DICT.pt[key] : key;
  }

  function send(msg) {
    try { window.ipc.postMessage(JSON.stringify(msg)); } catch (_) { /* fora do app */ }
  }

  function cmd(name, extra) {
    var m = { type: "cmd", name: name };
    if (extra) Object.keys(extra).forEach(function (k) { m[k] = extra[k]; });
    send(m);
  }

  function external(href) { send({ type: "external", href: href }); }

  function prefs() { return (state && state.prefs) || {}; }
  function tabsOf() { return (state && state.tabs) || []; }
  function onWelcome() { return !current || current.path == null; }
  function isFav(path) {
    return ((state && state.favorites) || []).some(function (f) { return f && f.path === path; });
  }
  function tocHasHeads() { return !!E.toc && E.toc.classList.contains("has-items"); }
  function overlayOn() {
    return (tocDrawer && mqToc.matches) || (treeDrawer && mqTree.matches);
  }

  // Buscar na pasta: vale com um documento aberto (a busca usa a pasta dele) ou com uma pasta na árvore.
  function searchEnabled() {
    return !onWelcome() || !!(state && state.tree);
  }

  function svgIcon(d, cls) {
    var svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("focusable", "false");
    if (cls) svg.setAttribute("class", cls);
    var p = document.createElementNS(SVG_NS, "path");
    p.setAttribute("d", d);
    svg.appendChild(p);
    return svg;
  }

  // Foco: as listas são refeitas a cada onState; se o foco se perder, volta ao item de mesma chave.
  function focusedKey() {
    var a = document.activeElement;
    var k = a && a.getAttribute ? a.getAttribute("data-key") : null;
    return k || null;
  }
  function restoreFocus(key) {
    var els = document.querySelectorAll("[data-key]");
    for (var i = 0; i < els.length; i++) {
      if (els[i].getAttribute("data-key") === key && !els[i].disabled) {
        els[i].focus({ preventScroll: true });
        return;
      }
    }
  }

  // ---------- Idioma e tema ----------
  function applyI18n() {
    document.documentElement.lang = lang === "en" ? "en" : "pt-BR";
    document.querySelectorAll("[data-i18n]").forEach(function (el) {
      el.textContent = t(el.getAttribute("data-i18n"));
    });
    document.querySelectorAll("[data-i18n-title]").forEach(function (el) {
      el.title = t(el.getAttribute("data-i18n-title"));
    });
    document.querySelectorAll("[data-i18n-aria]").forEach(function (el) {
      el.setAttribute("aria-label", t(el.getAttribute("data-i18n-aria")));
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach(function (el) {
      el.setAttribute("placeholder", t(el.getAttribute("data-i18n-placeholder")));
    });
    document.querySelectorAll("[data-lang]").forEach(function (b) {
      b.setAttribute("aria-pressed", String(b.getAttribute("data-lang") === lang));
    });
  }

  function applyTheme(name) {
    theme = THEMES.indexOf(name) >= 0 ? name : "andreunix";
    document.documentElement.setAttribute("data-theme", theme);
  }

  // Estado dos botões da barra, do índice e dos painéis. Chamada após cada onState e onDoc.
  function updateChrome() {
    var s = state || {};
    var pf = prefs();
    var welcome = onWelcome();
    var fav = !welcome && isFav(current.path);
    var body = document.body;

    body.classList.toggle("no-tabs", tabsOf().length === 0);
    body.classList.toggle("tree-pref", !!pf.treeOpen);
    body.classList.toggle("toc-pref", !!pf.tocOpen);
    body.classList.toggle("toc-drawer", tocDrawer && mqToc.matches);
    body.classList.toggle("tree-drawer", treeDrawer && mqTree.matches);
    body.classList.toggle("overlay-on", overlayOn());

    $("btn-back").disabled = !s.canBack;
    $("btn-forward").disabled = !s.canForward;
    var label = t("theme") + ": " + t("theme_" + theme);
    $("theme-label").textContent = label;
    $("btn-theme").setAttribute("aria-label", label);

    E.btnFav.disabled = welcome;
    E.btnFav.setAttribute("aria-pressed", String(fav));
    var favLabel = fav ? t("favTitleOn") : t("favTitle");
    E.btnFav.title = favLabel;
    E.btnFav.setAttribute("aria-label", favLabel);

    E.btnToc.disabled = welcome || !tocHasHeads();
    E.btnToc.setAttribute("aria-pressed", String(mqToc.matches ? tocDrawer : !!pf.tocOpen));
    E.btnTree.setAttribute("aria-pressed", String(mqTree.matches ? treeDrawer : !!pf.treeOpen));
    E.btnExport.disabled = welcome;
    E.btnPrint.disabled = welcome;
    E.btnSearch.disabled = !searchEnabled();
    E.btnPresent.disabled = welcome;
    if (searchOpen && !searchEnabled()) closeSearch(false);
  }

  // ---------- Exportar e imprimir ----------
  function exportDocument() {
    if (!onWelcome()) cmd("export");   // o Rust abre o diálogo de salvar e responde com um aviso
  }

  // Antes do diálogo de impressão, app.js troca os diagramas escuros pelo tema claro (ver prepareForPrint).
  function printDocument() {
    if (onWelcome()) return;
    var ready = window.mdview && typeof window.mdview.prepareForPrint === "function" ? window.mdview.prepareForPrint() : null;
    Promise.resolve(ready).catch(function () { /* sem diagramas: imprime assim mesmo */ }).then(function () {
      window.print();
    });
  }

  // ---------- Abas ----------
  function tabLabel(tb) { return tb.path ? String(tb.title || tb.path) : t("tabHome"); }

  function tabNodes() { return Array.prototype.slice.call(E.tabbar.querySelectorAll("[role='tab']")); }

  function makeTab(id) {
    var el = document.createElement("div");
    el.setAttribute("role", "tab");
    el.className = "tab";
    el.mdTabId = id;

    var title = document.createElement("span");
    title.className = "tab-title";
    el.appendChild(title);

    var x = document.createElement("button");
    x.type = "button";
    x.className = "tab-x";
    x.tabIndex = -1;          // o teclado fecha a aba com Ctrl+W
    x.textContent = "×";
    x.addEventListener("click", function (e) { e.stopPropagation(); cmd("closeTab", { id: id }); });
    el.appendChild(x);

    el.addEventListener("click", function () { cmd("activateTab", { id: id }); });
    // Botão do meio fecha a aba; o mousedown cancelado impede a rolagem automática do Windows.
    el.addEventListener("mousedown", function (e) { if (e.button === 1) e.preventDefault(); });
    el.addEventListener("auxclick", function (e) {
      if (e.button === 1) { e.preventDefault(); cmd("closeTab", { id: id }); }
    });
    return el;
  }

  function fillTab(el, tb, isActive) {
    var label = tabLabel(tb);
    el.className = "tab" + (isActive ? " active" : "");
    el.setAttribute("aria-selected", String(isActive));
    el.tabIndex = isActive ? 0 : -1;
    el.title = tb.path ? String(tb.path) : t("tabHome");
    el.firstChild.textContent = label;
    el.lastChild.title = t("tabClose");
    el.lastChild.setAttribute("aria-label", t("tabClose") + ": " + label);
  }

  function revealTab(el) {
    var box = E.tabbar;
    var l = el.offsetLeft;
    var r = l + el.offsetWidth;
    if (l < box.scrollLeft) box.scrollLeft = Math.max(0, l - 8);
    else if (r > box.scrollLeft + box.clientWidth) box.scrollLeft = r - box.clientWidth + 8;
  }

  function renderTabs(tabs, active) {
    var seen = {};
    tabs.forEach(function (tb, i) {
      var key = String(tb.id);
      var el = tabEls[key];
      if (!el) { el = makeTab(tb.id); tabEls[key] = el; }
      seen[key] = true;
      fillTab(el, tb, String(tb.id) === String(active));
      if (E.tabbar.childNodes[i] !== el) E.tabbar.insertBefore(el, E.tabbar.childNodes[i] || null);
    });
    Object.keys(tabEls).forEach(function (k) {
      if (seen[k]) return;
      var el = tabEls[k];
      if (el.parentNode) el.parentNode.removeChild(el);
      delete tabEls[k];
    });
    if (active !== lastActiveTab) {
      lastActiveTab = active;
      var act = tabEls[String(active)];
      if (act) revealTab(act);
    }
  }

  function focusTab(el) {
    if (!el) return;
    tabNodes().forEach(function (x) { x.tabIndex = -1; });
    el.tabIndex = 0;
    el.focus();
    revealTab(el);
  }

  // Teclado na faixa de abas: setas e Início/Fim movem o foco; Enter ou Espaço ativa.
  function onTabKey(e) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    var el = e.target.closest ? e.target.closest("[role='tab']") : null;
    if (!el) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      cmd("activateTab", { id: el.mdTabId });
      return;
    }
    var all = tabNodes();
    var i = all.indexOf(el);
    var j;
    if (e.key === "ArrowRight") j = (i + 1) % all.length;
    else if (e.key === "ArrowLeft") j = (i - 1 + all.length) % all.length;
    else if (e.key === "Home") j = 0;
    else if (e.key === "End") j = all.length - 1;
    else return;
    e.preventDefault();
    focusTab(all[j]);
  }

  // ---------- Listas da tela inicial e do menu ----------
  // Monta o botão de um item (recente ou favorito). Mesmo estilo nos dois.
  function entryButton(r, key, cls, onOpen) {
    var exists = r.exists !== false;
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = cls;
    if (key) btn.setAttribute("data-key", key);
    btn.disabled = !exists;
    btn.title = String(r.path || "");

    var name = document.createElement("span");
    name.className = "recent-name";
    name.textContent = String(r.name || r.path || "");
    btn.appendChild(name);

    var dir = document.createElement("span");
    dir.className = "recent-dir";
    dir.textContent = String(r.dir || "");
    btn.appendChild(dir);

    if (!exists) {
      var miss = document.createElement("span");
      miss.className = "recent-missing";
      miss.textContent = t("missing");
      btn.appendChild(miss);
    }
    btn.addEventListener("click", onOpen);
    return btn;
  }

  function renderRecents(list) {
    var ul = E.recentList;
    var k = focusedKey();
    ul.textContent = "";
    ul.hidden = list.length === 0;
    E.recentEmpty.hidden = list.length > 0;
    E.clearRecents.hidden = list.length === 0;
    list.forEach(function (r) {
      var li = document.createElement("li");
      li.appendChild(entryButton(r, "rec:" + r.path, "recent-item", function () {
        cmd("openPath", { path: r.path });
      }));
      ul.appendChild(li);
    });
    if (k && document.activeElement === document.body) restoreFocus(k);
  }

  function renderFavorites(list) {
    var ul = E.favList;
    var k = focusedKey();
    ul.textContent = "";
    ul.hidden = list.length === 0;
    E.favEmpty.hidden = list.length > 0;
    list.forEach(function (r) {
      var li = document.createElement("li");
      li.className = "list-row";
      li.appendChild(entryButton(r, "fav:" + r.path, "recent-item", function () {
        cmd("openPath", { path: r.path });
      }));
      var star = document.createElement("button");
      star.type = "button";
      star.className = "star-btn";
      star.setAttribute("data-key", "favstar:" + r.path);
      var label = t("favsRemove") + ": " + String(r.name || r.path || "");
      star.title = label;
      star.setAttribute("aria-label", label);
      star.appendChild(svgIcon(STAR_D, "star-ico"));
      star.addEventListener("click", function () { cmd("toggleFavorite", { path: r.path }); });
      li.appendChild(star);
      ul.appendChild(li);
    });
    if (k && document.activeElement === document.body) restoreFocus(k);
  }

  function renderAboutVersion() {
    var el = $("about-version");
    var v = state && state.version ? String(state.version) : "";
    el.textContent = v ? t("aboutVersion") + " " + v : "";
    el.hidden = !v;
  }

  // ---------- Menu "Recentes" (favoritos + até 10 recentes) ----------
  function menuItems() {
    return Array.prototype.slice.call(E.menu.querySelectorAll("[role='menuitem']:not([disabled])"));
  }

  function menuLabel(text) {
    var d = document.createElement("div");
    d.className = "menu-label";
    d.setAttribute("role", "presentation");
    d.textContent = text;
    return d;
  }

  function menuNote(text) {
    var d = document.createElement("div");
    d.className = "menu-note";
    d.setAttribute("role", "presentation");
    d.textContent = text;
    return d;
  }

  function menuSep() {
    var d = document.createElement("div");
    d.className = "menu-sep";
    d.setAttribute("role", "separator");
    return d;
  }

  function menuItem(r) {
    var btn = entryButton(r, "", "menu-item", function () {
      closeRecentMenu(false);
      cmd("openPath", { path: r.path, newTab: true });
    });
    btn.setAttribute("role", "menuitem");
    btn.tabIndex = -1;
    return btn;
  }

  function renderMenu() {
    var s = state || {};
    var favs = s.favorites || [];
    var recs = (s.recents || []).slice(0, 10);
    var m = E.menu;
    m.textContent = "";
    m.appendChild(menuLabel(t("favsTitle")));
    if (!favs.length) m.appendChild(menuNote(t("favsEmptyShort")));
    favs.forEach(function (r) { m.appendChild(menuItem(r)); });
    m.appendChild(menuSep());
    m.appendChild(menuLabel(t("recentsTitle")));
    if (!recs.length) m.appendChild(menuNote(t("menuEmpty")));
    recs.forEach(function (r) { m.appendChild(menuItem(r)); });
    m.appendChild(menuSep());
    var clear = document.createElement("button");
    clear.type = "button";
    clear.className = "menu-item menu-clear";
    clear.setAttribute("role", "menuitem");
    clear.tabIndex = -1;
    clear.textContent = t("clearRecents");
    clear.disabled = recs.length === 0;
    clear.addEventListener("click", function () {
      cmd("clearRecents");
      closeRecentMenu(true);
    });
    m.appendChild(clear);
  }

  function openRecentMenu(focusFirst) {
    renderMenu();
    E.menu.hidden = false;
    menuOpen = true;
    E.btnRecent.setAttribute("aria-expanded", "true");
    if (focusFirst) {
      var items = menuItems();
      if (items[0]) items[0].focus();
    }
  }

  function closeRecentMenu(returnFocus) {
    if (!menuOpen) return;
    menuOpen = false;
    E.menu.hidden = true;
    E.btnRecent.setAttribute("aria-expanded", "false");
    if (returnFocus) E.btnRecent.focus();
  }

  function onMenuKey(e) {
    var items = menuItems();
    var i = items.indexOf(document.activeElement);
    var j;
    if (e.key === "ArrowDown") j = i < 0 ? 0 : (i + 1) % items.length;
    else if (e.key === "ArrowUp") j = i < 0 ? items.length - 1 : (i - 1 + items.length) % items.length;
    else if (e.key === "Home") j = 0;
    else if (e.key === "End") j = items.length - 1;
    else return;
    e.preventDefault();
    if (items[j]) items[j].focus();
  }

  // ---------- Árvore de arquivos ----------
  function stripSlash(p) { return String(p || "").replace(/[\\\/]+$/, ""); }

  // Caminho relativo ('/') do arquivo ativo dentro da pasta da árvore, ou null.
  function activeRelOf(root) {
    var p = current && current.path;
    if (!p || !root) return null;
    var base = root.split("/").join("\\") + "\\";
    var full = String(p).split("/").join("\\");
    if (full.slice(0, base.length).toLowerCase() !== base.toLowerCase()) return null;
    return full.slice(base.length).split("\\").join("/");
  }

  function findRel(files, rel) {
    if (!rel) return null;
    var low = rel.toLowerCase();
    for (var i = 0; i < files.length; i++) {
      if (String(files[i]).toLowerCase() === low) return String(files[i]);
    }
    return null;
  }

  function expandAncestors(rel) {
    var parts = rel.split("/");
    var acc = "";
    for (var i = 0; i < parts.length - 1; i++) {
      acc = acc ? acc + "/" + parts[i] : parts[i];
      expanded[acc] = true;
    }
  }

  function buildModel(files) {
    var top = { key: "", dirs: Object.create(null), files: [] };
    files.forEach(function (rel) {
      var parts = String(rel).split("/");
      var node = top;
      for (var i = 0; i < parts.length - 1; i++) {
        var name = parts[i];
        if (!node.dirs[name]) {
          node.dirs[name] = {
            name: name,
            key: node.key ? node.key + "/" + name : name,
            dirs: Object.create(null),
            files: []
          };
        }
        node = node.dirs[name];
      }
      node.files.push({ name: parts[parts.length - 1], rel: String(rel) });
    });
    return top;
  }

  var collator = function (a, b) { return a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" }); };

  // Pastas primeiro, depois arquivos; cada grupo em ordem natural.
  function renderLevel(node, ul, depth, root, activeRel) {
    Object.keys(node.dirs).sort(collator).forEach(function (name) {
      var dn = node.dirs[name];
      var open = !!expanded[dn.key];
      var li = document.createElement("li");
      li.className = "tree-li";

      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "tree-row tree-dir";
      btn.setAttribute("data-key", "d:" + dn.key);
      btn.setAttribute("aria-expanded", String(open));
      btn.style.setProperty("--depth", String(depth));
      btn.appendChild(svgIcon("M9 6l6 6-6 6", "tree-chev"));
      var txt = document.createElement("span");
      txt.className = "tree-txt";
      txt.textContent = dn.name;
      btn.appendChild(txt);

      var sub = document.createElement("ul");
      sub.className = "tree-sub";
      sub.hidden = !open;
      btn.addEventListener("click", function () {
        var now = !expanded[dn.key];
        expanded[dn.key] = now;
        btn.setAttribute("aria-expanded", String(now));
        sub.hidden = !now;
      });

      li.appendChild(btn);
      li.appendChild(sub);
      renderLevel(dn, sub, depth + 1, root, activeRel);
      ul.appendChild(li);
    });

    node.files.slice().sort(function (a, b) { return collator(a.name, b.name); }).forEach(function (f) {
      var li = document.createElement("li");
      li.className = "tree-li";
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "tree-row tree-file";
      btn.setAttribute("data-key", "f:" + f.rel);
      btn.style.setProperty("--depth", String(depth));
      var pad = document.createElement("span");
      pad.className = "tree-pad";
      pad.setAttribute("aria-hidden", "true");
      btn.appendChild(pad);
      var txt = document.createElement("span");
      txt.className = "tree-txt";
      txt.textContent = f.name;
      btn.appendChild(txt);
      if (activeRel !== null && f.rel === activeRel) {
        btn.classList.add("active");
        btn.setAttribute("aria-current", "page");
      }
      btn.addEventListener("click", function () {
        cmd("openPath", { path: root + "\\" + f.rel.split("/").join("\\"), newTab: true });
        if (mqTree.matches) closeTreeDrawer();   // gaveta fecha ao escolher (local: a preferência fica como está)
      });
      li.appendChild(btn);
      ul.appendChild(li);
    });
  }

  function refreshTree() {
    var tr = state && state.tree;
    var k = focusedKey();
    if (!tr) {
      treeRootSeen = null;
      treeSig = null;
      lastActiveRel = null;
      expanded = Object.create(null);
      E.treeName.textContent = t("treeTitle");
      E.treeName.title = "";
      E.treeList.textContent = "";
      E.treeList.hidden = true;
      E.treeNote.hidden = true;
      E.treeEmptyText.textContent = t("treeNoFolder");
      E.treeEmpty.hidden = false;
      return;
    }
    var root = stripSlash(tr.root);
    if (root !== treeRootSeen) {
      treeRootSeen = root;
      expanded = Object.create(null);
      lastActiveRel = null;
      treeSig = null;
    }
    var files = tr.files || [];
    var activeRel = findRel(files, activeRelOf(root));
    var changed = activeRel !== lastActiveRel;
    if (changed) {
      lastActiveRel = activeRel;
      if (activeRel) expandAncestors(activeRel);
    }
    var sig = root + "\u0001" + (tr.truncated ? "1" : "0") + "\u0001" + files.join("\u0001");
    if (!changed && sig === treeSig) return;
    treeSig = sig;

    E.treeName.textContent = String(tr.name || tr.root || "");
    E.treeName.title = String(tr.root || "");
    E.treeList.textContent = "";
    renderLevel(buildModel(files), E.treeList, 0, root, activeRel);
    E.treeList.hidden = files.length === 0;
    E.treeNote.textContent = t("treeTruncated");
    E.treeNote.hidden = !tr.truncated;
    E.treeEmptyText.textContent = t("treeNoFiles");
    E.treeEmpty.hidden = files.length > 0;
    if (k && document.activeElement === document.body) restoreFocus(k);
  }

  // ---------- Telas e documento ----------
  function showWelcome() {
    layoutEl.hidden = true;   // esconde o documento e o índice juntos
    welcomeEl.hidden = false;
    window.scrollTo(0, 0);
  }

  function showDoc() {
    welcomeEl.hidden = true;
    layoutEl.hidden = false;
  }

  // ---------- API chamada pelo Rust ----------
  function onState(s) {
    state = s || {};
    var pf = prefs();
    lang = pf.lang === "en" ? "en" : "pt";
    applyTheme(pf.theme);
    applyI18n();
    renderTabs(tabsOf(), state.active);
    renderRecents(state.recents || []);
    renderFavorites(state.favorites || []);
    refreshTree();
    renderAboutVersion();
    updateChrome();
  }

  function onDoc(d) {
    d = d || {};
    leavePresent(true);   // documento novo, ou o mesmo recarregado: a apresentação não sobrevive a isso
    // A busca no documento pertence à aba: trocar de aba a fecha.
    if (current && current.tabId !== d.tabId && !d.jump && window.mdview) window.mdview.closeFind();
    // Guarda a rolagem da página que sai, para voltar a ela depois.
    if (current && current.path) {
      memo[current.tabId] = { path: current.path, y: window.scrollY };
    }
    current = { tabId: d.tabId, path: d.path == null ? null : d.path };
    if (!d.reload) tocDrawer = false;

    if (current.path == null) {
      showWelcome();
    } else {
      showDoc();
      if (window.mdview) window.mdview.setBody(d.html || "", d.jump || null);
      if (!d.reload) {   // live reload: setBody já mantém a rolagem
        var m = memo[d.tabId];
        window.scrollTo(0, m && m.path === d.path ? m.y : 0);
      }
    }
    refreshTree();
    updateChrome();
  }

  // Resultados da busca na pasta (pedidos por cmd "search"). Resposta de uma busca que já não é a do campo é descartada.
  function onSearch(r) {
    if (!searchOpen) return;
    r = r || {};
    var q = String(r.query || "");
    if (q !== searchQuery()) return;
    searchItems = (Array.isArray(r.results) ? r.results : []).map(function (h) {
      return {
        path: String(h.path || ""),
        rel: String(h.rel || ""),
        line: h.line != null ? String(h.line) : "",
        snippet: String(h.snippet || ""),
        ordinal: Number(h.ordinal) || 0,
        query: q
      };
    }).filter(function (it) { return it.path !== ""; });
    renderSearch(q, !!r.truncated);
  }

  function toast(msg) {
    var el = $("toast");
    el.textContent = msg == null ? "" : String(msg);
    el.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { el.classList.remove("show"); }, 3500);
  }

  // Chamado por app.js quando um link relativo não é .md, âncora nem web.
  function onBlockedLink() { toast(t("toastBlocked")); }

  // Arrastar arquivos: o Rust liga e desliga a faixa tracejada.
  function dragState(on) {
    if (E.dropzone) E.dropzone.hidden = !on;
  }

  // ---------- Bibliotecas opcionais (KaTeX e Mermaid) ----------
  // Carregadas do próprio app (vendor/, servido pelo Rust), no máximo uma vez, e só quando um documento precisa.
  var VENDOR = {
    katexCss: "vendor/katex.min.css",
    katexJs: "vendor/katex.min.js",
    mermaidJs: "vendor/mermaid.min.js"
  };
  var libLoad = { katex: null, mermaid: null };   // Promise<boolean>, guardada: nunca carrega de novo

  function addTag(tag, attrs) {
    return new Promise(function (resolve, reject) {
      var el = document.createElement(tag);
      Object.keys(attrs).forEach(function (k) { el.setAttribute(k, attrs[k]); });
      el.onload = function () { resolve(true); };
      el.onerror = function () { reject(new Error("não carregou: " + (attrs.src || attrs.href))); };
      document.head.appendChild(el);
    });
  }

  function loadKatex() {
    if (!libLoad.katex) {
      libLoad.katex = Promise.all([
        addTag("link", { rel: "stylesheet", href: VENDOR.katexCss }),
        addTag("script", { src: VENDOR.katexJs })
      ]).then(function () { return !!window.katex; }, function (err) {
        console.error(err);
        return false;
      });
    }
    return libLoad.katex;
  }

  function loadMermaid() {
    if (!libLoad.mermaid) {
      libLoad.mermaid = addTag("script", { src: VENDOR.mermaidJs }).then(function () {
        return !!window.mermaid;
      }, function (err) {
        console.error(err);
        return false;
      });
    }
    return libLoad.mermaid;
  }

  // Garante as libs pedidas. Nunca rejeita: sem a lib, app.js deixa o texto original no lugar.
  function ensureLibs(need) {
    var jobs = [];
    if (need && need.math && !window.katex) jobs.push(loadKatex());
    if (need && need.mermaid && !window.mermaid) jobs.push(loadMermaid());
    return Promise.all(jobs).then(function (ok) {
      if (ok.indexOf(false) >= 0 && !libFailShown) {
        libFailShown = true;
        toast(t("libsFail"));
      }
    });
  }

  window.mdviewShell = {
    onState: onState,
    onDoc: onDoc,
    onSearch: onSearch,
    toast: toast,
    onBlockedLink: onBlockedLink,
    dragState: dragState,
    ensureLibs: ensureLibs,
    // app.js consulta: com painel ou apresentação abertos, o documento não responde aos atalhos.
    busy: function () { return searchOpen || !!pres || presentPending; },
    // app.js avisa antes de trocar o corpo: a apresentação devolve os nós ao documento antes.
    beforeBody: function () { leavePresent(true); }
  };

  // ---------- Índice e árvore: alternar, fechar ----------
  function onWelcomeOrNoHeads() { return onWelcome() || !tocHasHeads(); }

  function toggleToc() {
    if (onWelcomeOrNoHeads()) return;
    if (mqToc.matches) {
      tocDrawer = !tocDrawer;   // abaixo de 1100 px: gaveta local, não persiste
      updateChrome();
    } else {
      cmd("setPref", { key: "tocOpen", value: !prefs().tocOpen });
    }
  }

  // Abaixo de 900 px a árvore é gaveta da sessão: abre só por clique ou Ctrl+B, e fechar não grava nada.
  // Acima de 900 px, a árvore segue a preferência salva (treeOpen), como antes.
  function toggleTree() {
    if (mqTree.matches) {
      treeDrawer = !treeDrawer;
      updateChrome();
    } else {
      cmd("setPref", { key: "treeOpen", value: !prefs().treeOpen });
    }
  }

  function closeTreeDrawer() {
    if (!treeDrawer) return;
    treeDrawer = false;
    // Se o foco estava dentro da gaveta, que some, volta ao botão Arquivos.
    var a = document.activeElement;
    if (a && E.tree && E.tree.contains(a)) E.btnTree.focus({ preventScroll: true });
    updateChrome();
  }

  function toggleFav() {
    if (!onWelcome()) cmd("toggleFavorite");
  }

  // Esc e clique no véu: fecha a gaveta do índice e, se estiver aberta em tela estreita, a da árvore.
  function closeOverlays() {
    tocDrawer = false;
    treeDrawer = false;   // gavetas locais: fechar não mexe na preferência salva
    updateChrome();
  }

  // ---------- Sobre (diálogo nativo: foco preso e Esc já vêm prontos) ----------
  function openAbout() {
    if (dlg.open) return;
    restoreFocusTo = document.activeElement;
    if (typeof dlg.showModal === "function") dlg.showModal();
    else dlg.setAttribute("open", "");
    // Foco no título (começa no topo do diálogo, e leitores de tela anunciam o nome).
    $("about-title").focus({ preventScroll: true });
  }

  function closeAbout() {
    if (dlg.open) dlg.close();
  }

  function onAboutClosed() {
    if (restoreFocusTo && typeof restoreFocusTo.focus === "function") restoreFocusTo.focus();
    restoreFocusTo = null;
  }

  // ---------- Atalhos da casca ----------
  function onKey(e) {
    if (searchOpen) return;   // com o painel de busca aberto, as teclas são dele (onSearchPanelKey)
    if (e.key === "Escape") {
      if (dlg.open) { e.preventDefault(); closeAbout(); return; }
      if (menuOpen) { e.preventDefault(); closeRecentMenu(true); return; }
      if (overlayOn() && !(e.target.closest && e.target.closest(".findbar"))) {
        e.preventDefault();
        closeOverlays();
      }
      return;
    }
    if (e.key === "F1") {
      e.preventDefault();
      openAbout();
      return;
    }
    // F5 inicia a apresentação e não recarrega a página. Ctrl+R, Ctrl+E e Ctrl+P são da casca, não do navegador.
    if (e.key === "F5") {
      e.preventDefault();
      if (!dlg.open) startPresent();
      return;
    }
    var ck = (e.ctrlKey || e.metaKey) ? String(e.key).toLowerCase() : "";
    if (ck === "r" || ck === "e" || ck === "p") e.preventDefault();
    if (dlg.open) return;   // com o Sobre aberto, os demais atalhos ficam quietos

    if (e.ctrlKey && e.key === "Tab" && !e.altKey && !e.metaKey) {
      e.preventDefault();
      cmd(e.shiftKey ? "prevTab" : "nextTab");
      return;
    }
    if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); cmd("back"); return; }
    if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); cmd("forward"); return; }
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      openSearch();
      return;
    }

    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
      var k = e.key.toLowerCase();
      if (k === "o") { e.preventDefault(); cmd("openDialog"); }
      else if (k === "t") { e.preventDefault(); cmd("newTab"); }
      else if (k === "w") {
        e.preventDefault();
        if (state && state.active != null) cmd("closeTab", { id: state.active });
      }
      else if (k === "d") { e.preventDefault(); toggleFav(); }
      else if (k === "b") { e.preventDefault(); toggleTree(); }
      else if (k === "e") { exportDocument(); }
      else if (k === "p") { printDocument(); }
      else if (e.key === "\\") { e.preventDefault(); toggleToc(); }
    }
  }

  // ---------- Splash: some em até ~880 ms, ou ao primeiro clique/tecla ----------
  function initSplash() {
    var sp = $("splash");
    var gone = false;
    function hide() {
      if (gone) return;
      gone = true;
      document.removeEventListener("keydown", hide, true);
      document.removeEventListener("pointerdown", hide, true);
      sp.classList.add("leaving");
      setTimeout(function () { sp.hidden = true; }, 180);
    }
    setTimeout(hide, 700);
    document.addEventListener("keydown", hide, true);
    document.addEventListener("pointerdown", hide, true);
  }

  function addMq(mq, fn) {
    if (mq.addEventListener) mq.addEventListener("change", fn);
    else mq.addListener(fn);
  }

  // ---------- Busca na pasta (Ctrl+Shift+F) ----------
  function searchQuery() { return E.searchInput.value.trim(); }
  function setSearchStatus(text) { E.searchStatus.textContent = text || ""; }

  // Trecho com o termo em destaque: só nós de texto e <mark>, nunca innerHTML.
  function appendHighlighted(parent, text, q) {
    var low = text.toLowerCase(), needle = q.toLowerCase();
    // Se a caixa-alta/baixa mudar o tamanho do texto, não há como alinhar o destaque: mostra sem realce.
    if (!needle || low.length !== text.length || needle.length !== q.length) {
      parent.appendChild(document.createTextNode(text));
      return;
    }
    var pos = 0, i;
    while ((i = low.indexOf(needle, pos)) !== -1) {
      if (i > pos) parent.appendChild(document.createTextNode(text.slice(pos, i)));
      var m = document.createElement("mark");
      m.textContent = text.slice(i, i + needle.length);
      parent.appendChild(m);
      pos = i + needle.length;
    }
    if (pos < text.length) parent.appendChild(document.createTextNode(text.slice(pos)));
  }

  function setSearchActive(i, reveal) {
    var items = E.searchList.children;
    if (searchActive >= 0 && items[searchActive]) {
      items[searchActive].setAttribute("aria-selected", "false");
      items[searchActive].classList.remove("active");
    }
    searchActive = i >= 0 && i < items.length ? i : -1;
    if (searchActive < 0) { E.searchInput.removeAttribute("aria-activedescendant"); return; }
    var li = items[searchActive];
    li.setAttribute("aria-selected", "true");
    li.classList.add("active");
    E.searchInput.setAttribute("aria-activedescendant", li.id);
    if (reveal) li.scrollIntoView({ block: "nearest" });
  }

  function clearSearchList() {
    searchItems = [];
    searchActive = -1;
    E.searchList.textContent = "";
    E.searchList.hidden = true;
    E.searchInput.setAttribute("aria-expanded", "false");
    E.searchInput.removeAttribute("aria-activedescendant");
  }

  function renderSearch(q, truncated) {
    E.searchList.textContent = "";
    searchActive = -1;
    if (!searchItems.length) {
      E.searchList.hidden = true;
      E.searchInput.setAttribute("aria-expanded", "false");
      E.searchInput.removeAttribute("aria-activedescendant");
      setSearchStatus(t("searchNone").replace("{q}", function () { return q; }));
      return;
    }
    searchItems.forEach(function (it, i) {
      var li = document.createElement("li");
      li.className = "search-item";
      li.id = "search-opt-" + i;
      li.setAttribute("role", "option");
      li.setAttribute("aria-selected", "false");
      li.addEventListener("mousedown", function (e) { e.preventDefault(); });   // o foco continua no campo
      li.addEventListener("mousemove", function () { if (searchActive !== i) setSearchActive(i, false); });
      li.addEventListener("click", function () { openSearchItem(i); });

      var head = document.createElement("span");
      head.className = "sr-head";
      var path = document.createElement("span");
      path.className = "sr-path";
      path.textContent = it.rel || it.path;
      path.title = it.path;
      var meta = document.createElement("span");
      meta.className = "sr-meta";
      meta.textContent = t("searchLine").replace("{n}", function () { return it.line; });
      head.appendChild(path);
      head.appendChild(meta);

      var snip = document.createElement("span");
      snip.className = "sr-snippet";
      appendHighlighted(snip, it.snippet, q);

      li.appendChild(head);
      li.appendChild(snip);
      E.searchList.appendChild(li);
    });
    E.searchList.hidden = false;
    E.searchInput.setAttribute("aria-expanded", "true");
    var n = searchItems.length;
    var msg = n === 1 ? t("searchCountOne") : t("searchCountMany").replace("{n}", function () { return String(n); });
    if (truncated) msg += ". " + t("searchTruncated");
    setSearchStatus(msg);
    setSearchActive(0, false);
  }

  // Digitou: limpa a lista e espera 250 ms de pausa antes de pedir a busca ao Rust.
  function scheduleSearch() {
    clearTimeout(searchTimer);
    searchTimer = null;
    clearSearchList();
    var q = searchQuery();
    if (!q) { setSearchStatus(t("searchHint")); return; }
    setSearchStatus(t("searchBusy"));
    searchTimer = setTimeout(function () {
      searchTimer = null;
      cmd("search", { query: q });
    }, 250);
  }

  function openSearch() {
    if (searchOpen || pres || presentPending || dlg.open) return;
    if (!searchEnabled()) { toast(t("searchNoFolder")); return; }
    closeRecentMenu(false);
    searchPrev = document.activeElement;
    searchOpen = true;
    E.searchBackdrop.hidden = false;
    E.searchPanel.hidden = false;
    E.searchInput.value = "";
    scheduleSearch();
    E.searchInput.focus();
  }

  function closeSearch(restore) {
    if (!searchOpen) return;
    var hadFocus = E.searchPanel.contains(document.activeElement);
    searchOpen = false;
    clearTimeout(searchTimer);
    searchTimer = null;
    E.searchPanel.hidden = true;
    E.searchBackdrop.hidden = true;
    E.searchInput.value = "";
    clearSearchList();
    setSearchStatus("");
    var back = searchPrev;
    searchPrev = null;
    if (restore && back && back !== document.body && typeof back.focus === "function" && document.contains(back)) {
      back.focus({ preventScroll: true });
    } else if (hadFocus && document.activeElement && typeof document.activeElement.blur === "function") {
      document.activeElement.blur();   // sem foco anterior: o campo escondido não fica com o foco
    }
  }

  // Abre o resultado i no documento: nova aba, com o salto para o termo (app.js leva ao acerto).
  function openSearchItem(i) {
    var it = searchItems[i];
    if (!it) return;
    closeSearch(true);
    cmd("openPath", { path: it.path, newTab: true, jump: { query: it.query, ordinal: it.ordinal } });
  }

  // Teclas do painel: setas escolhem, Enter abre, Esc fecha, Tab alterna entre o campo e o botão de fechar.
  function onSearchPanelKey(e) {
    e.stopPropagation();   // as teclas do painel não chegam aos atalhos da casca nem ao documento
    var k = e.key;
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && k.toLowerCase() === "f") {
      e.preventDefault();
      E.searchInput.focus();
      E.searchInput.select();
    } else if (k === "Escape") {
      e.preventDefault();
      closeSearch(true);
    } else if (k === "ArrowDown") {
      e.preventDefault();
      if (searchItems.length) setSearchActive(Math.min(searchActive + 1, searchItems.length - 1), true);
    } else if (k === "ArrowUp") {
      e.preventDefault();
      if (searchItems.length) setSearchActive(Math.max(searchActive - 1, 0), true);
    } else if (k === "Enter") {
      e.preventDefault();
      if (searchItems.length) openSearchItem(searchActive >= 0 ? searchActive : 0);
    } else if (k === "Tab") {
      e.preventDefault();
      if (document.activeElement === E.searchInput) E.searchClose.focus();
      else E.searchInput.focus();
    }
  }

  // ---------- Apresentação (F5): o documento vira um slide por vez ----------
  // Os nós do documento são movidos para os slides e devolvidos ao sair. Clonar um SVG do Mermaid
  // duplicaria os ids dele (e as setas quebrariam), por isso ninguém é clonado: o desenho fica como está.
  var MEDIA_SEL = "img, svg, table, hr, .katex, .mermaid-diagram";

  function isTag(n, tag) { return n.nodeType === 1 && n.tagName === tag; }

  // Tem conteúdo? Texto, imagem, tabela, fórmula ou diagrama. Espaço entre blocos não conta.
  function hasContent(n) {
    if (n.nodeType === 3) return n.nodeValue.trim() !== "";
    if (n.nodeType !== 1) return false;
    if (n.matches(MEDIA_SEL) || n.querySelector(MEDIA_SEL)) return true;
    return n.textContent.trim() !== "";
  }

  // Parte os nós do topo: em cada <hr> (que vira separador e sai do slide); sem <hr>, antes de cada h1 e h2.
  // Cada parte é {nodes, sep}. O separador volta ao documento logo depois dos nós da parte.
  function splitSlides(kids) {
    var useHr = kids.some(function (n) { return isTag(n, "HR"); });
    var parts = [], cur = [];
    kids.forEach(function (n) {
      if (useHr) {
        if (isTag(n, "HR")) { parts.push({ nodes: cur, sep: n }); cur = []; }
        else cur.push(n);
      } else {
        if ((isTag(n, "H1") || isTag(n, "H2")) && cur.length) { parts.push({ nodes: cur, sep: null }); cur = []; }
        cur.push(n);
      }
    });
    parts.push({ nodes: cur, sep: null });
    return parts;
  }

  // Devolve os nós ao documento, na ordem original. Usa o que está no slide agora (o Mermaid pode ter trocado um bloco
  // de código pelo desenho enquanto o slide existia); parte vazia não tem slide e volta do que foi guardado.
  function restoreParts(parts, art) {
    parts.forEach(function (p) {
      var src = p.el ? Array.prototype.slice.call(p.el.childNodes) : p.nodes;
      src.forEach(function (n) { art.appendChild(n); });
      if (p.sep) art.appendChild(p.sep);
    });
  }

  function showSlide(i) {
    if (!pres) return;
    var n = pres.slides.length;
    pres.index = Math.max(0, Math.min(n - 1, i));
    pres.slides.forEach(function (p, k) { p.el.parentNode.hidden = k !== pres.index; });
    E.presentStage.scrollTop = 0;
    E.presentCount.textContent = (pres.index + 1) + " / " + n;
  }

  // Pede a apresentação. Espera o documento terminar de desenhar (fórmulas e diagramas), senão os slides saem sem eles.
  function startPresent() {
    if (pres || presentPending || searchOpen || dlg.open) return;
    if (onWelcome()) { toast(t("presentNoDoc")); return; }
    presentPending = true;
    var ready = window.mdview && typeof window.mdview.ready === "function" ? window.mdview.ready() : null;
    Promise.resolve(ready).catch(function () { /* sem render: apresenta o que há */ }).then(function () {
      presentPending = false;
      if (!pres && !searchOpen && !dlg.open && !onWelcome()) openPresent();
    });
  }

  function openPresent() {
    // O primeiro .markdown-body é o do documento: o da apresentação fica no fim da página.
    var art = document.querySelector(".markdown-body");
    if (!art) return;
    var parts = splitSlides(Array.prototype.slice.call(art.childNodes));
    var live = [];
    parts.forEach(function (p) {
      p.empty = !p.nodes.some(hasContent);
      if (p.empty) {
        p.nodes.forEach(function (n) { E.presentStash.appendChild(n); });   // sem slide: fica guardado
      } else {
        var body = document.createElement("article");
        body.className = "markdown-body present-body";
        p.nodes.forEach(function (n) { body.appendChild(n); });
        var sec = document.createElement("section");
        sec.className = "present-slide";
        sec.appendChild(body);
        E.presentStage.appendChild(sec);
        p.el = body;
        live.push(p);
      }
      if (p.sep) E.presentStash.appendChild(p.sep);
    });
    if (!live.length) {
      restoreParts(parts, art);
      toast(t("presentEmpty"));
      return;
    }
    pres = { art: art, parts: parts, slides: live, index: 0, y: window.scrollY, focus: document.activeElement, fsOn: false };
    E.present.hidden = false;
    document.body.classList.add("presenting");
    showSlide(0);
    try {
      var rq = E.present.requestFullscreen ? E.present.requestFullscreen() : null;
      if (rq && typeof rq.catch === "function") rq.catch(function () { /* sem tela cheia: segue em janela */ });
    } catch (_) { /* sem tela cheia: segue em janela */ }
    E.present.focus({ preventScroll: true });
  }

  // Sai da apresentação e devolve o documento como estava: mesma ordem, mesmos desenhos.
  function leavePresent(notify) {
    if (!pres) return;
    var st = pres;
    pres = null;
    restoreParts(st.parts, st.art);
    E.presentStage.textContent = "";
    E.present.hidden = true;
    document.body.classList.remove("presenting");
    if (document.fullscreenElement) {
      try {
        var ex = document.exitFullscreen();
        if (ex && typeof ex.catch === "function") ex.catch(function () {});
      } catch (_) { /* segue */ }
    }
    window.scrollTo(0, st.y);
    var f = st.focus;
    if (f && typeof f.focus === "function" && document.contains(f)) f.focus({ preventScroll: true });
    if (notify) toast(t("presentEnded"));
  }

  // Enquanto apresenta, nenhum atalho da casca nem do documento responde: a captura para tudo aqui.
  function onPresentKey(e) {
    if (!pres) return;
    e.preventDefault();
    e.stopPropagation();
    var k = e.key;
    if (k === "Escape") leavePresent(false);
    else if (k === "ArrowRight" || k === "PageDown" || k === " " || k === "Enter") showSlide(pres.index + 1);
    else if (k === "ArrowLeft" || k === "PageUp" || k === "Backspace") showSlide(pres.index - 1);
    else if (k === "Home") showSlide(0);
    else if (k === "End") showSlide(pres.slides.length - 1);
  }

  function onPresentClick(e) {
    if (!pres || e.button !== 0) return;
    if (e.target.closest && e.target.closest("#present-x")) { leavePresent(false); return; }
    if (e.target.closest && e.target.closest("a")) return;   // link: a página trata
    showSlide(pres.index + 1);
  }

  // Esc na tela cheia também encerra a apresentação (o navegador pode consumir a tecla).
  function onFullscreenChange() {
    if (!pres) return;
    if (document.fullscreenElement === E.present) pres.fsOn = true;
    else if (pres.fsOn) leavePresent(false);
  }

  // ---------- Ligação dos controles ----------
  function wire() {
    $("btn-open").addEventListener("click", function () { cmd("openDialog"); });
    $("btn-back").addEventListener("click", function () { cmd("back"); });
    $("btn-forward").addEventListener("click", function () { cmd("forward"); });
    E.btnFav.addEventListener("click", toggleFav);

    E.btnRecent.addEventListener("click", function () {
      if (menuOpen) closeRecentMenu(false);
      else openRecentMenu(true);
    });
    E.btnRecent.addEventListener("keydown", function (e) {
      if (e.key !== "ArrowDown") return;
      e.preventDefault();
      if (!menuOpen) { openRecentMenu(true); return; }
      var items = menuItems();
      if (items[0]) items[0].focus();
    });
    E.menu.addEventListener("keydown", onMenuKey);
    // Foco que sai do menu (Tab ou clique fora) fecha o menu.
    E.recentWrap.addEventListener("focusout", function (e) {
      if (menuOpen && !E.recentWrap.contains(e.relatedTarget)) closeRecentMenu(false);
    });

    E.btnToc.addEventListener("click", toggleToc);
    E.btnTree.addEventListener("click", toggleTree);
    E.btnExport.addEventListener("click", exportDocument);
    E.btnPrint.addEventListener("click", printDocument);
    E.btnSearch.addEventListener("click", openSearch);
    E.btnPresent.addEventListener("click", startPresent);

    E.searchInput.addEventListener("input", scheduleSearch);
    E.searchPanel.addEventListener("keydown", onSearchPanelKey);
    E.searchClose.addEventListener("click", function () { closeSearch(true); });
    E.searchBackdrop.addEventListener("click", function () { closeSearch(true); });
    E.present.addEventListener("click", onPresentClick);
    $("btn-theme").addEventListener("click", function () {
      var next = THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length];
      cmd("setPref", { key: "theme", value: next });
    });
    $("btn-help").addEventListener("click", openAbout);

    E.tabNew.addEventListener("click", function () { cmd("newTab"); });
    E.tabbar.addEventListener("keydown", onTabKey);

    E.treeOpen.addEventListener("click", function () { cmd("openFolderDialog"); });
    E.treeEmptyOpen.addEventListener("click", function () { cmd("openFolderDialog"); });
    E.treeHide.addEventListener("click", function () {
      if (mqTree.matches) closeTreeDrawer();
      else cmd("setPref", { key: "treeOpen", value: false });
    });

    $("w-open").addEventListener("click", function () { cmd("openDialog"); });
    $("w-folder").addEventListener("click", function () { cmd("openFolderDialog"); });
    $("w-clear").addEventListener("click", function () { cmd("clearRecents"); });

    E.scrim.addEventListener("click", closeOverlays);
    // Clicar num link do índice fecha a gaveta (em tela larga, o índice fica aberto).
    E.toc.addEventListener("click", function (e) {
      if (tocDrawer && e.target.closest && e.target.closest("a")) {
        tocDrawer = false;
        updateChrome();
      }
    });

    document.querySelectorAll("[data-external]").forEach(function (b) {
      b.addEventListener("click", function () { external(b.getAttribute("data-external")); });
    });
    document.querySelectorAll("[data-lang]").forEach(function (b) {
      b.addEventListener("click", function () {
        cmd("setPref", { key: "lang", value: b.getAttribute("data-lang") });
      });
    });

    $("about-close").addEventListener("click", closeAbout);
    dlg.addEventListener("click", function (e) { if (e.target === dlg) closeAbout(); });
    dlg.addEventListener("close", onAboutClosed);

    document.addEventListener("keydown", onKey);
    // Captura: com a apresentação aberta, a tecla é dela e não chega a nenhum outro ouvinte.
    document.addEventListener("keydown", onPresentKey, true);
    document.addEventListener("fullscreenchange", onFullscreenChange);
    // Arrastar arquivos não pode navegar a página; o Rust trata o drop.
    document.addEventListener("dragover", function (e) { e.preventDefault(); });
    document.addEventListener("drop", function (e) { e.preventDefault(); dragState(false); });
    document.addEventListener("dragleave", function (e) {
      if (e.clientX <= 0 || e.clientY <= 0 || e.clientX >= window.innerWidth || e.clientY >= window.innerHeight) {
        dragState(false);
      }
    });
    window.addEventListener("blur", function () { dragState(false); });

    addMq(mqToc, function () {
      if (!mqToc.matches) tocDrawer = false;   // ao alargar, o índice volta a ser coluna
      updateChrome();
    });
    // Ao cruzar os 900 px nos dois sentidos, a gaveta da árvore se fecha (a preferência salva não muda).
    addMq(mqTree, function () {
      treeDrawer = false;
      updateChrome();
    });
  }

  function init() {
    layoutEl = document.querySelector(".layout");
    welcomeEl = $("welcome");
    dlg = $("about");
    E.tabbar = $("tabbar");
    E.tabNew = $("tab-new");
    E.treeName = $("tree-name");
    E.treeOpen = $("tree-open");
    E.treeHide = $("tree-hide");
    E.treeList = $("tree-list");
    E.treeNote = $("tree-note");
    E.treeEmpty = $("tree-empty");
    E.treeEmptyText = $("tree-empty-text");
    E.treeEmptyOpen = $("tree-empty-open");
    E.toc = $("toc");
    E.btnFav = $("btn-fav");
    E.btnRecent = $("btn-recent");
    E.recentWrap = $("recent-wrap");
    E.menu = $("recent-menu");
    E.btnToc = $("btn-toc");
    E.btnTree = $("btn-tree");
    E.btnExport = $("btn-export");
    E.btnPrint = $("btn-print");
    E.favList = $("fav-list");
    E.favEmpty = $("fav-empty");
    E.recentList = $("recent-list");
    E.recentEmpty = $("recent-empty");
    E.clearRecents = $("w-clear");
    E.dropzone = $("dropzone");
    E.scrim = $("scrim");
    E.tree = $("tree");
    E.btnSearch = $("btn-search");
    E.btnPresent = $("btn-present");
    E.searchPanel = $("search-panel");
    E.searchBackdrop = $("search-backdrop");
    E.searchInput = $("search-input");
    E.searchStatus = $("search-status");
    E.searchList = $("search-list");
    E.searchClose = $("search-close");
    E.present = $("present");
    E.presentStage = $("present-stage");
    E.presentStash = $("present-stash");
    E.presentCount = $("present-count");
    E.present.tabIndex = -1;

    applyI18n();
    wire();
    showWelcome();          // até o primeiro onDoc, a tela inicial é o que aparece
    initSplash();
    updateChrome();
    send({ type: "ready" });
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
