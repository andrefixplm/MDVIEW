// Prova visual e teste em janela real: abre o mdview com a porta de depuração do WebView2,
// executa passos na página e salva screenshots. Sem dependências (Node 22+). Não usa mouse/teclado do sistema.
//
//   node tools/prova-visual.mjs <passos.json>
//
// passos.json: { "exe": "...", "args": ["a.md"], "data": "pasta de dados temporária",
//   "steps": [ {"wait": 800}, {"size": [1366,768]}, {"eval": "expressão JS"}, {"shot": "saida.png"}, {"pdf": "saida.pdf"} ] }
// Cada "eval" imprime o resultado; "expect" falha se o valor for diferente.
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { tmpdir } from "node:os";

const cfg = JSON.parse(readFileSync(process.argv[2], "utf8"));
const port = cfg.port ?? 9347;
const data = resolve(cfg.data ?? `${tmpdir()}/mdview-prova-${Date.now()}`);
mkdirSync(data, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const child = spawn(resolve(cfg.exe), cfg.args ?? [], {
  env: {
    ...process.env,
    MDVIEW_DATA_DIR: data,
    ...(cfg.env ?? {}),
    WEBVIEW2_USER_DATA_FOLDER: `${data}/webview2`,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
  },
  stdio: "ignore",
});

let failed = 0;
try {
  let page;
  for (let i = 0; i < 60 && !page; i++) {
    await sleep(250);
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      page = list.find((t) => t.type === "page");
    } catch { /* ainda subindo */ }
  }
  if (!page) throw new Error("WebView2 não expôs a página de depuração");

  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, ko) => { ws.onopen = ok; ws.onerror = ko; });
  let seq = 0;
  const pending = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.method === "Runtime.exceptionThrown") {
      failed++;
      console.log("EXCEÇÃO NA PÁGINA:", msg.params.exceptionDetails.exception?.description);
    }
    pending.get(msg.id)?.(msg);
    pending.delete(msg.id);
  };
  const send = (method, params = {}) =>
    new Promise((ok) => { pending.set(++seq, ok); ws.send(JSON.stringify({ id: seq, method, params })); });

  await send("Runtime.enable");
  await sleep(1200);
  for (const s of cfg.steps) {
    if (s.wait) await sleep(s.wait);
    if (s.size) {
      await send("Emulation.setDeviceMetricsOverride",
        { width: s.size[0], height: s.size[1], deviceScaleFactor: 1, mobile: false });
      await sleep(400);
    }
    if (s.eval) {
      const r = await send("Runtime.evaluate", { expression: s.eval, awaitPromise: true, returnByValue: true });
      const value = r.result?.result?.value;
      const error = r.result?.exceptionDetails?.exception?.description;
      const ok = !error && (!("expect" in s) || JSON.stringify(value) === JSON.stringify(s.expect));
      if (!ok) failed++;
      console.log(`${ok ? "ok " : "FALHA"} ${s.name ?? s.eval} => ${error ?? JSON.stringify(value)}`);
      await sleep(s.after ?? 350);
    }
    if (s.pdf) {
      const r = await send("Page.printToPDF", { printBackground: true });
      mkdirSync(dirname(resolve(s.pdf)), { recursive: true });
      writeFileSync(s.pdf, Buffer.from(r.result.data, "base64"));
      console.log("pdf", s.pdf);
    }
    if (s.shot) {
      const r = await send("Page.captureScreenshot", { format: "png" });
      mkdirSync(dirname(resolve(s.shot)), { recursive: true });
      writeFileSync(s.shot, Buffer.from(r.result.data, "base64"));
      console.log("shot", s.shot);
    }
  }
  ws.close();
} catch (e) {
  failed++;
  console.log("FALHA", e.message);
} finally {
  child.kill();
}
console.log(failed ? `${failed} falha(s)` : "sem falhas");
process.exit(failed ? 1 : 0);
