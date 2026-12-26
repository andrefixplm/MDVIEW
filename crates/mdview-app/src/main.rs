//! MDVIEW — visualizador rápido de Markdown para Windows.
//!
//! Uso:
//!   mdview [arquivo.md ...]     abre arquivos (cada um em uma janela)
//!   mdview --register           associa .md/.markdown ao MDVIEW (usuário atual)
//!   mdview --register --no-default  igual, mas sem tomar o app padrão de .md
//!   mdview --unregister         remove a integração do Explorer
//!   mdview --register-preview   registra o preview handler (painel do Explorer)
//!   mdview --unregister-preview remove o preview handler

mod instance;
mod protocol;
mod registry;
mod viewer;

use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowId;

use viewer::Viewer;

/// Eventos enviados ao loop principal de threads de fundo ou do WebView.
#[derive(Debug)]
pub enum UserEvent {
    /// Caminhos vindos de outra instância (ou vazio = só focar).
    Open(Vec<PathBuf>),
    /// Mensagem JSON enviada pela página (`window.ipc.postMessage`).
    Ipc(WindowId, String),
    /// Arquivo (ou irmão na mesma pasta) mudou em disco.
    Changed(PathBuf),
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--register") => {
            let set_default = !args.iter().any(|a| a == "--no-default");
            return report(registry::register(&current_exe(), set_default), "Integração registrada.");
        }
        Some("--unregister") => return report(registry::unregister(), "Integração removida."),
        Some("--register-preview") => {
            return report(
                registry::register_preview(&preview_dll()),
                "Preview Handler registrado.",
            );
        }
        Some("--unregister-preview") => {
            return report(
                registry::unregister_preview(),
                "Preview Handler removido.",
            );
        }
        _ => {}
    }

    let paths: Vec<PathBuf> = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .map(|a| absolute(Path::new(a)))
        .collect();

    // Se já há uma janela aberta, entrega os arquivos a ela e encerra.
    if instance::send_to_running(&paths) {
        return;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    {
        let proxy = proxy.clone();
        instance::listen(move |paths| {
            let _ = proxy.send_event(UserEvent::Open(paths));
        });
    }

    let mut viewers: HashMap<WindowId, Viewer> = HashMap::new();
    if paths.is_empty() {
        open_window(&event_loop, &proxy, &mut viewers, None);
    } else {
        for p in paths.into_iter().filter(|p| p.is_file()) {
            open_window(&event_loop, &proxy, &mut viewers, Some(p));
        }
    }

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Open(paths)) => {
                if paths.is_empty() {
                    if let Some(v) = viewers.values().next() {
                        v.window.set_focus();
                    }
                }
                for p in paths.into_iter().filter(|p| p.is_file()) {
                    open_window(target, &proxy, &mut viewers, Some(absolute(&p)));
                }
            }
            Event::UserEvent(UserEvent::Ipc(id, msg)) => {
                handle_ipc(target, &proxy, &mut viewers, id, &msg, control_flow);
            }
            Event::UserEvent(UserEvent::Changed(path)) => {
                let changed = absolute(&path);
                for v in viewers.values() {
                    if v.path.as_deref() == Some(changed.as_path()) {
                        v.refresh_body();
                    }
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                viewers.remove(&window_id);
                if viewers.is_empty() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}

fn open_window(
    target: &tao::event_loop::EventLoopWindowTarget<UserEvent>,
    proxy: &EventLoopProxy<UserEvent>,
    viewers: &mut HashMap<WindowId, Viewer>,
    path: Option<PathBuf>,
) {
    match Viewer::create(target, proxy.clone(), path) {
        Ok(v) => {
            viewers.insert(v.id(), v);
        }
        Err(e) => eprintln!("mdview: não foi possível criar a janela: {e}"),
    }
}

fn handle_ipc(
    target: &tao::event_loop::EventLoopWindowTarget<UserEvent>,
    proxy: &EventLoopProxy<UserEvent>,
    viewers: &mut HashMap<WindowId, Viewer>,
    id: WindowId,
    msg: &str,
    control_flow: &mut ControlFlow,
) {
    let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
    let kind = v["type"].as_str().unwrap_or_default();
    match kind {
        "open" => {
            let (Some(href), Some(viewer)) = (v["href"].as_str(), viewers.get_mut(&id)) else { return };
            if let Some(target_path) = resolve_link(viewer.path.as_deref(), href) {
                viewer.navigate(target_path, proxy.clone(), true);
            }
        }
        "external" => {
            if let Some(href) = v["href"].as_str() {
                // Argumento direto ao explorer.exe: sem interpretação de shell.
                let _ = std::process::Command::new("explorer").arg(href).spawn();
            }
        }
        "shortcut" => match v["action"].as_str().unwrap_or_default() {
            "open" => {
                let Some(picked) = rfd::FileDialog::new()
                    .add_filter("Markdown", &["md", "markdown"])
                    .pick_file()
                else {
                    return;
                };
                match viewers.get_mut(&id) {
                    Some(cur) if cur.path.is_none() => cur.navigate(picked, proxy.clone(), true),
                    _ => open_window(target, proxy, viewers, Some(picked)),
                }
            }
            "new-tab" => open_window(target, proxy, viewers, None),
            "close-tab" => {
                viewers.remove(&id);
                if viewers.is_empty() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            "back" => {
                if let Some(v) = viewers.get_mut(&id) {
                    v.step_history(-1, proxy.clone());
                }
            }
            "forward" => {
                if let Some(v) = viewers.get_mut(&id) {
                    v.step_history(1, proxy.clone());
                }
            }
            _ => {}
        },
        _ => {} // "ready" e desconhecidos: nada a fazer
    }
}

/// Resolve um link `.md` relativo ao arquivo atual. Ignora âncoras (`#x`) e caminhos inexistentes.
fn resolve_link(current: Option<&Path>, href: &str) -> Option<PathBuf> {
    let without_anchor = href.split('#').next().unwrap_or_default();
    let decoded = percent_encoding::percent_decode_str(without_anchor).decode_utf8().ok()?;
    let base = current?.parent()?;
    let candidate = base.join(decoded.as_ref());
    candidate.is_file().then(|| absolute(&candidate))
}

/// Caminho absoluto e canônico quando possível (remove `..` e normaliza a caixa no Windows).
fn absolute(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn current_exe() -> PathBuf {
    env::current_exe().unwrap_or_else(|_| PathBuf::from("mdview.exe"))
}

/// Caminho da DLL do preview handler, que fica ao lado do executável.
fn preview_dll() -> PathBuf {
    current_exe()
        .parent()
        .map(|dir| dir.join("mdview-preview.dll"))
        .unwrap_or_else(|| PathBuf::from("mdview-preview.dll"))
}

fn report(result: std::io::Result<()>, ok_msg: &str) {
    match result {
        Ok(()) => println!("{ok_msg}"),
        Err(e) => {
            eprintln!("mdview: {e}");
            std::process::exit(1);
        }
    }
}
