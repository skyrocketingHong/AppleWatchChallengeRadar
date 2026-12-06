use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder},
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{config::Config, model::Challenge, storage};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Kind {
    NewChallenge,
    UpdatedChallenge,
    RemovedFutureChallenge,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::NewChallenge => "NEW_CHALLENGE",
            Self::UpdatedChallenge => "UPDATED_CHALLENGE",
            Self::RemovedFutureChallenge => "REMOVED_FUTURE_CHALLENGE",
        }
    }

    fn config_key(self) -> &'static str {
        match self {
            Self::NewChallenge => "newChallenge",
            Self::UpdatedChallenge => "updatedChallenge",
            Self::RemovedFutureChallenge => "removedFutureChallenge",
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Event {
    #[serde(rename = "event")]
    pub kind: Kind,
    canonical_id: String,
    title: Option<String>,
    scope: Option<String>,
    availability: Option<String>,
    predicate_human: Option<String>,
    sources: Vec<String>,
    changes: Vec<String>,
    text: String,
}

impl Event {
    pub fn new(kind: Kind, challenge: &Challenge, previous: Option<&Challenge>) -> Self {
        let mut changes = Vec::new();
        if let Some(previous) = previous.filter(|_| kind == Kind::UpdatedChallenge) {
            for (label, before, after) in [
                (
                    "完成条件",
                    &previous.predicate_human,
                    &challenge.predicate_human,
                ),
                (
                    "开始日期",
                    &previous.availability_start,
                    &challenge.availability_start,
                ),
                (
                    "结束日期",
                    &previous.availability_end,
                    &challenge.availability_end,
                ),
            ] {
                if before != after {
                    changes.push(format!(
                        "{label}：{} → {}",
                        before.as_deref().unwrap_or("未知"),
                        after.as_deref().unwrap_or("未知")
                    ));
                }
            }
            if previous.scope_type != challenge.scope_type
                || previous.country_codes != challenge.country_codes
            {
                changes.push(format!("范围：{} → {}", scope(previous), scope(challenge)));
            }
            if previous.trigger_mask != challenge.trigger_mask {
                changes.push(format!(
                    "触发：{:?} → {:?}",
                    previous.trigger_mask, challenge.trigger_mask
                ));
            }
            if changes.is_empty() {
                changes.push("规则已更新".into());
            }
        }
        let title = challenge
            .title_zh
            .clone()
            .or_else(|| challenge.title_en.clone());
        let display_title = title.as_deref().unwrap_or(&challenge.canonical_id);
        let date = challenge.availability_start.as_deref().unwrap_or("未知");
        let scope = scope(challenge);
        let sources = challenge.sources.join("、");
        let text = match kind {
            Kind::NewChallenge => format!(
                "发现 Apple Watch 新挑战\n\n{display_title}\n{}\n\n范围：{scope}\n日期：{date}\n完成条件：{}\n首次发现：{}\n定义来源：{sources}",
                challenge.canonical_id,
                challenge.predicate_human.as_deref().unwrap_or("未知"),
                challenge.first_seen.as_deref().unwrap_or("未知")
            ),
            Kind::UpdatedChallenge => format!(
                "Apple Watch 挑战信息已更新\n\n{}\n{display_title}\n\n变化：\n{}\n定义来源：Apple MobileAsset",
                challenge.canonical_id,
                changes.join("\n")
            ),
            Kind::RemovedFutureChallenge => format!(
                "Apple Watch 未来挑战可能被撤回\n\n{}\n{display_title}\n原定日期：{date}\n该挑战的已知来源均已从目录中移除。",
                challenge.canonical_id
            ),
        };
        Self {
            kind,
            canonical_id: challenge.canonical_id.clone(),
            title,
            scope: Some(scope),
            availability: challenge.availability_start.clone(),
            predicate_human: challenge.predicate_human.clone(),
            sources: challenge.sources.clone(),
            changes,
            text,
        }
    }
}

pub fn enqueue(
    db: &Connection,
    config: &Config,
    kind: Kind,
    challenge: &Challenge,
    previous: Option<&Challenge>,
    baseline: bool,
) -> Result<()> {
    if !config.enabled(&["notifications", "enabled"], true)
        || !config.enabled(&["notifications", "events", kind.config_key()], true)
    {
        return Ok(());
    }
    let id = &challenge.canonical_id;
    let key = match kind {
        Kind::UpdatedChallenge => format!("UPDATED:{id}:{}", challenge.business_fingerprint()),
        _ => format!("{}:{id}", kind.name()),
    };
    if baseline {
        storage::record_notification(db, &key, id, kind.name())?;
    } else if !enabled_providers(config).is_empty() && !storage::has_notification(db, &key)? {
        let event = Event::new(kind, challenge, previous);
        db.execute(
            "INSERT OR IGNORE INTO radar_notification_outbox(event_key,payload) VALUES (?,?)",
            params![key, serde_json::to_string(&event)?],
        )?;
    }
    Ok(())
}

pub fn dispatch(
    db: &mut Connection,
    config: &Config,
    client: &Client,
    running: &impl Fn() -> bool,
) -> Result<usize> {
    if !config.enabled(&["notifications", "enabled"], true) {
        return Ok(0);
    }
    let providers = enabled_providers(config);
    if providers.is_empty() {
        return Ok(0);
    }
    let pending = {
        let mut statement =
            db.prepare("SELECT event_key, payload FROM radar_notification_outbox ORDER BY rowid")?;
        statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut sent = 0;
    for (key, payload) in pending {
        if !running() {
            break;
        }
        let event: Event = serde_json::from_str(&payload)?;
        if !config.enabled(&["notifications", "events", event.kind.config_key()], true) {
            continue;
        }
        let mut all_delivered = true;
        for provider in &providers {
            if !running() {
                return Ok(sent);
            }
            let delivered: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM radar_notification_delivery WHERE event_key=? AND provider=?)",
                params![key,provider], |row| row.get(0))?;
            if delivered {
                continue;
            }
            if let Err(error) = send(config, client, provider, &event) {
                all_delivered = false;
                // Never log a URL, a request header, or a provider's response body.
                log::warn!(
                    "{provider} notification failed for {}: {error}",
                    event.canonical_id
                );
                continue;
            }
            db.execute(
                "INSERT INTO radar_notification_delivery(event_key,provider) VALUES (?,?)",
                params![key, provider],
            )?;
            log::info!(
                "notification delivered through {provider} for {}",
                event.canonical_id
            );
        }
        if all_delivered {
            let tx = db.transaction()?;
            storage::record_notification(&tx, &key, &event.canonical_id, event.kind.name())?;
            tx.execute(
                "DELETE FROM radar_notification_outbox WHERE event_key=?",
                [&key],
            )?;
            tx.commit()?;
            sent += 1;
        }
    }
    Ok(sent)
}

