//! Casca do app: a janela única, o WebView, o estado (abas, recentes, favoritos e
//! preferências) e a troca de mensagens com a página (`window.mdviewShell`).
//!
//! Página -> Rust: `window.ipc.postMessage(JSON)`. Rust -> página: `evaluate_script` com
//! argumentos sempre serializados por `serde_json`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use mdview_core::{escape_html, render_body, Assets};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{json, Value};
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder};
use wry::{NewWindowResponse, WebView, WebViewBuilder};

use crate::paths::{clean, is_markdown_file, resolve_link};
use crate::state::{Tab, Tabs};
use crate::store::{data_dir, Session, Store};
use crate::UserEvent;

const TITLE: &str = "MDView by Andreunix";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Origem da casca e das imagens locais (protocolo interno).
#[cfg(windows)]
const APP_ORIGIN: &str = "http://mdview.localhost";
#[cfg(not(windows))]
const APP_ORIGIN: &str = "mdview://localhost";

pub struct App {
    window: Window,
    webview: WebView,
    tabs: Tabs,
    store: Store,
    data_dir: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
    watcher: Option<RecommendedWatcher>,
    /// Pastas observadas: a pasta de cada arquivo aberto.
    watched: HashSet<PathBuf>,
}

impl App {
    /// Cria a janela única e carrega a casca. `args` são os arquivos da linha de comando.
    pub fn new(
        target: &EventLoopWindowTarget<UserEvent>,
        proxy: EventLoopProxy<UserEvent>,
        args: &[PathBuf],
    ) -> Result<Self, String> {
        let window = WindowBuilder::new()
            .with_title(window_title(None))
            .with_window_icon(window_icon())
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(420.0, 320.0))
            .build(target)
            .map_err(|e| e.to_string())?;

