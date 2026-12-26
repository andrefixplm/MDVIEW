//! Exportação HTML autocontida de um arquivo Markdown. As imagens relativas entram como
//! `data:`; KaTeX e Mermaid entram só quando o documento os usa. As bibliotecas saem de
//! `protocol::VENDOR_FILES`, ou seja, dos mesmos bytes embutidos no executável.

use std::fs;
use std::io;
use std::path::Path;

use mdview_core::{data_uri, render_body, render_export};

use crate::paths::{clean, is_markdown_name};
use crate::protocol::VENDOR_FILES;

/// Monta o HTML exportado do arquivo `source`.
pub fn build_html(source: &Path) -> io::Result<String> {
    let markdown = fs::read_to_string(source)?;
    // Renderização sem imagens só para descobrir quais bibliotecas o documento usa.
    let body = render_body(&markdown, None);
    let mut head = String::new();
    let mut scripts = String::new();
    if needs_katex(&body) {
        head.push_str(&format!("<style>{}</style>", katex_css()));
        let js = escape_end_tag(&vendor_text("vendor/katex.min.js"), "script");
        scripts.push_str(&format!("<script>{js}</script>"));
    }
    if needs_mermaid(&body) {
        let js = escape_end_tag(&vendor_text("vendor/mermaid.min.js"), "script");
        scripts.push_str(&format!("<script>{js}</script>"));
    }
    let title = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let base_dir = source.parent().unwrap_or_else(|| Path::new("."));
    Ok(render_export(&markdown, &title, base_dir, &head, &scripts))
}

/// Diz se o destino pode receber a exportação. Recusa `.md`/`.markdown` e o próprio arquivo de
/// origem: a exportação nunca sobrescreve o Markdown.
pub fn check_target(source: &Path, target: &Path) -> Result<(), &'static str> {
    if is_markdown_name(target) {
        return Err("Não é possível exportar para um arquivo .md ou .markdown.");
    }
    if same_file(source, target) {
        return Err("O HTML não pode substituir o arquivo de origem.");
    }
    Ok(())
}

/// `true` se `target` é o mesmo caminho de `source`. Destino que ainda não existe é comparado
/// pela pasta (canônica) mais o nome.
fn same_file(source: &Path, target: &Path) -> bool {
    let source = clean(source);
    let target = if target.exists() {
        clean(target)
    } else {
        match (target.parent(), target.file_name()) {
            (Some(dir), Some(name)) => clean(dir).join(name),
            _ => return false,
        }
    };
    source == target
}

/// `true` quando o corpo tem matemática (o app marca com `data-math-style`).
fn needs_katex(body: &str) -> bool {
    body.contains("data-math-style")
}

/// `true` quando o corpo tem bloco Mermaid (`lang="mermaid"` ou `language-mermaid`).
fn needs_mermaid(body: &str) -> bool {
    body.contains("lang=\"mermaid\"") || body.contains("language-mermaid")
}

/// CSS do KaTeX com as fontes `woff2` embutidas como `data:`. As variantes `woff` e `ttf` do
/// CSS continuam relativas (não são vendorizadas); navegadores que leem `woff2` não as pedem.
fn katex_css() -> String {
    let mut css = vendor_text("vendor/katex.min.css");
    for (name, mime, bytes) in VENDOR_FILES {
        if let Some(font) = name.strip_prefix("vendor/fonts/") {
            css = css.replace(&format!("url(fonts/{font})"), &format!("url({})", data_uri(mime, bytes)));
        }
    }
    escape_end_tag(&css, "style")
}

/// Texto de uma biblioteca embutida pelo nome da tabela (vazio se não existir).
fn vendor_text(name: &str) -> String {
    VENDOR_FILES
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, _, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .unwrap_or_default()
}

