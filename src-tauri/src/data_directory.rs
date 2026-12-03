use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde_json::{Map, Value};
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

pub const CONFIG_FILE: &str = "illutag.portable.json";

pub fn database_name(test_mode: bool) -> &'static str {
    if test_mode {
        "illutag.test.sqlite"
    } else {
        "illutag.sqlite"
    }
}

pub fn normalize_windows_path_for_shell(path: &str) -> String {
    if path
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(r"\\?\UNC\"))
    {
        return format!(r"\\{}", &path[8..]);
    }
    path.strip_prefix(r"\\?\").unwrap_or(path).to_string()
}

pub fn display_path(path: &Path) -> String {
    normalize_windows_path_for_shell(&path.to_string_lossy())
}

fn read_config(path: &Path) -> Result<Map<String, Value>, String> {
    match fs::read(path) {
        Ok(bytes) => {
            let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
            serde_json::from_slice(bytes).map_err(|error| format!("无法解析便携配置：{error}"))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(format!("无法读取便携配置：{error}")),
    }
}

fn configured_dir(config: &Map<String, Value>, exe_dir: &Path) -> Result<Option<PathBuf>, String> {
    let value = config.get("dataDir").or_else(|| config.get("data_dir"));
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(path)) if path.trim().is_empty() => Ok(None),
        Some(Value::String(path)) => Ok(Some(exe_dir.join(path.trim()))),
        _ => Err("便携配置中的 dataDir 不是目录路径".into()),
    }
}

fn write_config(path: &Path, config: &Map<String, Value>) -> Result<(), String> {
    static WRITE_ID: AtomicU64 = AtomicU64::new(0);
    let bytes =
        serde_json::to_vec_pretty(config).map_err(|error| format!("无法生成便携配置：{error}"))?;
    let name = format!(
        ".{CONFIG_FILE}.{}-{}.tmp",
        std::process::id(),
        WRITE_ID.fetch_add(1, Ordering::Relaxed)
    );
    let temp = path.with_file_name(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| format!("无法在 EXE 同级目录保存便携配置：{error}"))?;
    let flushed = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = flushed.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|error| format!("无法更新 EXE 同级的 {CONFIG_FILE}：{error}"))
}

pub(crate) fn read_only_database_uri(path: &Path) -> String {
    let normalized = if cfg!(windows) {
        display_path(path).replace('\\', "/")
    } else {
        path.to_string_lossy().into_owned()
    };
    // A leading // belongs to the UNC path, not to the URI authority.
    let mut uri = if normalized.starts_with('/') {
        "file://".to_string()
    } else {
        "file:///".to_string()
    };
    for byte in normalized.bytes() {
        if byte.is_ascii_alphanumeric() || b"/:-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri.push_str("?mode=ro&immutable=1");
    if cfg!(windows) {
        uri.push_str("&vfs=win32-longpath");
    }
    uri
}

fn inspect_database(path: &Path, file_name: &str) -> Result<(), String> {
    #[cfg(windows)]
    let _read_guard = {
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        // Keep the main file stable while SQLite inspects the schema without creating WAL/SHM files.
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .map_err(|error| {
                format!("无法只读检查 {file_name}，请确认该图库未被其他程序占用：{error}")
            })?
    };
    let conn = Connection::open_with_flags(
        read_only_database_uri(path),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|error| format!("无法打开 {file_name}：{error}"))?;
    conn.busy_timeout(Duration::from_millis(1500))
        .map_err(|error| format!("无法检查 {file_name}：{error}"))?;

    let inspect_error = |error: rusqlite::Error| match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
            format!("{file_name} 不是有效的 SQLite 数据库，或文件已损坏")
        }
        _ => format!("无法读取 {file_name}：{error}"),
    };
    let tables = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name IN ('images', 'folders')",
        [], |row| row.get::<_, i64>(0),
    ).map_err(inspect_error)?;
    if tables != 2 {
        let wal = path.with_file_name(format!("{file_name}-wal"));
        if fs::metadata(wal).is_ok_and(|meta| meta.len() > 0) {
            return Err(format!("{file_name} 的图库结构尚未写入主文件，请退出使用该库的程序，再使用已完整保存的数据库"));
        }
        return Err(format!(
            "{file_name} 不是可识别的 illuTag 数据库（缺少图库索引表）"
        ));
    }
    // Require the original library columns, not fields added by later migrations.
    for (table, required) in [
        (
            "folders",
            &["id", "path", "added_at", "last_scanned_at"][..],
        ),
        (
            "images",
            &[
                "id",
                "path",
                "file_name",
                "ext",
                "width",
                "height",
                "file_size",
                "modified_at",
                "imported_at",
                "folder_id",
            ][..],
        ),
    ] {
        let mut columns = conn
            .prepare("SELECT name FROM pragma_table_info(?1)")
            .map_err(inspect_error)?;
        let columns = columns
            .query_map([table], |row| row.get::<_, String>(0))
            .map_err(inspect_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(inspect_error)?;
        if !required
            .iter()
            .all(|column| columns.iter().any(|name| name.eq_ignore_ascii_case(column)))
        {
            return Err(format!(
                "{file_name} 不是可识别的 illuTag 数据库（{table} 表结构不匹配）"
            ));
        }
    }
    Ok(())
}

