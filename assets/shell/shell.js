// MDVIEW — casca da janela: barra, tela inicial, splash, Sobre e atalhos. Sem dependências. Roda offline.
// O Rust é dono do estado; esta página só desenha e envia comandos (window.ipc.postMessage).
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
      soon: "em breve",
      linksTitle: "Links",
      linkCoffee: "Apoiar com um café ↗",
      linkYt: "Canal no YouTube: @INOVEWARE ↗",
      creditsLabel: "Créditos: andreunix",
      fontsNote: "Fontes de terceiros: Space Grotesk, Plus Jakarta Sans e JetBrains Mono, sob a licença SIL Open Font License (OFL).",
      langTitle: "Idioma",
      close: "Fechar",
      toastBlocked: "Só arquivos Markdown e links da web abrem aqui"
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
      soon: "coming soon",
      linksTitle: "Links",
      linkCoffee: "Buy me a coffee ↗",
      linkYt: "YouTube channel: @INOVEWARE ↗",
      creditsLabel: "Credits: andreunix",
      fontsNote: "Third-party fonts: Space Grotesk, Plus Jakarta Sans and JetBrains Mono, under the SIL Open Font License (OFL).",
      langTitle: "Language",
      close: "Close",
      toastBlocked: "Only Markdown files and web links open here"
    }
  };

  var THEMES = ["andreunix", "light", "dark"];
  var lang = "pt";
  var theme = "andreunix";
  var state = null;      // último onState recebido do Rust
  var current = null;    // {tabId, path} da página exibida agora
  var memo = {};         // tabId -> {path, y}: rolagem guardada para voltar à aba
  var toastTimer = null;
  var restoreFocusTo = null;
  var layoutEl = null;
  var welcomeEl = null;
  var dlg = null;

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
    document.querySelectorAll("[data-lang]").forEach(function (b) {
      b.setAttribute("aria-pressed", String(b.getAttribute("data-lang") === lang));
    });
  }

  function applyTheme(name) {
    theme = THEMES.indexOf(name) >= 0 ? name : "andreunix";
    document.documentElement.setAttribute("data-theme", theme);
  }

  function updateToolbar() {
    var s = state || {};
    $("btn-back").disabled = !s.canBack;
    $("btn-forward").disabled = !s.canForward;
    var label = t("theme") + ": " + t("theme_" + theme);
    $("theme-label").textContent = label;
    $("btn-theme").setAttribute("aria-label", label);
  }

  // ---------- Tela inicial ----------
  function renderRecents(list) {
    var ul = $("recent-list");
    var empty = $("recent-empty");
    var clear = $("w-clear");
    var hasAny = list.length > 0;
    ul.textContent = "";
    ul.hidden = !hasAny;
    empty.hidden = hasAny;
    clear.hidden = !hasAny;

    list.forEach(function (r) {
      var exists = r.exists !== false;
      var li = document.createElement("li");
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "recent-item";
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

      btn.addEventListener("click", function () { cmd("openPath", { path: r.path }); });
      li.appendChild(btn);
      ul.appendChild(li);
    });
  }

  function renderAboutVersion() {
    var el = $("about-version");
    var v = state && state.version ? String(state.version) : "";
    el.textContent = v ? t("aboutVersion") + " " + v : "";
    el.hidden = !v;
  }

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
    var prefs = state.prefs || {};
    lang = prefs.lang === "en" ? "en" : "pt";
    applyTheme(prefs.theme);
    applyI18n();
    updateToolbar();
    renderRecents(state.recents || []);
    renderAboutVersion();
  }

  function onDoc(d) {
    d = d || {};
    // Guarda a rolagem da página que sai, para voltar a ela depois.
    if (current && current.path) {
      memo[current.tabId] = { path: current.path, y: window.scrollY };
    }
    current = { tabId: d.tabId, path: d.path == null ? null : d.path };

    if (d.path == null) { showWelcome(); return; }

    showDoc();
    if (window.mdview) window.mdview.setBody(d.html || "");
    if (d.reload) return;   // live reload: setBody já mantém a rolagem
    var m = memo[d.tabId];
    window.scrollTo(0, m && m.path === d.path ? m.y : 0);
  }

  // Busca na pasta chega na fase 5; até lá o Rust não envia resultados.
  function onSearch(r) {}

  function toast(msg) {
    var el = $("toast");
    el.textContent = msg == null ? "" : String(msg);
    el.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { el.classList.remove("show"); }, 3500);
  }

  // Chamado por app.js quando um link relativo não é .md, âncora nem web.
  function onBlockedLink() { toast(t("toastBlocked")); }

  window.mdviewShell = {
    onState: onState,
    onDoc: onDoc,
    onSearch: onSearch,
    toast: toast,
    onBlockedLink: onBlockedLink
  };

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
    if (e.key === "Escape") {
      if (dlg.open) { e.preventDefault(); closeAbout(); }
      return;
    }
    if (e.key === "F1") {
      e.preventDefault();
      openAbout();
      return;
    }
    if (dlg.open) return;   // com o Sobre aberto, os demais atalhos ficam quietos

    if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); cmd("back"); return; }
    if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); cmd("forward"); return; }

    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
      var k = e.key.toLowerCase();
      if (k === "o") { e.preventDefault(); cmd("openDialog"); }
      else if (k === "t") { e.preventDefault(); cmd("newTab"); }
      else if (k === "w") {
        e.preventDefault();
        if (state && state.active != null) cmd("closeTab", { id: state.active });
      }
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

  // ---------- Ligação dos controles ----------
  function wire() {
    $("btn-open").addEventListener("click", function () { cmd("openDialog"); });
    $("btn-back").addEventListener("click", function () { cmd("back"); });
    $("btn-forward").addEventListener("click", function () { cmd("forward"); });
    $("btn-theme").addEventListener("click", function () {
      var next = THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length];
      cmd("setPref", { key: "theme", value: next });
    });
    $("btn-help").addEventListener("click", openAbout);

    $("w-open").addEventListener("click", function () { cmd("openDialog"); });
    $("w-folder").addEventListener("click", function () { cmd("openFolderDialog"); });
    $("w-clear").addEventListener("click", function () { cmd("clearRecents"); });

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
    // Arrastar arquivos não pode navegar a página; o Rust trata o drop (fase 2).
    document.addEventListener("dragover", function (e) { e.preventDefault(); });
    document.addEventListener("drop", function (e) { e.preventDefault(); });
  }

  function init() {
    layoutEl = document.querySelector(".layout");
    welcomeEl = $("welcome");
    dlg = $("about");
    applyI18n();
    wire();
    showWelcome();          // até o primeiro onDoc, a tela inicial é o que aparece
    initSplash();
    send({ type: "ready" });
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
