//! MDView by Andreunix — visualizador rápido de Markdown para Windows.
//!
//! Uso:
//!   mdview [arquivo.md|pasta ...]  abre arquivos em abas; pasta vira a raiz da árvore
//!                                (sem argumentos, restaura a sessão)
//!   mdview --register           associa .md/.markdown ao MDVIEW (usuário atual)
//!   mdview --register --no-default  igual, mas sem tomar o app padrão de .md
//!   mdview --unregister         remove a integração do Explorer
//!   mdview --register-preview   registra o preview handler (painel do Explorer)
//!   mdview --unregister-preview remove o preview handler

mod app;
mod export;
mod files;
mod instance;
mod paths;
mod protocol;
mod registry;
mod state;
mod store;

use std::env;
use std::path::{Path, PathBuf};

use app::App;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};

/// Eventos enviados ao loop principal por threads de fundo ou pelo WebView.
#[derive(Debug)]
pub enum UserEvent {
    /// Caminhos vindos de outra instância (vazio = só trazer a janela para frente).
    Open(Vec<PathBuf>),
    /// Mensagem JSON enviada pela página (`window.ipc.postMessage`).
    Ipc(String),
    /// Arquivo (ou irmão na mesma pasta) mudou em disco.
    Changed(PathBuf),
    /// Itens soltos na janela (arquivos e pastas).
    Dropped(Vec<PathBuf>),
    /// Arrasto entrou (`true`) ou saiu da janela (`false`).
    DragState(bool),
    /// Algum arquivo Markdown da pasta da árvore foi criado, removido ou renomeado.
    TreeChanged,
    /// Resultado de uma busca de segundo plano (`seq` identifica o pedido).
    SearchDone { seq: u64, result: files::SearchResult },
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
        .map(|a| paths::clean(Path::new(a)))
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

    let mut app = match App::new(&event_loop, proxy, &paths) {
        Ok(app) => app,
        Err(e) => {
            eprintln!("mdview: não foi possível criar a janela: {e}");
            std::process::exit(1);
        }
    };

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Open(paths)) => app.open_external(&paths),
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                if app.ipc(&msg) {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::Changed(path)) => app.file_changed(&path),
            Event::UserEvent(UserEvent::Dropped(paths)) => app.dropped(&paths),
            Event::UserEvent(UserEvent::DragState(over)) => app.drag_state(over),
            Event::UserEvent(UserEvent::TreeChanged) => app.tree_changed(),
            Event::UserEvent(UserEvent::SearchDone { seq, result }) => app.search_done(seq, &result),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

/// Caminho da DLL do preview handler, que fica ao lado do executável.
fn preview_dll() -> PathBuf {
    current_exe()
        .parent()
        .map(|dir| dir.join("mdview-preview.dll"))
        .unwrap_or_else(|| PathBuf::from("mdview-preview.dll"))
}

fn current_exe() -> PathBuf {
    env::current_exe().unwrap_or_else(|_| PathBuf::from("mdview.exe"))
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