fn validate_existing_directory(directory: &Path, file_name: &str) -> Result<PathBuf, String> {
    let resolved = directory
        .canonicalize()
        .map_err(|error| format!("无法访问所选目录：{error}"))?;
    if !resolved.is_dir() {
        return Err("所选路径不是目录".into());
    }
    let database = resolved.join(file_name);
    match fs::metadata(&database) {
        Ok(info) if info.is_file() => {}
        Ok(_) => return Err(format!("所选目录中的 {file_name} 不是文件")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(format!(
                "所选目录没有 {file_name}，请选择已有的 illuTag 数据目录"
            ));
        }
        Err(error) => return Err(format!("无法访问 {file_name}：{error}")),
    }
    inspect_database(&database, file_name)?;
    // Check file permissions without creating or truncating the database.
    OpenOptions::new()
        .write(true)
        .open(&database)
        .map_err(|error| format!("{file_name} 无法供应用写入：{error}"))?;
    Ok(resolved)
}

pub fn select_directory(
    exe_dir: &Path,
    current_dir: &Path,
    file_name: &str,
    target: &Path,
) -> Result<Option<PathBuf>, String> {
    if !target.is_absolute() {
        return Err("请选择数据目录的完整路径".into());
    }
    let resolved = target
        .canonicalize()
        .map_err(|error| format!("无法访问所选目录：{error}"))?;
    if current_dir
        .canonicalize()
        .as_ref()
        .is_ok_and(|current| *current == resolved)
    {
        return Ok(None);
    }
    let directory = validate_existing_directory(&resolved, file_name)?;
    let config_path = exe_dir.join(CONFIG_FILE);
    let mut config = read_config(&config_path)?;
    config.remove("data_dir");
    config.insert(
        "dataDir".into(),
        Value::String(directory.to_string_lossy().into_owned()),
    );
    write_config(&config_path, &config)?;
    Ok(Some(directory))
}

pub fn available_legacy_dir(current: &Path, legacy: &Path, file_name: &str) -> Option<PathBuf> {
    let legacy = legacy.canonicalize().ok()?;
    let current = current
        .canonicalize()
        .unwrap_or_else(|_| current.to_path_buf());
    if legacy == current {
        return None;
    }
    validate_existing_directory(&legacy, file_name).ok()
}

