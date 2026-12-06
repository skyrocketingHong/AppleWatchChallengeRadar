use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, ensure};
use chrono::{NaiveDate, Utc};
use reqwest::blocking::Client;
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::model::Challenge;
use crate::notify::{self, Kind};
use crate::source::{Asset, Source};
use crate::storage::StoredAsset;
use crate::{calendar, normalize, storage};

pub const BOOTSTRAP: &str = "bootstrap_completed";
pub const LAST_SUCCESS: &str = "last_successful_update";
const PRESENTATION: &str = "presentation_config_fingerprint";

pub fn update(
    config: &Config,
    db: &mut Connection,
    forced_bootstrap: bool,
    running: &impl Fn() -> bool,
) -> Result<()> {
    let today = Utc::now().date_naive();
    let now = storage::now();
    let baseline = forced_bootstrap || storage::state(db, BOOTSTRAP)?.as_deref() != Some("true");
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .user_agent(concat!(
            "AppleWatchChallengeRadar/",
            env!("CARGO_PKG_VERSION")
        ))
        .build()?;
    let notifier = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let prior_assets = storage::assets(db)?;
    let mut current = storage::challenges(db)?;
    let mut fetched = BTreeMap::new();
    let mut missing_baseline = BTreeSet::new();
    let mut incomplete_catalogs = BTreeSet::new();
    let mut enabled_sources = 0;
    for source in Source::ALL
        .into_iter()
        .filter(|source| source.enabled(config))
    {
        let name = source.name();
        enabled_sources += 1;
        let source_baseline = storage::state(db, &format!("radar_{name}_baseline"))?;
        let established = source_baseline.as_deref().map_or_else(
            || prior_assets.iter().any(|asset| asset.source == name),
            |record| record == "true",
        );
        if !established {
            missing_baseline.insert(name);
        }
        if !running() {
            return Ok(());
        }
        match source.fetch(config, &client, running) {
            Ok(catalog) => {
                log::info!(
                    "{name} catalog has {} definitions in {} rows",
                    catalog.assets.len(),
                    catalog.raw_count
                );
                if catalog.unidentified > 0 {
                    log::warn!(
                        "{name} catalog has {} entries without a recognized challenge identifier",
                        catalog.unidentified
                    );
                    incomplete_catalogs.insert(name);
                }
                fetched.insert(name, catalog.assets);
            }
            Err(error) => log::error!("{name} catalog unavailable: {error}"),
        }
    }
    if fetched.is_empty() {
        if running() && enabled_sources > 0 {
            notify::dispatch(db, config, &notifier, running)?;
        }
        ensure!(
            !running() || enabled_sources == 0,
            "all enabled catalogs failed"
        );
        if running() {
            publish(config, db, &mut current, today, false)?;
        }
        return Ok(());
    }
    let old_lookup: BTreeMap<_, _> = prior_assets
        .iter()
        .map(|asset| (stored_key(asset), asset))
        .collect();
    let mut incoming: BTreeMap<&str, Vec<(&Asset, Challenge)>> = BTreeMap::new();
    let mut failed_definitions = BTreeSet::new();
    for (&name, assets) in &fetched {
        for asset in assets {
            let old = old_lookup.get(&asset_key(asset));
            if old.is_some_and(|old| {
                old.active && old.fingerprint.as_deref() == Some(asset.record.sha1.as_str())
            }) {
                continue;
            }
            if !running() {
                return Ok(());
            }
            match asset.definition(config, &client, true) {
                Ok(definition) => {
                    let challenge = normalize::normalize(asset, &definition, config);
                    incoming.entry(name).or_default().push((asset, challenge));
                }
                Err(error) => {
                    failed_definitions.insert(name);
                    log::warn!(
                        "{name} definition {} remains pending: {error}",
                        asset.record.source_identifier
                    );
                }
            }
        }
    }
    if !running() {
        return Ok(());
    }

    let tx = db.transaction()?;
    let mut affected = BTreeSet::new();
    for (&source, assets) in &fetched {
        let seen: BTreeSet<_> = assets.iter().map(asset_key).collect();
        for asset in prior_assets.iter().filter(|asset| asset.source == source) {
            let active = asset.active
                && (seen.contains(&stored_key(asset)) || incomplete_catalogs.contains(source));
            if asset.active != active {
                storage::mark_asset(&tx, asset, active, &now)?;
                affected.extend(asset.canonical_id.iter().cloned());
            }
        }
        storage::set_state(&tx, &format!("last_{source}_success"), &now)?;
        // An incomplete catalog can be inspected, but cannot establish a source baseline.
        if !incomplete_catalogs.contains(source) && !failed_definitions.contains(source) {
            storage::set_state(&tx, &format!("radar_{source}_baseline"), "true")?;
        } else if missing_baseline.contains(source) {
            storage::set_state(&tx, &format!("radar_{source}_baseline"), "false")?;
        }
    }
    let mut incoming_origin: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for (&source, items) in &incoming {
        let asset_type = config
            .string(&["sources", source, "assetType"])
            .unwrap_or_default();
        for (asset, challenge) in items {
            if let Some(old) = old_lookup.get(&asset_key(asset)) {
                affected.extend(old.canonical_id.iter().cloned());
            }
            affected.insert(challenge.canonical_id.clone());
            incoming_origin
                .entry(challenge.canonical_id.clone())
                .or_default()
                .insert(source);
            storage::save_asset(&tx, source, asset_type, challenge, &asset.record, &now)?;
        }
    }
    let mut items_by_challenge: BTreeMap<String, Vec<StoredAsset>> = BTreeMap::new();
    for item in storage::assets(&tx)?.into_iter().filter(|item| item.active) {
        if let Some(id) = item
            .canonical_id
            .as_ref()
            .filter(|&id| affected.contains(id))
        {
            items_by_challenge.entry(id.clone()).or_default().push(item);
        }
    }
    let mut events = 0;
    let mut changed = false;
    for id in affected {
        let previous = current.get(&id);
        let active_rows = items_by_challenge.remove(&id).unwrap_or_default();
        let mut next = resolve(config, &client, &fetched, &active_rows, previous);
        let kind = match (&mut next, previous) {
            (Some(next), prior) => {
                let mut kind = None;
                next.first_seen = prior
                    .and_then(|old| old.first_seen.clone())
                    .or_else(|| Some(now.clone()));
                next.last_seen = Some(now.clone());
                next.updated_at = prior
                    .and_then(|old| old.updated_at.clone())
                    .or_else(|| Some(now.clone()));
                next.sequence = prior.map_or(0, |old| old.sequence);
                if let Some(old) = prior {
                    if old.business_fingerprint() != next.business_fingerprint() || !old.active {
                        next.updated_at = Some(now.clone());
                        next.sequence = old.sequence + 1;
                        kind = Some(if old.active {
                            Kind::UpdatedChallenge
                        } else {
                            Kind::NewChallenge
                        });
                    }
                    changed |= next != old;
                } else {
                    changed = true;
                    kind = Some(Kind::NewChallenge);
                }
                kind
            }
            (None, Some(old)) if old.active && active_rows.is_empty() => {
                let mut inactive = old.clone();
                inactive.active = false;
                inactive.updated_at = Some(now.clone());
                next = Some(inactive);
                changed = true;
                old.availability_start
                    .as_deref()
                    .filter(|date| *date >= today.to_string().as_str())
                    .map(|_| Kind::RemovedFutureChallenge)
            }
            _ => None,
        };
        if let Some(next) = next {
            if let Some(kind) = kind {
                let new_source_baseline = incoming_origin.get(&id).is_some_and(|sources| {
                    sources
                        .iter()
                        .all(|source| missing_baseline.contains(source))
                });
                log::info!(
                    "challenge {id} {}",
                    match kind {
                        Kind::NewChallenge => "added",
                        Kind::UpdatedChallenge => "updated",
                        Kind::RemovedFutureChallenge => "withdrawn",
                    }
                );
                notify::enqueue(
                    &tx,
                    config,
                    kind,
                    &next,
                    previous,
                    baseline || new_source_baseline,
                )?;
                events += 1;
            }
            storage::save_challenge(&tx, &next)?;
            current.insert(id, next);
        }
    }
    if changed {
        storage::set_state(&tx, PRESENTATION, "")?;
    }
    if fetched
        .keys()
        .any(|name| !incomplete_catalogs.contains(name))
    {
        storage::set_state(&tx, LAST_SUCCESS, &now)?;
    }
    if baseline
        && fetched
            .keys()
            .any(|name| !incomplete_catalogs.contains(name) && !failed_definitions.contains(name))
    {
        storage::set_state(&tx, BOOTSTRAP, "true")?;
    }
    tx.commit()?;
    let files = publish(config, db, &mut current, today, false)?;
    let notifications = if forced_bootstrap {
        0
    } else {
        notify::dispatch(db, config, &notifier, running)?
    };
    log::info!(
        "update completed: {events} changes, {notifications} notifications, {} calendars published",
        files.len()
    );
    Ok(())
}

