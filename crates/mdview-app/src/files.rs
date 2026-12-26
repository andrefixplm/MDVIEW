//! Árvore de arquivos da pasta: varredura pura (sem janela), testável com pastas temporárias.
//!
//! Regras da varredura: `.md` e `.markdown` (sem diferenciar maiúsculas), em todos os níveis
//! até `MAX_DEPTH`; pastas ocultas (nome começando com `.`), `node_modules` e `target` ficam
//! de fora; links simbólicos e junções não são seguidos. Limites: `MAX_FILES` arquivos e
//! `MAX_ENTRIES` entradas lidas. Ao bater um limite, `truncated` fica `true` e a lista é parcial.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::paths::is_markdown_name;

/// Profundidade máxima de pastas abaixo da raiz (a raiz é o nível 0).
pub const MAX_DEPTH: usize = 6;
/// Quantidade máxima de arquivos listados.
pub const MAX_FILES: usize = 2000;
/// Quantidade máxima de entradas (arquivos e pastas) lidas no disco.
pub const MAX_ENTRIES: usize = 50_000;
/// Pastas de dependências e build que nunca são percorridas.
const SKIPPED_DIRS: &[&str] = &["node_modules", "target"];

/// Resultado de uma varredura: a raiz e os arquivos Markdown relativos a ela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub root: PathBuf,
    pub name: String,
    /// Caminhos relativos à raiz, com `/`, ordenados sem diferenciar maiúsculas.
    pub files: Vec<String>,
    /// `true` quando algum limite cortou a lista.
    pub truncated: bool,
}

impl Tree {
    /// Formato enviado à página em `onState.tree`.
    pub fn to_json(&self) -> Value {
        json!({
            "root": self.root.to_string_lossy().into_owned(),
            "name": self.name,
            "files": self.files,
            "truncated": self.truncated,
        })
    }
}

/// Varre `root` com os limites padrão.
pub fn scan(root: &Path) -> Tree {
    scan_limited(root, MAX_DEPTH, MAX_FILES, MAX_ENTRIES)
}

/// Raiz da árvore depois que o arquivo ativo mudou. Enquanto o arquivo ativo está dentro da
/// raiz atual, a raiz fica; fora dela, a raiz passa a ser a pasta do arquivo. Sem arquivo
/// ativo (tela inicial), a raiz atual fica.
pub fn next_root(current: Option<&Path>, active: Option<&Path>) -> Option<PathBuf> {
    let Some(file) = active else {
        return current.map(Path::to_path_buf);
    };
    match current {
        Some(root) if file.starts_with(root) => Some(root.to_path_buf()),
        _ => file.parent().map(Path::to_path_buf),
    }
}

/// Varredura com limites explícitos (os testes usam limites pequenos).
fn scan_limited(root: &Path, max_depth: usize, max_files: usize, max_entries: usize) -> Tree {
    let mut walker = Walker {
        max_depth,
        max_files,
        max_entries,
        files: Vec::new(),
        entries: 0,
        truncated: false,
        stopped: false,
    };
    walker.dir(root, "", 0);
    let mut files = walker.files;
    files.sort_by_cached_key(|f| (f.to_lowercase(), f.clone()));
    Tree {
        root: root.to_path_buf(),
        name: name_of(root),
        files,
        truncated: walker.truncated,
    }
}

struct Walker {
    max_depth: usize,
    max_files: usize,
    max_entries: usize,
    files: Vec<String>,
    entries: usize,
    truncated: bool,
    /// Ligado quando um limite de arquivos ou entradas corta a varredura.
    stopped: bool,
}

