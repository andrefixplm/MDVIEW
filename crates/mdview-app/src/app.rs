//! Casca do app: a janela única, o WebView, o estado (abas, recentes, favoritos e
//! preferências) e a troca de mensagens com a página (`window.mdviewShell`).
//!
//! Página -> Rust: `window.ipc.postMessage(JSON)`. Rust -> página: `evaluate_script` com
//! argumentos sempre serializados por `serde_json`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mdview_core::{escape_html, render_body, Assets};
use notify::event::{EventKind, ModifyKind, RemoveKind};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{json, Value};
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder};
use wry::{DragDropEvent, NewWindowResponse, WebView, WebViewBuilder};

use crate::export;
use crate::files::{self, Tree};
use crate::paths::{clean, is_markdown_file, is_markdown_name, resolve_link};
use crate::state::{Tab, Tabs};
use crate::store::{data_dir, Session, Store};
use crate::UserEvent;

const TITLE: &str = "MDView by Andreunix";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Espera sem novos avisos de pasta antes de rescanear (uma cópia em lote vira uma varredura).
const TREE_DEBOUNCE: Duration = Duration::from_millis(400);
/// Aviso quando algo solto na janela não é Markdown nem pasta.
const IGNORED_DROP_MSG: &str = "Só arquivos .md, .markdown ou pastas";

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
    /// Raiz da árvore: pasta escolhida pelo usuário ou pasta do arquivo ativo.
    tree_root: Option<PathBuf>,
    /// Arquivo ativo já considerado para `tree_root` (a raiz só muda quando a aba ativa muda).
    tree_seen: Option<PathBuf>,
    /// Varredura da raiz em cache; `None` com a árvore fechada ou sem raiz.
    tree: Option<Tree>,
    /// Observador recursivo da raiz; existe só enquanto a árvore está aberta.
    tree_watcher: Option<RecommendedWatcher>,
    /// Raiz que o observador de árvore acompanha agora.
    tree_watched: Option<PathBuf>,
    /// Há um aviso de árvore agendado e ainda não processado (evita avisos em rajada).
    tree_pending: Arc<AtomicBool>,
    /// Número da última busca pedida. Buscas de número menor são canceladas e suas respostas
    /// descartadas: só a busca mais recente chega à página.
    search_gen: Arc<AtomicU64>,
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
        let drag_proxy = proxy.clone();
        let webview = WebViewBuilder::new()
            .with_url(format!("{APP_ORIGIN}/_app/index.html"))
            .with_custom_protocol("mdview".into(), |_id, req| crate::protocol::handle(req))
            .with_navigation_handler(|url| navigation_allowed(&url))
            .with_new_window_req_handler(|_url, _features| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().to_string()));
            })
            .with_drag_drop_handler(move |event| {
                match event {
                    DragDropEvent::Enter { .. } => {
                        let _ = drag_proxy.send_event(UserEvent::DragState(true));
                    }
                    DragDropEvent::Leave => {
                        let _ = drag_proxy.send_event(UserEvent::DragState(false));
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = drag_proxy.send_event(UserEvent::DragState(false));
                        let _ = drag_proxy.send_event(UserEvent::Dropped(paths));
                    }
                    _ => {}
                }
                // Bloqueia o arrasto padrão do navegador (no Windows o retorno é ignorado).
                true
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
            tree_root: None,
            tree_seen: None,
            tree: None,
            tree_watcher: None,
            tree_watched: None,
            tree_pending: Arc::new(AtomicBool::new(false)),
            search_gen: Arc::new(AtomicU64::new(0)),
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
        app.sync_tree(false);
        app.persist();
        Ok(app)
    }

    /// Segunda instância: entrega os arquivos como abas (e a pasta como raiz da árvore) e
    /// traz a janela para frente.
    pub fn open_external(&mut self, paths: &[PathBuf]) {
        self.window.set_minimized(false);
        self.window.set_focus();
        let (opened, folder_set) = self.open_paths(paths);
        if opened {
            self.apply_tabs(None);
        } else if folder_set {
            self.apply_meta();
        }
    }

    /// Itens soltos na janela. Pasta vira a raiz da árvore (a primeira, se houver várias);
    /// arquivos Markdown abrem como abas; o resto é ignorado com aviso.
    pub fn dropped(&mut self, paths: &[PathBuf]) {
        let mut folder: Option<PathBuf> = None;
        let mut markdown: Vec<PathBuf> = Vec::new();
        let mut ignored = false;
        for path in paths.iter().map(|p| clean(p)) {
            if path.is_dir() {
                if folder.is_none() {
                    folder = Some(path);
                }
            } else if is_markdown_file(&path) {
                markdown.push(path);
            } else {
                ignored = true;
            }
        }
        let opened = !markdown.is_empty();
        for file in markdown {
            self.open_file(file, false);
        }
        // A pasta por último: a raiz escolhida pelo usuário vence sobre o arquivo solto junto.
        let folder_set = folder.is_some();
        if let Some(folder) = folder {
            self.open_folder(folder);
        }
        if opened {
            self.apply_tabs(None);
        } else if folder_set {
            self.apply_meta();
        }
        if ignored {
            self.toast(IGNORED_DROP_MSG);
        }
    }

    /// Arrasto sobre a janela: a página mostra ou esconde a área de soltar.
    pub fn drag_state(&self, over: bool) {
        self.call("dragState", &json!(over));
    }

    /// Aviso do observador da árvore (já agrupado em uma varredura): rescaneia a raiz.
    pub fn tree_changed(&mut self) {
        self.tree_pending.store(false, Ordering::SeqCst);
        self.sync_tree(true);
        self.emit_state();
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
            "openFolderDialog" => self.open_folder_dialog(),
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
            "export" => self.export(),
            "search" => self.cmd_search(msg),
            _ => {}
        }
        false
    }

    /// `openPath`: abre um `.md`/`.markdown` existente, em aba nova se pedido. O `jump` vai no
    /// `onDoc` que `apply_tabs` manda sempre, inclusive quando o arquivo já era a aba ativa.
    fn cmd_open_path(&mut self, msg: &Value) {
        let Some(raw) = msg["path"].as_str() else { return };
        let path = clean(Path::new(raw));
        if !is_markdown_file(&path) {
            self.toast("Só é possível abrir arquivos .md ou .markdown existentes.");
            return;
        }
        let new_tab = msg["newTab"].as_bool().unwrap_or(false);
        let jump = jump_from(msg);
        self.open_file(path, new_tab);
        self.apply_tabs(jump);
    }

    /// `search`: busca na raiz da árvore (ou na pasta que a árvore usaria). A busca roda em
    /// segundo plano e a resposta volta por `UserEvent::SearchDone`, então a janela não trava.
    /// Cada pedido novo cancela o anterior.
    fn cmd_search(&mut self, msg: &Value) {
        let query = msg["query"].as_str().unwrap_or_default().to_string();
        let seq = self.search_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let Some(root) = files::next_root(self.tree_root.as_deref(), self.active_path()) else {
            self.call("onSearch", &files::SearchResult::empty(&query).to_json());
            return;
        };
        let generation = Arc::clone(&self.search_gen);
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let cancelled = || generation.load(Ordering::SeqCst) != seq;
            let result = files::search(&root, &query, &cancelled);
            let _ = proxy.send_event(UserEvent::SearchDone { seq, result });
        });
    }

    /// Resposta de uma busca de segundo plano. Se outra busca foi pedida depois, descarta.
    pub fn search_done(&self, seq: u64, result: &files::SearchResult) {
        if seq != self.search_gen.load(Ordering::SeqCst) {
            return;
        }
        self.call("onSearch", &result.to_json());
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

    /// Diálogo de pasta: a pasta escolhida vira a raiz da árvore, que abre.
    fn open_folder_dialog(&mut self) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.open_folder(clean(&folder));
        self.apply_meta();
    }

    /// Pasta escolhida (argumento, arrastar ou diálogo): vira a raiz e abre a árvore. A raiz
    /// fica até a aba ativa passar a ser um arquivo fora dela.
    fn open_folder(&mut self, folder: PathBuf) {
        self.tree_root = Some(folder);
        self.tree_seen = self.active_path().map(Path::to_path_buf);
        self.store.set_pref("treeOpen", &json!(true));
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

    /// `export`: grava o HTML autocontido do arquivo da aba ativa. Sem arquivo na aba, não faz
    /// nada. Gancho de automação: com `MDVIEW_EXPORT_TO` definida, grava nesse caminho sem diálogo.
    fn export(&mut self) {
        let Some(source) = self.active_path().map(Path::to_path_buf) else {
            return;
        };
        let target = match std::env::var_os("MDVIEW_EXPORT_TO").filter(|v| !v.is_empty()) {
            Some(forced) => PathBuf::from(forced),
            None => {
                let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let mut dialog = rfd::FileDialog::new()
                    .set_file_name(format!("{stem}.html"))
                    .add_filter("HTML", &["html"]);
                if let Some(dir) = source.parent() {
                    dialog = dialog.set_directory(dir);
                }
                let Some(picked) = dialog.save_file() else {
                    return;
                };
                picked
            }
        };
        if let Err(motivo) = export::check_target(&source, &target) {
            self.toast(motivo);
            return;
        }
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match export::build_html(&source).and_then(|html| fs::write(&target, html)) {
            Ok(()) => self.toast(&format!("HTML exportado: {name}")),
            Err(e) => self.toast(&format!("Não foi possível exportar: {e}")),
        }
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

    /// Abre os caminhos dados (argumentos da linha de comando ou de outra instância): arquivos
    /// existentes em abas e, por último, a primeira pasta vira a raiz da árvore. Caminhos
    /// inexistentes são ignorados. Retorna `(abriu arquivos, definiu pasta)`.
    fn open_paths(&mut self, paths: &[PathBuf]) -> (bool, bool) {
        let mut opened = false;
        let mut folder: Option<PathBuf> = None;
        for path in paths.iter().map(|p| clean(p)) {
            if path.is_dir() {
                if folder.is_none() {
                    folder = Some(path);
                }
            } else if path.is_file() {
                self.open_file(path, false);
                opened = true;
            }
        }
        let folder_set = folder.is_some();
        if let Some(folder) = folder {
            self.open_folder(folder);
        }
        (opened, folder_set)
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
        self.sync_tree(false);
        self.persist();
        self.window.set_title(&window_title(self.active_path()));
        self.emit_state();
        if let Some(tab) = self.tabs.active() {
            self.emit_doc(tab, false, jump);
        }
    }

    /// Depois de mexer só em recentes, favoritos, árvore ou preferências: grava e manda o estado.
    fn apply_meta(&mut self) {
        self.sync_tree(false);
        self.persist();
        self.emit_state();
    }

    /// Raiz da árvore segue a aba ativa quando ela muda (regra de `files::next_root`).
    fn sync_tree_root(&mut self) {
        let active = self.active_path().map(Path::to_path_buf);
        if active == self.tree_seen {
            return;
        }
        self.tree_root = files::next_root(self.tree_root.as_deref(), active.as_deref());
        self.tree_seen = active;
    }

    /// Mantém raiz, varredura em cache e observador da árvore de acordo com o estado.
    /// Com a árvore fechada (ou sem raiz) nada é varrido nem observado. `force` refaz a
    /// varredura mesmo sem mudança de raiz (aviso de Markdown criado, removido ou renomeado).
    fn sync_tree(&mut self, force: bool) {
        self.sync_tree_root();
        let root = if self.store.prefs.tree_open { self.tree_root.clone() } else { None };
        self.sync_tree_watch(root.clone());
        self.tree = match root {
            None => None,
            Some(root) => match self.tree.take() {
                Some(tree) if !force && tree.root == root => Some(tree),
                _ => Some(files::scan(&root)),
            },
        };
    }

    /// Observa a raiz da árvore de forma recursiva, só enquanto a árvore está aberta.
    fn sync_tree_watch(&mut self, wanted: Option<PathBuf>) {
        if wanted == self.tree_watched {
            return;
        }
        if let Some(old) = self.tree_watched.take() {
            if let Some(watcher) = self.tree_watcher.as_mut() {
                let _ = watcher.unwatch(&old);
            }
        }
        let Some(root) = wanted else {
            return;
        };
        if self.tree_watcher.is_none() {
            self.tree_watcher = self.make_tree_watcher();
        }
        if let Some(watcher) = self.tree_watcher.as_mut() {
            if let Err(e) = watcher.watch(&root, RecursiveMode::Recursive) {
                eprintln!("mdview: não foi possível observar a pasta da árvore: {e}");
            }
        }
        self.tree_watched = Some(root);
    }

    /// Observador da árvore. Só agenda um aviso para criação, remoção ou renomeação de
    /// Markdown (ou de pasta); edição de conteúdo não rescaneia. Estouro do buffer também avisa.
    fn make_tree_watcher(&self) -> Option<RecommendedWatcher> {
        let proxy = self.proxy.clone();
        let pending = Arc::clone(&self.tree_pending);
        notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(event) = res else {
                return;
            };
            if event.need_rescan() || changes_tree_list(&event) {
                schedule_tree_scan(&proxy, &pending);
            }
        })
        .ok()
    }

    /// Árvore para `onState.tree`: `null` com a árvore fechada ou sem raiz.
    fn tree_json(&self) -> Value {
        self.tree.as_ref().map_or(Value::Null, Tree::to_json)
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
            "tree": self.tree_json(),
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

/// Criação, remoção ou renomeação que pode mudar a lista de Markdown da árvore.
fn changes_tree_list(event: &notify::Event) -> bool {
    match event.kind {
        EventKind::Create(_) => event.paths.iter().any(|p| is_markdown_name(p)),
        EventKind::Remove(RemoveKind::Folder) => true,
        EventKind::Remove(_) => event.paths.iter().any(|p| is_markdown_name(p)),
        // Renomeação de Markdown, ou de pasta (caminho sem extensão).
        EventKind::Modify(ModifyKind::Name(_)) => event
            .paths
            .iter()
            .any(|p| is_markdown_name(p) || p.extension().is_none()),
        _ => false,
    }
}

/// Agenda um aviso de árvore depois de `TREE_DEBOUNCE`. Enquanto um aviso já está agendado,
/// os novos eventos não criam outro: uma rajada vira uma varredura só.
fn schedule_tree_scan(proxy: &EventLoopProxy<UserEvent>, pending: &AtomicBool) {
    if pending.swap(true, Ordering::SeqCst) {
        return;
    }
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(TREE_DEBOUNCE);
        let _ = proxy.send_event(UserEvent::TreeChanged);
    });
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

