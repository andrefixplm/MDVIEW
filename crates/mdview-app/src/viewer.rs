//! Uma janela de visualização: arquivo atual, histórico (voltar/avançar) e live reload.

use std::fs;
use std::path::{Path, PathBuf};

use mdview_core::{escape_html, render_body, render_page, Assets};
use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};
use tao::dpi::LogicalSize;
use tao::event_loop::EventLoopWindowTarget;
use tao::window::{Icon, Window, WindowBuilder, WindowId};
use wry::{WebView, WebViewBuilder};

use crate::UserEvent;

/// Prefixo de imagens conforme a plataforma: no Windows o WebView2 expõe esquemas
/// personalizados como `http://<esquema>.localhost/`.
#[cfg(windows)]
pub const ASSET_PREFIX: &str = "http://mdview.localhost/";
#[cfg(not(windows))]
pub const ASSET_PREFIX: &str = "mdview://localhost/";

pub struct Viewer {
    pub window: Window,
    pub webview: WebView,
    /// Caminho canônico do arquivo, ou `None` para a tela inicial.
    pub path: Option<PathBuf>,
    history: Vec<PathBuf>,
    pos: usize,
    _watcher: Option<RecommendedWatcher>,
}

impl Viewer {
    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    /// Cria uma janela e carrega `path` (ou a tela inicial, se `None`).
    pub fn create(
        target: &EventLoopWindowTarget<UserEvent>,
        proxy: tao::event_loop::EventLoopProxy<UserEvent>,
        path: Option<PathBuf>,
    ) -> wry::Result<Self> {
        let title = path
            .as_deref()
            .and_then(|p| p.file_name())
            .map(|n| format!("{} — MDVIEW", n.to_string_lossy()))
            .unwrap_or_else(|| "MDVIEW".to_string());
        let window = WindowBuilder::new()
            .with_title(title)
            .with_window_icon(window_icon())
            .with_inner_size(LogicalSize::new(1020.0, 760.0))
            .with_min_inner_size(LogicalSize::new(420.0, 320.0))
            .build(target)
            .map_err(|e| wry::Error::Io(std::io::Error::other(e.to_string())))?;

        let id = window.id();
        let ipc_proxy = proxy.clone();
        let webview = WebViewBuilder::new()
            .with_html(welcome_or_empty())
            .with_custom_protocol("mdview".into(), |_id, req| crate::protocol::handle(req))
            .with_ipc_handler(move |req| {
                let _ = ipc_proxy.send_event(UserEvent::Ipc(id, req.body().to_string()));
            })
            .build(&window)?;

        let mut viewer = Viewer {
            window,
            webview,
            path: None,
            history: Vec::new(),
            pos: 0,
            _watcher: None,
        };
        if let Some(p) = path {
            viewer.navigate(p, proxy, true);
        }
        Ok(viewer)
    }

    /// Abre `path` nesta janela. `push` = adiciona ao histórico (navegação nova).
    pub fn navigate(&mut self, path: PathBuf, proxy: tao::event_loop::EventLoopProxy<UserEvent>, push: bool) {
        let path = fs::canonicalize(&path).unwrap_or(path);
        if push {
            // Nova navegação descarta o "avançar" e entra no fim da pilha.
            self.history.truncate(self.pos + 1);
            self.history.push(path.clone());
            self.pos = self.history.len() - 1;
        }
        self.path = Some(path.clone());
        self.watch(&path, proxy);
        self.window.set_title(&format!(
            "{} — MDVIEW",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        let page = self.page_for(&path);
        let _ = self.webview.load_html(&page);
    }

    /// Recua (`delta = -1`) ou avança (`+1`) no histórico desta janela.
    pub fn step_history(&mut self, delta: isize, proxy: tao::event_loop::EventLoopProxy<UserEvent>) {
        let next = self.pos as isize + delta;
        if next < 0 || next as usize >= self.history.len() {
            return;
        }
        self.pos = next as usize;
        let target = self.history[self.pos].clone();
        self.navigate(target, proxy, false);
    }

    /// Recarrega o corpo sem perder a rolagem (usado pelo live reload).
    pub fn refresh_body(&self) {
        let Some(path) = &self.path else { return };
        let body = render_body_for(path);
        if let Ok(json) = serde_json::to_string(&body) {
            let _ = self.webview.evaluate_script(&format!("window.mdview.setBody({json})"));
        }
    }

    fn page_for(&self, path: &Path) -> String {
        let md = fs::read_to_string(path).unwrap_or_else(|e| format!("> Não foi possível ler o arquivo: {e}"));
        let title = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        render_page(&md, &title, Some(&assets_for(path)))
    }

    fn watch(&mut self, path: &Path, proxy: tao::event_loop::EventLoopProxy<UserEvent>) {
        // Observa a pasta (editores salvam por renomeação; observar o arquivo perderia o alvo).
        // Descarta o observador anterior (ao navegar para outro arquivo).
        self._watcher = None;
        let Some(dir) = path.parent().map(Path::to_path_buf) else { return };
        let mut watcher = match notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                for p in event.paths {
                    let _ = proxy.send_event(UserEvent::Changed(p));
                }
            }
        }) {
            Ok(w) => w,
            Err(_) => return,
        };
        let _ = watcher.configure(Config::default());
        if watcher.watch(&dir, RecursiveMode::NonRecursive).is_ok() {
            self._watcher = Some(watcher);
        }
    }
}

/// Ícone da janela (barra de tarefas e Alt+Tab): RGBA 64x64 gerado em `assets/icon` e embutido.
fn window_icon() -> Option<Icon> {
    let rgba = include_bytes!("../../../assets/icon/window-64.rgba").to_vec();
    Icon::from_rgba(rgba, 64, 64).ok()
}

fn welcome_or_empty() -> String {
    let md = "# MDVIEW\n\nAbra um arquivo `.md` pelo Explorer ou pelo atalho **Ctrl+O**.\n";
    render_page(md, "MDVIEW", None)
}

fn assets_for(path: &Path) -> Assets {
    Assets {
        base_dir: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        url_prefix: ASSET_PREFIX.to_string(),
    }
}

fn render_body_for(path: &Path) -> String {
    let md = fs::read_to_string(path).unwrap_or_else(|e| escape_html(&e.to_string()));
    render_body(&md, Some(&assets_for(path)))
}