fn resolve(
    config: &Config,
    client: &Client,
    fetched: &BTreeMap<&str, Vec<Asset>>,
    rows: &[StoredAsset],
    previous: Option<&Challenge>,
) -> Option<Challenge> {
    let mut merged = None;
    for source in Source::ALL {
        let name = source.name();
        for row in rows.iter().filter(|item| item.source == name) {
            let normalized = row
                .normalized_json
                .as_deref()
                .and_then(|data| serde_json::from_str::<Challenge>(data).ok())
                .filter(|challenge| challenge.sources == [name]);
            let challenge = normalized
                .or_else(|| {
                    // Python stored the merged snapshot in each source row. Prefer the original cached bundle.
                    let asset = fetched.get(name)?.iter().find(|asset| {
                        asset.record.source_identifier == row.identifier
                            && asset.record.content_type == row.content_type
                            && row.fingerprint.as_deref() == Some(asset.record.sha1.as_str())
                    })?;
                    let definition = asset.definition(config, client, false).ok()?;
                    Some(normalize::normalize(asset, &definition, config))
                })
                .or_else(|| {
                    previous
                        .filter(|old| old.sources.contains(&row.source))
                        .map(|old| {
                            let mut fallback = old.clone();
                            fallback.sources = vec![row.source.clone()];
                            fallback
                        })
                });
            if let Some(mut challenge) = challenge {
                challenge.active = true;
                normalize::refresh(&mut challenge, config);
                if let Some(best) = merged.as_mut() {
                    normalize::merge(best, challenge);
                } else {
                    merged = Some(challenge);
                }
            }
        }
    }
    merged
}

