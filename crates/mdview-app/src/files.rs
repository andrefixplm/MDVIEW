//! Árvore de arquivos da pasta: varredura pura (sem janela), testável com pastas temporárias.
//!
//! Regras da varredura: `.md` e `.markdown` (sem diferenciar maiúsculas), em todos os níveis
//! até `MAX_DEPTH`; pastas ocultas (nome começando com `.`), `node_modules` e `target` ficam
//! de fora; links simbólicos e junções não são seguidos. Limites: `MAX_FILES` arquivos e
//! `MAX_ENTRIES` entradas lidas. Ao bater um limite, `truncated` fica `true` e a lista é parcial.
//!
//! Busca na pasta (`search`): percorre exatamente os arquivos que `scan` lista, sem diferenciar
//! maiúsculas (minúsculas Unicode, caractere a caractere). Ignora arquivos maiores que 2 MB e os
//! que não são UTF-8. Devolve no máximo `MAX_RESULTS` linhas, uma por linha que casa.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::paths::{clean, is_markdown_name};

/// Profundidade máxima de pastas abaixo da raiz (a raiz é o nível 0).
pub const MAX_DEPTH: usize = 6;
/// Quantidade máxima de arquivos listados.
pub const MAX_FILES: usize = 2000;
/// Quantidade máxima de entradas (arquivos e pastas) lidas no disco.
pub const MAX_ENTRIES: usize = 50_000;
/// Pastas de dependências e build que nunca são percorridas.
const SKIPPED_DIRS: &[&str] = &["node_modules", "target"];
/// Quantidade máxima de resultados de uma busca.
pub const MAX_RESULTS: usize = 200;
/// Consultas com mais caracteres que isto não buscam nada.
pub const MAX_QUERY_CHARS: usize = 200;
/// Arquivos maiores que isto são ignorados pela busca.
pub const MAX_SEARCH_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// Tamanho aproximado, em caracteres, do trecho mostrado em cada resultado.
const SNIPPET_CHARS: usize = 160;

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

/// Uma linha que casa com a consulta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Caminho absoluto limpo do arquivo.
    pub path: PathBuf,
    /// Caminho relativo à raiz, com `/`.
    pub rel: String,
    /// Número da linha, a partir de 1.
    pub line: usize,
    /// Trecho da linha em volta da primeira ocorrência, sem espaços nas pontas.
    pub snippet: String,
    /// Quantas ocorrências (sem sobreposição) existem antes desta no arquivo.
    pub ordinal: usize,
}

/// Resultado de uma busca: a consulta como recebida, as linhas e se a lista foi cortada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub query: String,
    pub results: Vec<Hit>,
    /// `true` quando há mais resultados que `MAX_RESULTS` ou algum limite da varredura cortou.
    pub truncated: bool,
}

impl SearchResult {
    /// Busca sem resultados (consulta vazia, longa demais, ou sem pasta).
    pub fn empty(query: &str) -> Self {
        SearchResult { query: query.to_string(), results: Vec::new(), truncated: false }
    }

    /// Formato enviado à página em `onSearch`.
    pub fn to_json(&self) -> Value {
        let results: Vec<Value> = self
            .results
            .iter()
            .map(|hit| {
                json!({
                    "path": hit.path.to_string_lossy().into_owned(),
                    "rel": hit.rel,
                    "line": hit.line,
                    "snippet": hit.snippet,
                    "ordinal": hit.ordinal,
                })
            })
            .collect();
        json!({
            "query": self.query,
            "results": results,
            "truncated": self.truncated,
        })
    }
}

