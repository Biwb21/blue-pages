use chrono::{Local, SecondsFormat, Utc};
use directories::BaseDirs;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const SYNC_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncFile {
    pub version: u32,
    pub updated_at: String,
    pub books: BTreeMap<String, BookSyncEntry>,
}

impl Default for SyncFile {
    fn default() -> Self {
        Self {
            version: SYNC_SCHEMA_VERSION,
            updated_at: utc_now_iso(),
            books: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookSyncEntry {
    pub title: String,
    pub current_page: usize,
    pub total_pages: usize,
    pub percent: f64,
    pub pages_read_today: usize,
    pub last_read_date: String,
}

#[derive(Debug, Clone)]
struct BookSessionTracker {
    last_page: usize,
    date: String,
    counted_pages: HashSet<usize>,
}

/// Gerencia a sincronização local, leve e atômica do progresso de leitura com o Daijiro Tasks.
pub struct SyncManager {
    sync_path: PathBuf,
    debounce: Duration,
    state: SyncFile,
    dirty_books: HashSet<String>,
    sessions: HashMap<String, BookSessionTracker>,
    last_change_at: Option<Instant>,
}

impl SyncManager {
    pub fn new() -> Self {
        Self::with_path_and_debounce(default_sync_path(), DEFAULT_DEBOUNCE)
    }

    pub fn with_path_and_debounce(sync_path: PathBuf, debounce: Duration) -> Self {
        let state = load_sync_file(&sync_path).unwrap_or_default();
        Self {
            sync_path,
            debounce,
            state,
            dirty_books: HashSet::new(),
            sessions: HashMap::new(),
            last_change_at: None,
        }
    }

    pub fn on_book_opened(
        &mut self,
        path: &Path,
        title: &str,
        current_page: usize,
        total_pages: usize,
        raw_percent: f32,
    ) {
        let today = local_today();
        self.on_book_opened_on_date(path, title, current_page, total_pages, raw_percent, &today);
    }

    pub(crate) fn on_book_opened_on_date(
        &mut self,
        path: &Path,
        title: &str,
        current_page: usize,
        total_pages: usize,
        raw_percent: f32,
        today: &str,
    ) {
        if !self.dirty_books.is_empty() {
            self.flush_now();
        }

        let key = book_key(path);
        let page = current_page.max(1);
        let total = total_pages.max(1);

        // Recarrega do disco para preservar progresso diário gravado em outra sessão do mesmo dia.
        if let Some(disk_state) = load_sync_file(&self.sync_path) {
            if let Some(disk_entry) = disk_state.books.get(&key) {
                self.state.books.insert(key.clone(), disk_entry.clone());
            }
        }

        let pages_read_today = match self.state.books.get(&key) {
            Some(existing) if existing.last_read_date == today => existing.pages_read_today,
            _ => 0,
        };

        let entry = BookSyncEntry {
            title: title.to_string(),
            current_page: page,
            total_pages: total,
            percent: round_percent(raw_percent),
            pages_read_today,
            last_read_date: today.to_string(),
        };
        self.state.books.insert(key.clone(), entry);

        let mut counted_pages = HashSet::new();
        counted_pages.insert(page);
        self.sessions.insert(
            key.clone(),
            BookSessionTracker {
                last_page: page,
                date: today.to_string(),
                counted_pages,
            },
        );

        self.dirty_books.insert(key);
        self.flush_now();
    }

    pub fn on_page_changed(
        &mut self,
        path: &Path,
        title: &str,
        current_page: usize,
        total_pages: usize,
        raw_percent: f32,
    ) {
        let today = local_today();
        self.on_page_changed_at(
            path,
            title,
            current_page,
            total_pages,
            raw_percent,
            &today,
            Instant::now(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn on_page_changed_at(
        &mut self,
        path: &Path,
        title: &str,
        current_page: usize,
        total_pages: usize,
        raw_percent: f32,
        today: &str,
        now: Instant,
    ) {
        let key = book_key(path);
        let page = current_page.max(1);
        let total = total_pages.max(1);
        let percent = round_percent(raw_percent);

        if let Some(existing) = self.state.books.get(&key) {
            if existing.current_page == page
                && existing.total_pages == total
                && existing.last_read_date == today
            {
                return;
            }
        }

        let entry = self
            .state
            .books
            .entry(key.clone())
            .or_insert_with(|| BookSyncEntry {
                title: title.to_string(),
                current_page: page,
                total_pages: total,
                percent,
                pages_read_today: 0,
                last_read_date: today.to_string(),
            });

        if entry.last_read_date != today {
            entry.pages_read_today = 0;
            entry.last_read_date = today.to_string();
        }

        let session = self
            .sessions
            .entry(key.clone())
            .or_insert_with(|| {
                let mut counted_pages = HashSet::new();
                counted_pages.insert(entry.current_page.max(1));
                BookSessionTracker {
                    last_page: entry.current_page.max(1),
                    date: today.to_string(),
                    counted_pages,
                }
            });

        if session.date != today {
            session.date = today.to_string();
            session.counted_pages.clear();
            session.counted_pages.insert(session.last_page);
        }

        if page > session.last_page {
            let mut newly_read = 0usize;
            for p in (session.last_page + 1)..=page {
                if session.counted_pages.insert(p) {
                    newly_read += 1;
                }
            }
            entry.pages_read_today += newly_read;
        } else if page < session.last_page {
            session.counted_pages.insert(page);
        }

        session.last_page = page;
        entry.title = title.to_string();
        entry.current_page = page;
        entry.total_pages = total;
        entry.percent = percent;

        self.dirty_books.insert(key);
        self.last_change_at = Some(now);
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.dirty_books.is_empty() {
            return;
        }
        if self.flush_if_due_at(Instant::now()) {
            return;
        }
        if let Some(last) = self.last_change_at {
            let elapsed = last.elapsed();
            if elapsed < self.debounce {
                // Acorda a UI reativa do egui quando o debounce expirar, mesmo sem eventos de mouse/teclado.
                ctx.request_repaint_after(self.debounce - elapsed);
            }
        }
    }

    pub(crate) fn flush_if_due_at(&mut self, now: Instant) -> bool {
        if self.dirty_books.is_empty() {
            return false;
        }
        if let Some(last) = self.last_change_at {
            if now.saturating_duration_since(last) >= self.debounce {
                self.flush_now();
                return true;
            }
        }
        false
    }

    pub fn flush_now(&mut self) {
        if self.dirty_books.is_empty() {
            self.last_change_at = None;
            return;
        }

        let mut merged = load_sync_file(&self.sync_path).unwrap_or_else(|| SyncFile {
            version: SYNC_SCHEMA_VERSION,
            updated_at: utc_now_iso(),
            books: BTreeMap::new(),
        });

        merged.version = SYNC_SCHEMA_VERSION;
        merged.updated_at = utc_now_iso();

        for key in &self.dirty_books {
            if let Some(entry) = self.state.books.get(key) {
                merged.books.insert(key.clone(), entry.clone());
            }
        }

        self.state = merged.clone();
        if let Err(err) = write_atomic(&self.sync_path, &merged) {
            eprintln!(
                "[blue-pages] Falha ao sincronizar {}: {}",
                self.sync_path.display(),
                err
            );
        }

        self.dirty_books.clear();
        self.last_change_at = None;
    }
}

impl Drop for SyncManager {
    fn drop(&mut self) {
        self.flush_now();
    }
}

pub fn default_sync_path() -> PathBuf {
    let base = BaseDirs::new()
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("daijiro").join("blue_pages_sync.json")
}

/// Normaliza o caminho do livro para caminho absoluto estável (usado na biblioteca e como chave no JSON).
pub fn normalize_book_path(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return strip_windows_verbatim_prefix(canonical);
    }
    if path.is_relative() {
        if let Ok(cwd) = std::env::current_dir() {
            return cwd.join(path);
        }
    }
    path.to_path_buf()
}

fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            if !rest.starts_with("UNC\\") {
                return PathBuf::from(rest);
            }
        }
    }
    path
}

fn book_key(path: &Path) -> String {
    normalize_book_path(path).to_string_lossy().into_owned()
}

fn round_percent(raw: f32) -> f64 {
    ((raw as f64 * 10.0).round() / 10.0).clamp(0.0, 100.0)
}

fn local_today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn utc_now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn load_sync_file(path: &Path) -> Option<SyncFile> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<SyncFile>(&raw).ok()
}

fn write_atomic(target: &Path, data: &SyncFile) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Caminho de sincronização sem diretório pai.".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Falha ao criar diretório {}: {}", parent.display(), e))?;

    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Falha ao serializar JSON: {}", e))?;

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("blue_pages_sync.json");
    let tmp_path = parent.join(format!(".{}.{}.tmp", file_name, std::process::id()));

    {
        let mut file = File::create(&tmp_path)
            .map_err(|e| format!("Falha ao criar temporário {}: {}", tmp_path.display(), e))?;
        if let Err(e) = file.write_all(json.as_bytes()) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Falha ao gravar temporário: {}", e));
        }
        let _ = file.sync_all();
    }

    if let Err(e) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Falha ao renomear {} -> {}: {}",
            tmp_path.display(),
            target.display(),
            e
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BookSyncEntry, SyncFile, SyncManager, SYNC_SCHEMA_VERSION};
    use serde_json::Value;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    struct TempDirGuard {
        root: PathBuf,
    }

    impl TempDirGuard {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let root = std::env::temp_dir().join(format!(
                "blue_pages_sync_test_{}_{}_{}",
                name,
                std::process::id(),
                nanos
            ));
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }

        fn sync_path(&self) -> PathBuf {
            self.root.join("daijiro").join("blue_pages_sync.json")
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn creates_parent_dir_writes_valid_json_contract_and_leaves_no_tmp() {
        let guard = TempDirGuard::new("contract");
        let sync_path = guard.sync_path();
        let book_path = guard.root.join("livro.epub");
        fs::write(&book_path, b"epub").unwrap();

        let mut mgr = SyncManager::with_path_and_debounce(sync_path.clone(), Duration::from_secs(2));
        mgr.on_book_opened_on_date(&book_path, "Título do Livro", 42, 250, 16.84, "2026-12-12");

        assert!(sync_path.exists());
        let raw = fs::read_to_string(&sync_path).unwrap();
        let val: Value = serde_json::from_str(&raw).unwrap();

        assert_eq!(val["version"], SYNC_SCHEMA_VERSION);
        assert!(val["updated_at"].as_str().unwrap().ends_with('Z'));

        let canonical_key = fs::canonicalize(&book_path)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let entry = &val["books"][&canonical_key];
        assert_eq!(entry["title"], "Título do Livro");
        assert_eq!(entry["current_page"], 42);
        assert_eq!(entry["total_pages"], 250);
        assert_eq!(entry["percent"], 16.8);
        assert_eq!(entry["pages_read_today"], 0);
        assert_eq!(entry["last_read_date"], "2026-12-12");

        // Nenhuma sobra .tmp no diretório
        let leftovers: Vec<_> = fs::read_dir(sync_path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn debounces_writes_until_duration_elapsed_or_flushed() {
        let guard = TempDirGuard::new("debounce");
        let sync_path = guard.sync_path();
        let book_path = guard.root.join("doc.pdf");
        fs::write(&book_path, b"pdf").unwrap();

        let mut mgr = SyncManager::with_path_and_debounce(sync_path.clone(), Duration::from_secs(2));
        let t0 = Instant::now();
        mgr.on_book_opened_on_date(&book_path, "Doc PDF", 1, 100, 1.0, "2026-12-12");

        mgr.on_page_changed_at(&book_path, "Doc PDF", 2, 100, 2.0, "2026-12-12", t0);
        assert!(!mgr.flush_if_due_at(t0 + Duration::from_millis(1500)));

        let on_disk_before: SyncFile =
            serde_json::from_str(&fs::read_to_string(&sync_path).unwrap()).unwrap();
        let key = fs::canonicalize(&book_path)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(on_disk_before.books[&key].current_page, 1);

        assert!(mgr.flush_if_due_at(t0 + Duration::from_secs(2)));
        let on_disk_after: SyncFile =
            serde_json::from_str(&fs::read_to_string(&sync_path).unwrap()).unwrap();
        assert_eq!(on_disk_after.books[&key].current_page, 2);
        assert_eq!(on_disk_after.books[&key].pages_read_today, 1);
    }

    #[test]
    fn tracks_pages_read_today_without_double_counting_and_resets_on_new_day() {
        let guard = TempDirGuard::new("daily_count");
        let sync_path = guard.sync_path();
        let book_path = guard.root.join("book.pdf");
        fs::write(&book_path, b"pdf").unwrap();
        let key = fs::canonicalize(&book_path)
            .unwrap()
            .to_string_lossy()
            .into_owned();

        let t0 = Instant::now();
        let mut mgr = SyncManager::with_path_and_debounce(sync_path.clone(), Duration::from_secs(2));
        // Abrir na página 42 não conta 42 páginas lidas.
        mgr.on_book_opened_on_date(&book_path, "Livro", 42, 200, 21.0, "2026-12-12");
        assert_eq!(mgr.state.books[&key].pages_read_today, 0);

        // Avança 42 -> 43 -> 44 (+2)
        mgr.on_page_changed_at(&book_path, "Livro", 43, 200, 21.5, "2026-12-12", t0);
        mgr.on_page_changed_at(&book_path, "Livro", 44, 200, 22.0, "2026-12-12", t0);
        assert_eq!(mgr.state.books[&key].pages_read_today, 2);

        // Volta para 42 e re-avança até 45 (+1 apenas pela página 45)
        mgr.on_page_changed_at(&book_path, "Livro", 42, 200, 21.0, "2026-12-12", t0);
        mgr.on_page_changed_at(&book_path, "Livro", 44, 200, 22.0, "2026-12-12", t0);
        mgr.on_page_changed_at(&book_path, "Livro", 45, 200, 22.5, "2026-12-12", t0);
        assert_eq!(mgr.state.books[&key].pages_read_today, 3);
        mgr.flush_now();

        // Nova sessão no mesmo dia preserva pages_read_today = 3 e soma mais 1
        let mut mgr2 = SyncManager::with_path_and_debounce(sync_path.clone(), Duration::from_secs(2));
        mgr2.on_book_opened_on_date(&book_path, "Livro", 45, 200, 22.5, "2026-12-12");
        assert_eq!(mgr2.state.books[&key].pages_read_today, 3);
        mgr2.on_page_changed_at(&book_path, "Livro", 46, 200, 23.0, "2026-12-12", t0);
        assert_eq!(mgr2.state.books[&key].pages_read_today, 4);

        // Virada de dia zera contador e atualiza last_read_date
        mgr2.on_page_changed_at(&book_path, "Livro", 47, 200, 23.5, "2026-12-13", t0);
        assert_eq!(mgr2.state.books[&key].last_read_date, "2026-12-13");
        assert_eq!(mgr2.state.books[&key].pages_read_today, 1);
    }

    #[test]
    fn preserves_other_books_in_shared_sync_file() {
        let guard = TempDirGuard::new("multi_book");
        let sync_path = guard.sync_path();
        let book_a = guard.root.join("a.epub");
        let book_b = guard.root.join("b.pdf");
        fs::write(&book_a, b"a").unwrap();
        fs::write(&book_b, b"b").unwrap();

        let mut initial = SyncFile {
            version: 1,
            updated_at: "2026-12-12T10:00:00Z".to_string(),
            books: Default::default(),
        };
        let key_a = fs::canonicalize(&book_a)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let key_b = fs::canonicalize(&book_b)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        initial.books.insert(
            key_a.clone(),
            BookSyncEntry {
                title: "Livro A".to_string(),
                current_page: 10,
                total_pages: 100,
                percent: 10.0,
                pages_read_today: 5,
                last_read_date: "2026-12-12".to_string(),
            },
        );
        fs::create_dir_all(sync_path.parent().unwrap()).unwrap();
        fs::write(&sync_path, serde_json::to_string_pretty(&initial).unwrap()).unwrap();

        let mut mgr = SyncManager::with_path_and_debounce(sync_path.clone(), Duration::from_secs(2));
        mgr.on_book_opened_on_date(&book_b, "Livro B", 3, 50, 6.0, "2026-12-12");

        let merged: SyncFile =
            serde_json::from_str(&fs::read_to_string(&sync_path).unwrap()).unwrap();
        assert!(merged.books.contains_key(&key_a));
        assert!(merged.books.contains_key(&key_b));
        assert_eq!(merged.books[&key_a].current_page, 10);
        assert_eq!(merged.books[&key_b].current_page, 3);
    }
}