fn enabled_providers(config: &Config) -> Vec<&'static str> {
    ["webhook", "bark", "ntfy"]
        .into_iter()
        .filter(|name| config.enabled(&["notifications", "providers", name, "enabled"], false))
        .collect()
}

fn send(config: &Config, client: &Client, provider: &str, event: &Event) -> Result<()> {
    let get = |key| {
        config
            .string(&["notifications", "providers", provider, key])
            .filter(|value| !value.is_empty())
    };
    let title = event.title.as_deref().unwrap_or(&event.canonical_id);
    let request: RequestBuilder = match provider {
        "webhook" => client.post(get("url").context("missing URL")?).json(event),
        "bark" => {
            let base = get("server").unwrap_or("https://api.day.app");
            let key = get("deviceKey").context("missing device key")?;
            client.get(with_segments(base, &[key, title, &event.text])?)
        }
        "ntfy" => {
            let base = get("server").unwrap_or("https://ntfy.sh");
            let topic = get("topic").context("missing topic")?;
            client
                .post(with_segments(base, &[topic])?)
                .header("Title", title)
                .header("Tags", "trophy")
                .header("Priority", "default")
                .body(event.text.clone())
        }
        _ => bail!("unknown provider"),
    };
    let response = request
        .timeout(Duration::from_secs(20))
        .send()
        .map_err(|error| {
            if error.is_timeout() {
                anyhow::anyhow!("request timed out")
            } else {
                anyhow::anyhow!("request failed")
            }
        })?;
    if !response.status().is_success() {
        bail!("HTTP {}", response.status().as_u16());
    }
    Ok(())
}

fn with_segments(base: &str, segments: &[&str]) -> Result<Url> {
    let mut url = Url::parse(base).map_err(|_| anyhow::anyhow!("invalid server URL"))?;
    url.path_segments_mut()
        .map_err(|_| anyhow::anyhow!("invalid server URL"))?
        .pop_if_empty()
        .extend(segments);
    Ok(url)
}

fn scope(challenge: &Challenge) -> String {
    match challenge.scope_type.as_str() {
        "global" => "全球".into(),
        "regional" => challenge.country_codes.join("、"),
        _ => "未知".into(),
    }
}
