//! Protocolo interno que entrega imagens locais referenciadas pelo Markdown.
//!
//! O núcleo reescreve `![x](img.png)` para `{prefixo}{caminho absoluto codificado}`.
//! Aqui o caminho é decodificado e servido, mas **só** para extensões de imagem,
//! para que um `.md` não consiga ler arquivos arbitrários do disco.

use std::borrow::Cow;
use std::path::PathBuf;

use percent_encoding::percent_decode_str;
use wry::http::{Request, Response};

const IMAGE_EXTS: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("ico", "image/x-icon"),
    ("svg", "image/svg+xml"),
];

/// Converte a URL pedida pela página no caminho do arquivo de imagem, se permitido.
pub fn resolve(req_path: &str) -> Option<(PathBuf, &'static str)> {
    let raw = req_path.trim_start_matches('/');
    let decoded = percent_decode_str(raw).decode_utf8().ok()?;
    let path = PathBuf::from(decoded.as_ref());
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let mime = IMAGE_EXTS.iter().find(|(e, _)| *e == ext)?.1;
    path.is_file().then_some((path, mime))
}

pub fn handle(req: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let not_found = || {
        Response::builder()
            .status(404)
            .body(Cow::Borrowed(&b""[..]))
            .expect("resposta 404")
    };
    match resolve(req.uri().path()) {
        Some((path, mime)) => match std::fs::read(&path) {
            Ok(bytes) => Response::builder()
                .header("Content-Type", mime)
                .header("Cache-Control", "no-cache")
                .body(Cow::Owned(bytes))
                .expect("resposta de imagem"),
            Err(_) => not_found(),
        },
        None => not_found(),
    }
}