/// `jump` de `openPath`, normalizado para `{query, ordinal}`. Sem consulta não há salto (`None`).
/// `ordinal` ausente ou inválido vira 0.
fn jump_from(msg: &Value) -> Option<Value> {
    let query = msg["jump"]["query"].as_str().filter(|q| !q.is_empty())?;
    let ordinal = msg["jump"]["ordinal"].as_u64().unwrap_or(0);
    Some(json!({"query": query, "ordinal": ordinal}))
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

    fn event_at(kind: EventKind, path_str: &str) -> notify::Event {
        notify::Event::new(kind).add_path(PathBuf::from(path_str))
    }

    #[test]
    fn tree_watch_reacts_to_markdown_or_folder_list_changes() {
        use notify::event::{CreateKind, RenameMode};
        assert!(changes_tree_list(&event_at(EventKind::Create(CreateKind::File), "C:/docs/nova.md")));
        assert!(changes_tree_list(&event_at(EventKind::Remove(RemoveKind::File), "C:/docs/velha.markdown")));
        assert!(changes_tree_list(&event_at(EventKind::Modify(ModifyKind::Name(RenameMode::To)), "C:/docs/x.md")));
        assert!(changes_tree_list(&event_at(EventKind::Remove(RemoveKind::Folder), "C:/docs/pasta")));
        assert!(changes_tree_list(&event_at(
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
            "C:/docs/pasta-nova"
        )));
    }

    #[test]
    fn tree_watch_ignores_content_edits_and_other_files() {
        use notify::event::{CreateKind, DataChange};
        assert!(!changes_tree_list(&event_at(
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            "C:/docs/nota.md"
        )));
        assert!(!changes_tree_list(&event_at(EventKind::Create(CreateKind::File), "C:/docs/imagem.png")));
        assert!(!changes_tree_list(&event_at(EventKind::Remove(RemoveKind::File), "C:/docs/obj.o")));
    }

    #[test]
    fn open_path_jump_is_normalized() {
        assert_eq!(
            jump_from(&json!({"jump": {"query": "nota", "ordinal": 2}})),
            Some(json!({"query": "nota", "ordinal": 2}))
        );
        assert_eq!(
            jump_from(&json!({"jump": {"query": "nota"}})),
            Some(json!({"query": "nota", "ordinal": 0}))
        );
        assert_eq!(jump_from(&json!({"jump": {"query": ""}})), None);
        assert_eq!(jump_from(&json!({"jump": null})), None);
        assert_eq!(jump_from(&json!({"path": "a.md"})), None);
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
