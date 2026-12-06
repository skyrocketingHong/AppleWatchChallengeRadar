use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use chrono::Utc;
use plist::{Dictionary, Value};
use reqwest::blocking::Client;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::config::Config;
use crate::model::SourceRecord;

const DEFINITION: &str = "Definition";
const MAX_CATALOG: u64 = 32 * 1024 * 1024;
const MAX_BUNDLE: u64 = 64 * 1024 * 1024;
const MAX_PLIST: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Current,
    Legacy,
}

impl Source {
    pub const ALL: [Self; 2] = [Self::Current, Self::Legacy];

    pub fn name(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Legacy => "legacy",
        }
    }

    pub fn enabled(self, config: &Config) -> bool {
        config.enabled(&["sources", self.name(), "enabled"], true)
    }

    pub fn fetch(
        self,
        config: &Config,
        client: &Client,
        running: &impl Fn() -> bool,
    ) -> Result<Catalog> {
        let name = self.name();
        let url = config
            .string(&["sources", name, "catalogUrl"])
            .context("missing catalogUrl")?;
        let mut result = Err(anyhow::anyhow!("catalog fetch interrupted"));
        for (attempt, backoff) in [0, 5, 30, 120].into_iter().enumerate() {
            if attempt > 0 {
                log::warn!("{name} catalog retry {attempt} in {backoff}s");
                for _ in 0..backoff {
                    ensure!(running(), "catalog fetch interrupted");
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
            ensure!(running(), "catalog fetch interrupted");
            result = fetch_bytes(client, url, MAX_CATALOG, Duration::from_secs(60));
            if result.is_ok() {
                break;
            }
        }
        let bytes = result?;
        let assets = self.parse_catalog(&bytes)?;
        let directory = config.state_dir.join("catalogs").join(name);
        fs::create_dir_all(&directory)?;
        let current = directory.join("current.plist");
        let old = match fs::read(&current) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error).context("read previous catalog"),
        };
        if old != bytes {
            if !old.is_empty() {
                atomic_write(&directory.join("previous.plist"), &old)?;
            }
            atomic_write(&current, &bytes)?;
            let old_assets = self.parse_catalog(&old).unwrap_or_default();
            if fingerprints(&assets.assets) != fingerprints(&old_assets.assets) {
                let snapshots = config.state_dir.join("catalogs/snapshots").join(name);
                fs::create_dir_all(&snapshots)?;
                atomic_write(
                    &snapshots.join(format!("{}.plist", Utc::now().format("%Y%m%dT%H%M%S%.fZ"))),
                    &bytes,
                )?;
            }
        }
        Ok(assets)
    }

    pub fn inspect(self, config: &Config) -> Json {
        let path = config
            .state_dir
            .join("catalogs")
            .join(self.name())
            .join("current.plist");
        match fs::read(path) {
            Ok(content) => match self.parse_catalog(&content) {
                Ok(assets) => {
                    json!({"status":"ok", "definitions":assets.assets.len(), "asset_count":assets.raw_count, "unidentified_candidates":assets.unidentified})
                }
                Err(error) => json!({"status":"parse-failed", "error":error.to_string()}),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                json!({"status":"no-catalog"})
            }
            Err(_) => json!({"status":"unreadable"}),
        }
    }

    fn parse_catalog(self, content: &[u8]) -> Result<Catalog> {
        let root =
            Value::from_reader(std::io::Cursor::new(content)).context("parse catalog plist")?;
        let rows = root
            .as_dictionary()
            .and_then(|dictionary| dictionary.get("Assets"))
            .and_then(Value::as_array)
            .context("catalog has no Assets array")?;
        let assets = rows
            .iter()
            .map(|value| value.as_dictionary().context("invalid catalog asset"))
            .collect::<Result<Vec<_>>>()?;
        let has_definitions = assets
            .iter()
            .any(|asset| scalar(asset.get("ContentTypeIdentifier")).as_deref() == Some(DEFINITION));
        if self == Self::Current && !rows.is_empty() {
            ensure!(
                has_definitions,
                "current catalog contains no Definition assets"
            );
        }
        let mut definitions = BTreeMap::new();
        let mut unidentified = 0;
        for row in assets.into_iter().filter(|asset| {
            !has_definitions
                || scalar(asset.get("ContentTypeIdentifier")).as_deref() == Some(DEFINITION)
        }) {
            let identifier = scalar(row.get("DefinitionIdentifier"))
                .or_else(|| scalar(row.get("identifier")))
                .filter(|id| {
                    !id.is_empty() && id.len() <= 512 && !id.chars().any(char::is_control)
                });
            let Some(identifier) = identifier else {
                ensure!(
                    self == Self::Legacy,
                    "Current Definition has no valid identifier"
                );
                unidentified += 1;
                continue;
            };
            let asset = Asset::parse(self, row, identifier);
            // MobileAsset lists compatibility variants under the same key; retain the last one,
            // as the Python source did, so existing fingerprint baselines carry over.
            definitions.insert(
                (
                    asset.record.source_identifier.clone(),
                    asset.record.content_type.clone(),
                ),
                asset,
            );
        }
        Ok(Catalog {
            assets: definitions.into_values().collect(),
            raw_count: rows.len(),
            unidentified,
        })
    }
}

#[derive(Default)]
pub struct Catalog {
    pub assets: Vec<Asset>,
    pub raw_count: usize,
    pub unidentified: usize,
}

pub struct Asset {
    pub source: Source,
    pub record: SourceRecord,
}

