//! Protocolo interno `mdview`, servido em `http://mdview.localhost/` no Windows.
//!
//! - `_app/...`: a casca da janela, a partir de bytes embutidos. Só casam os nomes da
//!   tabela `APP_FILES` (comparação exata), nunca leitura de disco.
//! - Demais caminhos: imagens locais referenciadas pelo Markdown. O núcleo reescreve
//!   `![x](img.png)` para `{prefixo}{caminho absoluto codificado}`. Aqui só servimos
//!   extensões de imagem de arquivos existentes, para um `.md` não ler o disco à vontade.

use std::borrow::Cow;
use std::path::PathBuf;

use percent_encoding::percent_decode_str;
use wry::http::{Request, Response};

/// Prefixo das rotas da casca dentro do protocolo.
const APP_PREFIX: &str = "/_app/";

/// Arquivos da casca: caminho relativo a `_app/`, tipo MIME e bytes embutidos.
const APP_FILES: &[(&str, &str, &[u8])] = &[
    ("index.html", "text/html; charset=utf-8", include_bytes!("../../../assets/shell/index.html")),
    ("shell.js", "text/javascript; charset=utf-8", include_bytes!("../../../assets/shell/shell.js")),
    ("shell.css", "text/css; charset=utf-8", include_bytes!("../../../assets/shell/shell.css")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../../../assets/app.js")),
    ("app.css", "text/css; charset=utf-8", include_bytes!("../../../assets/app.css")),
    ("fonts/SpaceGrotesk.ttf", "font/ttf", include_bytes!("../../../assets/shell/fonts/SpaceGrotesk.ttf")),
    ("fonts/PlusJakartaSans.ttf", "font/ttf", include_bytes!("../../../assets/shell/fonts/PlusJakartaSans.ttf")),
    ("fonts/JetBrainsMono.ttf", "font/ttf", include_bytes!("../../../assets/shell/fonts/JetBrainsMono.ttf")),
    ("logo-andreunix.webp", "image/webp", include_bytes!("../../../assets/shell/logo-andreunix.webp")),
];

/// Fonte do KaTeX (`woff2`) como entrada de `VENDOR_FILES`. O nome é o que o CSS do KaTeX pede
/// (`fonts/NAME.woff2`), que resolve para `_app/vendor/fonts/NAME.woff2`.
macro_rules! katex_font {
    ($nome:literal) => {
        (
            concat!("vendor/fonts/", $nome, ".woff2"),
            "font/woff2",
            include_bytes!(concat!("../../../assets/vendor/katex/fonts/", $nome, ".woff2")),
        )
    };
}

/// Bibliotecas opcionais (KaTeX e Mermaid, MIT), embutidas como a casca. Só casam os nomes
/// desta tabela. Mesma origem da página, então não precisam de cabeçalho CORS.
pub(crate) const VENDOR_FILES: &[(&str, &str, &[u8])] = &[
    ("vendor/katex.min.css", "text/css; charset=utf-8", include_bytes!("../../../assets/vendor/katex/katex.min.css")),
    ("vendor/katex.min.js", "text/javascript; charset=utf-8", include_bytes!("../../../assets/vendor/katex/katex.min.js")),
    ("vendor/mermaid.min.js", "text/javascript; charset=utf-8", include_bytes!("../../../assets/vendor/mermaid/mermaid.min.js")),
    katex_font!("KaTeX_AMS-Regular"),
    katex_font!("KaTeX_Caligraphic-Bold"),
    katex_font!("KaTeX_Caligraphic-Regular"),
    katex_font!("KaTeX_Fraktur-Bold"),
    katex_font!("KaTeX_Fraktur-Regular"),
    katex_font!("KaTeX_Main-Bold"),
    katex_font!("KaTeX_Main-BoldItalic"),
    katex_font!("KaTeX_Main-Italic"),
    katex_font!("KaTeX_Main-Regular"),
    katex_font!("KaTeX_Math-BoldItalic"),
    katex_font!("KaTeX_Math-Italic"),
    katex_font!("KaTeX_SansSerif-Bold"),
    katex_font!("KaTeX_SansSerif-Italic"),
    katex_font!("KaTeX_SansSerif-Regular"),
    katex_font!("KaTeX_Script-Regular"),
    katex_font!("KaTeX_Size1-Regular"),
    katex_font!("KaTeX_Size2-Regular"),
    katex_font!("KaTeX_Size3-Regular"),
    katex_font!("KaTeX_Size4-Regular"),
    katex_font!("KaTeX_Typewriter-Regular"),
];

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
    let path = req.uri().path();
    if let Some(rel) = path.strip_prefix(APP_PREFIX) {
        return app_file(rel);
    }
    match resolve(path) {
        Some((file, mime)) => match std::fs::read(&file) {
            Ok(bytes) => response(200, mime, Cow::Owned(bytes)),
            Err(_) => not_found(),
        },
        None => not_found(),
    }
}

/// Serve um arquivo da casca ou uma biblioteca opcional pela tabela exata. Qualquer outro nome é 404.
fn app_file(rel: &str) -> Response<Cow<'static, [u8]>> {
    let found = APP_FILES.iter().chain(VENDOR_FILES.iter()).find(|(name, _, _)| *name == rel);
    match found {
        Some(&(_, mime, bytes)) => response(200, mime, Cow::Borrowed(bytes)),
        None => not_found(),
    }
}