fn asset_key(asset: &Asset) -> (&str, &str, &str) {
    (
        asset.source.name(),
        &asset.record.source_identifier,
        &asset.record.content_type,
    )
}

fn stored_key(asset: &StoredAsset) -> (&str, &str, &str) {
    (&asset.source, &asset.identifier, &asset.content_type)
}

pub fn generate(config: &Config, db: &mut Connection) -> Result<Vec<PathBuf>> {
    publish(
        config,
        db,
        &mut storage::challenges(db)?,
        Utc::now().date_naive(),
        true,
    )
}

fn publish(
    config: &Config,
    db: &mut Connection,
    current: &mut BTreeMap<String, Challenge>,
    today: NaiveDate,
    force: bool,
) -> Result<Vec<PathBuf>> {
    let fingerprint = presentation_fingerprint(config, today)?;
    if !force
        && storage::state(db, PRESENTATION)?.as_deref() == Some(&fingerprint)
        && calendar::output_complete(config)
    {
        return Ok(Vec::new());
    }
    let tx = db.transaction()?;
    for challenge in current.values_mut() {
        let before = challenge.clone();
        normalize::refresh(challenge, config);
        if before != *challenge {
            storage::save_challenge(&tx, challenge)?;
        }
    }
    tx.commit()?;
    let published: Vec<_> = current
        .values()
        .filter(|challenge| challenge.active)
        .cloned()
        .collect();
    let paths = calendar::generate(config, &published, today)?;
    storage::set_state(db, PRESENTATION, &fingerprint)?;
    Ok(paths)
}

fn presentation_fingerprint(config: &Config, today: NaiveDate) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(env!("CARGO_PKG_VERSION"));
    hash.update(today.to_string());
    for key in [
        "calendar",
        "feeds",
        "names",
        "references",
        "reference_source",
        "types",
    ] {
        hash.update(serde_yaml::to_string(config.get(&[key]))?);
    }
    Ok(hex::encode(hash.finalize()))
}
