//! Instância única: o segundo `mdview arquivo.md` entrega os caminhos ao processo já aberto
//! e encerra. Usa TCP em loopback (127.0.0.1) com uma porta fixa; sem dependências extras.
//!
//! Protocolo: uma linha por caminho, UTF-8. Linha vazia = só trazer a janela para frente.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

pub const PORT: u16 = 47832;

/// Tenta entregar os caminhos a uma instância já em execução. `true` = entregue.
pub fn send_to_running(paths: &[PathBuf]) -> bool {
    let addr = ([127, 0, 0, 1], PORT).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else {
        return false;
    };
    let mut payload = String::new();
    if paths.is_empty() {
        payload.push('\n');
    }
    for p in paths {
        payload.push_str(&p.to_string_lossy());
        payload.push('\n');
    }
    stream.write_all(payload.as_bytes()).is_ok()
}

/// Escuta novas instâncias em uma thread e chama `on_paths` com cada lote recebido.
/// Retorna `false` se a porta estiver ocupada (aí o app roda sem instância única).
pub fn listen<F>(on_paths: F) -> bool
where
    F: Fn(Vec<PathBuf>) + Send + 'static,
{
    let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else {
        return false;
    };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let reader = BufReader::new(stream);
            let paths: Vec<PathBuf> = reader
                .lines()
                .map_while(Result::ok)
                .filter(|l| !l.trim().is_empty())
                .map(PathBuf::from)
                .collect();
            on_paths(paths);
        }
    });
    true
}
