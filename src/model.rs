use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct SourceRecord {
    pub source_identifier: String,
    pub content_type: String,
    pub content_version: Option<String>,
    pub compatibility_version: Option<i64>,
    pub sha1: String,
    pub relative_path: Option<String>,
    pub download_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Challenge {
    pub canonical_id: String,
    pub title_zh: Option<String>,
    pub title_en: Option<String>,
    pub year: Option<i64>,
    pub visibility_start: Option<String>,
    pub visibility_end: Option<String>,
    pub availability_start: Option<String>,
    pub availability_end: Option<String>,
    pub alert_dates: Vec<String>,
    pub scope_type: String,
    pub country_codes: Vec<String>,
    pub predicate_raw: Option<String>,
    pub predicate_human: Option<String>,
    pub predicate_parsed: bool,
    pub trigger_mask: Option<i64>,
    pub badge_shape: Option<String>,
    pub display_order: Option<i64>,
    pub sources: Vec<String>,
    pub source_records: BTreeMap<String, SourceRecord>,
    pub first_seen: Option<String>,
    pub last_seen: Option<String>,
    pub updated_at: Option<String>,
    pub sequence: i64,
    pub active: bool,
}

impl Challenge {
    pub fn business_fingerprint(&self) -> String {
        let mut countries = self.country_codes.clone();
        countries.sort_unstable();
        [
            self.availability_start.clone().unwrap_or_default(),
            self.availability_end.clone().unwrap_or_default(),
            self.visibility_start.clone().unwrap_or_default(),
            self.visibility_end.clone().unwrap_or_default(),
            self.scope_type.clone(),
            countries.join(","),
            self.predicate_raw.clone().unwrap_or_default(),
            self.trigger_mask
                .map(|mask| mask.to_string())
                .unwrap_or_default(),
            self.badge_shape.clone().unwrap_or_default(),
        ]
        .join("|")
    }
}