/// Busca `query` nos arquivos Markdown de `root`, com as mesmas regras e limites de `scan`.
/// Consulta vazia, só com espaços, ou com mais de `MAX_QUERY_CHARS` caracteres não busca nada.
/// `cancelled` é consultado entre arquivos: quando devolve `true`, a busca para e o resultado
/// fica parcial (quem chama deve descartá-lo).
pub fn search(root: &Path, query: &str, cancelled: &dyn Fn() -> bool) -> SearchResult {
    if query.trim().is_empty() || query.chars().count() > MAX_QUERY_CHARS {
        return SearchResult::empty(query);
    }
    let needle = fold_case(query);
    let tree = scan(root);
    let mut out = SearchResult {
        query: query.to_string(),
        results: Vec::new(),
        truncated: tree.truncated,
    };
    for rel in &tree.files {
        if cancelled() {
            break;
        }
        let path = join_native(root, rel);
        let Some(text) = read_searchable(&path) else {
            continue;
        };
        // Ocorrências nas linhas anteriores deste arquivo: base do `ordinal` da próxima linha.
        let mut earlier = 0;
        for (index, line) in text.lines().enumerate() {
            let spans = find_spans(line, &needle);
            let Some(&(start, end)) = spans.first() else {
                continue;
            };
            if out.results.len() >= MAX_RESULTS {
                out.truncated = true;
                return out;
            }
            out.results.push(Hit {
                path: clean(&path),
                rel: rel.clone(),
                line: index + 1,
                snippet: snippet(line, start, end),
                ordinal: earlier,
            });
            earlier += spans.len();
        }
    }
    out
}

