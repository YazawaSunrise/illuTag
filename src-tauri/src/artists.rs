use super::{
    open_database, read_app_meta_value, write_app_meta_value, AppState, ACTIVE_GALLERY_IMAGE_WHERE,
};
use regex::{Regex, RegexBuilder};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

const CONFIG_KEY: &str = "artistRecognition";
const PRESET: &str = r"^@(?P<handle>[A-Za-z0-9_]+)(?:$|[ \t].*)";
pub(super) const EFFECTIVE_ARTIST_SQL: &str =
    "CASE mode WHEN 'manual' THEN manual_artist_id WHEN 'unknown' THEN NULL ELSE auto_artist_id END";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleRole {
    #[default]
    Source,
    Artist,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ArtistRule {
    pattern: String,
    #[serde(default)]
    role: RuleRole,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ArtistSettings {
    enabled: bool,
    rules: Vec<ArtistRule>,
}

impl Default for ArtistSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            rules: vec![ArtistRule {
                pattern: PRESET.into(),
                role: RuleRole::Source,
            }],
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistAccount {
    id: i64,
    handle: String,
    nickname: Option<String>,
}

#[derive(Serialize)]
pub struct ArtistDetail {
    artist: Option<ArtistAccount>,
    source: Option<ArtistAccount>,
    mode: String,
}

#[derive(Serialize)]
pub struct SampleMatch {
    name: String,
    handle: Option<String>,
    role: Option<RuleRole>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRecognition {
    total: usize,
    matched: usize,
    automatic_artists: usize,
    manual_kept: usize,
    examples: Vec<SampleMatch>,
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

pub(super) fn migrate(conn: &Connection) -> Result<(), String> {
    super::ensure_app_meta_table(conn)?;
    conn.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS artist_accounts (
           id INTEGER PRIMARY KEY,
           platform TEXT NOT NULL,
           handle_key TEXT NOT NULL,
           handle TEXT NOT NULL,
           nickname TEXT,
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
    .map_err(db_error)
}

fn db_error(error: rusqlite::Error) -> String {
    format!("读取或保存画师资料失败：{error}")
}

pub fn valid_handle(handle: &str) -> bool {
    (1..=15).contains(&handle.len())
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

pub(super) struct CompiledRules(Vec<(Regex, RuleRole)>);

fn compile(rules: &[ArtistRule]) -> Result<CompiledRules, String> {
    if rules.len() > 32 {
        return Err("最多可保存 32 条文件名规则".into());
    }
    rules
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
                return Err(error("正则必须包含命名捕获组 (?P<handle>...)"));
            }
            Ok((re, rule.role))
        })
        .collect::<Result<_, _>>()
        .map(CompiledRules)
}

fn recognize<'a>(rules: &CompiledRules, name: &'a str) -> Option<(&'a str, RuleRole)> {
    let name = Path::new(name);
    let stem = name.file_stem()?.to_str()?;
    let handle_char = |c: char| c == '_' || c.is_alphanumeric();
    rules.0.iter().find_map(|(re, role)| {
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
            .then_some((handle, *role))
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

pub fn save_settings(config: ArtistSettings, state: &AppState) -> Result<(), String> {
    compile(&config.rules)?;
    let conn = open_database(&state.database_path)?;
    let data = serde_json::to_string(&config).map_err(|error| error.to_string())?;
    write_app_meta_value(&conn, CONFIG_KEY, &data)
}

pub fn preview_samples(rules: Vec<ArtistRule>, names: String) -> Result<Vec<SampleMatch>, String> {
    let rules = compile(&rules)?;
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
        handle: matched.map(|(handle, _)| handle.to_owned()),
        role: matched.map(|(_, role)| role),
    }
}

pub(super) fn active_rules(conn: &Connection) -> Result<CompiledRules, String> {
    let settings = read_settings(conn)?;
    if !settings.enabled {
        return Ok(CompiledRules(Vec::new()));
    }
    compile(&settings.rules)
}

fn ensure_account(conn: &Connection, handle: &str) -> Result<i64, String> {
    if !valid_handle(handle) {
        return Err("请输入 1 至 15 位英文字母、数字或下划线组成的 X 账号".into());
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
    if let Some((handle, role)) = recognize(rules, name) {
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
        ).map_err(db_error)?;
    } else {
        conn.execute(
            "INSERT INTO image_artist_links (image_id, source_account_id, auto_artist_id) VALUES (?1, ?2, ?3)
             ON CONFLICT(image_id) DO UPDATE SET
               source_account_id = CASE mode WHEN 'auto' THEN excluded.source_account_id
                   ELSE COALESCE(image_artist_links.source_account_id, excluded.source_account_id) END,
               auto_artist_id = excluded.auto_artist_id",
            params![id, source, automatic],
        ).map_err(db_error)?;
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
    let rules = compile(&settings.rules)?;
    let mut result = LibraryRecognition::default();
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
            result.automatic_artists +=
                usize::from(mode == "auto" && matches!(matched, Some((_, RuleRole::Artist))));
            result.manual_kept += usize::from(mode != "auto");
            if result.examples.len() < 12 && matched.is_some() {
                result.examples.push(sample(&rules, &name));
            }
            if apply && (matched.is_some() || had_automatic) {
                update_auto(&tx, &id, matched)?;
            }
        }
    }
    tx.commit().map_err(db_error)?;
    Ok(result)
}

fn account(conn: &Connection, id: Option<i64>) -> Result<Option<ArtistAccount>, String> {
    let Some(id) = id else { return Ok(None) };
    conn.query_row(
        "SELECT id, handle, nickname FROM artist_accounts WHERE id = ?1 AND platform = 'x'",
        [id],
        |r| {
            Ok(ArtistAccount {
                id: r.get(0)?,
                handle: r.get(1)?,
                nickname: r.get(2)?,
            })
        },
    )
    .optional()
    .map_err(db_error)
}

fn read_detail(conn: &Connection, id: &str) -> Result<ArtistDetail, String> {
    let info: Option<(Option<i64>, Option<i64>, String)> = conn.query_row(
        &format!("SELECT {EFFECTIVE_ARTIST_SQL}, source_account_id, mode FROM image_artist_links WHERE image_id = ?1"),
        [id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    ).optional().map_err(db_error)?;
    let (artist, source, mode) = info.unwrap_or((None, None, "auto".into()));
    Ok(ArtistDetail {
        artist: account(conn, artist)?,
        source: account(conn, source)?,
        mode,
    })
}

pub fn detail(id: &str, state: &AppState) -> Result<ArtistDetail, String> {
    read_detail(&open_database(&state.database_path)?, id)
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
    ).map_err(db_error)?;
    if mode == "auto" {
        update_auto(&tx, id, recognize(&compile(&config.rules)?, &name))?;
    }
    let result = read_detail(&tx, id)?;
    tx.commit().map_err(db_error)?;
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

pub(super) fn export_backup(conn: &Connection) -> Result<ArtistBackup, String> {
    let mut accounts = conn
        .prepare("SELECT id, handle, nickname FROM artist_accounts WHERE platform = 'x'")
        .map_err(db_error)?;
    let accounts = accounts
        .query_map([], |row| {
            Ok(ArtistAccount {
                id: row.get(0)?,
                handle: row.get(1)?,
                nickname: row.get(2)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let mut links = conn.prepare(
        "SELECT image_id, source_account_id, auto_artist_id, manual_artist_id, mode FROM image_artist_links
         WHERE mode <> 'auto' OR source_account_id IS NOT NULL OR auto_artist_id IS NOT NULL"
    ).map_err(db_error)?;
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
    }
    for link in &backup.links {
        let lookup = |id: Option<i64>| id.and_then(|id| accounts.get(&id).copied());
        conn.execute(
            "INSERT INTO image_artist_links (image_id, source_account_id, auto_artist_id, manual_artist_id, mode)
             SELECT id, ?2, ?3, ?4, ?5 FROM images WHERE id = ?1
             ON CONFLICT(image_id) DO UPDATE SET
               source_account_id = excluded.source_account_id, auto_artist_id = excluded.auto_artist_id,
               manual_artist_id = excluded.manual_artist_id, mode = excluded.mode",
            params![link.image_id, lookup(link.source), lookup(link.automatic), lookup(link.manual), link.mode],
        ).map_err(db_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{
        add_gallery_folder, list_gallery_image_ids_for_scope, list_gallery_images_page,
    };
    use std::{fs, path::PathBuf};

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

    fn settings_for(role: RuleRole) -> ArtistSettings {
        ArtistSettings {
            enabled: true,
            rules: vec![ArtistRule {
                pattern: PRESET.into(),
                role,
            }],
        }
    }

    #[test]
    fn samples_validate_complete_handles_and_rule_order() {
        assert_eq!(
            x_profile_url("Some_Artist").unwrap(),
            "https://x.com/Some_Artist"
        );
        assert!(x_profile_url("x.com/other").is_err());
        let config = settings_for(RuleRole::Source);
        let rows = preview_samples(config.rules.clone(),
            "@Example_Art cover.png\n@EXAMPLE_ART.jpg\n@abcdefghijklmnop.jpg\n@ok-bad.png\nno-match.png".into()).unwrap();
        assert_eq!(
            rows.iter()
                .map(|row| row.handle.as_deref())
                .collect::<Vec<_>>(),
            [Some("Example_Art"), Some("EXAMPLE_ART"), None, None, None]
        );
        let partial = ArtistRule {
            pattern: r"@(?P<handle>[a-z]+)".into(),
            role: RuleRole::Source,
        };
        let complete = ArtistRule {
            pattern: r"@(?P<handle>[a-z_]+)".into(),
            role: RuleRole::Artist,
        };
        let rules = compile(&[partial, complete]).unwrap();
        assert_eq!(recognize(&rules, "@ok_with_underscore.jpg"), None); // 18 characters
        assert_eq!(
            recognize(&rules, "@ok_under.jpg"),
            Some(("ok_under", RuleRole::Artist))
        );
        assert!(compile(&[ArtistRule {
            pattern: ".*".into(),
            role: RuleRole::Source
        }])
        .is_err());
        assert!(compile(&[ArtistRule {
            pattern: "(".into(),
            role: RuleRole::Source
        }])
        .is_err());
    }

    #[test]
    fn filename_rules_allow_explicit_underscore_delimiters() {
        let rules = compile(&[ArtistRule {
            pattern: r"^[0-9]{8}-[0-9]{6}_(?P<handle>[A-Za-z0-9_]{1,15})_[A-Za-z0-9-]+$".into(),
            role: RuleRole::Artist,
        }])
        .unwrap();
        for (filename, handle) in [
            ("20240530-105019_umberwig_GO0ki6QbQAAvaIl.png", "umberwig"),
            (
                "20240530-105019_under_score_GO0ki6QbQAAvaIl.png",
                "under_score",
            ),
        ] {
            assert_eq!(
                recognize(&rules, filename),
                Some((handle, RuleRole::Artist))
            );
        }
        assert_eq!(
            recognize(&rules, "20240530-105019_abcdefghijklmnop_token.png"),
            None
        );
    }

    #[test]
    fn filename_rules_reject_truncation_at_unconsumed_boundaries() {
        let filename = "20240530-105019_under_score_GO0ki6QbQAAvaIl.png";
        for pattern in [
            r"(?P<handle>under_score)_[A-Za-z0-9-]+$",
            r"^[0-9]{8}-[0-9]{6}_(?P<handle>under_score)",
            r"(?P<handle>under|score)",
        ] {
            let rules = compile(&[ArtistRule {
                pattern: pattern.into(),
                role: RuleRole::Artist,
            }])
            .unwrap();
            assert_eq!(recognize(&rules, filename), None, "{pattern}");
        }
    }

    #[test]
    fn imports_previews_and_preserves_manual_state_and_backup() {
        let fixture = Fixture::new();
        let state = &fixture.1;
        assert!(!settings(state).unwrap().enabled);
        let old = fixture.import("before", "@Art_Name old.png");
        assert!(detail(&old, state).unwrap().source.is_none());
        save_settings(settings_for(RuleRole::Source), state).unwrap();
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
        set_nickname(artist.id, "Local nickname", state).unwrap();
        set_image_artist(&new, "unknown", None, state).unwrap();
        save_settings(settings_for(RuleRole::Artist), state).unwrap();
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
        ensure_account(&conn, "Unrelated").unwrap(); // Force differing numeric IDs.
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
        save_settings(settings_for(RuleRole::Artist), state).unwrap();
        let sample = fixture.import("sample", "@Paged_Art.png");
        let artist = detail(&sample, state).unwrap().artist.unwrap();
        let conn = open_database(&state.database_path).unwrap();
        conn.execute("UPDATE images SET modified_at = 1 WHERE id = ?1", [&sample])
            .unwrap();
        conn.execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<30001)
             INSERT INTO images (id,path,file_name,ext,width,height,file_size,modified_at,imported_at,folder_id)
             SELECT 'fixture-' || i, 'fixture-' || i, 'fixture.png', 'png', 8,8,1,30002+i,1,
             (SELECT MIN(id) FROM folders) FROM n;"
        ).unwrap();
        conn.execute(
            "INSERT INTO image_artist_links (image_id, auto_artist_id)
             SELECT id, ?1 FROM images WHERE id LIKE 'fixture-%' ORDER BY modified_at ASC LIMIT 5001",
            [artist.id],
        ).unwrap();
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
}
