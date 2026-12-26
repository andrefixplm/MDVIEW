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
  var SKIP_FIND = "script,style,.katex,.mermaid-diagram:not(.is-error)";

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
        // Fórmulas e diagramas já desenhados não são buscados (trocar o texto deles quebraria o desenho).
        return n.parentNode.closest(SKIP_FIND) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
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

  // Parte de cima que a barra e as abas cobrem (0 fora da casca). Um acerto não pode ficar atrás disso.
  function headerBottom() {
    var bottom = 0;
    ["toolbar", "tabbar-wrap"].forEach(function (id) {
      var el = document.getElementById(id);
      if (!el) return;
      var r = el.getBoundingClientRect();
      if (r.height > 0 && r.bottom > bottom) bottom = r.bottom;
    });
    return bottom;
  }

  function revealHit(el) {
    el.scrollIntoView({ block: "center" });
    var top = headerBottom() + 12;
    var r = el.getBoundingClientRect();
    if (r.top < top) window.scrollBy(0, r.top - top);
  }

  function goTo(i) {
    var n = findState.hits.length;
    if (!n) return;
    if (findState.idx >= 0 && findState.hits[findState.idx]) findState.hits[findState.idx].classList.remove("current");
    findState.idx = i;
    var cur = findState.hits[i];
    cur.classList.add("current");
    revealHit(cur);
    updateCount();
  }

  function step(dir, first) {
    var n = findState.hits.length;
    if (!n) return;
    goTo(first || findState.idx < 0 ? 0 : (findState.idx + dir + n) % n);
  }

  // Salto vindo do painel de busca da pasta: procura o termo e vai ao acerto de número `ordinal` (0 = primeiro).
  // Acertos do documento e da busca na pasta nem sempre batem (sintaxe Markdown, URLs): o número é limitado ao último acerto;
  // número inválido vai ao primeiro. Sem acerto nenhum, só abre o documento.
  function jumpTo(q, ordinal) {
    if (!q) return;
    runFind(q);
    var n = findState.hits.length;
    if (!n) { closeFind(); return; }   // sem acerto: a barra não fica com um termo que não aparece na página
    input.value = q;
    bar.classList.add("open");
    var k = Math.floor(Number(ordinal));
    goTo(k >= 0 ? Math.min(k, n - 1) : 0);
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

  // ---------- Diagramas (Mermaid) e fórmulas (KaTeX) ----------
  // As libs são opcionais: sem elas, o código e a fórmula ficam como texto. Na casca, shell.js carrega
  // as libs sob demanda (ensureLibs); fora dela, usa window.katex / window.mermaid se existirem.
  var MSG = {
    pt: { mmdErr: "Não foi possível desenhar este diagrama. Confira a sintaxe Mermaid abaixo.", mmdDetail: "Detalhe: " },
    en: { mmdErr: "This diagram could not be drawn. Check the Mermaid syntax below.", mmdDetail: "Detail: " }
  };
  function msg(key) {
    var l = (document.documentElement.lang || "").slice(0, 2).toLowerCase() === "en" ? "en" : "pt";
    return MSG[l][key];
  }

  var docSeq = 0;        // sobe a cada setBody: desenhos que terminam depois de outro documento são descartados
  var mmdTheme = null;   // tema do Mermaid aplicado agora ("dark" ou "default")
  var mmdCount = 0;
  var printing = false;  // true entre o preparo para impressão e o afterprint

  function article() { return document.querySelector(".markdown-body"); }

  // Tema efetivo: data-theme (andreunix e dark são escuros); sem data-theme, segue o sistema.
  function darkEffective() {
    var t = document.documentElement.getAttribute("data-theme");
    if (t === "dark" || t === "andreunix") return true;
    if (t === "light") return false;
    return matchMedia("(prefers-color-scheme: dark)").matches;
  }

  // Blocos ```mermaid: o comrak+syntect emite <pre class="syntax-highlighting"><code class="language-mermaid">.
  function mermaidCodes(root) {
    return Array.prototype.slice.call(root.querySelectorAll("code.language-mermaid, pre[lang='mermaid'] > code"));
  }

  // Aplica o tema do Mermaid só quando muda. Devolve o módulo, ou null se a lib não estiver carregada.
  function initMermaid(forced) {
    var m = window.mermaid;
    if (!m) return null;
    var th = forced || (darkEffective() ? "dark" : "default");
    if (th !== mmdTheme) {
      mmdTheme = th;
      m.initialize({ startOnLoad: false, securityLevel: "strict", theme: th });
    }
    return m;
  }

  // Mermaid deixa um elemento temporário (#d<id>) no corpo quando falha: some com ele.
  function cleanupMermaidTemps(id) {
    ["d" + id, id].forEach(function (x) {
      var el = document.getElementById(x);
      if (el && el.parentNode) el.parentNode.removeChild(el);
    });
  }

  // Ainda vale desenhar? Não, se o documento mudou, se o diagrama já foi refeito ou se saiu da página.
  function isCurrent(host, pre, seq, run) {
    var anchor = host.isConnected ? host : pre;
    return seq === docSeq && host.mdviewRun === run && !!anchor && anchor.isConnected;
  }

  function showMermaidError(host, src, err, pre) {
    host.className = "mermaid-diagram is-error";
    host.textContent = "";
    var p = document.createElement("p");
    p.className = "mermaid-msg";
    p.textContent = msg("mmdErr");
    host.appendChild(p);
    var first = String((err && err.message) || err || "").split("\n")[0].slice(0, 200);
    if (first) {
      var d = document.createElement("p");
      d.className = "mermaid-detail";
      d.textContent = msg("mmdDetail") + first;
      host.appendChild(d);
    }
    var pre2 = document.createElement("pre");
    var code = document.createElement("code");
    code.textContent = src;
    pre2.appendChild(code);
    host.appendChild(pre2);
    if (pre && pre.parentNode) pre.parentNode.replaceChild(host, pre);
  }

  // Desenha (ou redesenha) um diagrama. `pre` é o bloco de código original: só sai da página quando o desenho dá certo.
  function drawMermaid(host, src, pre, seq, m) {
    var run = host.mdviewRun = (host.mdviewRun || 0) + 1;
    var dark = mmdTheme === "dark";   // tema com que este desenho sai (a impressão nativa o inverte, ver app.css)
    var id = "mmd-" + (++mmdCount) + "-" + Math.random().toString(36).slice(2, 8);
    var p;
    try { p = m.render(id, src); } catch (err) { p = Promise.reject(err); }
    return Promise.resolve(p).then(function (r) {
      cleanupMermaidTemps(id);
      if (!isCurrent(host, pre, seq, run)) return;
      host.className = "mermaid-diagram" + (dark ? " is-dark" : "");
      host.innerHTML = r.svg;
      if (typeof r.bindFunctions === "function") r.bindFunctions(host);
      if (!host.isConnected && pre && pre.parentNode) pre.parentNode.replaceChild(host, pre);
    }, function (err) {
      cleanupMermaidTemps(id);
      if (!isCurrent(host, pre, seq, run)) return;
      showMermaidError(host, src, err, pre);
    });
  }

  function renderMermaid(root, seq) {
    var m = initMermaid();
    if (!m) return Promise.resolve();
    return Promise.all(mermaidCodes(root).map(function (code) {
      var pre = code.closest("pre") || code;
      var src = code.textContent;
      var host = document.createElement("div");
      host.className = "mermaid-diagram";
      host.mdviewSource = src;
      return drawMermaid(host, src, pre, seq, m);
    }));
  }

  // Refaz todos os diagramas da página com o tema atual (trocar de tema, ou impressão).
  function rerenderMermaid(forced) {
    var m = initMermaid(forced);
    if (!m) return Promise.resolve();
    var seq = docSeq;
    var hosts = Array.prototype.slice.call(document.querySelectorAll(".mermaid-diagram"));
    return Promise.all(hosts.map(function (h) {
      return drawMermaid(h, h.mdviewSource || "", null, seq, m);
    }));
  }

  // Fórmulas: [data-math-style] vem como span (inline ou $$), code (inline de `$...$`) ou pre>code (bloco ```math).
  function renderMath(root) {
    var k = window.katex;
    if (!k) return;
    Array.prototype.slice.call(root.querySelectorAll("[data-math-style]")).forEach(function (el) {
      var display = el.getAttribute("data-math-style") === "display";
      var inPre = el.tagName === "CODE" && !!el.parentNode && el.parentNode.tagName === "PRE";
      var target = inPre ? el.parentNode : el;
      if (!target.parentNode) return;
      var host = document.createElement(inPre ? "div" : "span");
      host.className = display ? "math-display" : "math-inline";
      try {
        k.render(el.textContent, host, { displayMode: display, throwOnError: false });
      } catch (_) { return; /* mantém o texto original */ }
      target.parentNode.replaceChild(host, target);
    });
  }

  // Desenha o que a página precisa. Devolve uma Promise que termina quando tudo está pronto.
  function renderExtras(seq) {
    var root = article();
    if (!root) return Promise.resolve();
    var needMath = !!root.querySelector("[data-math-style]");
    var needMmd = mermaidCodes(root).length > 0;
    var ready = Promise.resolve();
    if (SHELL && window.mdviewShell && typeof window.mdviewShell.ensureLibs === "function" &&
        ((needMath && !window.katex) || (needMmd && !window.mermaid))) {
      ready = window.mdviewShell.ensureLibs({ math: needMath, mermaid: needMmd });
    }
    return Promise.resolve(ready).catch(function () { /* sem lib: o texto original fica */ }).then(function () {
      if (seq !== docSeq) return;   // o documento mudou enquanto a lib carregava
      var r = article();
      if (!r) return;
      if (needMath) renderMath(r);
      if (needMmd) return renderMermaid(r, seq);
    });
  }

  // Antes de imprimir, diagramas escuros viram o tema claro (texto escuro no papel). Depois, voltam.
  function prepareForPrint() {
    if (!window.mermaid || !darkEffective() || !document.querySelector(".mermaid-diagram")) return Promise.resolve();
    printing = true;
    return rerenderMermaid("default");
  }
  window.addEventListener("afterprint", function () {
    if (!printing) return;
    printing = false;
    rerenderMermaid();
  });

  // Tema trocado (botão, casca ou sistema): os diagramas são redesenhados com o tema atual.
  function onThemeMaybeChanged() {
    if (window.mermaid && document.querySelector(".mermaid-diagram")) rerenderMermaid();
  }
  try {
    new MutationObserver(onThemeMaybeChanged).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  } catch (_) { /* sem MutationObserver: o tema só vale no próximo documento */ }
  try {
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", onThemeMaybeChanged);
  } catch (_) { /* navegador antigo: ignora */ }

  // Render de fórmulas e diagramas do documento atual. A apresentação espera por ele antes de separar os slides.
  var pendingBody = Promise.resolve();

  // ---------- API usada pelo app Rust ----------
  window.mdview = {
    closeFind: function () { if (bar) closeFind(); },
    // Troca só o corpo, preservando rolagem e tema. `jump` ({query, ordinal}) leva ao acerto depois do render.
    setBody: function (html, jump) {
      // Na casca, a apresentação precisa devolver os nós ao documento antes de o corpo ser trocado.
      if (SHELL && window.mdviewShell && typeof window.mdviewShell.beforeBody === "function") window.mdviewShell.beforeBody();
      var y = window.scrollY;
      var seq = ++docSeq;
      var article = document.querySelector(".markdown-body");
      article.innerHTML = html;
      findState.hits = [];
      findState.idx = -1;
      buildToc();
      window.scrollTo(0, y);
      // Fórmulas e diagramas podem esperar a lib: a busca roda depois, sobre o texto já desenhado.
      pendingBody = renderExtras(seq).then(function () {
        if (seq !== docSeq) return;
        if (jump && jump.query) jumpTo(String(jump.query), jump.ordinal);
        else if (findState.last) runFind(findState.last);
      });
    },
    // Promise que termina quando o documento atual está desenhado (fórmulas e diagramas incluídos).
    ready: function () { return pendingBody; },
    openFind: openFind,
    buildToc: buildToc,
    prepareForPrint: prepareForPrint
  };

  // ---------- Atalhos ----------
  document.addEventListener("keydown", function (e) {
    // Na casca, painéis abertos (busca na pasta, apresentação) ficam com o teclado: o documento não responde.
    if (SHELL && window.mdviewShell && typeof window.mdviewShell.busy === "function" && window.mdviewShell.busy()) return;
    // Ctrl+Shift+F é a busca na pasta (shell.js); só o Ctrl+F sem Shift abre a busca no documento.
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "f") {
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
  renderExtras(docSeq);
  // Na casca, quem anuncia "ready" é shell.js (depois de montar a barra e a tela inicial).
  if (!SHELL) ipc({ type: "ready" });
})();