impl Walker {
    /// Percorre uma pasta. `prefix` é o caminho relativo dela (vazio na raiz).
    fn dir(&mut self, dir: &Path, prefix: &str, depth: usize) {
        if self.stopped {
            return;
        }
        let Ok(read) = fs::read_dir(dir) else { return };
        // Lê no máximo o que ainda cabe no orçamento de entradas (memória limitada).
        let budget = self.max_entries.saturating_sub(self.entries);
        let mut entries: Vec<(String, PathBuf)> = read
            .flatten()
            .take(budget.saturating_add(1))
            .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
            .collect();
        if entries.len() > budget {
            entries.truncate(budget);
            self.truncated = true;
        }
        // Ordem por nome: o corte dos limites fica determinístico.
        entries.sort_by_cached_key(|(name, _)| name.to_lowercase());

        for (name, path) in entries {
            if self.stopped {
                return;
            }
            if self.entries >= self.max_entries {
                self.cut();
                return;
            }
            self.entries += 1;
            if is_link(&path) {
                continue;
            }
            if path.is_dir() {
                if is_skipped_dir(&name) {
                    continue;
                }
                if depth + 1 > self.max_depth {
                    // Pasta além do limite: a lista fica incompleta.
                    self.truncated = true;
                    continue;
                }
                let child = join_rel(prefix, &name);
                self.dir(&path, &child, depth + 1);
            } else if path.is_file() && is_markdown_name(&path) {
                if self.files.len() >= self.max_files {
                    self.cut();
                    return;
                }
                self.files.push(join_rel(prefix, &name));
            }
        }
    }

    /// Marca a lista como parcial e encerra a varredura inteira.
    fn cut(&mut self) {
        self.truncated = true;
        self.stopped = true;
    }
}

/// Pasta ignorada pela varredura: oculta (começa com `.`), `node_modules` ou `target`.
fn is_skipped_dir(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRS.iter().any(|skip| name.eq_ignore_ascii_case(skip))
}

/// Link simbólico ou junção. Junções do Windows não aparecem como link simbólico para o Rust,
/// por isso também conta como link uma pasta que `read_link` consegue ler.
fn is_link(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return true;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    meta.is_dir() && fs::read_link(path).is_ok()
}

fn join_rel(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    }
}

