//! Núcleo do MDVIEW: converte Markdown (GFM + extensões) em HTML com realce de sintaxe.
//!
//! Segurança: HTML cru no Markdown é escapado (`render.r#unsafe` fica `false`),
//! então um `.md` não consegue injetar `<script>` na página.

use std::path::PathBuf;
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
