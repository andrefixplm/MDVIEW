//! Estado persistido em `estado.json`: recentes, favoritos, sessão e preferências.
//!
//! Arquivo ausente ou corrompido vira o padrão (nunca dá pânico). A gravação é atômica:
//! escreve num temporário e renomeia por cima do arquivo.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const FILE_NAME: &str = "estado.json";
const TEMP_NAME: &str = "estado.json.tmp";
/// Quantidade máxima de arquivos recentes guardados.
pub const MAX_RECENTS: usize = 20;
const THEMES: &[&str] = &["andreunix", "light", "dark"];
const LANGS: &[&str] = &["pt", "en"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    /// Arquivos abertos recentemente, o mais recente primeiro, sem repetição.
    pub recents: Vec<PathBuf>,
    pub favorites: Vec<PathBuf>,
    pub session: Session,
    pub prefs: Prefs,
}

/// Abas da última sessão: só os arquivos (abas da tela inicial não entram).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub tabs: Vec<PathBuf>,
    /// Índice da aba ativa dentro de `tabs`.
    pub active: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub theme: String,
    pub lang: String,
    pub toc_open: bool,
    pub tree_open: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            theme: "andreunix".to_string(),
            lang: "pt".to_string(),
            toc_open: true,
            tree_open: false,
        }
    }
}

impl Store {
    /// Lê `estado.json` da pasta. Ausente ou inválido: padrão.
    pub fn load(dir: &Path) -> Store {
        fs::read_to_string(dir.join(FILE_NAME))
            .ok()
            .and_then(|texto| serde_json::from_str::<Store>(&texto).ok())
            .map(Store::normalized)
            .unwrap_or_default()
    }

    /// Grava `estado.json` de forma atômica (temporário + renomeação).
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let temp = dir.join(TEMP_NAME);
        {
            let mut file = fs::File::create(&temp)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&temp, dir.join(FILE_NAME))
    }

    /// Põe o arquivo no topo dos recentes, sem repetir, e corta na quantidade máxima.
    pub fn add_recent(&mut self, path: PathBuf) {
        self.recents.retain(|p| p != &path);
        self.recents.insert(0, path);
        self.recents.truncate(MAX_RECENTS);
    }

    /// Limpa os recentes. Os favoritos ficam.
    pub fn clear_recents(&mut self) {
        self.recents.clear();
    }

    /// Adiciona ou remove dos favoritos.
    pub fn toggle_favorite(&mut self, path: &Path) {
        match self.favorites.iter().position(|p| p == path) {
            Some(index) => {
                self.favorites.remove(index);
            }
            None => self.favorites.push(path.to_path_buf()),
        }
    }

    /// Aplica uma preferência vinda da página. Valores inválidos são recusados (`false`).
    pub fn set_pref(&mut self, key: &str, value: &Value) -> bool {
        match key {
            "theme" => match value.as_str().filter(|t| THEMES.contains(t)) {
                Some(theme) => {
                    self.prefs.theme = theme.to_string();
                    true
                }
                None => false,
            },
            "lang" => match value.as_str().filter(|l| LANGS.contains(l)) {
                Some(lang) => {
                    self.prefs.lang = lang.to_string();
                    true
                }
                None => false,
            },
            "tocOpen" => match value.as_bool() {
                Some(open) => {
                    self.prefs.toc_open = open;
                    true
                }
                None => false,
            },
            "treeOpen" => match value.as_bool() {
                Some(open) => {
                    self.prefs.tree_open = open;
                    true
                }
                None => false,
            },
            _ => false,
        }
    }

    /// Corrige valores que o arquivo pode ter fora do esperado (tema, idioma, repetições, excesso).
    fn normalized(mut self) -> Store {
        self.recents = unique(self.recents, MAX_RECENTS);
        self.favorites = unique(self.favorites, usize::MAX);
        let defaults = Prefs::default();
        if !THEMES.contains(&self.prefs.theme.as_str()) {
            self.prefs.theme = defaults.theme;
        }
        if !LANGS.contains(&self.prefs.lang.as_str()) {
            self.prefs.lang = defaults.lang;
        }
        if self.session.active >= self.session.tabs.len() {
            self.session.active = 0;
        }
        self
    }
}

/// Pasta dos dados: `MDVIEW_DATA_DIR` (uso em testes) ou `%APPDATA%\MDView`.
pub fn data_dir() -> PathBuf {
    data_dir_from(env::var_os("MDVIEW_DATA_DIR"), env::var_os("APPDATA"))
}

fn data_dir_from(override_dir: Option<OsString>, appdata: Option<OsString>) -> PathBuf {
    match (override_dir, appdata) {
        (Some(dir), _) if !dir.is_empty() => PathBuf::from(dir),
        (_, Some(appdata)) => PathBuf::from(appdata).join("MDView"),
        _ => env::temp_dir().join("MDView"),
    }
}

