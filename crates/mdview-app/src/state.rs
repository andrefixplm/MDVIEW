//! Modelo puro das abas: não conhece janela nem WebView, por isso é testável.
//!
//! Regras de abertura: arquivo já aberto ativa a aba dele; se a aba ativa é a tela
//! inicial, o arquivo abre nela; senão, abre uma aba nova.

use std::path::{Path, PathBuf};

/// Identificador estável de uma aba (não muda quando outras abas fecham).
pub type TabId = u64;

/// Uma aba: o arquivo mostrado e o histórico de navegação dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    /// Arquivo mostrado; `None` na tela inicial.
    pub path: Option<PathBuf>,
    /// Arquivos visitados nesta aba, em ordem. Vazio na tela inicial.
    pub history: Vec<PathBuf>,
    /// Posição atual em `history`.
    pub pos: usize,
}

impl Tab {
    fn welcome(id: TabId) -> Self {
        Tab { id, path: None, history: Vec::new(), pos: 0 }
    }

    /// Navegação nova: descarta o "avançar" e entra no fim do histórico.
    fn push(&mut self, path: PathBuf) {
        self.history.truncate(self.pos + 1);
        self.history.push(path.clone());
        self.pos = self.history.len() - 1;
        self.path = Some(path);
    }
}

/// Conjunto ordenado de abas e a aba ativa.
#[derive(Debug)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: Option<TabId>,
    next_id: TabId,
}

impl Tabs {
    pub fn new() -> Self {
        Tabs { tabs: Vec::new(), active: None, next_id: 1 }
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active(&self) -> Option<&Tab> {
        let id = self.active?;
        self.tabs.iter().find(|t| t.id == id)
    }

    /// Cria uma aba na tela inicial e a ativa.
    pub fn new_tab(&mut self) -> TabId {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab::welcome(id));
        self.active = Some(id);
        id
    }

    /// Abre `path` e a ativa. `new_tab = true` força aba nova (exceto se o arquivo já está aberto).
    pub fn open(&mut self, path: PathBuf, new_tab: bool) -> TabId {
        if let Some(id) = self.id_with_path(&path) {
            self.active = Some(id);
            return id;
        }
        let welcome_id = match self.active() {
            Some(tab) if !new_tab && tab.path.is_none() => Some(tab.id),
            _ => None,
        };
        let id = welcome_id.unwrap_or_else(|| self.new_tab());
        self.navigate_in(id, path);
        self.active = Some(id);
        id
    }

    /// Navegação por link na aba ativa (entra no histórico). Sem aba ativa, cria uma.
    pub fn navigate(&mut self, path: PathBuf) -> TabId {
        let active = self.active().map(|t| t.id);
        let id = active.unwrap_or_else(|| self.new_tab());
        self.navigate_in(id, path);
        id
    }

    /// Fecha a aba. Retorna `true` se não sobrou nenhuma (o app deve encerrar).
    pub fn close(&mut self, id: TabId) -> bool {
        if let Some(index) = self.index_of(id) {
            self.tabs.remove(index);
            if self.active == Some(id) {
                // Ativa a aba que ocupou o lugar da fechada (ou a última, se era a última).
                self.active = self.tabs.get(index).or_else(|| self.tabs.last()).map(|t| t.id);
            }
        }
        self.tabs.is_empty()
    }

    /// Ativa a aba `id`. Retorna `false` se ela não existe.
    pub fn activate(&mut self, id: TabId) -> bool {
        let found = self.index_of(id).is_some();
        if found {
            self.active = Some(id);
        }
        found
    }

    /// Próxima aba, com volta ao início.
    pub fn next(&mut self) {
        self.step(1);
    }

    /// Aba anterior, com volta ao fim.
    pub fn prev(&mut self) {
        self.step(-1);
    }

    /// Volta uma página no histórico da aba ativa. `false` se não há para onde voltar.
    pub fn back(&mut self) -> bool {
        self.move_in_history(-1)
    }

    /// Avança uma página no histórico da aba ativa. `false` se não há para onde ir.
    pub fn forward(&mut self) -> bool {
        self.move_in_history(1)
    }

    pub fn can_back(&self) -> bool {
        self.active().is_some_and(|t| t.pos > 0)
    }