        let ipc_proxy = proxy.clone();
        let webview = WebViewBuilder::new()
            .with_url(format!("{APP_ORIGIN}/_app/index.html"))
            .with_custom_protocol("mdview".into(), |_id, req| crate::protocol::handle(req))
            .with_navigation_handler(|url| navigation_allowed(&url))
            .with_new_window_req_handler(|_url, _features| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().to_string()));
            })
            .build(&window)
            .map_err(|e| e.to_string())?;

        let data_dir = data_dir();
        let store = Store::load(&data_dir);
        let mut app = App {
            window,
            webview,
            tabs: Tabs::new(),
            store,
            data_dir,
            proxy,
            watcher: None,
            watched: HashSet::new(),
        };
        if args.is_empty() {
            app.restore_session();
        } else {
            app.open_paths(args);
        }
        if app.tabs.tabs().is_empty() {
            app.tabs.new_tab();
        }
        app.sync_watch();
        Ok(app)
    }

    /// Segunda instância: entrega os arquivos como abas e traz a janela para frente.
    pub fn open_external(&mut self, paths: &[PathBuf]) {
        self.window.set_minimized(false);
        self.window.set_focus();
        if self.open_paths(paths) {
            self.apply_tabs(None);
        }
    }

    /// Arquivo mudou em disco: se é o da aba ativa, recarrega o corpo mantendo a rolagem.
    pub fn file_changed(&mut self, changed: &Path) {
        let changed = clean(changed);
        if let Some(tab) = self.tabs.active() {
            if tab.path.as_deref() == Some(changed.as_path()) {
                self.emit_doc(tab, true, None);
            }
        }
    }

    /// Trata uma mensagem da página. Retorna `true` quando o app deve encerrar.
    pub fn ipc(&mut self, msg: &str) -> bool {
        let Ok(value) = serde_json::from_str::<Value>(msg) else { return false };
        match value["type"].as_str().unwrap_or_default() {
            "ready" => {
                self.emit_state();
                if let Some(tab) = self.tabs.active() {
                    self.emit_doc(tab, false, None);
                }
            }
            "open" => {
                if let Some(href) = value["href"].as_str() {
                    self.open_link(href);
                }
            }
            "external" => {
                if let Some(href) = value["href"].as_str().filter(|h| external_allowed(h)) {
                    // Argumento direto ao explorer.exe: sem interpretação de shell.
                    let _ = Command::new("explorer").arg(href).spawn();
                }
            }
            "cmd" => return self.command(&value),
            _ => {}
        }
        false
    }

    /// Comandos da página (`{type:"cmd", name, ...}`). Retorna `true` para encerrar.
    fn command(&mut self, msg: &Value) -> bool {
        match msg["name"].as_str().unwrap_or_default() {
            "newTab" => {
                self.tabs.new_tab();
                self.apply_tabs(None);
            }
            "closeTab" => {
                let Some(id) = msg["id"].as_u64() else { return false };
                if self.tabs.close(id) {
                    self.persist();
                    return true;
                }
                self.apply_tabs(None);
            }
            "activateTab" => {
                if msg["id"].as_u64().is_some_and(|id| self.tabs.activate(id)) {
                    self.apply_tabs(None);
                }
            }
            "nextTab" => {
                self.tabs.next();
                self.apply_tabs(None);
            }
            "prevTab" => {
                self.tabs.prev();
                self.apply_tabs(None);
            }
            "back" => {
                if self.tabs.back() {
                    self.apply_tabs(None);
                }
            }
            "forward" => {
                if self.tabs.forward() {
                    self.apply_tabs(None);
                }
            }
            "openPath" => self.cmd_open_path(msg),
            "openDialog" => self.open_dialog(),
            "toggleFavorite" => self.toggle_favorite(msg),
            "clearRecents" => {
                self.store.clear_recents();
                self.apply_meta();
            }
            "setPref" => {
                let key = msg["key"].as_str().unwrap_or_default();
                if self.store.set_pref(key, &msg["value"]) {
                    self.apply_meta();
                }
            }
            // Árvore, busca e exportação entram nas fases 3 a 5 do plano.
            _ => {}
        }
        false
    }

    /// `openPath`: abre um `.md`/`.markdown` existente, em aba nova se pedido.
    fn cmd_open_path(&mut self, msg: &Value) {
        let Some(raw) = msg["path"].as_str() else { return };
        let path = clean(Path::new(raw));
        if !is_markdown_file(&path) {
            self.toast("Só é possível abrir arquivos .md ou .markdown existentes.");
            return;
        }
        let new_tab = msg["newTab"].as_bool().unwrap_or(false);
        let jump = msg.get("jump").filter(|j| !j.is_null()).cloned();
        self.open_file(path, new_tab);
        self.apply_tabs(jump);
    }

    /// Diálogo nativo com vários arquivos Markdown.
    fn open_dialog(&mut self) {
        let Some(picked) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown"])
            .pick_files()
        else {
            return;
        };
        let files: Vec<PathBuf> = picked.iter().map(|p| clean(p)).filter(|p| is_markdown_file(p)).collect();
        if files.is_empty() {
            return;
        }
        for file in files {
            self.open_file(file, false);
        }
        self.apply_tabs(None);
    }

    /// Favorita (ou desfavorita) o arquivo dado; sem caminho, o da aba ativa.
    fn toggle_favorite(&mut self, msg: &Value) {
        let path = match msg["path"].as_str() {
            Some(raw) => clean(Path::new(raw)),
            None => match self.active_path() {
                Some(path) => path.to_path_buf(),
                None => return,
            },
        };
        self.store.toggle_favorite(&path);
        self.apply_meta();
    }

    /// Link relativo `.md` na aba ativa: navega nela (entra no histórico).
    fn open_link(&mut self, href: &str) {
        let Some(current) = self.active_path() else { return };
        let Some(target) = resolve_link(current, href) else { return };
        self.store.add_recent(target.clone());
        self.tabs.navigate(target);
        self.apply_tabs(None);
    }

    /// Abre arquivo em aba (regras de `state::Tabs::open`) e registra nos recentes.
    fn open_file(&mut self, path: PathBuf, new_tab: bool) {
        self.store.add_recent(path.clone());
        self.tabs.open(path, new_tab);
    }

    /// Abre os arquivos existentes dados (argumentos da linha de comando ou de outra
    /// instância). Pastas e caminhos inexistentes são ignorados. Retorna se abriu algum.
    fn open_paths(&mut self, paths: &[PathBuf]) -> bool {
        let mut opened = false;
        for path in paths.iter().map(|p| clean(p)).filter(|p| p.is_file()) {
            self.open_file(path, false);
            opened = true;
        }
        opened
    }

    /// Reabre as abas da última sessão, só com arquivos que ainda existem.
    fn restore_session(&mut self) {
        let session = self.store.session.clone();
        let mut active = None;
        for (index, path) in session.tabs.iter().enumerate() {
            if !path.is_file() {
                continue;
            }
            let id = self.tabs.open(path.clone(), false);
            if index == session.active {
                active = Some(id);
            }
        }
        if let Some(id) = active {
            self.tabs.activate(id);
        }
    }

    /// Depois de mexer nas abas: grava, ajusta a observação, título, e manda estado e documento ativo.
    fn apply_tabs(&mut self, jump: Option<Value>) {
        self.sync_watch();
        self.persist();
        self.window.set_title(&window_title(self.active_path()));
        self.emit_state();
        if let Some(tab) = self.tabs.active() {
            self.emit_doc(tab, false, jump);
        }
    }

    /// Depois de mexer só em recentes, favoritos ou preferências: grava e manda o estado.
    fn apply_meta(&mut self) {
        self.persist();
        self.emit_state();
    }

    /// Grava `estado.json`: arquivos das abas, com a aba ativa.
    fn persist(&mut self) {
        let tabs: Vec<PathBuf> = self.tabs.tabs().iter().filter_map(|t| t.path.clone()).collect();
        let active = self
            .active_path()
            .and_then(|ativo| tabs.iter().position(|p| p == ativo))
            .unwrap_or(0);
        self.store.session = Session { tabs, active };
        if let Err(e) = self.store.save(&self.data_dir) {
            eprintln!("mdview: não foi possível salvar o estado: {e}");
        }
    }

    /// Mantém observadas (não recursivo) só as pastas dos arquivos abertos.
    fn sync_watch(&mut self) {
        let wanted: HashSet<PathBuf> = self
            .tabs
            .tabs()
            .iter()
            .filter_map(|t| t.path.as_deref()?.parent().map(Path::to_path_buf))
            .collect();
        if self.watcher.is_none() {
            let proxy = self.proxy.clone();
            self.watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(event) = res {
                    for path in event.paths {
                        let _ = proxy.send_event(UserEvent::Changed(path));
                    }
                }
            })
            .ok();
        }
        let Some(watcher) = self.watcher.as_mut() else { return };
        for dir in self.watched.difference(&wanted) {
            let _ = watcher.unwatch(dir);
        }
        for dir in wanted.difference(&self.watched) {
            let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
        }
        self.watched = wanted;
    }

    fn active_path(&self) -> Option<&Path> {
        self.tabs.active().and_then(|t| t.path.as_deref())
    }

    /// Manda `window.mdviewShell.onState` com tudo que a barra e os painéis mostram.
    fn emit_state(&self) {
        let prefs = &self.store.prefs;
        let tabs: Vec<Value> = self
            .tabs
            .tabs()
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": tab_title(t),
                    "path": t.path.as_deref().map(|p| p.to_string_lossy().into_owned()),
                })
            })
            .collect();
        let state = json!({
            "version": VERSION,
            "prefs": {
                "theme": prefs.theme,
                "lang": prefs.lang,
                "tocOpen": prefs.toc_open,
                "treeOpen": prefs.tree_open,
            },
            "tabs": tabs,
            "active": self.tabs.active().map(|t| t.id),
            "canBack": self.tabs.can_back(),
            "canForward": self.tabs.can_forward(),
            "recents": self.store.recents.iter().map(|p| entry(p)).collect::<Vec<Value>>(),
            "favorites": self.store.favorites.iter().map(|p| entry(p)).collect::<Vec<Value>>(),
            // A árvore de arquivos entra na fase 3 do plano.
            "tree": null,
        });
        self.call("onState", &state);
    }

    /// Manda `window.mdviewShell.onDoc` com o HTML do corpo da aba.
    fn emit_doc(&self, tab: &Tab, reload: bool, jump: Option<Value>) {
        let (path, html) = match &tab.path {
            Some(path) => (Some(path.to_string_lossy().into_owned()), render_file(path)),
            None => (None, String::new()),
        };
        let doc = json!({
            "tabId": tab.id,
            "path": path,
            "html": html,
            "reload": reload,
            "jump": jump,
        });
        self.call("onDoc", &doc);
    }

    fn toast(&self, text: &str) {
        self.call("toast", &json!(text));
    }

    /// Chama `window.mdviewShell.<func>(arg)`. O argumento é JSON, nunca texto colado.
    fn call(&self, func: &str, arg: &Value) {
        let _ = self.webview.evaluate_script(&format!("window.mdviewShell.{func}({arg})"));
    }
}

