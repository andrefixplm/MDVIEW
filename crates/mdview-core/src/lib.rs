//! Núcleo do MDVIEW: converte Markdown (GFM + extensões) em HTML com realce de sintaxe.
//!
//! Segurança: HTML cru no Markdown é escapado (`render.r#unsafe` fica `false`),
//! então um `.md` não consegue injetar `<script>` na página.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use comrak::options::{Plugins, URLRewriter};
use comrak::plugins::syntect::SyntectAdapter;
use comrak::{markdown_to_html_with_plugins, Options};
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};

const APP_CSS: &str = include_str!("../../../assets/app.css");
const APP_JS: &str = include_str!("../../../assets/app.js");

/// Onde estão as imagens relativas do documento e como o app as serve.
///
/// Uma imagem `foto.png` dentro de `C:\docs\a.md` vira
/// `{url_prefix}{pct(C:\docs\foto.png)}`, que o app resolve no protocolo interno.
#[derive(Debug, Clone)]
pub struct Assets {
    pub base_dir: PathBuf,
    pub url_prefix: String,
}

struct ImageRewriter(Assets);

impl URLRewriter for ImageRewriter {
    fn to_html(&self, url: &str) -> String {
        if !is_relative(url) {
            return url.to_string();
        }
        let decoded = percent_decode_str(url).decode_utf8_lossy();
        let full = self.0.base_dir.join(decoded.as_ref());
        let full = full.to_string_lossy();
        format!(
            "{}{}",
            self.0.url_prefix,
            utf8_percent_encode(&full, NON_ALPHANUMERIC)
        )
    }
}

/// `true` para caminhos relativos ao `.md` (sem esquema, sem barra inicial, sem letra de unidade).
fn is_relative(url: &str) -> bool {
    if url.is_empty() || url.starts_with('#') || url.starts_with('/') || url.starts_with('\\') {
        return false;
    }
    if url.contains("://") || url.starts_with("data:") || url.starts_with("mailto:") {
        return false;
    }
    let mut chars = url.chars();
    let is_drive = matches!((chars.next(), chars.next()), (Some(c), Some(':')) if c.is_ascii_alphabetic());
    !is_drive
}

/// Opções de renderização usadas por todo o MDVIEW.
fn options(assets: Option<&Assets>) -> Options<'static> {
    let mut opts = Options::default();
    let ext = &mut opts.extension;
    ext.strikethrough = true;
    ext.table = true;
    ext.autolink = true;
    ext.tasklist = true;
    ext.footnotes = true;
    ext.alerts = true;
    ext.description_lists = true;
    ext.math_dollars = true;
    ext.math_code = true;
    ext.underline = true;
    ext.highlight = true;
    ext.subscript = true;
    ext.superscript = true;
    ext.front_matter_delimiter = Some("---".to_string());
    // Ids nos títulos (para o índice lateral e para âncoras #links).
    ext.header_id_prefix = Some(String::new());
    if let Some(a) = assets {
        ext.image_url_rewriter = Some(Arc::new(ImageRewriter(a.clone())));
    }
    opts.render.tasklist_classes = true;
    opts
}

/// Converte Markdown para o fragmento HTML do corpo (sem `<html>`).
pub fn render_body(markdown: &str, assets: Option<&Assets>) -> String {
    let opts = options(assets);
    // `None` = realce por classes CSS, o que permite trocar claro/escuro só com CSS.
    let highlighter = SyntectAdapter::new(None);
    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&highlighter);
    markdown_to_html_with_plugins(markdown, &opts, &plugins)
}

/// Monta a página completa: CSS/JS embutidos (funciona offline) + corpo renderizado.
pub fn render_page(markdown: &str, title: &str, assets: Option<&Assets>) -> String {
    let body = render_body(markdown, assets);
    let title = escape_html(title);
    format!(
        "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n<style>{APP_CSS}</style>\n</head>\n\
         <body>\n<div class=\"layout\">\n<aside class=\"toc\" id=\"toc\" aria-label=\"Índice\"></aside>\n\
         <main class=\"doc\" id=\"doc\">\n<article class=\"markdown-body\">\n{body}\n</article>\n</main>\n\
         </div>\n<script>{APP_JS}</script>\n</body>\n</html>\n"
    )
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Maior arquivo de imagem embutido na exportação (10 MB). Maior que isso fica como caminho relativo.
const EXPORT_MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;

/// Extensões de imagem que a exportação embute (as mesmas que o app serve).
const EXPORT_IMAGE_EXTS: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("svg", "image/svg+xml"),
    ("ico", "image/x-icon"),
];