/// Minúsculas por caractere (sem a regra do sigma final de `str::to_lowercase`), para que
/// consulta e texto sejam dobrados do mesmo jeito.
fn fold_case(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// Texto em minúsculas e, para cada byte dele, a faixa de bytes do caractere original de onde
/// veio. Um caractere pode crescer ao virar minúscula (ex.: `İ` vira `i` + acento).
fn fold_with_origin(line: &str) -> (String, Vec<(usize, usize)>) {
    let mut folded = String::with_capacity(line.len());
    let mut origin = Vec::with_capacity(line.len());
    for (start, ch) in line.char_indices() {
        let span = (start, start + ch.len_utf8());
        for lower in ch.to_lowercase() {
            let before = folded.len();
            folded.push(lower);
            origin.extend(std::iter::repeat(span).take(folded.len() - before));
        }
    }
    (folded, origin)
}

/// Ocorrências de `needle` (já em minúsculas) em `line`, sem sobreposição, como faixas de bytes
/// da linha original. Toda faixa começa e termina em fronteira de caractere da linha original,
/// então pode ser fatiada com segurança.
fn find_spans(line: &str, needle: &str) -> Vec<(usize, usize)> {
    if line.is_ascii() {
        // Linha ASCII: um byte por caractere, e minúsculas ASCII não mudam o tamanho.
        return line
            .to_ascii_lowercase()
            .match_indices(needle)
            .map(|(at, found)| (at, at + found.len()))
            .collect();
    }
    let (folded, origin) = fold_with_origin(line);
    folded
        .match_indices(needle)
        .map(|(at, found)| (origin[at].0, origin[at + found.len() - 1].1))
        .collect()
}

/// Trecho de até `SNIPPET_CHARS` caracteres em volta de `line[start..end]`, sem espaços nas
/// pontas. `…` marca cada lado em que o texto foi cortado. `start` e `end` são fronteiras de
/// caractere de `line`. Uma ocorrência maior que o trecho aparece inteira.
fn snippet(line: &str, start: usize, end: usize) -> String {
    let total = line.chars().count();
    let prefix = line[..start].chars().count();
    let span = line[start..end].chars().count();
    let room = SNIPPET_CHARS.saturating_sub(span);
    // Metade do espaço vai para antes e metade para depois; o que sobrar de um lado vai para o outro.
    let after_first = (total - prefix - span).min(room / 2);
    let before = prefix.min(room - after_first);
    let after = (total - prefix - span).min(room - before);
    let from = prefix - before;
    let to = prefix + span + after;
    let body: String = line.chars().skip(from).take(to - from).collect();
    let mut text = body.trim().to_string();
    if from > 0 {
        text.insert(0, '…');
    }
    if to < total {
        text.push('…');
    }
    text
}

/// Texto de um arquivo para a busca. `None` para arquivo grande demais, ilegível ou não UTF-8.
/// Lê um byte além do limite: se passar dele, o arquivo cresceu depois da checagem e é ignorado.
/// Um BOM no início é tirado.
fn read_searchable(path: &Path) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_SEARCH_FILE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_SEARCH_FILE_BYTES {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    if let Some(rest) = text.strip_prefix('\u{feff}') {
        return Some(rest.to_string());
    }
    Some(text)
}

/// Caminho de um arquivo da lista (com `/`) dentro de `root`, com os separadores do sistema.
fn join_native(root: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(root.to_path_buf(), |path, part| path.join(part))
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

    /// Cria um arquivo de texto (com as pastas necessárias) dentro de `dir`.
    fn write_text(dir: &Path, rel: &str, text: &str) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Busca sem cancelamento (atalho para os testes).
    fn find(dir: &Path, query: &str) -> SearchResult {
        search(dir, query, &|| false)
    }

    #[test]
    fn search_reports_line_ordinal_and_slash_paths() {
        let dir = fresh_dir("busca-basica");
        write_text(&dir, "guias/a.md", "linha um\nNota aqui\nsem nada\nnota de novo\n");
        write_text(&dir, "b.md", "primeira\nUMA NOTA\n");
        let found = find(&dir, "nota");
        assert_eq!(found.query, "nota");
        assert!(!found.truncated);
        let got: Vec<(&str, usize, usize)> = found
            .results
            .iter()
            .map(|h| (h.rel.as_str(), h.line, h.ordinal))
            .collect();
        assert_eq!(got, vec![("b.md", 2, 0), ("guias/a.md", 2, 0), ("guias/a.md", 4, 1)]);
        assert!(found.results[0].path.is_absolute());
        assert_eq!(found.results[0].path, clean(&dir.join("b.md")));
    }

    #[test]
    fn ordinal_counts_every_earlier_match_in_the_file() {
        let dir = fresh_dir("busca-ordinal");
        // Linha 1 tem duas ocorrências; a linha 2 começa depois delas (ordinal 2).
        write_text(&dir, "n.md", "nota nota\nNOTA\nsem\nnota");
        let found = find(&dir, "Nota");
        let got: Vec<(usize, usize)> = found.results.iter().map(|h| (h.line, h.ordinal)).collect();
        assert_eq!(got, vec![(1, 0), (2, 2), (4, 3)]);
    }

    #[test]
    fn empty_or_too_long_query_gives_no_results() {
        let dir = fresh_dir("busca-consulta");
        write_text(&dir, "a.md", "nota\n");
        for query in ["", "   ", "\t"] {
            assert_eq!(find(&dir, query), SearchResult::empty(query));
        }
        // Consulta com 201 caracteres não busca, mesmo estando no texto.
        let longa = "a".repeat(MAX_QUERY_CHARS + 1);
        write_text(&dir, "longa.md", &format!("{longa}\n"));
        assert!(find(&dir, &longa).results.is_empty());
        // No limite exato (200 caracteres) ainda busca.
        let no_limite = "a".repeat(MAX_QUERY_CHARS);
        assert_eq!(find(&dir, &no_limite).results.len(), 1);
    }

    #[test]
    fn case_folding_handles_growing_and_accented_characters() {
        // "İ" (2 bytes) vira "i" + acento combinado: a faixa cobre o caractere inteiro.
        assert_eq!(find_spans("\u{130}stambul", "i"), vec![(0, 2)]);
        // "Ȼ" (2 bytes) vira "ⱥ" (3 bytes): a faixa volta para os bytes do original.
        assert_eq!(find_spans("a\u{23A}b", &fold_case("\u{2C65}")), vec![(1, 3)]);
        // Acentos: "AÇÃO" acha "ação".
        let line = "Uma AÇÃO aqui";
        let spans = find_spans(line, &fold_case("ação"));
        assert_eq!(spans.len(), 1);
        assert_eq!(&line[spans[0].0..spans[0].1], "AÇÃO");
        // Emoji (4 bytes) antes do texto não desloca a faixa.
        let line = "🙂 Nota 🙂 nota";
        let trechos: Vec<&str> = find_spans(line, &fold_case("NOTA"))
            .iter()
            .map(|&(a, b)| &line[a..b])
            .collect();
        assert_eq!(trechos, vec!["Nota", "nota"]);
    }

    #[test]
    fn snippet_keeps_the_match_and_marks_cuts() {
        assert_eq!(snippet("uma nota curta", 4, 8), "uma nota curta");
        // Ocorrência no meio de uma linha longa: trecho de 160 caracteres com "…" dos dois lados.
        let meio = format!("{}nota{}", "a".repeat(300), "b".repeat(300));
        let trecho = snippet(&meio, 300, 304);
        assert!(trecho.starts_with('…') && trecho.ends_with('…'));
        assert!(trecho.contains("nota"));
        assert_eq!(trecho.chars().count(), SNIPPET_CHARS + 2);
        // Ocorrência no começo da linha: só corta do lado direito.
        let inicio = format!("nota{}", "b".repeat(300));
        let trecho = snippet(&inicio, 0, 4);
        assert!(trecho.starts_with("nota") && trecho.ends_with('…'));
        assert_eq!(trecho.chars().count(), SNIPPET_CHARS + 1);
        // Caracteres multibyte antes da ocorrência não geram corte inválido.
        let acento = format!("{}😀 nota 🙂", "é".repeat(200));
        let p = acento.find("nota").unwrap();
        assert!(snippet(&acento, p, p + 4).contains("nota"));
    }

    #[test]
    fn results_are_capped_and_marked_truncated() {
        let dir = fresh_dir("busca-limite");
        let muitas: String = (0..MAX_RESULTS + 5).map(|n| format!("linha {n} nota\n")).collect();
        write_text(&dir, "muitas.md", &muitas);
        let found = find(&dir, "nota");
        assert_eq!(found.results.len(), MAX_RESULTS);
        assert!(found.truncated);
        // Exatamente no limite: lista completa e sem aviso.
        let exato: String = (0..MAX_RESULTS).map(|n| format!("linha {n} nota\n")).collect();
        write_text(&dir, "muitas.md", &exato);
        let found = find(&dir, "nota");
        assert_eq!(found.results.len(), MAX_RESULTS);
        assert!(!found.truncated);
    }

    #[test]
    fn skips_big_non_utf8_and_ignored_folders() {
        let dir = fresh_dir("busca-pulados");
        write_text(&dir, "ok.md", "uma nota\n");
        write_text(&dir, "node_modules/x.md", "nota\n");
        write_text(&dir, ".oculta/y.md", "nota\n");
        fs::write(dir.join("binario.md"), [0xff, b'n', b'o', b't', b'a', 0xfe]).unwrap();
        // Exatamente 2 MB entra; um byte a mais fica de fora.
        let no_limite = format!("nota\n{}", "x".repeat(MAX_SEARCH_FILE_BYTES as usize - 5));
        write_text(&dir, "limite.md", &no_limite);
        let grande = format!("nota\n{}", "x".repeat(MAX_SEARCH_FILE_BYTES as usize));
        write_text(&dir, "grande.md", &grande);
        let rels: Vec<String> = find(&dir, "nota").results.into_iter().map(|h| h.rel).collect();
        assert_eq!(rels, vec!["limite.md", "ok.md"]);
    }

    #[test]
    fn cancelled_search_stops_before_reading_files() {
        let dir = fresh_dir("busca-cancelada");
        write_text(&dir, "a.md", "nota\n");
        assert!(search(&dir, "nota", &|| true).results.is_empty());
        assert_eq!(search(&dir, "nota", &|| false).results.len(), 1);
    }

    #[test]
    fn bom_and_crlf_do_not_leak_into_snippets() {
        let dir = fresh_dir("busca-bom");
        write_text(&dir, "bom.md", "\u{feff}nota\r\nsegunda\r\n");
        let found = find(&dir, "nota");
        assert_eq!(found.results.len(), 1);
        assert_eq!(found.results[0].snippet, "nota");
        assert_eq!(found.results[0].line, 1);
    }

    #[test]
    fn search_json_has_the_contract_shape() {
        let dir = fresh_dir("busca-json");
        write_text(&dir, "guias/a.md", "uma nota\n");
        let value = find(&dir, "NOTA").to_json();
        assert_eq!(value["query"], "NOTA");
        assert_eq!(value["truncated"], false);
        let hit = &value["results"][0];
        assert_eq!(hit["rel"], "guias/a.md");
        assert_eq!(hit["line"], 1);
        assert_eq!(hit["ordinal"], 0);
        assert_eq!(hit["snippet"], "uma nota");
        assert!(hit["path"].as_str().unwrap().ends_with("a.md"));
    }

    #[test]
    fn search_in_missing_root_is_empty() {
        let dir = fresh_dir("busca-ausente").join("nao-existe");
        let found = find(&dir, "nota");
        assert!(found.results.is_empty());
        assert!(!found.truncated);
    }
}
