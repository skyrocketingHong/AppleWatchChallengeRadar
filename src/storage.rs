use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use sha2::{Digest, Sha256};

use crate::model::{Challenge, SourceRecord};

pub fn open(directory: &Path) -> Result<Connection> {
    std::fs::create_dir_all(directory)?;
    let db = Connection::open(directory.join("challenges.db"))?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.execute_batch(include_str!("schema.sql"))?;
    Ok(db)
}

pub fn read_only(directory: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(
        directory.join("challenges.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    db.busy_timeout(Duration::from_secs(5))?;
    Ok(db)
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Micros, false)
}

pub fn state(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT value FROM system_state WHERE key=?1",
            [key],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

pub fn set_state(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute("INSERT INTO system_state(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key,value])?;
    Ok(())
}

pub struct StoredAsset {
    pub source: String,
    pub identifier: String,
    pub content_type: String,
    pub canonical_id: Option<String>,
    pub fingerprint: Option<String>,
    pub normalized_json: Option<String>,
    pub active: bool,
}

pub fn assets(db: &Connection) -> Result<Vec<StoredAsset>> {
    let mut statement = db.prepare("SELECT source, coalesce(source_identifier,''), coalesce(content_type,'Definition'), canonical_id, sha1, raw_metadata, active_in_catalog FROM source_assets")?;
    Ok(statement
        .query_map([], |row| {
            Ok(StoredAsset {
                source: row.get(0)?,
                identifier: row.get(1)?,
                content_type: row.get(2)?,
                canonical_id: row.get(3)?,
                fingerprint: row.get(4)?,
                normalized_json: row.get(5)?,
                active: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn save_asset(
    db: &Connection,
    source: &str,
    asset_type: &str,
    challenge: &Challenge,
    record: &SourceRecord,
    now: &str,
) -> Result<()> {
    let normalized = serde_json::to_string(challenge)?;
    db.execute("INSERT INTO source_assets (
        source, asset_type, source_identifier, canonical_id, content_type, content_version,
        compatibility_version, sha1, relative_path, download_url, raw_metadata, first_seen, last_seen, active_in_catalog
    ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12,1)
    ON CONFLICT(source, source_identifier, content_type) DO UPDATE SET
        asset_type=excluded.asset_type, canonical_id=excluded.canonical_id, content_version=excluded.content_version,
        compatibility_version=excluded.compatibility_version, sha1=excluded.sha1, relative_path=excluded.relative_path,
        download_url=excluded.download_url, raw_metadata=excluded.raw_metadata, last_seen=excluded.last_seen,
        active_in_catalog=1", params![source, asset_type, record.source_identifier, challenge.canonical_id,
        record.content_type, record.content_version, record.compatibility_version, record.sha1, record.relative_path,
        record.download_url, normalized, now])?;
    let fp = hex::encode(Sha256::digest(serde_json::to_vec(record)?));
    let previous: Option<String> = db.query_row("SELECT fingerprint FROM challenge_history WHERE canonical_id=? AND source=? ORDER BY id DESC LIMIT 1", params![challenge.canonical_id,source], |row| row.get(0)).optional()?;
    if previous.as_deref() != Some(&fp) {
        db.execute("INSERT INTO challenge_history(canonical_id,source,fingerprint,normalized_json,detected_at) VALUES (?,?,?,?,?)",
            params![challenge.canonical_id,source,fp,normalized,now])?;
    }
    Ok(())
}

pub fn mark_asset(db: &Connection, asset: &StoredAsset, active: bool, now: &str) -> Result<()> {
    db.execute("UPDATE source_assets SET active_in_catalog=?1, last_seen=?2 WHERE source=?3 AND source_identifier=?4 AND content_type=?5",
        params![active, now, asset.source, asset.identifier, asset.content_type])?;
    Ok(())
}

pub fn challenges(db: &Connection) -> Result<BTreeMap<String, Challenge>> {
    let mut statement = db.prepare("SELECT canonical_id,title_zh,title_en,year,visibility_start,visibility_end,
        availability_start,availability_end,alert_dates,scope_type,country_codes,predicate_raw,predicate_human,
        predicate_parsed,trigger_mask,badge_shape,display_order,sources,first_seen,last_seen,updated_at,sequence,active FROM challenges")?;
    let mut results = BTreeMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let challenge = Challenge {
            canonical_id: row.get(0)?,
            title_zh: row.get(1)?,
            title_en: row.get(2)?,
            year: row.get(3)?,
            visibility_start: row.get(4)?,
            visibility_end: row.get(5)?,
            availability_start: row.get(6)?,
            availability_end: row.get(7)?,
            alert_dates: json_list(row, 8)?,
            scope_type: row.get(9)?,
            country_codes: json_list(row, 10)?,
            predicate_raw: row.get(11)?,
            predicate_human: row.get(12)?,
            predicate_parsed: row.get(13)?,
            trigger_mask: row.get(14)?,
            badge_shape: row.get(15)?,
            display_order: row.get(16)?,
            sources: json_list(row, 17)?,
            first_seen: row.get(18)?,
            last_seen: row.get(19)?,
            updated_at: row.get(20)?,
            sequence: row.get(21)?,
            active: row.get(22)?,
            ..Challenge::default()
        };
        results.insert(challenge.canonical_id.clone(), challenge);
    }
    Ok(results)
}

fn json_list(row: &Row<'_>, column: usize) -> Result<Vec<String>> {
    let encoded: Option<String> = row.get(column)?;
    match encoded.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => serde_json::from_str(value).context("invalid challenge list in SQLite"),
        None => Ok(Vec::new()),
    }
}

pub fn save_challenge(db: &Connection, challenge: &Challenge) -> Result<()> {
    db.execute("INSERT INTO challenges (canonical_id, title_zh, title_en, year, visibility_start, visibility_end,
        availability_start, availability_end, alert_dates, scope_type, country_codes, predicate_raw, predicate_human,
        predicate_parsed, trigger_mask, badge_shape, display_order, sources, first_seen, last_seen, updated_at, sequence, active)
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
        ON CONFLICT(canonical_id) DO UPDATE SET title_zh=excluded.title_zh, title_en=excluded.title_en, year=excluded.year,
        visibility_start=excluded.visibility_start, visibility_end=excluded.visibility_end, availability_start=excluded.availability_start,
        availability_end=excluded.availability_end, alert_dates=excluded.alert_dates, scope_type=excluded.scope_type,
        country_codes=excluded.country_codes, predicate_raw=excluded.predicate_raw, predicate_human=excluded.predicate_human,
        predicate_parsed=excluded.predicate_parsed, trigger_mask=excluded.trigger_mask, badge_shape=excluded.badge_shape,
        display_order=excluded.display_order, sources=excluded.sources, first_seen=excluded.first_seen, last_seen=excluded.last_seen,
        updated_at=excluded.updated_at, sequence=excluded.sequence, active=excluded.active",
        params![challenge.canonical_id, challenge.title_zh, challenge.title_en, challenge.year, challenge.visibility_start,
            challenge.visibility_end, challenge.availability_start, challenge.availability_end, serde_json::to_string(&challenge.alert_dates)?,
            challenge.scope_type, serde_json::to_string(&challenge.country_codes)?, challenge.predicate_raw, challenge.predicate_human,
            challenge.predicate_parsed, challenge.trigger_mask, challenge.badge_shape, challenge.display_order,
            serde_json::to_string(&challenge.sources)?, challenge.first_seen, challenge.last_seen, challenge.updated_at, challenge.sequence, challenge.active])?;
    Ok(())
}

pub fn record_notification(
    db: &Connection,
    key: &str,
    canonical_id: &str,
    event_type: &str,
) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO notifications(event_key,canonical_id,event_type,sent_at) VALUES (?,?,?,?)",
        params![key,canonical_id,event_type,now()])?;
    Ok(())
}

pub fn has_notification(db: &Connection, key: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM notifications WHERE event_key=?)",
        [key],
        |row| row.get(0),
    )?)
}