const BASE64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Codifica bytes em base64 padrão (RFC 4648, com preenchimento `=`).
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(BASE64_ALPHABET[(n >> 18) as usize & 63]));
        out.push(char::from(BASE64_ALPHABET[(n >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 { char::from(BASE64_ALPHABET[(n >> 6) as usize & 63]) } else { '=' });
        out.push(if chunk.len() > 2 { char::from(BASE64_ALPHABET[n as usize & 63]) } else { '=' });
    }
    out
}

/// URL `data:` com o tipo MIME e os bytes em base64.
pub fn data_uri(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64_encode(bytes))
}

/// Reescreve imagens relativas como `data:` (só para a exportação HTML autocontida).
struct EmbedImages {
    base_dir: PathBuf,
}

impl URLRewriter for EmbedImages {
    fn to_html(&self, url: &str) -> String {
        if !is_relative(url) {
            return url.to_string();
        }
        embed_image(&self.base_dir, url).unwrap_or_else(|| url.to_string())
    }
}

/// Lê a imagem relativa e devolve a `data:`. `None` (fica o caminho relativo) se não é uma
/// imagem conhecida, não existe, não é arquivo ou passa de `EXPORT_MAX_IMAGE_BYTES`.
fn embed_image(base_dir: &Path, url: &str) -> Option<String> {
    let decoded = percent_decode_str(url).decode_utf8_lossy();
    let path = base_dir.join(decoded.as_ref());
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let mime = EXPORT_IMAGE_EXTS.iter().find(|(e, _)| *e == ext)?.1;
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > EXPORT_MAX_IMAGE_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    Some(data_uri(mime, &bytes))
}

/// Página HTML autocontida para exportação: como `render_page`, mas com as imagens relativas
/// embutidas como `data:`. `head_extra` entra no fim do `<head>`; `scripts_before_app_js` vai
/// logo antes do `<script>` do app.js (bibliotecas opcionais, como KaTeX e Mermaid).
pub fn render_export(
    markdown: &str,
    title: &str,
    base_dir: &Path,
    head_extra: &str,
    scripts_before_app_js: &str,
) -> String {
    let mut opts = options(None);
    opts.extension.image_url_rewriter = Some(Arc::new(EmbedImages { base_dir: base_dir.to_path_buf() }));
    let highlighter = SyntectAdapter::new(None);
    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&highlighter);
    let body = markdown_to_html_with_plugins(markdown, &opts, &plugins);
    let title = escape_html(title);
    format!(
        "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n<style>{APP_CSS}</style>\n{head_extra}\n</head>\n\
         <body>\n<div class=\"layout\">\n<aside class=\"toc\" id=\"toc\" aria-label=\"Índice\"></aside>\n\
         <main class=\"doc\" id=\"doc\">\n<article class=\"markdown-body\">\n{body}\n</article>\n</main>\n\
         </div>\n{scripts_before_app_js}\n<script>{APP_JS}</script>\n</body>\n</html>\n"
    )
}

#[cfg(test)]
mod export_tests {
    use super::*;

    /// Pasta temporária exclusiva de cada teste (limpa antes de usar).
    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdview-export-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn base64_uses_plus_and_slash() {
        // 0xFB 0xFF -> índices 62 ('+') e 63 ('/').
        assert_eq!(base64_encode(&[0xFB, 0xFF]), "+/8=");
    }

    #[test]
    fn data_uri_has_mime_and_base64() {
        assert_eq!(data_uri("font/woff2", b"foo"), "data:font/woff2;base64,Zm9v");
    }

    #[test]
    fn export_embeds_relative_images_as_data_uri() {
        let dir = pasta("imagem");
        std::fs::write(dir.join("foto.png"), [0x89, b'P', b'N', b'G']).unwrap();
        let html = render_export("![foto](foto.png)", "t", &dir, "", "");
        assert!(html.contains("src=\"data:image/png;base64,"), "{html}");
        assert!(!html.contains("src=\"foto.png\""), "{html}");
    }

    #[test]
    fn export_keeps_relative_url_when_image_is_missing_or_not_an_image() {
        let dir = pasta("ausente");
        std::fs::write(dir.join("segredo.txt"), "não é imagem").unwrap();
        let html = render_export("![a](nao-existe.png) ![b](segredo.txt)", "t", &dir, "", "");
        assert!(html.contains("src=\"nao-existe.png\""), "{html}");
        assert!(html.contains("src=\"segredo.txt\""), "{html}");
        assert!(!html.contains("data:image/"), "{html}");
    }