impl Asset {
    fn parse(source: Source, row: &Dictionary, identifier: String) -> Self {
        let relative_path = scalar(row.get("__RelativePath"));
        let content_version = scalar(row.get("_ContentVersion"));
        let sha1 = match row.get("_Measurement") {
            Some(Value::Data(bytes)) => hex::encode(bytes),
            Some(Value::String(value)) => value.clone(),
            _ => format!(
                "v{}:{}",
                content_version.as_deref().unwrap_or("?"),
                relative_path.as_deref().unwrap_or("?")
            ),
        };
        let download_url = scalar(row.get("__BaseURL"))
            .zip(relative_path.as_ref())
            .map(|(base, path)| format!("{base}{path}"));
        Self {
            source,
            record: SourceRecord {
                source_identifier: identifier,
                content_type: scalar(row.get("ContentTypeIdentifier"))
                    .unwrap_or_else(|| DEFINITION.into()),
                content_version,
                compatibility_version: integer(row.get("_CompatibilityVersion")),
                sha1,
                relative_path,
                download_url,
            },
        }
    }

    pub fn definition(&self, config: &Config, client: &Client, fetch: bool) -> Result<Dictionary> {
        let directory = config
            .state_dir
            .join("assets")
            .join(self.source.name())
            .join(cache_component(&self.record.source_identifier));
        let version = self.record.content_version.as_deref().unwrap_or("0");
        let path = directory.join(format!(
            "{}-{}.zip",
            cache_component(version),
            cache_component(&self.record.sha1)
        ));
        if let Ok(file) = File::open(&path)
            && let Ok(definition) = parse_bundle(self.source, file)
        {
            return Ok(definition);
        }
        ensure!(fetch, "no parseable cached definition");
        let url = self
            .record
            .download_url
            .as_deref()
            .context("definition has no download URL")?;
        let bytes = fetch_bytes(client, url, MAX_BUNDLE, Duration::from_secs(120))?;
        let definition = parse_bundle(self.source, std::io::Cursor::new(&bytes))?;
        fs::create_dir_all(&directory)?;
        atomic_write(&path, &bytes)?;
        Ok(definition)
    }
}

fn fingerprints(assets: &[Asset]) -> BTreeMap<(&str, &str), &str> {
    assets
        .iter()
        .map(|asset| {
            let record = &asset.record;
            (
                (
                    record.source_identifier.as_str(),
                    record.content_type.as_str(),
                ),
                record.sha1.as_str(),
            )
        })
        .collect()
}

fn cache_component(value: &str) -> String {
    if value.is_empty()
        || value.len() > 120
        || matches!(value, "." | "..")
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return format!("hash-{}", hex::encode(Sha256::digest(value.as_bytes())));
    }
    value.to_owned()
}

pub fn scalar(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(value) => Some(value.clone()),
        Value::Integer(value) => Some(value.to_string()),
        Value::Real(value) => Some(value.to_string()),
        _ => None,
    }
}

pub fn integer(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Integer(value) => value.as_signed(),
        Value::String(value) => value.parse().ok(),
        Value::Real(value) if value.is_finite() => Some(*value as i64),
        _ => None,
    }
}

fn parse_bundle(source: Source, reader: impl Read + std::io::Seek) -> Result<Dictionary> {
    let mut archive = ZipArchive::new(reader).context("read definition ZIP")?;
    if source == Source::Current {
        let entry = archive
            .file_names()
            .filter(|name| name.rsplit('/').next() == Some("Definition.plist"))
            .min_by_key(|name| (*name != "AssetData/Definition.plist", *name))
            .map(str::to_owned)
            .context("missing Definition.plist")?;
        let file = archive.by_name(&entry)?;
        return plist_dictionary(&mut file.take(MAX_PLIST + 1));
    }
    let mut best: Option<(u32, Dictionary)> = None;
    for index in 0..archive.len() {
        let file = archive.by_index(index)?;
        if !file.is_file() || !file.name().ends_with(".plist") || file.size() > MAX_PLIST {
            continue;
        }
        if let Ok(definition) = plist_dictionary(&mut file.take(MAX_PLIST + 1)) {
            let score = definition_score(&definition);
            if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
                best = Some((score, definition));
            }
        }
    }
    best.map(|(_, definition)| definition)
        .context("no parseable plist in Legacy ZIP")
}

fn plist_dictionary(reader: &mut impl Read) -> Result<Dictionary> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_PLIST,
        "definition plist exceeds size limit"
    );
    let value =
        Value::from_reader(std::io::Cursor::new(bytes)).context("parse definition plist")?;
    if let Value::Dictionary(payload) = value {
        Ok(payload)
    } else {
        bail!("definition plist is not a dictionary")
    }
}

fn definition_score(payload: &Dictionary) -> u32 {
    let count = |keys: &[&str]| {
        keys.iter()
            .filter(|key| payload.contains_key(**key))
            .count() as u32
    };
    15 * count(&[
        "identifier",
        "challengeIdentifier",
        "title",
        "name",
        "availabilityStart",
    ]) + 20 * u32::from(count(&["predicate", "completionCriteria", "activityType"]) > 0)
        + 10 * u32::from(count(&["AssetData", "Contents"]) > 0)
        + payload.len().min(20) as u32
}

fn fetch_bytes(client: &Client, url: &str, limit: u64, timeout: Duration) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .timeout(timeout)
        .send()
        .map_err(reqwest::Error::without_url)?
        .error_for_status()
        .map_err(reqwest::Error::without_url)?;
    ensure!(
        response
            .content_length()
            .is_none_or(|length| length <= limit),
        "response exceeds size limit"
    );
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .context("read response body")?;
    ensure!(bytes.len() as u64 <= limit, "response exceeds size limit");
    Ok(bytes)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = NamedTempFile::new_in(path.parent().context("invalid output path")?)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