pub fn resolve_at_startup(
    exe_dir: Result<PathBuf, String>,
    app_data_dir: PathBuf,
    file_name: &str,
) -> Result<(PathBuf, Option<String>), String> {
    let mut warning = None;
    if let Ok(exe_dir) = &exe_dir {
        match read_config(&exe_dir.join(CONFIG_FILE))
            .and_then(|config| configured_dir(&config, exe_dir))
        {
            Ok(Some(directory)) => match validate_existing_directory(&directory, file_name) {
                Ok(_) => return Ok((directory, None)),
                Err(error) => {
                    warning = Some(format!(
                        "配置的数据目录 {} 不可用：{error}",
                        display_path(&directory)
                    ))
                }
            },
            Ok(None) => {}
            Err(error) => warning = Some(error),
        }
    }

    let mut reasons = Vec::new();
    if let Some(reason) = warning {
        reasons.push(reason);
    }
    let finish = |directory: PathBuf, reasons: &[String]| {
        let warning = (!reasons.is_empty()).then(|| {
            format!(
                "{}。本次使用数据目录：{}",
                reasons.join("；"),
                display_path(&directory)
            )
        });
        Ok((directory, warning))
    };

    let portable = exe_dir.map(|path| path.join("data"));
    if let Ok(directory) = &portable {
        match directory.join(file_name).try_exists() {
            Ok(true) => match validate_existing_directory(directory, file_name) {
                Ok(_) => return finish(directory.clone(), &reasons),
                Err(error) => reasons.push(format!("EXE 同级 data 目录不可用：{error}")),
            },
            Ok(false) => {
                if validate_existing_directory(&app_data_dir, file_name).is_ok() {
                    return finish(app_data_dir, &reasons);
                }
                match fs::create_dir_all(directory) {
                    Ok(()) => return finish(directory.clone(), &reasons),
                    Err(error) => reasons.push(format!("无法创建 EXE 同级 data 目录：{error}")),
                }
            }
            Err(error) => reasons.push(format!("无法检查 EXE 同级 data 目录：{error}")),
        }
    } else if let Err(error) = portable {
        reasons.push(error);
    }

    let fallback = if app_data_dir
        .join(file_name)
        .try_exists()
        .map_err(|error| format!("无法检查系统数据目录：{error}"))?
    {
        validate_existing_directory(&app_data_dir, file_name)
            .map_err(|error| format!("系统数据目录也不可用：{error}"))?;
        app_data_dir
    } else {
        fs::create_dir_all(&app_data_dir)
            .map_err(|error| format!("无法创建系统数据目录：{error}"))?;
        app_data_dir
    };
    finish(fallback, &reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeMap,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture {
        root: PathBuf,
        preserve: bool,
    }

    impl Fixture {
        fn new() -> Self {
            let base = std::env::var_os("ILLUTAG_DATA_DIR_CHECK_ROOT");
            let preserve = base.is_some();
            let root = base
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join(format!(
                    "illutag-data-selection-{}-{}",
                    std::process::id(),
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                ));
            fs::create_dir(&root).unwrap();
            if preserve {
                eprintln!("[data-dir-check] {}", display_path(&root));
            }
            Self { root, preserve }
        }

        fn directory(&self, relative: &str) -> PathBuf {
            let path = self.root.join(relative);
            fs::create_dir_all(&path).unwrap();
            path
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            if !self.preserve {
                let _ = fs::remove_dir_all(&self.root);
            }
        }
    }

    fn make_db(path: &Path, file_name: &str, marker: &str) {
        let conn = Connection::open(path.join(file_name)).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE folders(id INTEGER PRIMARY KEY, path TEXT, added_at INTEGER, last_scanned_at INTEGER);
             CREATE TABLE images(id TEXT PRIMARY KEY, path TEXT, file_name TEXT, ext TEXT, width INTEGER, height INTEGER,
                 file_size INTEGER, modified_at INTEGER, imported_at INTEGER, folder_id INTEGER);
             INSERT INTO folders VALUES (1,'D:/originals',0,NULL);"
        ).unwrap();
        conn.execute(
            "INSERT INTO images VALUES (?1,'D:/originals/keep.png','keep.png','png',8,8,100,0,0,1)",
            [marker],
        )
        .unwrap();
        fs::create_dir(path.join("thumbnails")).unwrap();
        fs::write(path.join("thumbnails/thumb.webp"), marker.as_bytes()).unwrap();
    }

    fn read_marker(path: &Path, file: &str) -> String {
        Connection::open_with_flags(
            read_only_database_uri(&path.join(file)),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .unwrap()
        .query_row("SELECT id FROM images", [], |row| row.get(0))
        .unwrap()
    }

    fn snapshot(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        walkdir::WalkDir::new(path)
            .into_iter()
            .map(Result::unwrap)
            .filter(|entry| entry.file_type().is_file())
            .map(|entry| {
                (
                    entry.path().strip_prefix(path).unwrap().to_path_buf(),
                    fs::read(entry.path()).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn selects_existing_b_without_touching_data_and_resolves_b_on_next_start() {
        let f = Fixture::new();
        let exe = f.directory("app");
        let config_path = exe.join(CONFIG_FILE);
        let a = f.directory("app/data");
        let b = f.directory("independent-B-测试 #100%");
        let legacy = f.directory("unused-AppData");
        let db_name = database_name(false);
        make_db(&a, db_name, "A");
        make_db(&b, db_name, "B");
        fs::write(
            &config_path,
            b"\xef\xbb\xbf{\"data_dir\":\"data\",\"keepMe\":{\"custom\":true}}",
        )
        .unwrap();
        let before_a = snapshot(&a);
        let before_b = snapshot(&b);

        let (current, warning) =
            resolve_at_startup(Ok(exe.clone()), legacy.clone(), db_name).unwrap();
        assert_eq!(current, a);
        assert!(warning.is_none());
        assert_eq!(read_marker(&current, db_name), "A");
        let original_config = fs::read(&config_path).unwrap();
        assert!(select_directory(&exe, &current, db_name, &a)
            .unwrap()
            .is_none());
        assert_eq!(fs::read(&config_path).unwrap(), original_config);
        assert_eq!(
            select_directory(&exe, &current, db_name, &b).unwrap(),
            Some(b.canonicalize().unwrap())
        );
        assert_eq!(read_marker(&current, db_name), "A");
        assert!(snapshot(&a) == before_a, "A directory contents changed");
        assert!(snapshot(&b) == before_b, "B directory contents changed");

        let (next_start, warning) = resolve_at_startup(Ok(exe.clone()), legacy, db_name).unwrap();
        assert_eq!(
            next_start.canonicalize().unwrap(),
            b.canonicalize().unwrap()
        );
        assert!(warning.is_none());
        assert_eq!(read_marker(&next_start, db_name), "B");
        assert!(
            snapshot(&a) == before_a,
            "A directory contents changed after restart"
        );
        assert!(
            snapshot(&b) == before_b,
            "B directory contents changed after restart"
        );
        let selection = read_config(&config_path).unwrap();
        assert!(selection.contains_key("dataDir"));
        assert_eq!(selection["keepMe"]["custom"], Value::Bool(true));
        assert!(!selection.contains_key("data_dir"));
        assert!(select_directory(&exe, &current, db_name, &a)
            .unwrap()
            .is_none());
        assert_eq!(read_config(&config_path).unwrap(), selection);
    }

    #[test]
    fn rejects_wrong_file_names_invalid_sqlite_and_unrelated_tables() {
        let f = Fixture::new();
        let exe = f.directory("app");
        let current = f.directory("app/data");
        let empty = f.directory("empty");
        let bad = f.directory("not-sqlite");
        let unrelated = f.directory("unrelated");
        let unrelated_same_tables = f.directory("same-table-names");
        let db_name = database_name(false);
        let test_db = database_name(true);
        fs::write(bad.join(db_name), b"not a sqlite database").unwrap();
        Connection::open(unrelated.join(db_name))
            .unwrap()
            .execute_batch("CREATE TABLE invoices(id INTEGER PRIMARY KEY)")
            .unwrap();
        Connection::open(unrelated_same_tables.join(db_name))
            .unwrap()
            .execute_batch("CREATE TABLE images(id TEXT); CREATE TABLE folders (id INTEGER);")
            .unwrap();
        assert!(select_directory(&exe, &current, db_name, &empty)
            .unwrap_err()
            .contains("没有"));
        assert!(select_directory(&exe, &current, db_name, &bad)
            .unwrap_err()
            .contains("SQLite"));
        for dir in [&unrelated, &unrelated_same_tables] {
            let before = snapshot(dir);
            assert!(select_directory(&exe, &current, db_name, dir)
                .unwrap_err()
                .contains("不是可识别的 illuTag"));
            assert_eq!(snapshot(dir), before);
        }
        let test_dir = f.directory("test-db-only");
        make_db(&test_dir, test_db, "test");
        assert!(select_directory(&exe, &current, db_name, &test_dir).is_err());
        assert!(select_directory(&exe, &current, test_db, &bad)
            .unwrap_err()
            .contains(test_db));
        assert!(!exe.join(CONFIG_FILE).exists());
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
        assert!(select_directory(&exe, &current, test_db, &test_dir)
            .unwrap()
            .is_some());
    }

    #[test]
    fn falls_back_but_preserves_unavailable_selection_and_only_reports_usable_legacy() {
        let f = Fixture::new();
        let exe = f.directory("app");
        let a = f.directory("app/data");
        let legacy = f.directory("AppData");
        let vanished = f.root.join("gone");
        let db_name = database_name(false);
        make_db(&a, db_name, "portable");
        make_db(&legacy, db_name, "legacy");
        let config_path = exe.join(CONFIG_FILE);
        write_config(
            &config_path,
            &Map::from_iter([("dataDir".to_owned(), Value::String(display_path(&vanished)))]),
        )
        .unwrap();
        let before = fs::read(&config_path).unwrap();
        let (current, warning) =
            resolve_at_startup(Ok(exe.clone()), legacy.clone(), db_name).unwrap();
        assert_eq!(current, a);
        assert!(warning.unwrap().contains("gone"));
        assert!(!vanished.exists());
        assert_eq!(fs::read(&config_path).unwrap(), before);
        assert_eq!(
            available_legacy_dir(&current, &legacy, db_name),
            Some(legacy.canonicalize().unwrap())
        );
        assert!(available_legacy_dir(&legacy, &legacy, db_name).is_none());
        assert!(available_legacy_dir(&current, &legacy, database_name(true)).is_none());

        let uninitialized_exe = f.directory("clean-exe");
        let (active, warning) =
            resolve_at_startup(Ok(uninitialized_exe), legacy.clone(), db_name).unwrap();
        assert_eq!(active, legacy);
        assert!(warning.is_none());
    }

    #[test]
    fn path_display_keeps_unc_and_drive_roots() {
        assert_eq!(
            normalize_windows_path_for_shell(r"\\?\C:\库\数据"),
            r"C:\库\数据"
        );
        assert_eq!(
            normalize_windows_path_for_shell(r"\\?\UNC\host\share\库"),
            r"\\host\share\库"
        );
        assert_eq!(
            normalize_windows_path_for_shell(r"\\?\unc\host\share"),
            r"\\host\share"
        );
        assert_eq!(
            normalize_windows_path_for_shell(r"\\host\share"),
            r"\\host\share"
        );
    }
}