/// Troca `</tag` (sem diferenciar maiúsculas) por `<\/tag`, para o conteúdo não fechar o
/// elemento `<script>` ou `<style>` que o envolve.
fn escape_end_tag(text: &str, tag: &str) -> String {
    let needle = format!("</{tag}");
    // Minúsculas ASCII mantêm os mesmos índices de bytes que o texto original.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, _) in lower.match_indices(&needle) {
        out.push_str(&text[last..start]);
        out.push_str("<\\/");
        out.push_str(&text[start + 2..start + needle.len()]);
        last = start + needle.len();
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Pasta temporária exclusiva de cada teste (limpa antes de usar).
    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdview-export-app-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn escrever(dir: &Path, nome: &str, conteudo: &str) -> PathBuf {
        let file = dir.join(nome);
        fs::write(&file, conteudo).unwrap();
        file
    }

    // Marcas exclusivas das bibliotecas (o app.js também cita "katex" e "mermaid", por isso
    // não se usa a palavra solta).
    const MARCA_KATEX_JS: &str = "KaTeX parse error";
    const MARCA_MERMAID_JS: &str = "__esbuild_esm_mermaid_nm";
    const FONTE_EMBUTIDA: &str = "url(data:font/woff2;base64,";

    #[test]
    fn plain_document_embeds_no_library() {
        let dir = pasta("simples");
        let file = escrever(&dir, "nota.md", "# Plano\n\nTexto simples, sem fórmula nem diagrama.\n");
        let html = build_html(&file).unwrap();
        assert!(html.contains("<h1"), "título não renderizado");
        assert!(!html.contains(FONTE_EMBUTIDA), "fonte do KaTeX embutida sem necessidade");
        assert!(!html.contains(MARCA_KATEX_JS), "KaTeX embutido sem necessidade");
        assert!(!html.contains(MARCA_MERMAID_JS), "Mermaid embutido sem necessidade");
    }

    #[test]
    fn math_document_embeds_katex_with_font_data_uris() {
        let dir = pasta("matematica");
        let file = escrever(&dir, "formula.md", "Energia: $E = mc^2$\n\n$$\\int_0^1 x\\,dx$$\n");
        let html = build_html(&file).unwrap();
        assert!(html.contains(MARCA_KATEX_JS), "KaTeX não embutido");
        assert!(html.contains("@font-face"), "CSS do KaTeX não embutido");
        assert!(html.contains(FONTE_EMBUTIDA), "fontes do KaTeX não viraram data:");
        assert_eq!(html.matches(FONTE_EMBUTIDA).count(), 20, "as 20 fontes woff2 devem estar embutidas");
        assert!(!html.contains("url(fonts/KaTeX_AMS-Regular.woff2)"), "fonte ainda relativa");
        assert!(!html.contains(MARCA_MERMAID_JS), "Mermaid embutido sem necessidade");
    }

    #[test]
    fn mermaid_document_embeds_mermaid() {
        let dir = pasta("mermaid");
        let file = escrever(&dir, "fluxo.md", "```mermaid\ngraph TD; A-->B;\n```\n");
        let html = build_html(&file).unwrap();
        assert!(html.contains(MARCA_MERMAID_JS), "Mermaid não embutido");
        // O bundle do Mermaid já traz texto do KaTeX; o que prova que o KaTeX não entrou é o CSS
        // dele (com fontes em data:), que só sai quando há matemática.
        assert!(!html.contains(FONTE_EMBUTIDA), "CSS do KaTeX embutido sem necessidade");
    }

    #[test]
    fn image_becomes_data_uri_in_export() {
        let dir = pasta("imagem");
        fs::write(dir.join("foto.png"), [0x89, b'P', b'N', b'G']).unwrap();
        let file = escrever(&dir, "com-foto.md", "![foto](foto.png)\n");
        let html = build_html(&file).unwrap();
        assert!(html.contains("src=\"data:image/png;base64,"), "imagem não embutida");
        assert!(!html.contains("src=\"foto.png\""), "caminho relativo ainda presente");
    }

    #[test]
    fn raw_script_in_markdown_stays_escaped() {
        let dir = pasta("script");
        let file = escrever(&dir, "perigo.md", "<script>alert(1)</script>\n");
        let html = build_html(&file).unwrap();
        assert!(!html.contains("<script>alert(1)"), "script cru no HTML exportado");
    }

    #[test]
    fn end_tags_inside_inlined_code_are_escaped() {
        assert_eq!(escape_end_tag("a</script>b</SCRIPT>c", "script"), "a<\\/script>b<\\/SCRIPT>c");
        assert_eq!(escape_end_tag("x</style>y", "style"), "x<\\/style>y");
        assert_eq!(escape_end_tag("sem marca", "script"), "sem marca");
    }

    #[test]
    fn target_never_overwrites_markdown_or_the_source() {
        let dir = pasta("destino");
        let texto = escrever(&dir, "dados.txt", "texto");
        let md = escrever(&dir, "nota.md", "# nota");
        // Extensão Markdown, em qualquer caixa.
        assert!(check_target(&md, &md).is_err());
        assert!(check_target(&md, &dir.join("saida.MD")).is_err());
        // Mesmo arquivo de origem (um .txt aberto também não pode ser sobrescrito).
        assert!(check_target(&texto, &texto).is_err());
        // Destinos legítimos, novos.
        assert!(check_target(&md, &dir.join("saida.html")).is_ok());
        assert!(check_target(&texto, &dir.join("saida.html")).is_ok());
    }

    #[test]
    fn needs_detection_looks_at_rendered_markers() {
        assert!(needs_katex("<span data-math-style=\"inline\">x</span>"));
        assert!(!needs_katex("<p>x</p>"));
        assert!(needs_mermaid("<pre lang=\"mermaid\"><code>graph</code></pre>"));
        assert!(needs_mermaid("<code class=\"language-mermaid\">graph</code>"));
        assert!(!needs_mermaid("<pre lang=\"rust\"><code>fn</code></pre>"));
    }
}
