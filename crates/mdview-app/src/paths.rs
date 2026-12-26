//! Caminhos limpos e predicados de arquivo usados em todo o app.

use std::fs;
use std::path::{Path, PathBuf};

use percent_encoding::percent_decode_str;

/// Caminho absoluto e canônico, sem o prefixo `\\?\` do Windows.
pub fn clean(path: &Path) -> PathBuf {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    strip_verbatim(&canonical)
}

/// Remove `\\?\` quando é seguido de letra de unidade (`\\?\C:\a.md` vira `C:\a.md`).
/// Caminhos UNC e outros são devolvidos sem alteração.
pub fn strip_verbatim(path: &Path) -> PathBuf {
    if let Some(rest) = path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

/// `true` para `.md` e `.markdown` (sem diferenciar maiúsculas).
pub fn is_markdown_name(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

/// Arquivo existente com extensão Markdown.
pub fn is_markdown_file(path: &Path) -> bool {
    is_markdown_name(path) && path.is_file()
}

/// Resolve um link relativo `.md` a partir do arquivo atual. Ignora âncoras (`#x`) e
/// devolve `None` se o alvo não existe ou não é Markdown.
pub fn resolve_link(current: &Path, href: &str) -> Option<PathBuf> {
    let without_anchor = href.split('#').next().unwrap_or_default();
    let decoded = percent_decode_str(without_anchor).decode_utf8().ok()?;
    let candidate = current.parent()?.join(decoded.as_ref());
    is_markdown_file(&candidate).then(|| clean(&candidate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdview-caminhos-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn strip_verbatim_removes_prefix_before_drive_letter() {
        assert_eq!(strip_verbatim(Path::new(r"\\?\C:\docs\a.md")), PathBuf::from(r"C:\docs\a.md"));
    }

    #[test]
    fn strip_verbatim_keeps_other_paths() {
        assert_eq!(strip_verbatim(Path::new(r"C:\docs\a.md")), PathBuf::from(r"C:\docs\a.md"));
        assert_eq!(
            strip_verbatim(Path::new(r"\\?\UNC\servidor\pasta\a.md")),
            PathBuf::from(r"\\?\UNC\servidor\pasta\a.md")
        );
        assert_eq!(strip_verbatim(Path::new(r"\\?\Volume{1}\a.md")), PathBuf::from(r"\\?\Volume{1}\a.md"));
    }

    #[test]
    fn markdown_extension_is_case_insensitive() {
        assert!(is_markdown_name(Path::new("a.md")));
        assert!(is_markdown_name(Path::new("A.MD")));
        assert!(is_markdown_name(Path::new("b.markdown")));
        assert!(!is_markdown_name(Path::new("c.txt")));
        assert!(!is_markdown_name(Path::new("sem-extensao")));
    }

    #[test]
    fn markdown_file_must_exist() {
        let dir = pasta("existencia");
        fs::write(dir.join("a.md"), "# a").unwrap();
        assert!(is_markdown_file(&dir.join("a.md")));
        assert!(!is_markdown_file(&dir.join("b.md")));
    }

    #[test]
    fn resolve_link_handles_anchors_encoding_and_non_markdown() {
        let dir = pasta("links");
        fs::write(dir.join("a.md"), "# a").unwrap();
        fs::write(dir.join("b c.md"), "# b").unwrap();
        fs::write(dir.join("dados.txt"), "x").unwrap();
        let atual = dir.join("a.md");
        assert_eq!(resolve_link(&atual, "a.md#topo"), Some(clean(&dir.join("a.md"))));
        assert_eq!(resolve_link(&atual, "b%20c.md"), Some(clean(&dir.join("b c.md"))));
        assert_eq!(resolve_link(&atual, "nao-existe.md"), None);
        assert_eq!(resolve_link(&atual, "dados.txt"), None);
        assert_eq!(resolve_link(&atual, "#so-ancora"), None);
    }
}