fn response(status: u16, mime: &str, body: Cow<'static, [u8]>) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Cache-Control", "no-cache")
        .body(body)
        .expect("resposta válida do protocolo")
}

fn not_found() -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(404)
        .body(Cow::Borrowed(&b""[..]))
        .expect("resposta 404")
}

#[cfg(test)]
mod tests {
    use super::*;
    use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};

    fn get(uri: &str) -> Response<Cow<'static, [u8]>> {
        handle(Request::builder().uri(uri).body(Vec::new()).unwrap())
    }

    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdview-proto-{}-{nome}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Caminho de disco codificado como o núcleo faz para as imagens.
    fn codificado(path: &std::path::Path) -> String {
        utf8_percent_encode(&path.to_string_lossy(), NON_ALPHANUMERIC).to_string()
    }

    #[test]
    fn unknown_app_names_are_not_found() {
        assert_eq!(get("http://mdview.localhost/_app/x").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/index.html/").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/fonts/SpaceGrotesk").status(), 404);
    }

    #[test]
    fn app_paths_with_traversal_are_not_found() {
        assert_eq!(get("http://mdview.localhost/_app/../shell.js").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/fonts/../app.js").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/..%2Fapp.js").status(), 404);
    }

    #[test]
    fn known_app_files_are_served_with_their_type() {
        let css = get("http://mdview.localhost/_app/app.css");
        assert_eq!(css.status(), 200);
        assert_eq!(css.headers()["Content-Type"], "text/css; charset=utf-8");
        let font = get("http://mdview.localhost/_app/fonts/SpaceGrotesk.ttf");
        assert_eq!(font.status(), 200);
        assert_eq!(font.headers()["Content-Type"], "font/ttf");
        assert!(!font.body().is_empty());
    }

    #[test]
    fn app_table_names_are_exact_and_unique() {
        let mut names: Vec<&str> = APP_FILES.iter().map(|(name, _, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), APP_FILES.len());
        assert_eq!(APP_FILES.len(), 9);
    }

    #[test]
    fn non_image_disk_path_is_not_found() {
        let dir = pasta("texto");
        let file = dir.join("segredo.txt");
        std::fs::write(&file, "não deve sair").unwrap();
        let md = dir.join("nota.md");
        std::fs::write(&md, "# nota").unwrap();
        assert_eq!(get(&format!("http://mdview.localhost/{}", codificado(&file))).status(), 404);
        assert_eq!(get(&format!("http://mdview.localhost/{}", codificado(&md))).status(), 404);
    }

    #[test]
    fn image_disk_path_is_served() {
        let dir = pasta("imagem");
        let file = dir.join("foto.png");
        std::fs::write(&file, [0x89, b'P', b'N', b'G']).unwrap();
        let resposta = get(&format!("http://mdview.localhost/{}", codificado(&file)));
        assert_eq!(resposta.status(), 200);
        assert_eq!(resposta.headers()["Content-Type"], "image/png");
    }

    #[test]
    fn missing_image_is_not_found() {
        let dir = pasta("ausente");
        let file = dir.join("nao-existe.png");
        assert_eq!(get(&format!("http://mdview.localhost/{}", codificado(&file))).status(), 404);
    }

    #[test]
    fn vendor_routes_serve_katex_and_mermaid() {
        let css = get("http://mdview.localhost/_app/vendor/katex.min.css");
        assert_eq!(css.status(), 200);
        assert_eq!(css.headers()["Content-Type"], "text/css; charset=utf-8");
        assert!(!css.body().is_empty());
        let katex = get("http://mdview.localhost/_app/vendor/katex.min.js");
        assert_eq!(katex.status(), 200);
        assert_eq!(katex.headers()["Content-Type"], "text/javascript; charset=utf-8");
        assert!(!katex.body().is_empty());
        let mermaid = get("http://mdview.localhost/_app/vendor/mermaid.min.js");
        assert_eq!(mermaid.status(), 200);
        assert!(!mermaid.body().is_empty());
    }

    #[test]
    fn every_katex_woff2_in_the_asset_folder_is_served() {
        let pasta = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/vendor/katex/fonts");
        let mut conferidas = 0;
        for entrada in std::fs::read_dir(pasta).unwrap() {
            let nome = entrada.unwrap().file_name().to_string_lossy().into_owned();
            if !nome.ends_with(".woff2") {
                continue;
            }
            let resposta = get(&format!("http://mdview.localhost/_app/vendor/fonts/{nome}"));
            assert_eq!(resposta.status(), 200, "{nome}");
            assert_eq!(resposta.headers()["Content-Type"], "font/woff2", "{nome}");
            assert!(!resposta.body().is_empty(), "{nome}");
            conferidas += 1;
        }
        assert_eq!(conferidas, 20);
    }

    #[test]
    fn unknown_vendor_names_are_not_found() {
        assert_eq!(get("http://mdview.localhost/_app/vendor/nao-existe.js").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/vendor/katex.min.css/").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/vendor/").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/vendor/fonts/KaTeX_AMS-Regular.ttf").status(), 404);
        assert_eq!(get("http://mdview.localhost/_app/vendor/../app.js").status(), 404);
    }

    #[test]
    fn vendor_table_names_are_exact_and_unique() {
        let mut names: Vec<&str> = VENDOR_FILES.iter().map(|(name, _, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), VENDOR_FILES.len());
        assert_eq!(VENDOR_FILES.len(), 23);
    }
}