/// Título da janela: `<arquivo> — MDView by Andreunix`, ou só o nome do app na tela inicial.
fn window_title(path: Option<&Path>) -> String {
    match path.and_then(Path::file_name) {
        Some(name) => format!("{} — {TITLE}", name.to_string_lossy()),
        None => TITLE.to_string(),
    }
}

/// Nome da aba: o arquivo, ou "Início" na tela inicial.
fn tab_title(tab: &Tab) -> String {
    match tab.path.as_deref().and_then(Path::file_name) {
        Some(name) => name.to_string_lossy().into_owned(),
        None => "Início".to_string(),
    }
}

/// Entrada de recente ou favorito enviada à página.
fn entry(path: &Path) -> Value {
    json!({
        "path": path.to_string_lossy().into_owned(),
        "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "dir": path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        "exists": path.is_file(),
    })
}

/// Corpo HTML de um arquivo. Erro de leitura vira mensagem escapada.
fn render_file(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(md) => render_body(&md, Some(&assets_for(path))),
        Err(e) => {
            let message = format!("Não foi possível ler o arquivo: {e}");
            format!("<p class=\"erro\">{}</p>", escape_html(&message))
        }
    }
}

fn assets_for(path: &Path) -> Assets {
    Assets {
        base_dir: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        url_prefix: format!("{APP_ORIGIN}/"),
    }
}