    #[test]
    fn export_keeps_images_over_ten_megabytes_as_relative_urls() {
        let dir = pasta("grande");
        let grande = vec![0u8; EXPORT_MAX_IMAGE_BYTES as usize + 1];
        std::fs::write(dir.join("grande.png"), grande).unwrap();
        let html = render_export("![g](grande.png)", "t", &dir, "", "");
        assert!(html.contains("src=\"grande.png\""), "{html}");
    }

    #[test]
    fn export_keeps_web_and_absolute_images_untouched() {
        let dir = pasta("web");
        let html = render_export("![a](https://ex.com/a.png) ![b](/abs/b.png)", "t", &dir, "", "");
        assert!(html.contains("src=\"https://ex.com/a.png\""), "{html}");
        assert!(html.contains("src=\"/abs/b.png\""), "{html}");
    }

    #[test]
    fn export_places_head_extra_and_scripts_before_app_js() {
        let dir = pasta("lugares");
        let html = render_export(
            "# x",
            "t",
            &dir,
            "<meta name=\"marca-cabeca\">",
            "<script>var marca_antes=1;</script>",
        );
        let cabeca = html.find("marca-cabeca").unwrap();
        assert!(cabeca < html.find("</head>").unwrap(), "{html}");
        let antes = html.find("var marca_antes=1;").unwrap();
        assert!(antes < html.find(APP_JS).unwrap(), "{html}");
    }

    #[test]
    fn export_is_standalone_and_escapes_title() {
        let dir = pasta("pagina");
        let html = render_export("# x", "<b>t</b>", &dir, "", "");
        assert!(html.contains("&lt;b&gt;t&lt;/b&gt;"), "{html}");
        assert!(html.contains("<article class=\"markdown-body\">"), "{html}");
        assert!(html.contains(APP_CSS), "{html}");
    }

    #[test]
    fn export_keeps_raw_html_escaped() {
        let dir = pasta("raw");
        let html = render_export("<script>alert(1)</script>", "t", &dir, "", "");
        assert!(!html.contains("<script>alert(1)"), "{html}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> Assets {
        Assets {
            base_dir: PathBuf::from(r"C:\docs"),
            url_prefix: "http://mdview.localhost/".into(),
        }
    }

    #[test]
    fn gfm_table_and_tasklist() {
        let html = render_body("| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] feito\n- [ ] falta\n", None);
        assert!(html.contains("<table>"));
        assert!(html.contains("type=\"checkbox\""));
    }

    #[test]
    fn headings_get_ids_for_toc() {
        let html = render_body("# Título Principal\n\n## Sub seção", None);
        // comrak preserva letras acentuadas nos ids (válido em HTML5).
        assert!(html.contains("id=\"título-principal\""), "{html}");
        assert!(html.contains("id=\"sub-seção\""), "{html}");
    }

    #[test]
    fn raw_html_is_escaped() {
        let html = render_body("<script>alert(1)</script>", None);
        assert!(!html.contains("<script>"), "{html}");
    }

    #[test]
    fn code_block_is_highlighted_with_classes() {
        let html = render_body("```rust\nfn main() {}\n```", None);
        assert!(html.contains("<span class="), "{html}");
    }

    #[test]
    fn alerts_render() {
        let html = render_body("> [!NOTE]\n> texto", None);
        assert!(html.contains("markdown-alert"), "{html}");
    }

    #[test]
    fn relative_images_point_to_asset_protocol() {
        let html = render_body("![foto](img/a%20b.png)", Some(&assets()));
        // "img/a%20b.png" decodifica para "img/a b.png" e junta com C:\docs.
        // Todo o caminho vai codificado num único segmento (o comrak também codifica / e .).
        assert!(
            html.contains("src=\"http://mdview.localhost/C%3A%5Cdocs%5Cimg%2Fa%20b%2Epng\""),
            "{html}"
        );
    }

    #[test]
    fn absolute_and_web_images_are_untouched() {
        let html = render_body("![x](https://ex.com/a.png)", Some(&assets()));
        assert!(html.contains("https://ex.com/a.png"), "{html}");
    }

    #[test]
    fn page_escapes_title_and_embeds_assets() {
        let page = render_page("# x", "<b>t</b>", None);
        assert!(page.contains("&lt;b&gt;t&lt;/b&gt;"));
        assert!(page.contains("<article class=\"markdown-body\">"));
    }
}