    pub fn can_forward(&self) -> bool {
        self.active().is_some_and(|t| t.pos + 1 < t.history.len())
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn active_index(&self) -> Option<usize> {
        let id = self.active?;
        self.index_of(id)
    }

    fn id_with_path(&self, path: &Path) -> Option<TabId> {
        self.tabs.iter().find(|t| t.path.as_deref() == Some(path)).map(|t| t.id)
    }

    fn navigate_in(&mut self, id: TabId, path: PathBuf) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.push(path);
        }
    }

    fn step(&mut self, delta: isize) {
        let Some(index) = self.active_index() else { return };
        let len = self.tabs.len() as isize;
        let target = (index as isize + delta).rem_euclid(len) as usize;
        self.active = Some(self.tabs[target].id);
    }

    fn move_in_history(&mut self, delta: isize) -> bool {
        let Some(index) = self.active_index() else { return false };
        let tab = &mut self.tabs[index];
        let target = tab.pos as isize + delta;
        if target < 0 || target as usize >= tab.history.len() {
            return false;
        }
        tab.pos = target as usize;
        tab.path = Some(tab.history[tab.pos].clone());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(nome: &str) -> PathBuf {
        PathBuf::from(nome)
    }

    fn atual(t: &Tabs) -> Option<PathBuf> {
        t.active().and_then(|x| x.path.clone())
    }

    #[test]
    fn open_reuses_welcome_tab() {
        let mut t = Tabs::new();
        let welcome = t.new_tab();
        assert_eq!(t.open(p("a.md"), false), welcome);
        assert_eq!(t.tabs().len(), 1);
        assert_eq!(atual(&t), Some(p("a.md")));
    }

    #[test]
    fn open_from_file_tab_creates_new_tab() {
        let mut t = Tabs::new();
        t.open(p("a.md"), false);
        let b = t.open(p("b.md"), false);
        assert_eq!(t.tabs().len(), 2);
        assert_eq!(t.active().map(|x| x.id), Some(b));
    }

    #[test]
    fn open_existing_activates_its_tab() {
        let mut t = Tabs::new();
        let a = t.open(p("a.md"), false);
        t.open(p("b.md"), false);
        assert_eq!(t.open(p("a.md"), false), a);
        assert_eq!(t.tabs().len(), 2);
        assert_eq!(t.active().map(|x| x.id), Some(a));
    }

    #[test]
    fn new_tab_flag_forces_new_tab_from_welcome() {
        let mut t = Tabs::new();
        t.new_tab();
        t.open(p("a.md"), true);
        assert_eq!(t.tabs().len(), 2);
    }

    #[test]
    fn closing_last_tab_reports_empty() {
        let mut t = Tabs::new();
        let a = t.open(p("a.md"), false);
        assert!(t.close(a));
        assert!(t.active().is_none());
    }

    #[test]
    fn closing_active_tab_activates_neighbor() {
        let mut t = Tabs::new();
        let a = t.open(p("a.md"), false);
        let b = t.open(p("b.md"), false);
        let c = t.open(p("c.md"), false);
        t.activate(b);
        assert!(!t.close(b));
        assert_eq!(t.active().map(|x| x.id), Some(c));
        assert!(!t.close(c));
        assert_eq!(t.active().map(|x| x.id), Some(a));
    }

    #[test]
    fn closing_inactive_tab_keeps_active() {
        let mut t = Tabs::new();
        let a = t.open(p("a.md"), false);
        let b = t.open(p("b.md"), false);
        t.close(a);
        assert_eq!(t.active().map(|x| x.id), Some(b));
    }

    #[test]
    fn activate_unknown_tab_is_false() {
        let mut t = Tabs::new();
        t.open(p("a.md"), false);
        assert!(!t.activate(999));
    }

    #[test]
    fn next_and_prev_wrap_around() {
        let mut t = Tabs::new();
        let a = t.open(p("a.md"), false);
        t.open(p("b.md"), false);
        let c = t.open(p("c.md"), false);
        t.next();
        assert_eq!(t.active().map(|x| x.id), Some(a));
        t.prev();
        assert_eq!(t.active().map(|x| x.id), Some(c));
    }

    #[test]
    fn navigate_builds_history_and_back_forward_move_through_it() {
        let mut t = Tabs::new();
        t.open(p("a.md"), false);
        t.navigate(p("b.md"));
        t.navigate(p("c.md"));
        assert!(t.back());
        assert_eq!(atual(&t), Some(p("b.md")));
        assert!(t.back());
        assert_eq!(atual(&t), Some(p("a.md")));
        assert!(!t.back());
        assert!(t.forward());
        assert_eq!(atual(&t), Some(p("b.md")));
    }

    #[test]
    fn navigate_after_back_discards_forward_history() {
        let mut t = Tabs::new();
        t.open(p("a.md"), false);
        t.navigate(p("b.md"));
        t.navigate(p("c.md"));
        t.back();
        t.back();
        t.navigate(p("d.md"));
        assert_eq!(t.active().unwrap().history, vec![p("a.md"), p("d.md")]);
        assert!(!t.can_forward());
        assert!(!t.forward());
        assert!(t.can_back());
    }

    #[test]
    fn navigate_creates_tab_when_there_is_none() {
        let mut t = Tabs::new();
        t.navigate(p("a.md"));
        assert_eq!(t.tabs().len(), 1);
        assert_eq!(atual(&t), Some(p("a.md")));
    }

    #[test]
    fn welcome_tab_has_no_history() {
        let mut t = Tabs::new();
        t.new_tab();
        assert!(!t.can_back());
        assert!(!t.can_forward());
        assert!(!t.back());
    }
}
