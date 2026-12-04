use super::{
    now_ms, open_database, read_app_meta_value, write_app_meta_value, AppState,
    ACTIVE_GALLERY_IMAGE_WHERE,
};
use regex::{Regex, RegexBuilder};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::Read,
    path::Path,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::Duration,
};

const CONFIG_KEY: &str = "artistRecognition";
pub(super) const DEFAULT_DATETIME_PRESET: &str =
    r"^\d{8}-\d{6}_(?<handle>[A-Za-z0-9_]+)_[A-Za-z0-9-]+$";
pub(super) const EFFECTIVE_ARTIST_SQL: &str =
    "CASE mode WHEN 'manual' THEN manual_artist_id WHEN 'unknown' THEN NULL ELSE auto_artist_id END";

const AVATAR_DIR_NAME: &str = "artist_avatars";
const AVATAR_MAX_DIMENSION: u32 = 256;
const AVATAR_WEBP_QUALITY: f32 = 82.0;
const AVATAR_MAX_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024;
const PROFILE_SYNC_INTERVAL_MS: u64 = 1200;
const PROFILE_SYNC_MAX_CONSECUTIVE_NETWORK_ERRORS: usize = 3;
const FXTWITTER_USER_AGENT: &str = "illuTag/1.0.9 (+https://github.com/YazawaSunrise/illuTag)";

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleRole {
    #[default]
    Source,
    Artist,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ArtistRule {
    pub pattern: String,
    #[serde(default)]
    pub role: RuleRole,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSettings {
    pub enabled: bool,
    pub rules: Vec<ArtistRule>,
    #[serde(default)]
    pub repost_handles: Vec<String>,
    #[serde(default = "default_true")]
    pub auto_sync_profiles: bool,
}

impl Default for ArtistSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            rules: vec![ArtistRule {
                pattern: DEFAULT_DATETIME_PRESET.into(),
                role: RuleRole::Artist,
            }],
            repost_handles: Vec::new(),
            auto_sync_profiles: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistAccount {
    pub id: i64,
    pub handle: String,
    pub nickname: Option<String>,
    #[serde(default)]
    pub remote_name: Option<String>,
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub profile_synced_at: Option<i64>,
    #[serde(default)]
    pub profile_sync_status: Option<String>,
    #[serde(default)]
    pub is_favorite: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDirectoryItem {
    pub account: ArtistAccount,
    pub image_count: usize,
    pub cover_image_path: Option<String>,
    pub cover_thumbnail_path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetail {
    pub artist: Option<ArtistAccount>,
    pub source: Option<ArtistAccount>,
    pub mode: String,
    pub artist_image_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleMatch {
    pub name: String,
    pub handle: Option<String>,
    pub role: Option<RuleRole>,
    pub repost_matched: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRecognition {
    pub total: usize,
    pub matched: usize,
    pub automatic_artists: usize,
    pub unique_artists: usize,
    pub source_only: usize,
    pub manual_kept: usize,
    pub examples: Vec<SampleMatch>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkRepostResult {
    pub config: ArtistSettings,
    pub detail: ArtistDetail,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistProfileSyncStatus {
    pub running: bool,
    pub paused: bool,
    pub pause_reason: Option<String>,
    pub total_artists: usize,
    pub synced_artists: usize,
    pub pending_artists: usize,
    pub last_handle: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshArtistProfileResult {
    pub account: ArtistAccount,
    pub detail: Option<ArtistDetail>,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistBackup {
    accounts: Vec<ArtistAccount>,
    links: Vec<BackupArtistLink>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupArtistLink {
    image_id: String,
    source: Option<i64>,
    automatic: Option<i64>,
    manual: Option<i64>,
    mode: String,
}

type ProfileUpdateCallback = Arc<dyn Fn(&ArtistAccount) + Send + Sync>;

#[derive(Default)]
struct SyncRuntime {
    running: bool,
    paused: bool,
    pause_reason: Option<String>,
    priority_queue: VecDeque<i64>,
    session_failed_ids: HashSet<i64>,
    consecutive_errors: usize,
    last_handle: Option<String>,
    last_error: Option<String>,
}

#[derive(Default)]
pub struct ArtistProfileSyncState {
    runtime: Mutex<SyncRuntime>,
    condvar: Condvar,
    on_updated: Mutex<Option<ProfileUpdateCallback>>,
}

impl ArtistProfileSyncState {
    pub fn set_update_callback(&self, callback: ProfileUpdateCallback) {
        if let Ok(mut guard) = self.on_updated.lock() {
            *guard = Some(callback);
        }
    }

    fn notify_updated(&self, account: &ArtistAccount) {
        let cb = self
            .on_updated
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().cloned());
        if let Some(callback) = cb {
            callback(account);
        }
    }
}

pub(super) fn migrate(conn: &Connection) -> Result<(), String> {
    super::ensure_app_meta_table(conn)?;
    conn.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS artist_accounts (
           id INTEGER PRIMARY KEY,
           platform TEXT NOT NULL,
           handle_key TEXT NOT NULL,
           handle TEXT NOT NULL,
           nickname TEXT,
           remote_name TEXT,
           avatar_file TEXT,
           profile_synced_at INTEGER,
           profile_sync_status TEXT NOT NULL DEFAULT 'none',
           is_favorite INTEGER NOT NULL DEFAULT 0,
           UNIQUE(platform, handle_key)
         );
         CREATE TABLE IF NOT EXISTS image_artist_links (
           image_id TEXT PRIMARY KEY REFERENCES images(id) ON DELETE CASCADE,
           source_account_id INTEGER REFERENCES artist_accounts(id),
           auto_artist_id INTEGER REFERENCES artist_accounts(id),
           manual_artist_id INTEGER REFERENCES artist_accounts(id),
           mode TEXT NOT NULL DEFAULT 'auto' CHECK(mode IN ('auto','manual','unknown'))
         );
         CREATE INDEX IF NOT EXISTS idx_image_effective_artist
           ON image_artist_links(({EFFECTIVE_ARTIST_SQL}), image_id);"
    ))
    .map_err(db_error)?;

    let mut existing_cols = HashSet::new();
    {
        let mut stmt = conn
            .prepare("PRAGMA table_info(artist_accounts)")
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(db_error)?;
        for col in rows {
            existing_cols.insert(col.map_err(db_error)?);
        }
    }

    for (name, alter_sql) in [
        (
            "remote_name",
            "ALTER TABLE artist_accounts ADD COLUMN remote_name TEXT",
        ),
        (
            "avatar_file",
            "ALTER TABLE artist_accounts ADD COLUMN avatar_file TEXT",
        ),
        (
            "profile_synced_at",
            "ALTER TABLE artist_accounts ADD COLUMN profile_synced_at INTEGER",
        ),
        (
            "profile_sync_status",
            "ALTER TABLE artist_accounts ADD COLUMN profile_sync_status TEXT NOT NULL DEFAULT 'none'",
        ),
        (
            "is_favorite",
            "ALTER TABLE artist_accounts ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        if !existing_cols.contains(name) {
            conn.execute(alter_sql, []).map_err(db_error)?;
        }
    }

    Ok(())
}

fn db_error(error: rusqlite::Error) -> String {
    format!("读取或保存画师资料失败：{error}")
}

pub fn valid_handle(handle: &str) -> bool {
    (1..=32).contains(&handle.len())
        && handle
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub fn x_profile_url(handle: &str) -> Result<String, String> {
    if !valid_handle(handle) {
        return Err("无效的 X 账号".into());
    }
    Ok(format!("https://x.com/{handle}"))
}

pub fn normalize_repost_handles(handles: &[String]) -> Result<Vec<String>, String> {
    let mut normalized = Vec::new();
    let mut seen = HashSet::new();
    for raw in handles {
        let trimmed = raw.trim().trim_start_matches('@');
        if trimmed.is_empty() {
            continue;
        }
        if !valid_handle(trimmed) {
            return Err(format!(
                "搬运/来源号“{trimmed}”格式无效，仅支持 1~32 位字母、数字或下划线"
            ));
        }
        let key = trimmed.to_ascii_lowercase();
        if seen.insert(key.clone()) {
            normalized.push(key);
            if normalized.len() > 500 {
                return Err("搬运/来源号名单最多可保存 500 个账号".into());
            }
        }
    }
    Ok(normalized)
}

pub(super) struct CompiledRules {
    rules: Vec<(Regex, RuleRole)>,
    repost_handles: HashSet<String>,
}

fn compile(rules: &[ArtistRule], repost_handles: &[String]) -> Result<CompiledRules, String> {
    if rules.len() > 32 {
        return Err("最多可保存 32 条文件名规则".into());
    }
    let normalized_reposts = normalize_repost_handles(repost_handles)?;
    let compiled = rules
        .iter()
        .enumerate()
        .map(|(index, rule)| {
            let error = |reason: &str| format!("规则 {}：{reason}", index + 1);
            if rule.pattern.len() > 4096 {
                return Err(error("正则表达式过长"));
            }
            let re = RegexBuilder::new(&rule.pattern)
                .size_limit(2 * 1024 * 1024)
                .build()
                .map_err(|err| error(&format!("正则无效（{err}）")))?;
            if !re.capture_names().flatten().any(|name| name == "handle") {
                return Err(error(
                    "正则必须包含命名捕获组 (?<handle>...) 或 (?P<handle>...)",
                ));
            }
            Ok((re, rule.role))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CompiledRules {
        rules: compiled,
        repost_handles: normalized_reposts.into_iter().collect(),
    })
}

fn recognize<'a>(rules: &CompiledRules, name: &'a str) -> Option<(&'a str, RuleRole, bool)> {
    let name = Path::new(name);
    let stem = name.file_stem()?.to_str()?;
    let handle_char = |c: char| c == '_' || c.is_alphanumeric();
    rules.rules.iter().find_map(|(re, role)| {
        re.captures_iter(stem).find_map(|captures| {
            let matched = captures.get(0)?;
            let capture = captures.name("handle")?;
            let handle = capture.as_str();
            // Characters consumed by the rule may be deliberate delimiters.
            (valid_handle(handle)
                && (capture.start() > matched.start()
                    || !stem[..capture.start()]
                        .chars()
                        .next_back()
                        .is_some_and(handle_char))
                && (capture.end() < matched.end()
                    || !stem[capture.end()..]
                        .chars()
                        .next()
                        .is_some_and(handle_char)))
            .then(|| {
                let is_repost = rules.repost_handles.contains(&handle.to_ascii_lowercase());
                let effective_role = if is_repost { RuleRole::Source } else { *role };
                (handle, effective_role, is_repost)
            })
        })
    })
}

fn read_settings(conn: &Connection) -> Result<ArtistSettings, String> {
    match read_app_meta_value(conn, CONFIG_KEY)? {
        Some(settings) => {
            serde_json::from_str(&settings).map_err(|error| format!("读取画师规则失败：{error}"))
        }
        None => Ok(ArtistSettings::default()),
    }
}

pub fn settings(state: &AppState) -> Result<ArtistSettings, String> {
    read_settings(&open_database(&state.database_path)?)
}

fn write_settings_to_conn(conn: &Connection, config: &ArtistSettings) -> Result<(), String> {
    let data = serde_json::to_string(config).map_err(|error| error.to_string())?;
    write_app_meta_value(conn, CONFIG_KEY, &data)
}

pub fn save_settings(mut config: ArtistSettings, state: &AppState) -> Result<ArtistSettings, String> {
    config.repost_handles = normalize_repost_handles(&config.repost_handles)?;
    compile(&config.rules, &config.repost_handles)?;
    let conn = open_database(&state.database_path)?;
    write_settings_to_conn(&conn, &config)?;
    if config.enabled && config.auto_sync_profiles {
        if let Ok(mut rt) = state.artist_profile_sync.runtime.lock() {
            rt.paused = false;
            rt.pause_reason = None;
            rt.consecutive_errors = 0;
            rt.session_failed_ids.clear();
        }
        ensure_profile_sync(state);
    } else {
        state.artist_profile_sync.condvar.notify_all();
    }
    Ok(config)
}

pub fn preview_samples(
    rules: Vec<ArtistRule>,
    repost_handles: Vec<String>,
    names: String,
) -> Result<Vec<SampleMatch>, String> {
    let rules = compile(&rules, &repost_handles)?;
    Ok(names
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .take(100)
        .map(|name| sample(&rules, name))
        .collect())
}

fn sample(rules: &CompiledRules, name: &str) -> SampleMatch {
    let matched = recognize(rules, name);
    SampleMatch {
        name: name.into(),
        handle: matched.map(|(handle, _, _)| handle.to_owned()),
        role: matched.map(|(_, role, _)| role),
        repost_matched: matched.is_some_and(|(_, _, is_repost)| is_repost),
    }
}

pub(super) fn active_rules(conn: &Connection) -> Result<CompiledRules, String> {
    let settings = read_settings(conn)?;
    if !settings.enabled {
        return Ok(CompiledRules {
            rules: Vec::new(),
            repost_handles: HashSet::new(),
        });
    }
    compile(&settings.rules, &settings.repost_handles)
}

fn ensure_account(conn: &Connection, handle: &str) -> Result<i64, String> {
    if !valid_handle(handle) {
        return Err("请输入 1 至 32 位英文字母、数字或下划线组成的 X 账号".into());
    }
    let key = handle.to_ascii_lowercase();
    conn.execute(
        "INSERT OR IGNORE INTO artist_accounts (platform, handle_key, handle) VALUES ('x', ?1, ?2)",
        params![key, handle],
    )
    .map_err(db_error)?;
    conn.query_row(
        "SELECT id FROM artist_accounts WHERE platform = 'x' AND handle_key = ?1",
        [key],
        |row| row.get(0),
    )
    .map_err(db_error)
}

pub(super) fn identify_new(
    conn: &Connection,
    rules: &CompiledRules,
    id: &str,
    name: &str,
) -> Result<(), String> {
    if let Some((handle, role, _)) = recognize(rules, name) {
        update_auto(conn, id, Some((handle, role)))?;
    }
    Ok(())
}

fn update_auto(
    conn: &Connection,
    id: &str,
    recognized: Option<(&str, RuleRole)>,
) -> Result<(), String> {
    let (source, automatic) = match recognized {
        Some((handle, role)) => {
            let account = ensure_account(conn, handle)?;
            (Some(account), (role == RuleRole::Artist).then_some(account))
        }
        None => (None, None),
    };
    if source.is_none() {
        conn.execute(
            "UPDATE image_artist_links SET
               source_account_id = CASE mode WHEN 'auto' THEN NULL ELSE source_account_id END,
               auto_artist_id = NULL WHERE image_id = ?1 AND (source_account_id IS NOT NULL OR auto_artist_id IS NOT NULL)",
            [id],
        )
        .map_err(db_error)?;
    } else {
        conn.execute(
            "INSERT INTO image_artist_links (image_id, source_account_id, auto_artist_id) VALUES (?1, ?2, ?3)
             ON CONFLICT(image_id) DO UPDATE SET
               source_account_id = CASE mode WHEN 'auto' THEN excluded.source_account_id
                   ELSE COALESCE(image_artist_links.source_account_id, excluded.source_account_id) END,
               auto_artist_id = excluded.auto_artist_id",
            params![id, source, automatic],
        )
        .map_err(db_error)?;
    }
    Ok(())
}

pub fn recognize_library(apply: bool, state: &AppState) -> Result<LibraryRecognition, String> {
    let mut conn = open_database(&state.database_path)?;
    let tx = if apply {
        conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
    } else {
        conn.transaction()
    }
    .map_err(db_error)?;
    let settings = read_settings(&tx)?;
    if !settings.enabled {
        return Err("请先开启画师识别".into());
    }
    let rules = compile(&settings.rules, &settings.repost_handles)?;
    let mut result = LibraryRecognition::default();
    let mut unique_artist_keys = HashSet::new();
    {
        let mut stmt = tx
            .prepare(&format!(
                "SELECT i.id, i.file_name, COALESCE(a.mode, 'auto'),
             (a.source_account_id IS NOT NULL OR a.auto_artist_id IS NOT NULL) FROM images i
             LEFT JOIN image_artist_links a ON a.image_id = i.id WHERE {ACTIVE_GALLERY_IMAGE_WHERE}
             AND COALESCE(i.missing, 0) = 0 ORDER BY i.id"
            ))
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            })
            .map_err(db_error)?;
        for row in rows {
            let (id, name, mode, had_automatic) = row.map_err(db_error)?;
            let matched = recognize(&rules, &name);
            result.total += 1;
            result.matched += usize::from(matched.is_some());
            if let Some((handle, role, _)) = matched {
                if role == RuleRole::Artist {
                    if mode == "auto" {
                        result.automatic_artists += 1;
                        unique_artist_keys.insert(handle.to_ascii_lowercase());
                    }
                } else {
                    result.source_only += 1;
                }
            }
            result.manual_kept += usize::from(mode != "auto");
            if result.examples.len() < 12 && matched.is_some() {
                result.examples.push(sample(&rules, &name));
            }
            if apply && (matched.is_some() || had_automatic) {
                update_auto(&tx, &id, matched.map(|(h, r, _)| (h, r)))?;
            }
        }
    }
    result.unique_artists = unique_artist_keys.len();
    tx.commit().map_err(db_error)?;
    if apply && settings.auto_sync_profiles {
        ensure_profile_sync(state);
    }
    Ok(result)
}

fn resolve_avatar_path(data_dir: &Path, avatar_file: Option<&str>) -> Option<String> {
    if data_dir.as_os_str().is_empty() {
        return None;
    }
    let file_name = avatar_file?.trim();
    if file_name.is_empty() {
        return None;
    }
    let full = data_dir.join(AVATAR_DIR_NAME).join(file_name);
    full.is_file().then(|| full.to_string_lossy().into_owned())
}

fn account(
    conn: &Connection,
    data_dir: &Path,
    id: Option<i64>,
) -> Result<Option<ArtistAccount>, String> {
    let Some(id) = id else { return Ok(None) };
    conn.query_row(
        "SELECT id, handle, nickname, remote_name, avatar_file, profile_synced_at, profile_sync_status, COALESCE(is_favorite, 0) != 0
         FROM artist_accounts WHERE id = ?1 AND platform = 'x'",
        [id],
        |r| {
            let avatar_file: Option<String> = r.get(4)?;
            Ok(ArtistAccount {
                id: r.get(0)?,
                handle: r.get(1)?,
                nickname: r.get(2)?,
                remote_name: r.get(3)?,
                avatar_path: resolve_avatar_path(data_dir, avatar_file.as_deref()),
                profile_synced_at: r.get(5)?,
                profile_sync_status: r.get(6)?,
                is_favorite: r.get(7)?,
            })
        },
    )
    .optional()
    .map_err(db_error)
}

fn count_artist_images(conn: &Connection, artist_id: i64) -> Result<usize, String> {
    let count: i64 = conn
        .query_row(
            &format!(
                "SELECT COUNT(*) FROM images i
                 JOIN image_artist_links a ON a.image_id = i.id
                 WHERE {ACTIVE_GALLERY_IMAGE_WHERE}
                   AND COALESCE(i.missing, 0) = 0
                   AND ({EFFECTIVE_ARTIST_SQL}) = ?1"
            ),
            [artist_id],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    Ok(count.max(0) as usize)
}

fn read_detail(conn: &Connection, data_dir: &Path, id: &str) -> Result<ArtistDetail, String> {
    let info: Option<(Option<i64>, Option<i64>, String)> = conn
        .query_row(
            &format!(
                "SELECT {EFFECTIVE_ARTIST_SQL}, source_account_id, mode FROM image_artist_links WHERE image_id = ?1"
            ),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (artist_id, source_id, mode) = info.unwrap_or((None, None, "auto".into()));
    let artist = account(conn, data_dir, artist_id)?;
    let artist_image_count = match artist.as_ref() {
        Some(account) => count_artist_images(conn, account.id)?,
        None => 0,
    };
    Ok(ArtistDetail {
        artist,
        source: account(conn, data_dir, source_id)?,
        mode,
        artist_image_count,
    })
}

pub fn detail(id: &str, state: &AppState) -> Result<ArtistDetail, String> {
    read_detail(&open_database(&state.database_path)?, &state.data_dir, id)
}

pub fn set_image_artist(
    id: &str,
    mode: &str,
    handle: Option<&str>,
    state: &AppState,
) -> Result<ArtistDetail, String> {
    let mut conn = open_database(&state.database_path)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let config = read_settings(&tx)?;
    if !config.enabled {
        return Err("请先开启画师识别".into());
    }
    let name: String = tx
        .query_row("SELECT file_name FROM images WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(db_error)?
        .ok_or("图片已不存在")?;
    let manual = match mode {
        "manual" => {
            let handle = handle.unwrap_or("").trim();
            Some(ensure_account(
                &tx,
                handle.strip_prefix('@').unwrap_or(handle),
            )?)
        }
        "auto" | "unknown" => None,
        _ => return Err("无效的画师设置".into()),
    };
    tx.execute(
        "INSERT INTO image_artist_links (image_id, mode, manual_artist_id) VALUES (?1, ?2, ?3)
         ON CONFLICT(image_id) DO UPDATE SET mode = excluded.mode, manual_artist_id = excluded.manual_artist_id",
        params![id, mode, manual],
    )
    .map_err(db_error)?;
    if mode == "auto" {
        let compiled = compile(&config.rules, &config.repost_handles)?;
        update_auto(&tx, id, recognize(&compiled, &name).map(|(h, r, _)| (h, r)))?;
    }
    let result = read_detail(&tx, &state.data_dir, id)?;
    tx.commit().map_err(db_error)?;
    if config.auto_sync_profiles {
        if let Some(artist) = result.artist.as_ref() {
            if artist.profile_sync_status.as_deref().unwrap_or("none") == "none" {
                prioritize_profile_sync(artist.id, state);
            }
        }
    }
    Ok(result)
}

pub fn set_nickname(id: i64, nickname: &str, state: &AppState) -> Result<(), String> {
    let nickname = nickname.trim();
    if nickname.chars().count() > 80 || nickname.chars().any(char::is_control) {
        return Err("昵称最多 80 个字符，不能换行".into());
    }
    let conn = open_database(&state.database_path)?;
    if !read_settings(&conn)?.enabled {
        return Err("请先开启画师识别".into());
    }
    let rows = conn
        .execute(
            "UPDATE artist_accounts SET nickname = ?2 WHERE id = ?1 AND platform = 'x'",
            params![id, (!nickname.is_empty()).then_some(nickname)],
        )
        .map_err(db_error)?;
    if rows == 0 {
        return Err("画师已不存在".into());
    }
    Ok(())
}

pub fn set_favorite(
    artist_id: i64,
    is_favorite: bool,
    state: &AppState,
) -> Result<ArtistAccount, String> {
    let conn = open_database(&state.database_path)?;
    let rows = conn
        .execute(
            "UPDATE artist_accounts SET is_favorite = ?2 WHERE id = ?1 AND platform = 'x'",
            params![artist_id, if is_favorite { 1 } else { 0 }],
        )
        .map_err(db_error)?;
    if rows == 0 {
        return Err("画师已不存在".into());
    }
    let updated = account(&conn, &state.data_dir, Some(artist_id))?.ok_or("画师已不存在")?;
    state.artist_profile_sync.notify_updated(&updated);
    Ok(updated)
}

pub fn list_directory(state: &AppState) -> Result<Vec<ArtistDirectoryItem>, String> {
    let conn = open_database(&state.database_path)?;
    let avatar_dir = state.data_dir.join(AVATAR_DIR_NAME);
    let existing_avatars: HashSet<String> = fs::read_dir(&avatar_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    let sql = format!(
        "WITH ranked_images AS (
           SELECT
             ({EFFECTIVE_ARTIST_SQL}) AS artist_id,
             i.path AS image_path,
             t.thumb_path AS thumb_path,
             COUNT(*) OVER (PARTITION BY ({EFFECTIVE_ARTIST_SQL})) AS image_count,
             ROW_NUMBER() OVER (
               PARTITION BY ({EFFECTIVE_ARTIST_SQL})
               ORDER BY COALESCE(i.is_favorite, 0) DESC, i.modified_at DESC, i.id ASC
             ) AS rn
           FROM image_artist_links l
           JOIN images i ON i.id = l.image_id
           LEFT JOIN image_thumbnails t ON t.image_id = i.id
           WHERE ({EFFECTIVE_ARTIST_SQL}) IS NOT NULL
             AND {ACTIVE_GALLERY_IMAGE_WHERE}
             AND COALESCE(i.missing, 0) = 0
         )
         SELECT
           aa.id,
           aa.handle,
           aa.nickname,
           aa.remote_name,
           aa.avatar_file,
           aa.profile_synced_at,
           aa.profile_sync_status,
           COALESCE(aa.is_favorite, 0) != 0 AS is_favorite,
           COALESCE(ri.image_count, 0) AS image_count,
           ri.image_path,
           ri.thumb_path
         FROM artist_accounts aa
         LEFT JOIN ranked_images ri ON ri.artist_id = aa.id AND ri.rn = 1
         WHERE aa.platform = 'x'
           AND (COALESCE(ri.image_count, 0) > 0 OR COALESCE(aa.is_favorite, 0) != 0)
         ORDER BY is_favorite DESC, image_count DESC, LOWER(aa.handle) ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(db_error)?;
    let rows = stmt
        .query_map([], |row| {
            let avatar_file: Option<String> = row.get(4)?;
            let count: i64 = row.get(8)?;
            let cover_image_path: Option<String> = row.get(9)?;
            let cover_thumbnail_path: Option<String> = row.get(10)?;
            let avatar_path = avatar_file
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty() && existing_avatars.contains(*name))
                .map(|name| avatar_dir.join(name).to_string_lossy().into_owned());
            Ok(ArtistDirectoryItem {
                account: ArtistAccount {
                    id: row.get(0)?,
                    handle: row.get(1)?,
                    nickname: row.get(2)?,
                    remote_name: row.get(3)?,
                    avatar_path,
                    profile_synced_at: row.get(5)?,
                    profile_sync_status: row.get(6)?,
                    is_favorite: row.get(7)?,
                },
                image_count: count.max(0) as usize,
                cover_image_path,
                cover_thumbnail_path,
            })
        })
        .map_err(db_error)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

pub fn mark_account_as_repost(
    handle: &str,
    image_id: &str,
    state: &AppState,
) -> Result<MarkRepostResult, String> {
    let cleaned = handle.trim().trim_start_matches('@');
    if !valid_handle(cleaned) {
        return Err("无效的 X 账号".into());
    }
    let mut conn = open_database(&state.database_path)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut config = read_settings(&tx)?;
    if !config.enabled {
        return Err("请先开启画师识别".into());
    }
    let image_exists: Option<String> = tx
        .query_row("SELECT id FROM images WHERE id = ?1", [image_id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(db_error)?;
    if image_exists.is_none() {
        return Err("图片已不存在".into());
    }

    let mut next_handles = config.repost_handles.clone();
    next_handles.push(cleaned.to_string());
    config.repost_handles = normalize_repost_handles(&next_handles)?;
    compile(&config.rules, &config.repost_handles)?;
    write_settings_to_conn(&tx, &config)?;

    let account_id = ensure_account(&tx, cleaned)?;
    tx.execute(
        "UPDATE image_artist_links
         SET auto_artist_id = NULL,
             source_account_id = COALESCE(source_account_id, ?1)
         WHERE auto_artist_id = ?1",
        [account_id],
    )
    .map_err(db_error)?;

    tx.execute(
        "INSERT INTO image_artist_links (image_id, source_account_id, auto_artist_id, manual_artist_id, mode)
         VALUES (?1, ?2, NULL, NULL, 'auto')
         ON CONFLICT(image_id) DO UPDATE SET
           source_account_id = COALESCE(image_artist_links.source_account_id, ?2),
           auto_artist_id = CASE WHEN image_artist_links.auto_artist_id = ?2 THEN NULL ELSE image_artist_links.auto_artist_id END,
           manual_artist_id = CASE WHEN image_artist_links.manual_artist_id = ?2 THEN NULL ELSE image_artist_links.manual_artist_id END,
           mode = CASE WHEN image_artist_links.mode = 'manual' AND image_artist_links.manual_artist_id = ?2 THEN 'auto' ELSE image_artist_links.mode END",
        params![image_id, account_id],
    )
    .map_err(db_error)?;

    let detail = read_detail(&tx, &state.data_dir, image_id)?;
    tx.commit().map_err(db_error)?;
    Ok(MarkRepostResult { config, detail })
}

#[derive(Debug, Deserialize)]
struct FxTwitterUserResponse {
    code: Option<i64>,
    message: Option<String>,
    user: Option<FxTwitterUser>,
}

#[derive(Debug, Deserialize)]
struct FxTwitterUser {
    name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug)]
enum FxFetchError {
    NotFound,
    RateLimited,
    Network(String),
}

fn parse_fxtwitter_profile(json_str: &str) -> Result<(Option<String>, Option<String>), FxFetchError> {
    let parsed: FxTwitterUserResponse = serde_json::from_str(json_str)
        .map_err(|err| FxFetchError::Network(format!("解析画师资料响应失败：{err}")))?;
    if matches!(parsed.code, Some(404) | Some(401)) {
        return Err(FxFetchError::NotFound);
    }
    let Some(user) = parsed.user else {
        if let Some(code) = parsed.code {
            if code != 200 {
                return Err(FxFetchError::Network(
                    parsed
                        .message
                        .unwrap_or_else(|| format!("接口返回错误码 {code}")),
                ));
            }
        }
        return Err(FxFetchError::NotFound);
    };
    let remote_name = user
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let avatar_url = user
        .avatar_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok((remote_name, avatar_url))
}

fn upgrade_avatar_url(url: &str) -> Option<String> {
    url.contains("_normal.")
        .then(|| url.replacen("_normal.", "_400x400.", 1))
}

fn build_http_client() -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder().timeout(Duration::from_secs(15));
    #[cfg(target_os = "windows")]
    {
        let has_env_proxy = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
            .iter()
            .any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty()));
        if !has_env_proxy {
            if let Some(proxy_url) = read_windows_system_proxy_url() {
                if let Ok(proxy) = reqwest::Proxy::all(&proxy_url) {
                    builder = builder.proxy(proxy);
                }
            }
        }
    }
    builder
        .build()
        .map_err(|error| format!("创建网络客户端失败：{error}"))
}

#[cfg(target_os = "windows")]
fn parse_windows_proxy_server(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains('=') {
        return Some(if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            format!("http://{trimmed}")
        });
    }
    let mut http_entry = None;
    let mut https_entry = None;
    let mut socks_entry = None;
    for part in trimmed.split(';') {
        let Some((scheme, addr)) = part.split_once('=') else {
            continue;
        };
        let addr = addr.trim();
        if addr.is_empty() {
            continue;
        }
        match scheme.trim().to_ascii_lowercase().as_str() {
            "https" => https_entry = Some(format!("http://{addr}")),
            "http" => http_entry = Some(format!("http://{addr}")),
            "socks" | "socks5" => socks_entry = Some(format!("socks5://{addr}")),
            _ => {}
        }
    }
    https_entry.or(http_entry).or(socks_entry)
}

#[cfg(target_os = "windows")]
fn read_windows_system_proxy_url() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    let enabled_out = std::process::Command::new("reg")
        .args(["query", KEY, "/v", "ProxyEnable"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !enabled_out.status.success() {
        return None;
    }
    let enabled_text = String::from_utf8_lossy(&enabled_out.stdout);
    let enabled = enabled_text
        .lines()
        .any(|line| line.contains("ProxyEnable") && (line.trim_end().ends_with("0x1") || line.trim_end().ends_with(" 1")));
    if !enabled {
        return None;
    }

    let server_out = std::process::Command::new("reg")
        .args(["query", KEY, "/v", "ProxyServer"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !server_out.status.success() {
        return None;
    }
    let server_text = String::from_utf8_lossy(&server_out.stdout);
    let raw_server = server_text
        .lines()
        .find(|line| line.contains("ProxyServer"))
        .and_then(|line| line.split("REG_SZ").nth(1))?;
    parse_windows_proxy_server(raw_server)
}

fn fetch_fxtwitter_profile(
    client: &reqwest::blocking::Client,
    handle: &str,
) -> Result<(Option<String>, Option<String>), FxFetchError> {
    if !valid_handle(handle) {
        return Err(FxFetchError::NotFound);
    }
    let url = format!("https://api.fxtwitter.com/{handle}");
    let response = client
        .get(&url)
        .header("Accept", "application/json")
        .header("User-Agent", FXTWITTER_USER_AGENT)
        .send()
        .map_err(|err| FxFetchError::Network(format!("请求画师资料失败：{err}")))?;

    let status = response.status();
    if status.as_u16() == 404 {
        return Err(FxFetchError::NotFound);
    }
    if status.as_u16() == 429 {
        return Err(FxFetchError::RateLimited);
    }
    if !status.is_success() {
        return Err(FxFetchError::Network(format!(
            "拉取画师资料返回状态 {status}"
        )));
    }
    let body = response
        .text()
        .map_err(|err| FxFetchError::Network(format!("读取画师资料响应失败：{err}")))?;
    parse_fxtwitter_profile(&body)
}

fn encode_avatar_webp(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut img =
        image::load_from_memory(bytes).map_err(|err| format!("解码画师头像失败：{err}"))?;
    if img.width() > AVATAR_MAX_DIMENSION || img.height() > AVATAR_MAX_DIMENSION {
        img = img.resize(
            AVATAR_MAX_DIMENSION,
            AVATAR_MAX_DIMENSION,
            image::imageops::FilterType::Lanczos3,
        );
    }
    let rgba = img.to_rgba8();
    let encoder = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
    Ok(encoder.encode(AVATAR_WEBP_QUALITY).to_vec())
}

fn write_avatar_webp(
    data_dir: &Path,
    account_id: i64,
    webp_bytes: &[u8],
) -> Result<String, String> {
    if data_dir.as_os_str().is_empty() {
        return Err("数据目录未初始化".into());
    }
    let dir = data_dir.join(AVATAR_DIR_NAME);
    fs::create_dir_all(&dir).map_err(|err| format!("创建头像缓存目录失败：{err}"))?;
    let file_name = format!("{account_id}.webp");
    let target = dir.join(&file_name);
    let tmp = dir.join(format!("{account_id}.webp.tmp"));
    fs::write(&tmp, webp_bytes).map_err(|err| format!("写入头像缓存失败：{err}"))?;
    if let Err(err) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存头像缓存失败：{err}"));
    }
    Ok(file_name)
}

fn download_bytes_limited(
    client: &reqwest::blocking::Client,
    url: &str,
) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .header("User-Agent", FXTWITTER_USER_AGENT)
        .send()
        .map_err(|err| format!("下载头像失败：{err}"))?;
    if !response.status().is_success() {
        return Err(format!("下载头像返回状态 {}", response.status()));
    }
    if let Some(len) = response.content_length() {
        if len > AVATAR_MAX_DOWNLOAD_BYTES {
            return Err("头像文件过大".into());
        }
    }
    let mut bytes = Vec::new();
    let mut limited = response.take(AVATAR_MAX_DOWNLOAD_BYTES + 1);
    limited
        .read_to_end(&mut bytes)
        .map_err(|err| format!("读取头像数据失败：{err}"))?;
    if bytes.len() as u64 > AVATAR_MAX_DOWNLOAD_BYTES {
        return Err("头像文件过大".into());
    }
    Ok(bytes)
}

fn download_and_save_avatar(
    client: &reqwest::blocking::Client,
    data_dir: &Path,
    account_id: i64,
    avatar_url: &str,
) -> Result<String, String> {
    let bytes = match upgrade_avatar_url(avatar_url) {
        Some(hd_url) => download_bytes_limited(client, &hd_url)
            .or_else(|_| download_bytes_limited(client, avatar_url))?,
        None => download_bytes_limited(client, avatar_url)?,
    };
    let webp = encode_avatar_webp(&bytes)?;
    write_avatar_webp(data_dir, account_id, &webp)
}

fn save_fetched_profile(
    conn: &Connection,
    data_dir: &Path,
    account_id: i64,
    remote_name: Option<&str>,
    avatar_file: Option<&str>,
    status: &str,
) -> Result<Option<ArtistAccount>, String> {
    let now = now_ms();
    conn.execute(
        "UPDATE artist_accounts
         SET remote_name = COALESCE(?2, remote_name),
             avatar_file = COALESCE(?3, avatar_file),
             profile_synced_at = ?4,
             profile_sync_status = ?5
         WHERE id = ?1 AND platform = 'x'",
        params![account_id, remote_name, avatar_file, now, status],
    )
    .map_err(db_error)?;
    account(conn, data_dir, Some(account_id))
}

fn sync_single_artist_in_db(
    state: &AppState,
    client: &reqwest::blocking::Client,
    account_id: i64,
    handle: &str,
) -> Result<ArtistAccount, FxFetchError> {
    match fetch_fxtwitter_profile(client, handle) {
        Ok((remote_name, avatar_url)) => {
            let avatar_file = avatar_url.and_then(|url| {
                if state.data_dir.as_os_str().is_empty() {
                    None
                } else {
                    download_and_save_avatar(client, &state.data_dir, account_id, &url).ok()
                }
            });
            let conn = open_database(&state.database_path).map_err(FxFetchError::Network)?;
            let updated = save_fetched_profile(
                &conn,
                &state.data_dir,
                account_id,
                remote_name.as_deref(),
                avatar_file.as_deref(),
                "ok",
            )
            .map_err(FxFetchError::Network)?
            .ok_or(FxFetchError::NotFound)?;
            Ok(updated)
        }
        Err(FxFetchError::NotFound) => {
            if let Ok(conn) = open_database(&state.database_path) {
                let _ = save_fetched_profile(
                    &conn,
                    &state.data_dir,
                    account_id,
                    None,
                    None,
                    "not_found",
                );
            }
            Err(FxFetchError::NotFound)
        }
        Err(other) => Err(other),
    }
}

fn query_profile_sync_counts(conn: &Connection) -> Result<(usize, usize), String> {
    let (total, synced): (i64, i64) = conn
        .query_row(
            &format!(
                "SELECT
                   COUNT(DISTINCT aa.id),
                   COUNT(DISTINCT CASE WHEN aa.profile_sync_status IN ('ok', 'not_found') THEN aa.id END)
                 FROM artist_accounts aa
                 JOIN image_artist_links ial ON ({EFFECTIVE_ARTIST_SQL}) = aa.id
                 JOIN images i ON i.id = ial.image_id
                 WHERE aa.platform = 'x'
                   AND {ACTIVE_GALLERY_IMAGE_WHERE}
                   AND COALESCE(i.missing, 0) = 0"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(db_error)?;
    Ok((total.max(0) as usize, synced.max(0) as usize))
}

fn next_pending_artist(
    conn: &Connection,
    priority_queue: &mut VecDeque<i64>,
    session_failed: &HashSet<i64>,
) -> Result<Option<(i64, String)>, String> {
    while let Some(candidate_id) = priority_queue.pop_front() {
        let row: Option<(i64, String)> = conn
            .query_row(
                &format!(
                    "SELECT aa.id, aa.handle
                     FROM artist_accounts aa
                     JOIN image_artist_links ial ON ({EFFECTIVE_ARTIST_SQL}) = aa.id
                     JOIN images i ON i.id = ial.image_id
                     WHERE aa.id = ?1
                       AND aa.platform = 'x'
                       AND aa.profile_sync_status = 'none'
                       AND {ACTIVE_GALLERY_IMAGE_WHERE}
                       AND COALESCE(i.missing, 0) = 0
                     LIMIT 1"
                ),
                [candidate_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_error)?;
        if row.is_some() {
            return Ok(row);
        }
    }

    let mut stmt = conn
        .prepare(&format!(
            "SELECT aa.id, aa.handle, COUNT(*) AS cnt
             FROM artist_accounts aa
             JOIN image_artist_links ial ON ({EFFECTIVE_ARTIST_SQL}) = aa.id
             JOIN images i ON i.id = ial.image_id
             WHERE aa.platform = 'x'
               AND aa.profile_sync_status = 'none'
               AND {ACTIVE_GALLERY_IMAGE_WHERE}
               AND COALESCE(i.missing, 0) = 0
             GROUP BY aa.id
             ORDER BY cnt DESC, aa.id ASC"
        ))
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_error)?;
    for row in rows {
        let (id, handle) = row.map_err(db_error)?;
        if !session_failed.contains(&id) {
            return Ok(Some((id, handle)));
        }
    }
    Ok(None)
}

fn spawn_profile_sync_worker_if_needed(state: &AppState) {
    let sync = &state.artist_profile_sync;
    {
        let Ok(mut rt) = sync.runtime.lock() else {
            return;
        };
        if rt.running || rt.paused {
            return;
        }
        rt.running = true;
    }

    let worker_state = state.clone();
    thread::spawn(move || {
        let client = match build_http_client() {
            Ok(client) => client,
            Err(err) => {
                if let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() {
                    rt.running = false;
                    rt.paused = true;
                    rt.pause_reason = Some(err.clone());
                    rt.last_error = Some(err);
                }
                return;
            }
        };

        loop {
            let should_continue = open_database(&worker_state.database_path)
                .ok()
                .and_then(|conn| read_settings(&conn).ok())
                .is_some_and(|cfg| cfg.enabled && cfg.auto_sync_profiles);
            if !should_continue {
                if let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() {
                    rt.running = false;
                }
                break;
            }

            let next_target = {
                let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() else {
                    break;
                };
                if rt.paused {
                    rt.running = false;
                    break;
                }
                let Ok(conn) = open_database(&worker_state.database_path) else {
                    rt.running = false;
                    break;
                };
                let failed_snapshot = rt.session_failed_ids.clone();
                let target = next_pending_artist(&conn, &mut rt.priority_queue, &failed_snapshot);
                match target {
                    Ok(Some((id, handle))) => {
                        rt.last_handle = Some(handle.clone());
                        Some((id, handle))
                    }
                    Ok(None) => {
                        rt.running = false;
                        None
                    }
                    Err(err) => {
                        rt.last_error = Some(err);
                        rt.running = false;
                        None
                    }
                }
            };

            let Some((artist_id, handle)) = next_target else {
                break;
            };

            match sync_single_artist_in_db(&worker_state, &client, artist_id, &handle) {
                Ok(updated) => {
                    if let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() {
                        rt.consecutive_errors = 0;
                        rt.last_error = None;
                    }
                    worker_state.artist_profile_sync.notify_updated(&updated);
                }
                Err(FxFetchError::NotFound) => {
                    if let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() {
                        rt.consecutive_errors = 0;
                    }
                    if let Ok(conn) = open_database(&worker_state.database_path) {
                        if let Ok(Some(updated)) =
                            account(&conn, &worker_state.data_dir, Some(artist_id))
                        {
                            worker_state.artist_profile_sync.notify_updated(&updated);
                        }
                    }
                }
                Err(FxFetchError::RateLimited) => {
                    if let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() {
                        rt.paused = true;
                        rt.running = false;
                        rt.pause_reason = Some("触发接口限流，已自动暂停，可稍后点击继续".into());
                        rt.last_error = Some("HTTP 429 限流".into());
                    }
                    break;
                }
                Err(FxFetchError::Network(msg)) => {
                    if let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() {
                        rt.session_failed_ids.insert(artist_id);
                        rt.consecutive_errors += 1;
                        rt.last_error = Some(msg);
                        if rt.consecutive_errors >= PROFILE_SYNC_MAX_CONSECUTIVE_NETWORK_ERRORS {
                            rt.paused = true;
                            rt.running = false;
                            rt.pause_reason = Some(
                                "网络连接连续失败，已自动暂停（访问 X 通常需要开启系统代理）".into(),
                            );
                            break;
                        }
                    }
                }
            }

            let Ok(mut rt) = worker_state.artist_profile_sync.runtime.lock() else {
                break;
            };
            if rt.paused {
                rt.running = false;
                break;
            }
            let wait_res = worker_state
                .artist_profile_sync
                .condvar
                .wait_timeout(rt, Duration::from_millis(PROFILE_SYNC_INTERVAL_MS));
            let Ok((rt_after, _)) = wait_res else {
                break;
            };
            if rt_after.paused {
                let mut rt_mut = rt_after;
                rt_mut.running = false;
                break;
            }
        }
    });
}

pub fn ensure_profile_sync(state: &AppState) {
    if state.database_path.as_os_str().is_empty() {
        return;
    }
    let Ok(conn) = open_database(&state.database_path) else {
        return;
    };
    let Ok(cfg) = read_settings(&conn) else {
        return;
    };
    if !cfg.enabled || !cfg.auto_sync_profiles {
        return;
    }
    spawn_profile_sync_worker_if_needed(state);
}

pub fn start_profile_sync(state: &AppState) -> Result<ArtistProfileSyncStatus, String> {
    let cfg = settings(state)?;
    if !cfg.enabled {
        return Err("请先开启画师识别".into());
    }
    if !cfg.auto_sync_profiles {
        return Err("请先开启自动从 X 同步画师资料".into());
    }
    if let Ok(mut rt) = state.artist_profile_sync.runtime.lock() {
        rt.paused = false;
        rt.pause_reason = None;
        rt.consecutive_errors = 0;
        rt.session_failed_ids.clear();
        rt.last_error = None;
    }
    spawn_profile_sync_worker_if_needed(state);
    profile_sync_status(state)
}

pub fn pause_profile_sync(state: &AppState) -> Result<ArtistProfileSyncStatus, String> {
    if let Ok(mut rt) = state.artist_profile_sync.runtime.lock() {
        rt.paused = true;
        rt.pause_reason = Some("已手动暂停".into());
    }
    state.artist_profile_sync.condvar.notify_all();
    profile_sync_status(state)
}

pub fn prioritize_profile_sync(artist_id: i64, state: &AppState) {
    if let Ok(mut rt) = state.artist_profile_sync.runtime.lock() {
        rt.session_failed_ids.remove(&artist_id);
        rt.priority_queue.retain(|&id| id != artist_id);
        rt.priority_queue.push_front(artist_id);
    }
    ensure_profile_sync(state);
}

pub fn profile_sync_status(state: &AppState) -> Result<ArtistProfileSyncStatus, String> {
    let conn = open_database(&state.database_path)?;
    let (total_artists, synced_artists) = query_profile_sync_counts(&conn)?;
    let pending_artists = total_artists.saturating_sub(synced_artists);
    let rt = state
        .artist_profile_sync
        .runtime
        .lock()
        .map_err(|_| "同步状态被占用".to_string())?;
    Ok(ArtistProfileSyncStatus {
        running: rt.running,
        paused: rt.paused,
        pause_reason: rt.pause_reason.clone(),
        total_artists,
        synced_artists,
        pending_artists,
        last_handle: rt.last_handle.clone(),
        last_error: rt.last_error.clone(),
    })
}

pub fn refresh_artist_profile(
    artist_id: i64,
    image_id: Option<&str>,
    state: &AppState,
) -> Result<RefreshArtistProfileResult, String> {
    let conn = open_database(&state.database_path)?;
    if !read_settings(&conn)?.enabled {
        return Err("请先开启画师识别".into());
    }
    let existing = account(&conn, &state.data_dir, Some(artist_id))?.ok_or("画师已不存在")?;
    drop(conn);

    let client = build_http_client()?;
    let updated = match sync_single_artist_in_db(state, &client, artist_id, &existing.handle) {
        Ok(acc) => acc,
        Err(FxFetchError::NotFound) => {
            let conn = open_database(&state.database_path)?;
            account(&conn, &state.data_dir, Some(artist_id))?.ok_or("画师已不存在")?
        }
        Err(FxFetchError::RateLimited) => {
            return Err("请求过于频繁（429），请稍后再试".into());
        }
        Err(FxFetchError::Network(err)) => return Err(err),
    };

    state.artist_profile_sync.notify_updated(&updated);
    let detail = match image_id {
        Some(img_id) => Some(detail(img_id, state)?),
        None => None,
    };
    Ok(RefreshArtistProfileResult {
        account: updated,
        detail,
    })
}

pub(super) fn export_backup(conn: &Connection) -> Result<ArtistBackup, String> {
    let mut accounts = conn
        .prepare("SELECT id, handle, nickname, remote_name, COALESCE(is_favorite, 0) != 0 FROM artist_accounts WHERE platform = 'x'")
        .map_err(db_error)?;
    let accounts = accounts
        .query_map([], |row| {
            Ok(ArtistAccount {
                id: row.get(0)?,
                handle: row.get(1)?,
                nickname: row.get(2)?,
                remote_name: row.get(3)?,
                avatar_path: None,
                profile_synced_at: None,
                profile_sync_status: None,
                is_favorite: row.get(4)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let mut links = conn
        .prepare(
            "SELECT image_id, source_account_id, auto_artist_id, manual_artist_id, mode FROM image_artist_links
             WHERE mode <> 'auto' OR source_account_id IS NOT NULL OR auto_artist_id IS NOT NULL",
        )
        .map_err(db_error)?;
    let links = links
        .query_map([], |row| {
            Ok(BackupArtistLink {
                image_id: row.get(0)?,
                source: row.get(1)?,
                automatic: row.get(2)?,
                manual: row.get(3)?,
                mode: row.get(4)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    Ok(ArtistBackup { accounts, links })
}

pub(super) fn import_backup(conn: &Connection, backup: &ArtistBackup) -> Result<(), String> {
    let mut accounts = HashMap::new();
    for existing in &backup.accounts {
        let id = ensure_account(conn, &existing.handle)?;
        accounts.insert(existing.id, id);
        if let Some(nickname) = &existing.nickname {
            conn.execute(
                "UPDATE artist_accounts SET nickname = ?2 WHERE id = ?1",
                params![id, nickname],
            )
            .map_err(db_error)?;
        }
        if let Some(remote_name) = &existing.remote_name {
            conn.execute(
                "UPDATE artist_accounts SET remote_name = COALESCE(NULLIF(remote_name, ''), ?2) WHERE id = ?1",
                params![id, remote_name],
            )
            .map_err(db_error)?;
        }
        if existing.is_favorite {
            conn.execute(
                "UPDATE artist_accounts SET is_favorite = 1 WHERE id = ?1",
                [id],
            )
            .map_err(db_error)?;
        }
    }
    for link in &backup.links {
        let lookup = |id: Option<i64>| id.and_then(|id| accounts.get(&id).copied());
        conn.execute(
            "INSERT INTO image_artist_links (image_id, source_account_id, auto_artist_id, manual_artist_id, mode)
             SELECT id, ?2, ?3, ?4, ?5 FROM images WHERE id = ?1
             ON CONFLICT(image_id) DO UPDATE SET
               source_account_id = excluded.source_account_id, auto_artist_id = excluded.auto_artist_id,
               manual_artist_id = excluded.manual_artist_id, mode = excluded.mode",
            params![
                link.image_id,
                lookup(link.source),
                lookup(link.automatic),
                lookup(link.manual),
                link.mode
            ],
        )
        .map_err(db_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{
        add_gallery_folder, list_gallery_image_ids_for_scope, list_gallery_images_page,
    };
    use std::{fs, io::Cursor, path::PathBuf};

    struct Fixture(PathBuf, AppState);

    impl Fixture {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "illutag-artists-{}-{}-{}",
                std::process::id(),
                super::super::now_ms(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            let state = AppState {
                database_path: dir.join("test.sqlite"),
                data_dir: dir.clone(),
                ..AppState::default()
            };
            Self(dir, state)
        }

        fn import(&self, dir: &str, name: &str) -> String {
            let dir = self.0.join(dir);
            fs::create_dir_all(&dir).unwrap();
            image::RgbImage::new(8, 8).save(dir.join(name)).unwrap();
            add_gallery_folder(dir.to_str().unwrap().to_owned(), &self.1)
                .unwrap()
                .images
                .into_iter()
                .find(|image| image.file_name == name)
                .unwrap()
                .id
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn settings_for(pattern: &str, role: RuleRole, repost_handles: Vec<&str>) -> ArtistSettings {
        ArtistSettings {
            enabled: true,
            rules: vec![ArtistRule {
                pattern: pattern.into(),
                role,
            }],
            repost_handles: repost_handles.into_iter().map(str::to_string).collect(),
            auto_sync_profiles: false,
        }
    }

    #[test]
    fn recognizes_user_datetime_filenames_with_underscores_and_both_capture_syntaxes() {
        assert_eq!(
            x_profile_url("Some_Artist").unwrap(),
            "https://x.com/Some_Artist"
        );
        assert!(x_profile_url("x.com/other").is_err());

        for syntax in [
            DEFAULT_DATETIME_PRESET,
            r"^\d{8}-\d{6}_(?P<handle>[A-Za-z0-9_]+)_[A-Za-z0-9-]+$",
        ] {
            let rules = compile(
                &[ArtistRule {
                    pattern: syntax.into(),
                    role: RuleRole::Artist,
                }],
                &[],
            )
            .unwrap();
            assert_eq!(
                recognize(&rules, "20261121-121040_totomoto_illust_HXpdwAUa8AAnobx.jpg"),
                Some(("totomoto_illust", RuleRole::Artist, false))
            );
            assert_eq!(
                recognize(&rules, "20261121-110019_tetosigure_HXo5ExsagAE3Ta3.png"),
                Some(("tetosigure", RuleRole::Artist, false))
            );
        }
    }

    #[test]
    fn repost_handles_downgrade_matched_accounts_to_source() {
        let samples = preview_samples(
            vec![ArtistRule {
                pattern: DEFAULT_DATETIME_PRESET.into(),
                role: RuleRole::Artist,
            }],
            vec!["@Anime_Repost_Bot".into()],
            "20261121-121040_totomoto_illust_HXpdwAUa8AAnobx.jpg\n20261121-130500_anime_repost_bot_HX99x88y77z.jpg\nno-match.png".into(),
        )
        .unwrap();
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[0].handle.as_deref(), Some("totomoto_illust"));
        assert_eq!(samples[0].role, Some(RuleRole::Artist));
        assert!(!samples[0].repost_matched);

        assert_eq!(samples[1].handle.as_deref(), Some("anime_repost_bot"));
        assert_eq!(samples[1].role, Some(RuleRole::Source));
        assert!(samples[1].repost_matched);

        assert_eq!(samples[2].handle, None);
        assert_eq!(samples[2].role, None);
    }

    #[test]
    fn filename_rules_reject_truncation_at_unconsumed_boundaries() {
        let filename = "20240530-105019_under_score_GO0ki6QbQAAvaIl.png";
        for pattern in [
            r"(?<handle>under_score)_[A-Za-z0-9-]+$",
            r"^[0-9]{8}-[0-9]{6}_(?<handle>under_score)",
            r"(?<handle>under|score)",
        ] {
            let rules = compile(
                &[ArtistRule {
                    pattern: pattern.into(),
                    role: RuleRole::Artist,
                }],
                &[],
            )
            .unwrap();
            assert_eq!(recognize(&rules, filename), None, "{pattern}");
        }
    }

    #[test]
    fn mark_account_as_repost_updates_settings_and_downgrades_existing_images() {
        let fixture = Fixture::new();
        let state = &fixture.1;
        save_settings(
            settings_for(DEFAULT_DATETIME_PRESET, RuleRole::Artist, vec![]),
            state,
        )
        .unwrap();
        let img1 = fixture.import("x", "20261121-130500_anime_repost_bot_HX99x88y77z.jpg");
        let img2 = fixture.import("x", "20261121-130600_anime_repost_bot_HX88x77y66z.jpg");
        let img3 = fixture.import("x", "20261121-121040_totomoto_illust_HXpdwAUa8AAnobx.jpg");

        let d1 = detail(&img1, state).unwrap();
        assert_eq!(d1.artist.as_ref().unwrap().handle, "anime_repost_bot");
        assert_eq!(d1.artist_image_count, 2);

        let res = mark_account_as_repost("anime_repost_bot", &img1, state).unwrap();
        assert_eq!(res.config.repost_handles, vec!["anime_repost_bot"]);
        assert!(res.detail.artist.is_none());
        assert_eq!(res.detail.source.unwrap().handle, "anime_repost_bot");
        assert_eq!(res.detail.artist_image_count, 0);

        let d2 = detail(&img2, state).unwrap();
        assert!(d2.artist.is_none());
        assert_eq!(d2.source.unwrap().handle, "anime_repost_bot");

        let d3 = detail(&img3, state).unwrap();
        assert_eq!(d3.artist.unwrap().handle, "totomoto_illust");
        assert_eq!(d3.artist_image_count, 1);
    }

    #[test]
    fn parses_fxtwitter_profile_upgrades_avatar_and_resizes_webp() {
        let payload = r#"{
            "code": 200,
            "message": "OK",
            "user": {
                "screen_name": "tetosigure",
                "name": "しぐれてと",
                "avatar_url": "https://pbs.twimg.com/profile_images/1936171403323031552/j5k5Fn24_normal.jpg"
            }
        }"#;
        let (name, avatar_url) = parse_fxtwitter_profile(payload).unwrap();
        assert_eq!(name.as_deref(), Some("しぐれてと"));
        let avatar_url = avatar_url.unwrap();
        assert_eq!(
            upgrade_avatar_url(&avatar_url).as_deref(),
            Some("https://pbs.twimg.com/profile_images/1936171403323031552/j5k5Fn24_400x400.jpg")
        );
        assert!(matches!(
            parse_fxtwitter_profile(r#"{"code":404,"message":"User not found"}"#),
            Err(FxFetchError::NotFound)
        ));

        let large = image::DynamicImage::ImageRgb8(image::RgbImage::new(512, 512));
        let mut png_bytes = Vec::new();
        large
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();
        let webp_bytes = encode_avatar_webp(&png_bytes).unwrap();
        let decoded = image::load_from_memory(&webp_bytes).unwrap();
        assert!(decoded.width() <= AVATAR_MAX_DIMENSION);
        assert!(decoded.height() <= AVATAR_MAX_DIMENSION);
        assert_eq!(decoded.width(), 256);
    }

    #[test]
    fn migrates_legacy_artist_table_and_protects_manual_nickname_and_counts() {
        let fixture = Fixture::new();
        let state = &fixture.1;

        // Simulate legacy table without the 4 new profile columns.
        {
            let conn = Connection::open(&state.database_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS app_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE artist_accounts (
                   id INTEGER PRIMARY KEY,
                   platform TEXT NOT NULL,
                   handle_key TEXT NOT NULL,
                   handle TEXT NOT NULL,
                   nickname TEXT,
                   UNIQUE(platform, handle_key)
                 );
                 CREATE TABLE images (
                   id TEXT PRIMARY KEY,
                   path TEXT NOT NULL,
                   file_name TEXT NOT NULL,
                   ext TEXT NOT NULL,
                   width INTEGER NOT NULL,
                   height INTEGER NOT NULL,
                   file_size INTEGER NOT NULL,
                   modified_at INTEGER NOT NULL,
                   imported_at INTEGER NOT NULL,
                   folder_id INTEGER NOT NULL,
                   source TEXT DEFAULT 'library',
                   trashed INTEGER DEFAULT 0,
                   missing INTEGER DEFAULT 0
                 );
                 CREATE TABLE image_artist_links (
                   image_id TEXT PRIMARY KEY,
                   source_account_id INTEGER,
                   auto_artist_id INTEGER,
                   manual_artist_id INTEGER,
                   mode TEXT NOT NULL DEFAULT 'auto'
                 );",
            )
            .unwrap();
            migrate(&conn).unwrap();
            let mut cols = HashSet::new();
            let mut stmt = conn.prepare("PRAGMA table_info(artist_accounts)").unwrap();
            for name in stmt
                .query_map([], |r| r.get::<_, String>(1))
                .unwrap()
                .flatten()
            {
                cols.insert(name);
            }
            assert!(cols.contains("remote_name"));
            assert!(cols.contains("avatar_file"));
            assert!(cols.contains("profile_synced_at"));
            assert!(cols.contains("profile_sync_status"));
        }

        // Now test real DB isolation on a fresh fixture.
        let fx2 = Fixture::new();
        let st2 = &fx2.1;
        save_settings(
            settings_for(DEFAULT_DATETIME_PRESET, RuleRole::Artist, vec!["repost_acc"]),
            st2,
        )
        .unwrap();
        let img_artist = fx2.import("a", "20261121-121040_totomoto_illust_HXpdwAUa8AAnobx.jpg");
        let _img_repost = fx2.import("a", "20261121-121041_repost_acc_HXpdwAUa8AAnoby.jpg");

        let status_before = profile_sync_status(st2).unwrap();
        assert_eq!(status_before.total_artists, 1);
        assert_eq!(status_before.synced_artists, 0);
        assert_eq!(status_before.pending_artists, 1);

        let artist_id = detail(&img_artist, st2).unwrap().artist.unwrap().id;
        set_nickname(artist_id, "我的中文备注", st2).unwrap();

        let webp = encode_avatar_webp(
            &fs::read(
                fx2.0
                    .join("a")
                    .join("20261121-121040_totomoto_illust_HXpdwAUa8AAnobx.jpg"),
            )
            .unwrap(),
        )
        .unwrap();
        let avatar_file = write_avatar_webp(&st2.data_dir, artist_id, &webp).unwrap();
        let conn = open_database(&st2.database_path).unwrap();
        let saved = save_fetched_profile(
            &conn,
            &st2.data_dir,
            artist_id,
            Some("X Official Name"),
            Some(&avatar_file),
            "ok",
        )
        .unwrap()
        .unwrap();

        assert_eq!(saved.nickname.as_deref(), Some("我的中文备注"));
        assert_eq!(saved.remote_name.as_deref(), Some("X Official Name"));
        assert!(saved.avatar_path.as_deref().is_some_and(|p| Path::new(p).is_file()));
        assert_eq!(saved.profile_sync_status.as_deref(), Some("ok"));

        let status_after = profile_sync_status(st2).unwrap();
        assert_eq!(status_after.total_artists, 1);
        assert_eq!(status_after.synced_artists, 1);
        assert_eq!(status_after.pending_artists, 0);
    }

    #[test]
    fn imports_previews_and_preserves_manual_state_and_backup() {
        let fixture = Fixture::new();
        let state = &fixture.1;
        assert!(!settings(state).unwrap().enabled);
        let at_pattern = r"^@(?<handle>[A-Za-z0-9_]+)(?:$|[ \t].*)";
        let old = fixture.import("before", "@Art_Name old.png");
        assert!(detail(&old, state).unwrap().source.is_none());
        save_settings(settings_for(at_pattern, RuleRole::Source, vec![]), state).unwrap();
        let new = fixture.import("after", "@ART_NAME new.png");
        let from_new = detail(&new, state).unwrap();
        assert!(from_new.artist.is_none());
        let source = from_new.source.unwrap();
        assert_eq!(recognize_library(false, state).unwrap().matched, 2);
        assert!(detail(&old, state).unwrap().source.is_none());
        recognize_library(true, state).unwrap();
        assert_eq!(detail(&old, state).unwrap().source.unwrap().id, source.id);

        let edited = set_image_artist(&old, "manual", Some("Other_Art"), state).unwrap();
        let artist = edited.artist.unwrap();
        assert_eq!(edited.source.unwrap().id, source.id);
        assert_eq!(edited.artist_image_count, 1);
        set_nickname(artist.id, "Local nickname", state).unwrap();
        set_image_artist(&new, "unknown", None, state).unwrap();
        save_settings(settings_for(at_pattern, RuleRole::Artist, vec![]), state).unwrap();
        assert_eq!(recognize_library(true, state).unwrap().manual_kept, 2);
        assert_eq!(detail(&old, state).unwrap().artist.unwrap().id, artist.id);
        assert!(detail(&new, state).unwrap().artist.is_none());
        assert_eq!(
            set_image_artist(&new, "auto", None, state)
                .unwrap()
                .artist
                .unwrap()
                .id,
            source.id
        );

        let reopened = AppState {
            database_path: state.database_path.clone(),
            data_dir: state.data_dir.clone(),
            ..AppState::default()
        };
        assert_eq!(
            detail(&old, &reopened)
                .unwrap()
                .artist
                .unwrap()
                .nickname
                .as_deref(),
            Some("Local nickname")
        );
        save_settings(ArtistSettings::default(), &reopened).unwrap();
        let disabled = fixture.import("disabled", "@Ignored.png");
        assert!(detail(&disabled, state).unwrap().source.is_none());
        assert_eq!(detail(&old, state).unwrap().artist.unwrap().id, artist.id);
        let conn = open_database(&state.database_path).unwrap();
        let backup = export_backup(&conn).unwrap();
        conn.execute("DELETE FROM image_artist_links", []).unwrap();
        conn.execute("DELETE FROM artist_accounts", []).unwrap();
        ensure_account(&conn, "Unrelated").unwrap();
        import_backup(&conn, &backup).unwrap();
        assert_eq!(
            detail(&old, state).unwrap().artist.unwrap().handle,
            "Other_Art"
        );
        assert_eq!(
            detail(&old, state).unwrap().source.unwrap().handle,
            "ART_NAME"
        );
    }

    #[test]
    fn artist_scope_reaches_images_past_the_first_gallery_page() {
        let fixture = Fixture::new();
        let state = &fixture.1;
        save_settings(
            settings_for(
                r"^@(?<handle>[A-Za-z0-9_]+)(?:$|[ \t].*)",
                RuleRole::Artist,
                vec![],
            ),
            state,
        )
        .unwrap();
        let sample = fixture.import("sample", "@Paged_Art.png");
        let artist = detail(&sample, state).unwrap().artist.unwrap();
        let conn = open_database(&state.database_path).unwrap();
        conn.execute("UPDATE images SET modified_at = 1 WHERE id = ?1", [&sample])
            .unwrap();
        conn.execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<30001)
             INSERT INTO images (id,path,file_name,ext,width,height,file_size,modified_at,imported_at,folder_id)
             SELECT 'fixture-' || i, 'fixture-' || i, 'fixture.png', 'png', 8,8,1,30002+i,1,
             (SELECT MIN(id) FROM folders) FROM n;",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO image_artist_links (image_id, auto_artist_id)
             SELECT id, ?1 FROM images WHERE id LIKE 'fixture-%' ORDER BY modified_at ASC LIMIT 5001",
            [artist.id],
        )
        .unwrap();
        let scope = format!("artist:{}", artist.id);
        let first = list_gallery_images_page(scope.clone(), None, None, 0, 5000, state).unwrap();
        let later = list_gallery_images_page(scope.clone(), None, None, 5000, 5000, state).unwrap();
        assert_eq!(first.total_image_count, 5002);
        assert_eq!(first.images.len(), 5000);
        assert_eq!(later.images.len(), 2);
        assert!(later.images.iter().any(|entry| entry.id == sample));
        assert_eq!(
            list_gallery_image_ids_for_scope(scope, None, None, state)
                .unwrap()
                .len(),
            5002
        );
    }

    #[test]
    fn lists_artist_directory_and_filters_favorite_artists_scope() {
        let fixture = Fixture::new();
        let state = &fixture.1;
        save_settings(
            settings_for(
                r"^@(?<handle>[A-Za-z0-9_]+)(?:$|[ \t].*)",
                RuleRole::Artist,
                vec![],
            ),
            state,
        )
        .unwrap();
        let alpha_img = fixture.import("alpha-1", "@Alpha_Art.png");
        let beta_img = fixture.import("beta-1", "@Beta_Art.png");
        let alpha = detail(&alpha_img, state).unwrap().artist.unwrap();
        let beta = detail(&beta_img, state).unwrap().artist.unwrap();

        let dir_before = list_directory(state).unwrap();
        assert_eq!(dir_before.len(), 2);
        assert!(!dir_before[0].account.is_favorite);
        assert!(dir_before.iter().all(|item| item.image_count == 1));
        assert!(dir_before
            .iter()
            .all(|item| item.cover_image_path.is_some()));

        let fav_beta = set_favorite(beta.id, true, state).unwrap();
        assert!(fav_beta.is_favorite);

        let dir_after = list_directory(state).unwrap();
        assert_eq!(dir_after[0].account.id, beta.id);
        assert!(dir_after[0].account.is_favorite);
        assert!(!dir_after[1].account.is_favorite);

        let fav_page =
            list_gallery_images_page("favorite_artists".into(), None, None, 0, 50, state).unwrap();
        assert_eq!(fav_page.total_image_count, 1);
        assert_eq!(fav_page.images.len(), 1);
        assert_eq!(fav_page.images[0].id, beta_img);
        assert_ne!(fav_page.images[0].id, alpha_img);
        assert_eq!(
            list_gallery_image_ids_for_scope("favorite_artists".into(), None, None, state).unwrap(),
            vec![beta_img]
        );
        assert!(alpha.id != beta.id);
    }
}