/// Só a casca e `about:blank` podem carregar na janela. Links externos saem pelo `external`.
fn navigation_allowed(url: &str) -> bool {
    url.starts_with(&format!("{APP_ORIGIN}/_app/")) || url == "about:blank"
}

/// Links que a página pode abrir no navegador: só http, https e mailto.
fn external_allowed(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

/// Ícone da janela (barra de tarefas e Alt+Tab): RGBA 64x64 gerado em `assets/icon` e embutido.
fn window_icon() -> Option<Icon> {
    let rgba = include_bytes!("../../../assets/icon/window-64.rgba").to_vec();
    Icon::from_rgba(rgba, 64, 64).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_title_names_the_file_or_the_app() {
        assert_eq!(window_title(Some(Path::new("notas.md"))), "notas.md — MDView by Andreunix");
        assert_eq!(window_title(None), "MDView by Andreunix");
    }

    #[test]
    fn navigation_allows_only_the_shell_and_blank_page() {
        assert!(navigation_allowed(&format!("{APP_ORIGIN}/_app/index.html")));
        assert!(navigation_allowed(&format!("{APP_ORIGIN}/_app/index.html#topo")));
        assert!(navigation_allowed("about:blank"));
        assert!(!navigation_allowed(&format!("{APP_ORIGIN}/outra-rota")));
        assert!(!navigation_allowed("https://exemplo.com/"));
        assert!(!navigation_allowed("file:///C:/Windows/win.ini"));
        assert!(!navigation_allowed("javascript:alert(1)"));
    }

    #[test]
    fn external_allows_only_web_and_mail() {
        assert!(external_allowed("https://www.youtube.com/@INOVEWARE"));
        assert!(external_allowed("HTTP://exemplo.com"));
        assert!(external_allowed("mailto:alguem@exemplo.com"));
        assert!(!external_allowed("file:///C:/Windows/system32/calc.exe"));
        assert!(!external_allowed(r"C:\Windows\system32\calc.exe"));
        assert!(!external_allowed("ms-settings:"));
        assert!(!external_allowed("javascript:alert(1)"));
    }

    #[test]
    fn welcome_tab_title_and_recent_entry() {
        let welcome = Tab { id: 1, path: None, history: Vec::new(), pos: 0 };
        assert_eq!(tab_title(&welcome), "Início");
        let value = entry(Path::new("nao-existe/notas.md"));
        assert_eq!(value["name"], "notas.md");
        assert_eq!(value["exists"], false);
    }

    #[test]
    fn render_file_renders_existing_markdown() {
        let dir = std::env::temp_dir().join(format!("mdview-app-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("titulo.md");
        fs::write(&file, "# Olá").unwrap();
        assert!(render_file(&file).contains("<h1"));
    }
}