/// Nome exibido da raiz: o nome da pasta, ou o caminho inteiro se não há nome (ex.: `C:\`).
fn name_of(root: &Path) -> String {
    match root.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => root.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pasta temporária exclusiva de cada teste (limpa antes de usar).
    fn fresh_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mdview-tree-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_md(dir: &Path, rel: &str) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "# nota").unwrap();
    }

    #[test]
    fn finds_markdown_recursively_with_slash_paths() {
        let dir = fresh_dir("recursivo");
        write_md(&dir,"raiz.md");
        write_md(&dir,"guias/a.markdown");
        write_md(&dir,"guias/fundo/b.MD");
        write_md(&dir,"imagem.png");
        write_md(&dir,"texto.txt");
        let tree = scan(&dir);
        assert_eq!(tree.files, vec!["guias/a.markdown", "guias/fundo/b.MD", "raiz.md"]);
        assert!(!tree.truncated);
        assert_eq!(tree.name, dir.file_name().unwrap().to_string_lossy().into_owned());
    }

    #[test]
    fn skips_hidden_dependency_and_build_directories() {
        let dir = fresh_dir("ignorados");
        write_md(&dir,"ok.md");
        write_md(&dir,".git/oculto.md");
        write_md(&dir,"node_modules/pacote/leia.md");
        write_md(&dir,"target/saida.md");
        write_md(&dir,"Target/saida2.md");
        assert_eq!(scan(&dir).files, vec!["ok.md"]);
    }

    #[test]
    fn sorts_case_insensitively() {
        let dir = fresh_dir("ordem");
        write_md(&dir,"b.md");
        write_md(&dir,"A.md");
        write_md(&dir,"c/z.md");
        write_md(&dir,"a/x.md");
        assert_eq!(scan(&dir).files, vec!["A.md", "a/x.md", "b.md", "c/z.md"]);
    }

    #[test]
    fn depth_limit_cuts_deeper_folders_and_marks_truncated() {
        let dir = fresh_dir("profundidade");
        // Pastas até o nível 2 com limite 2: o arquivo do nível 2 entra, o do nível 3 não.
        write_md(&dir,"n1/n2/dentro.md");
        write_md(&dir,"n1/n2/n3/fundo.md");
        let tree = scan_limited(&dir, 2, MAX_FILES, MAX_ENTRIES);
        assert_eq!(tree.files, vec!["n1/n2/dentro.md"]);
        assert!(tree.truncated);
    }

    #[test]
    fn default_depth_is_six_levels() {
        let dir = fresh_dir("profundidade-padrao");
        write_md(&dir,"a/b/c/d/e/f/ok.md");
        write_md(&dir,"a/b/c/d/e/f/g/alem.md");
        let tree = scan(&dir);
        assert_eq!(tree.files, vec!["a/b/c/d/e/f/ok.md"]);
        assert!(tree.truncated);
    }

    #[test]
    fn file_limit_cuts_list_and_marks_truncated() {
        let dir = fresh_dir("limite-arquivos");
        for n in 0..5 {
            write_md(&dir,&format!("nota-{n}.md"));
        }
        let tree = scan_limited(&dir, MAX_DEPTH, 3, MAX_ENTRIES);
        assert_eq!(tree.files.len(), 3);
        assert!(tree.truncated);
    }

    #[test]
    fn exactly_at_file_limit_is_not_truncated() {
        let dir = fresh_dir("limite-exato");
        write_md(&dir,"a.md");
        write_md(&dir,"b.md");
        let tree = scan_limited(&dir, MAX_DEPTH, 2, MAX_ENTRIES);
        assert_eq!(tree.files.len(), 2);
        assert!(!tree.truncated);
    }

    #[test]
    fn entry_limit_cuts_scan_and_marks_truncated() {
        let dir = fresh_dir("limite-entradas");
        for n in 0..6 {
            fs::write(dir.join(format!("solto-{n}.txt")), "x").unwrap();
        }
        write_md(&dir,"zz.md");
        let tree = scan_limited(&dir, MAX_DEPTH, MAX_FILES, 3);
        assert!(tree.truncated);
        assert!(tree.files.is_empty());
    }

    #[test]
    fn missing_root_gives_empty_tree() {
        let dir = fresh_dir("ausente").join("nao-existe");
        let tree = scan(&dir);
        assert!(tree.files.is_empty());
        assert!(!tree.truncated);
    }

    #[test]
    fn links_and_junctions_are_not_followed() {
        let dir = fresh_dir("links");
        let target_dir = fresh_dir("links-target");
        write_md(&target_dir, "fora.md");
        write_md(&dir, "dentro.md");
        let link = dir.join("atalho");
        let created = create_dir_link(&target_dir, &link);
        if !created {
            eprintln!("links_and_junctions_are_not_followed: sem permissão para criar link; teste pulado");
            return;
        }
        assert_eq!(scan(&dir).files, vec!["dentro.md"]);
    }

    /// Cria um link de pasta: link simbólico, ou junção no Windows sem privilégio especial.
    fn create_dir_link(target: &Path, link: &Path) -> bool {
        #[cfg(windows)]
        {
            if std::os::windows::fs::symlink_dir(target, link).is_ok() {
                return true;
            }
            std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .output()
                .is_ok_and(|out| out.status.success())
        }
        #[cfg(not(windows))]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
    }

    #[test]
    fn next_root_keeps_root_while_active_file_is_inside() {
        let root = Path::new("C:/docs");
        assert_eq!(
            next_root(Some(root), Some(Path::new("C:/docs/guias/a.md"))),
            Some(PathBuf::from("C:/docs"))
        );
        // Prefixo de texto não basta: "docs2" não está dentro de "docs".
        assert_eq!(
            next_root(Some(root), Some(Path::new("C:/docs2/b.md"))),
            Some(PathBuf::from("C:/docs2"))
        );
    }

    #[test]
    fn next_root_follows_active_file_outside_root() {
        assert_eq!(
            next_root(Some(Path::new("C:/docs")), Some(Path::new("C:/outro/c.md"))),
            Some(PathBuf::from("C:/outro"))
        );
        assert_eq!(next_root(None, Some(Path::new("C:/solo/d.md"))), Some(PathBuf::from("C:/solo")));
    }

    #[test]
    fn next_root_without_active_file_keeps_current_root() {
        assert_eq!(next_root(Some(Path::new("C:/docs")), None), Some(PathBuf::from("C:/docs")));
        assert_eq!(next_root(None, None), None);
    }

    #[test]
    fn tree_json_has_the_contract_shape() {
        let tree = Tree {
            root: PathBuf::from("C:/docs"),
            name: "docs".into(),
            files: vec!["guias/a.md".into()],
            truncated: false,
        };
        let value = tree.to_json();
        assert_eq!(value["root"], "C:/docs");
        assert_eq!(value["name"], "docs");
        assert_eq!(value["files"][0], "guias/a.md");
        assert_eq!(value["truncated"], false);
    }
}
