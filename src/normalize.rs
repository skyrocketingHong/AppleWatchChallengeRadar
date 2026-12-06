use std::collections::BTreeSet;
use std::time::SystemTime;

use chrono::{DateTime, NaiveDate, Utc};
use plist::{Dictionary, Value};

use crate::config::Config;
use crate::model::Challenge;
use crate::predicate;
use crate::source::{Asset, integer, scalar};

pub fn canonical_id<'a>(identifier: &'a str, config: &'a Config) -> &'a str {
    config
        .string(&["aliases", identifier, "canonical"])
        .filter(|alias| !alias.is_empty())
        .unwrap_or(identifier)
}

pub fn normalize(asset: &Asset, definition: &Dictionary, config: &Config) -> Challenge {
    let canonical_id = canonical_id(&asset.record.source_identifier, config).to_owned();
    let availability_start = date(field(definition, "availabilityStart"));
    let (scope_type, country_codes) = scope(
        field(definition, "availableCountryCodes")
            .or_else(|| field(definition, "available_country_codes")),
    );
    let year = canonical_id
        .rsplit_once('_')
        .and_then(|(_, suffix)| (suffix.len() == 4).then(|| suffix.parse().ok()).flatten())
        .or_else(|| availability_start.as_deref()?.get(..4)?.parse().ok());
    let mut challenge = Challenge {
        canonical_id,
        year,
        visibility_start: date(field(definition, "visibilityStart")),
        visibility_end: date(field(definition, "visibilityEnd")),
        availability_start,
        availability_end: date(field(definition, "availabilityEnd")),
        alert_dates: list(field(definition, "alertDates"))
            .filter_map(|value| date(Some(value)))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        scope_type: scope_type.to_owned(),
        country_codes,
        predicate_raw: scalar(field(definition, "predicate")),
        trigger_mask: integer(field(definition, "triggers")),
        badge_shape: scalar(field(definition, "badgeShapeName")),
        display_order: integer(field(definition, "displayOrder")),
        sources: vec![asset.source.name().to_owned()],
        source_records: [(asset.source.name().to_owned(), asset.record.clone())].into(),
        active: true,
        ..Challenge::default()
    };
    refresh(&mut challenge, config);
    challenge
}

pub fn refresh(challenge: &mut Challenge, config: &Config) {
    let name = config.get(&["names"]).as_mapping().and_then(|names| {
        names
            .iter()
            .filter_map(|(key, value)| Some((key.as_str()?, value)))
            .filter(|(key, _)| {
                challenge.canonical_id == *key
                    || challenge
                        .canonical_id
                        .strip_prefix(key)
                        .is_some_and(|suffix| suffix.starts_with('_'))
            })
            .max_by_key(|(key, _)| key.len())
            .map(|(_, value)| value)
    });
    challenge.title_zh = name
        .and_then(|value| value["zh"].as_str())
        .map(str::to_owned);
    challenge.title_en = name
        .and_then(|value| value["en"].as_str())
        .map(str::to_owned);
    (challenge.predicate_human, challenge.predicate_parsed) =
        predicate::format(challenge.predicate_raw.as_deref(), config);
}

/// Current precedes Legacy. Fill fields that the preferred source does not define.
pub fn merge(preferred: &mut Challenge, fallback: Challenge) {
    macro_rules! fill {
        ($field:ident) => {
            if preferred.$field.is_none() {
                preferred.$field = fallback.$field;
            }
        };
    }
    if preferred.predicate_raw.is_some()
        && fallback.predicate_raw.is_some()
        && preferred.predicate_raw != fallback.predicate_raw
    {
        log::warn!("source rule conflict for {}", preferred.canonical_id);
    }
    if preferred.predicate_raw.is_none() {
        preferred.predicate_raw = fallback.predicate_raw;
        preferred.predicate_human = fallback.predicate_human;
        preferred.predicate_parsed = fallback.predicate_parsed;
    }
    if preferred.scope_type == "unknown" {
        preferred.scope_type = fallback.scope_type;
        preferred.country_codes = fallback.country_codes;
    } else if fallback.scope_type != "unknown"
        && (preferred.scope_type != fallback.scope_type
            || preferred.country_codes != fallback.country_codes)
    {
        log::warn!("source scope conflict for {}", preferred.canonical_id);
    }
    if preferred.availability_start.is_some()
        && fallback.availability_start.is_some()
        && preferred.availability_start != fallback.availability_start
        || preferred.availability_end.is_some()
            && fallback.availability_end.is_some()
            && preferred.availability_end != fallback.availability_end
    {
        log::warn!(
            "source availability conflict for {}",
            preferred.canonical_id
        );
    }
    fill!(title_zh);
    fill!(title_en);
    fill!(year);
    fill!(visibility_start);
    fill!(visibility_end);
    fill!(availability_start);
    fill!(availability_end);
    fill!(trigger_mask);
    fill!(badge_shape);
    fill!(display_order);
    preferred.alert_dates.extend(fallback.alert_dates);
    preferred.alert_dates.sort_unstable();
    preferred.alert_dates.dedup();
    for source in fallback.sources {
        if !preferred.sources.contains(&source) {
            preferred.sources.push(source);
        }
    }
    preferred.source_records.extend(fallback.source_records);
}

fn field<'a>(definition: &'a Dictionary, name: &str) -> Option<&'a Value> {
    definition.get(name).or_else(|| {
        definition
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    })
}

fn date(value: Option<&Value>) -> Option<String> {
    let date = match value? {
        Value::Date(value) => DateTime::<Utc>::from(SystemTime::from(*value)).date_naive(),
        Value::String(value) => NaiveDate::parse_from_str(value.get(..10)?, "%Y-%m-%d").ok()?,
        Value::Integer(value) => DateTime::from_timestamp(value.as_signed()?, 0)?.date_naive(),
        Value::Real(value) if value.is_finite() => {
            DateTime::from_timestamp(value.floor() as i64, 0)?.date_naive()
        }
        _ => return None,
    };
    Some(date.to_string())
}

fn list(value: Option<&Value>) -> impl Iterator<Item = &Value> {
    value.into_iter().flat_map(|value| {
        value
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(value))
    })
}

fn scope(value: Option<&Value>) -> (&'static str, Vec<String>) {
    match value {
        Some(Value::Array(codes)) if codes.is_empty() => ("global", Vec::new()),
        Some(Value::Array(_) | Value::String(_)) => {
            let regions: Vec<_> = list(value)
                .filter_map(|item| scalar(Some(item)))
                .filter(|code| {
                    code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic())
                })
                .collect();
            if regions.is_empty() {
                ("unknown", Vec::new())
            } else {
                ("regional", regions)
            }
        }
        _ => ("unknown", Vec::new()),
    }
}
