// MDVIEW — comportamento da página. Sem dependências. Roda offline.
(function () {
  "use strict";

  // Na casca (window.MDVIEW_SHELL), o Rust é dono do tema, dos atalhos e do "ready"; aqui sobra só o documento.
  var SHELL = window.MDVIEW_SHELL === true;
  var THEME_KEY = "mdview-theme";
  var ipc = function (msg) {
    try { window.ipc.postMessage(JSON.stringify(msg)); } catch (_) { /* fora do app */ }
  };

  // ---------- Tema (claro/escuro) ----------
  function applyTheme(t) {
    if (t) document.documentElement.setAttribute("data-theme", t);
  }
  if (!SHELL) { try { applyTheme(localStorage.getItem(THEME_KEY)); } catch (_) {} }

  function toggleTheme() {
    var cur = document.documentElement.getAttribute("data-theme");
    var dark = cur ? cur === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
    var next = dark ? "light" : "dark";
    applyTheme(next);
    try { localStorage.setItem(THEME_KEY, next); } catch (_) {}
  }

  // ---------- Índice (TOC) + scroll-spy ----------
  var spyObserver = null;

  // Recria o índice a partir dos títulos do corpo. Chamada por setBody (e pela casca, se precisar).
  function buildToc() {
    var toc = document.getElementById("toc");
    var layout = document.querySelector(".layout");
    if (!toc || !layout) return;
    toc.innerHTML = "";
    if (spyObserver) { spyObserver.disconnect(); spyObserver = null; }

    var heads = document.querySelectorAll(".markdown-body h1[id], .markdown-body h2[id], .markdown-body h3[id], .markdown-body h4[id]");
    if (!heads.length) { toc.classList.remove("has-items"); layout.classList.remove("with-toc"); return; }

    var ul = document.createElement("ul");
    var links = {};
    heads.forEach(function (h) {
      var li = document.createElement("li");
      li.className = "lvl-" + h.tagName.substring(1);
      var a = document.createElement("a");
      a.href = "#" + h.id;
      a.textContent = h.textContent.replace(/\s*#\s*$/, "");
      li.appendChild(a);
      ul.appendChild(li);
      links[h.id] = a;
    });
    toc.appendChild(ul);
    toc.classList.add("has-items");
    layout.classList.add("with-toc");

    spyObserver = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (!e.isIntersecting) return;
        Object.keys(links).forEach(function (k) { links[k].classList.remove("active"); });
        var a = links[e.target.id];
        if (a) {
          a.classList.add("active");
          a.scrollIntoView({ block: "nearest" });
        }
      });
    }, { rootMargin: "0px 0px -75% 0px" });
    heads.forEach(function (h) { spyObserver.observe(h); });
  }

  // ---------- Links: .md abre no app; externos no navegador ----------
  document.addEventListener("click", function (ev) {
    var a = ev.target.closest && ev.target.closest("a[href]");
    if (!a) return;
    var href = a.getAttribute("href");
    if (!href || href.charAt(0) === "#") return;
    if (/^https?:\/\//i.test(href) || /^mailto:/i.test(href)) {
      ev.preventDefault();
      ipc({ type: "external", href: href });
      return;
    }
    if (/\.(md|markdown)(#.*)?$/i.test(href)) {
      ev.preventDefault();
      ipc({ type: "open", href: href });
      return;
    }
    // Outro caminho relativo (imagem, pdf, pasta...) não navega a página: fica bloqueado.
    ev.preventDefault();
    if (SHELL && window.mdviewShell && window.mdviewShell.onBlockedLink) window.mdviewShell.onBlockedLink();
  });

  // ---------- Busca (Ctrl+F) ----------
  var findState = { hits: [], idx: -1, last: "" };
  var bar = null, input = null, counter = null;

  function clearHits() {
    document.querySelectorAll("mark.find-hit").forEach(function (m) {
      var parent = m.parentNode;
      parent.replaceChild(document.createTextNode(m.textContent), m);
      parent.normalize();
    });
    findState.hits = [];
    findState.idx = -1;
  }

  function runFind(q) {
    clearHits();
    findState.last = q;
    if (!q) { counter.textContent = ""; return; }
    var root = document.querySelector(".markdown-body");
    var walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: function (n) {
        return n.parentNode.closest("script,style") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
      }
    });
    var nodes = [], n;
    while ((n = walker.nextNode())) nodes.push(n);
    var lower = q.toLowerCase();
    nodes.forEach(function (node) {
      var text = node.nodeValue, low = text.toLowerCase(), pos = 0, i;
      if (low.indexOf(lower) === -1) return;
      var frag = document.createDocumentFragment();
      while ((i = low.indexOf(lower, pos)) !== -1) {
        if (i > pos) frag.appendChild(document.createTextNode(text.slice(pos, i)));
        var mk = document.createElement("mark");
        mk.className = "find-hit";
        mk.textContent = text.slice(i, i + q.length);
        frag.appendChild(mk);
        findState.hits.push(mk);
        pos = i + q.length;
      }
      if (pos < text.length) frag.appendChild(document.createTextNode(text.slice(pos)));
      node.parentNode.replaceChild(frag, node);
    });
    if (findState.hits.length) step(1, true);
    updateCount();
  }

  function updateCount() {
    counter.textContent = findState.hits.length
      ? (findState.idx + 1) + " / " + findState.hits.length
      : (findState.last ? "0 / 0" : "");
  }

  function step(dir, first) {
    var n = findState.hits.length;
    if (!n) return;
    if (findState.idx >= 0 && !first) findState.hits[findState.idx].classList.remove("current");
    findState.idx = first ? 0 : (findState.idx + dir + n) % n;
    var cur = findState.hits[findState.idx];
    cur.classList.add("current");
    cur.scrollIntoView({ block: "center" });
    updateCount();
  }

  function openFind() {
    bar.classList.add("open");
    input.focus();
    input.select();
  }
  function closeFind() {
    bar.classList.remove("open");
    clearHits();
    input.value = "";
    counter.textContent = "";
    findState.last = "";
  }

  function buildFindBar() {
    bar = document.createElement("div");
    bar.className = "findbar";
    bar.innerHTML =
      '<input type="search" placeholder="Localizar" aria-label="Localizar">' +
      '<span class="count"></span>' +
      '<button type="button" data-act="prev" title="Anterior (Shift+Enter)">&#8593;</button>' +
      '<button type="button" data-act="next" title="Próximo (Enter)">&#8595;</button>' +
      '<button type="button" data-act="close" title="Fechar (Esc)">&#10005;</button>';
    document.body.appendChild(bar);
    input = bar.querySelector("input");
    counter = bar.querySelector(".count");
    var debounce = null;
    input.addEventListener("input", function () {
      clearTimeout(debounce);
      debounce = setTimeout(function () { runFind(input.value); }, 120);
    });
    input.addEventListener("keydown", function (e) {
      if (e.key === "Enter") { e.preventDefault(); step(e.shiftKey ? -1 : 1); }
      if (e.key === "Escape") { closeFind(); }
    });
    bar.addEventListener("click", function (e) {
      var act = e.target.getAttribute && e.target.getAttribute("data-act");
      if (act === "next") step(1);
      if (act === "prev") step(-1);
      if (act === "close") closeFind();
    });
  }

  // ---------- Botão de tema flutuante (só fora da casca; na casca a barra tem o seu) ----------
  function buildThemeButton() {
    var b = document.createElement("button");
    b.className = "theme-btn";
    b.type = "button";
    b.title = "Alternar tema claro/escuro";
    b.setAttribute("aria-label", "Alternar tema");
    b.textContent = "◐";
    b.addEventListener("click", toggleTheme);
    document.body.appendChild(b);
  }

  // ---------- Diagramas e fórmulas (opcionais: só se a lib estiver carregada) ----------
  function renderExtras() {
    var root = document.querySelector(".markdown-body");
    if (window.mermaid) {
      root.querySelectorAll("pre[lang='mermaid'] code, code.language-mermaid").forEach(function (code) {
        var host = document.createElement("div");
        host.className = "mermaid-diagram";
        var src = code.textContent;
        var pre = code.closest("pre") || code;
        pre.replaceWith(host);
        window.mermaid.render("mmd-" + Math.random().toString(36).slice(2), src)
          .then(function (r) { host.innerHTML = r.svg; })
          .catch(function (err) { host.textContent = String(err); });
      });
    }
    if (window.katex) {
      root.querySelectorAll("[data-math-style]").forEach(function (el) {
        var display = el.getAttribute("data-math-style") === "display";
        try {
          window.katex.render(el.textContent, el, { displayMode: display, throwOnError: false });
        } catch (_) { /* mantém o texto original */ }
      });
    }
  }

  // ---------- API usada pelo app Rust ----------
  window.mdview = {
    // Troca só o corpo, preservando rolagem e tema.
    setBody: function (html) {
      var y = window.scrollY;
      var article = document.querySelector(".markdown-body");
      article.innerHTML = html;
      if (findState.last) runFind(findState.last);
      buildToc();
      renderExtras();
      window.scrollTo(0, y);
    },
    openFind: openFind,
    buildToc: buildToc
  };

  // ---------- Atalhos ----------
  document.addEventListener("keydown", function (e) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      openFind();
    }
    // Na casca, Ctrl+O/T/W e Alt+setas são tratados por shell.js (que envia os comandos ao Rust).
    if (SHELL) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") {
      e.preventDefault();
      ipc({ type: "shortcut", action: "open" });
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "t") {
      e.preventDefault();
      ipc({ type: "shortcut", action: "new-tab" });
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "w") {
      e.preventDefault();
      ipc({ type: "shortcut", action: "close-tab" });
    }
    if (e.altKey && e.key === "ArrowLeft") ipc({ type: "shortcut", action: "back" });
    if (e.altKey && e.key === "ArrowRight") ipc({ type: "shortcut", action: "forward" });
  });

  // ---------- Inicialização ----------
  buildFindBar();
  if (!SHELL) buildThemeButton();
  buildToc();
  renderExtras();
  // Na casca, quem anuncia "ready" é shell.js (depois de montar a barra e a tela inicial).
  if (!SHELL) ipc({ type: "ready" });
})();