/// Remove repetições mantendo a ordem, e corta em `max` itens.
fn unique(paths: Vec<PathBuf>, max: usize) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for path in paths {
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out.truncate(max);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Pasta temporária exclusiva de cada teste (limpa antes de usar).
    fn pasta(nome: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("mdview-teste-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn arquivo(n: usize) -> PathBuf {
        PathBuf::from(format!("C:/docs/nota-{n}.md"))
    }

    #[test]
    fn missing_file_gives_defaults() {
        let store = Store::load(&pasta("ausente"));
        assert_eq!(store, Store::default());
        assert_eq!(store.prefs.theme, "andreunix");
        assert_eq!(store.prefs.lang, "pt");
        assert!(store.prefs.toc_open);
        assert!(!store.prefs.tree_open);
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let dir = pasta("corrompido");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE_NAME), "{ isto não é json").unwrap();
        assert_eq!(Store::load(&dir), Store::default());
    }

    #[test]
    fn save_then_load_keeps_everything() {
        let dir = pasta("ida-e-volta");
        let mut store = Store::default();
        store.add_recent(arquivo(1));
        store.toggle_favorite(&arquivo(2));
        store.session = Session { tabs: vec![arquivo(3), arquivo(4)], active: 1 };
        store.set_pref("theme", &json!("light"));
        store.set_pref("treeOpen", &json!(true));
        store.save(&dir).unwrap();
        assert_eq!(Store::load(&dir), store);
    }

    #[test]
    fn save_leaves_no_temporary_file() {
        let dir = pasta("atomica");
        Store::default().save(&dir).unwrap();
        assert!(dir.join(FILE_NAME).is_file());
        assert!(!dir.join(TEMP_NAME).exists());
    }

    #[test]
    fn recents_are_most_recent_first_without_duplicates() {
        let mut store = Store::default();
        store.add_recent(arquivo(1));
        store.add_recent(arquivo(2));
        store.add_recent(arquivo(1));
        assert_eq!(store.recents, vec![arquivo(1), arquivo(2)]);
    }

    #[test]
    fn recents_are_capped_at_twenty() {
        let mut store = Store::default();
        for n in 0..25 {
            store.add_recent(arquivo(n));
        }
        assert_eq!(store.recents.len(), MAX_RECENTS);
        assert_eq!(store.recents[0], arquivo(24));
        assert_eq!(store.recents[MAX_RECENTS - 1], arquivo(5));
    }

    #[test]
    fn clear_recents_keeps_favorites() {
        let mut store = Store::default();
        store.add_recent(arquivo(1));
        store.toggle_favorite(&arquivo(2));
        store.clear_recents();
        assert!(store.recents.is_empty());
        assert_eq!(store.favorites, vec![arquivo(2)]);
    }

    #[test]
    fn toggle_favorite_adds_then_removes() {
        let mut store = Store::default();
        store.toggle_favorite(&arquivo(1));
        assert_eq!(store.favorites, vec![arquivo(1)]);
        store.toggle_favorite(&arquivo(1));
        assert!(store.favorites.is_empty());
    }

    #[test]
    fn set_pref_accepts_only_valid_values() {
        let mut store = Store::default();
        assert!(!store.set_pref("theme", &json!("neon")));
        assert!(store.set_pref("theme", &json!("light")));
        assert_eq!(store.prefs.theme, "light");
        assert!(!store.set_pref("lang", &json!("xx")));
        assert!(store.set_pref("lang", &json!("en")));
        assert!(!store.set_pref("tocOpen", &json!("sim")));
        assert!(store.set_pref("tocOpen", &json!(false)));
        assert!(!store.prefs.toc_open);
        assert!(!store.set_pref("desconhecida", &json!(1)));
    }

    #[test]
    fn invalid_values_in_file_are_normalized() {
        let dir = pasta("normalizado");
        fs::create_dir_all(&dir).unwrap();
        let json = json!({
            "prefs": {"theme": "neon", "lang": "xx", "tocOpen": false},
            "session": {"tabs": ["C:/a.md"], "active": 9},
        });
        fs::write(dir.join(FILE_NAME), json.to_string()).unwrap();
        let store = Store::load(&dir);
        assert_eq!(store.prefs.theme, "andreunix");
        assert_eq!(store.prefs.lang, "pt");
        assert!(!store.prefs.toc_open);
        assert_eq!(store.session.active, 0);
    }

    #[test]
    fn oversized_recents_in_file_are_capped() {
        let dir = pasta("excesso");
        fs::create_dir_all(&dir).unwrap();
        let mut store = Store::default();
        store.recents = (0..30).map(arquivo).collect();
        fs::write(dir.join(FILE_NAME), serde_json::to_string(&store).unwrap()).unwrap();
        assert_eq!(Store::load(&dir).recents.len(), MAX_RECENTS);
    }

    #[test]
    fn data_dir_prefers_override_then_appdata() {
        assert_eq!(
            data_dir_from(Some("D:/teste".into()), Some("C:/AppData".into())),
            PathBuf::from("D:/teste")
        );
        assert_eq!(
            data_dir_from(Some(OsString::new()), Some("C:/AppData".into())),
            PathBuf::from("C:/AppData").join("MDView")
        );
        assert_eq!(data_dir_from(None, None), env::temp_dir().join("MDView"));
    }
}
