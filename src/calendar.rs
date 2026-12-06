use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use chrono::{Days, NaiveDate, Utc};
use regex::Regex;
use tempfile::NamedTempFile;

use crate::{config::Config, model::Challenge, predicate::UNKNOWN_HUMAN};

const FEEDS: [&str; 6] = ["all", "history", "upcoming", "global", "cn", "us"];
const COPYRIGHT_NOTICE: &str = "Apple Watch 健身挑战的奖章模型、纹理与贴纸版权归 Apple Inc. 所有。";
const INDEPENDENCE_NOTICE: &str =
    "AppleWatchChallengeRadar 为独立项目，未经 Apple Inc. 授权、赞助或认可。";

static DURATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(-)?P(?:([0-9]+)D)?(?:T(?:([0-9]+(?:\.[0-9]+)?)H)?(?:([0-9]+(?:\.[0-9]+)?)M)?(?:([0-9]+(?:\.[0-9]+)?)S)?)?$")
        .expect("valid calendar alarm duration regex")
});

pub fn output_complete(config: &Config) -> bool {
    FEEDS
        .into_iter()
        .filter(|name| config.enabled(&["feeds", name, "enabled"], true))
        .all(|name| config.output_dir.join(format!("{name}.ics")).is_file())
}

pub fn generate(
    config: &Config,
    challenges: &[Challenge],
    today: NaiveDate,
) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(&config.output_dir).context("create calendar output directory")?;
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let alarms = alarms(config);
    let mut sorted: Vec<_> = challenges.iter().collect();
    sorted.sort_unstable_by(|left, right| {
        (left.availability_start.as_deref(), &left.canonical_id)
            .cmp(&(right.availability_start.as_deref(), &right.canonical_id))
    });
    let events: Vec<_> = sorted
        .into_iter()
        .filter_map(|challenge| {
            let rendered = render_event(challenge, config, &stamp, &alarms);
            if rendered.is_none() {
                log::warn!("calendar event skipped for a challenge without a usable start date");
            }
            rendered.map(|event| (challenge, event))
        })
        .collect();
    let mut pending = Vec::new();
    for name in FEEDS {
        if !config.enabled(&["feeds", name, "enabled"], true) {
            continue;
        }
        let mut content = String::from(concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n",
            "PRODID:-//apple-watch-challenge-radar//Apple Watch Challenges//ZH_CN\r\n",
            "CALSCALE:GREGORIAN\r\n",
        ));
        let mut count = 0;
        for (challenge, event) in &events {
            if feed_contains(name, challenge, config, today) {
                content.push_str(event);
                count += 1;
            }
        }
        content.push_str("END:VCALENDAR\r\n");
        validate(&content, count)
            .with_context(|| format!("invalid generated calendar {name}.ics"))?;
        let mut output =
            NamedTempFile::new_in(&config.output_dir).context("stage calendar file")?;
        output
            .write_all(content.as_bytes())
            .context("write calendar file")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            output
                .as_file()
                .set_permissions(fs::Permissions::from_mode(0o644))
                .context("set calendar file permissions")?;
        }
        output.as_file().sync_all().context("sync calendar file")?;
        pending.push((name, count, output));
    }
    let mut written = Vec::with_capacity(pending.len());
    for (name, count, output) in pending {
        let path = config.output_dir.join(format!("{name}.ics"));
        output
            .persist(&path)
            .with_context(|| format!("publish calendar {name}.ics"))?;
        written.push(path);
        log::info!("{name}.ics generated ({count} events)");
    }
    #[cfg(unix)]
    File::open(&config.output_dir)?
        .sync_all()
        .context("sync calendar directory")?;
    Ok(written)
}

fn parse_date(value: Option<&str>) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value?, "%Y-%m-%d").ok()
}

fn feed_contains(name: &str, challenge: &Challenge, config: &Config, today: NaiveDate) -> bool {
    let global = challenge.scope_type == "global";
    let end = parse_date(challenge.availability_end.as_deref());
    match name {
        "all" => true,
        "history" => end.is_some_and(|end| end < today),
        "upcoming" => end.is_none_or(|end| end >= today),
        "global" => global,
        "cn" | "us" if global => config.enabled(&["feeds", name, "includeGlobal"], true),
        "cn" | "us" if challenge.scope_type == "regional" => {
            if let Some(regions) = config.get(&["feeds", name, "regions"]).as_sequence() {
                regions
                    .iter()
                    .filter_map(serde_yaml::Value::as_str)
                    .any(|region| challenge.country_codes.iter().any(|code| code == region))
            } else {
                challenge
                    .country_codes
                    .iter()
                    .any(|code| code.eq_ignore_ascii_case(name))
            }
        }
        _ => false,
    }
}

fn challenge_name(challenge: &Challenge) -> &str {
    challenge
        .title_zh
        .as_deref()
        .filter(|name| !name.is_empty())
        .or_else(|| {
            challenge
                .title_en
                .as_deref()
                .filter(|name| !name.is_empty())
        })
        .unwrap_or(&challenge.canonical_id)
}

fn scope_label(challenge: &Challenge) -> String {
    match challenge.scope_type.as_str() {
        "global" => "全球".to_owned(),
        "regional" => {
            let regions = challenge
                .country_codes
                .iter()
                .map(|code| {
                    let name = match code.as_str() {
                        "CN" => "中国",
                        "US" => "美国",
                        "JP" => "日本",
                        "RU" => "俄罗斯",
                        _ => return code.clone(),
                    };
                    format!("{name}（{code}）")
                })
                .collect::<Vec<_>>()
                .join("、");
            if regions.is_empty() {
                "仅限未知".to_owned()
            } else {
                format!("仅限{regions}")
            }
        }
        _ => "未知".to_owned(),
    }
}

fn date_range(start: Option<&str>, end: Option<&str>) -> Option<String> {
    let start = start.filter(|date| !date.is_empty());
    let end = end.filter(|date| !date.is_empty());
    match (start, end) {
        (Some(start), Some(end)) if start != end => Some(format!("{start} 至 {end}")),
        (Some(start), _) => Some(start.to_owned()),
        (None, Some(end)) => Some(format!("截至 {end}（开始日期未知）")),
        (None, None) => None,
    }
}

fn description(challenge: &Challenge, config: &Config) -> String {
    let name = challenge_name(challenge);
    let scope = scope_label(challenge);
    let rule = challenge
        .predicate_human
        .as_deref()
        .filter(|rule| !rule.is_empty())
        .unwrap_or(UNKNOWN_HUMAN);
    let mut description =
        format!("挑战：{name}\n适用地区：{scope}\n\n完成条件（Apple 规则解析）：\n{rule}");
    if let Some(range) = date_range(
        challenge.availability_start.as_deref(),
        challenge.availability_end.as_deref(),
    ) {
        description.push_str(&format!("\n\n获奖日期：{range}"));
    }
    if let Some(range) = date_range(
        challenge.visibility_start.as_deref(),
        challenge.visibility_end.as_deref(),
    ) {
        description.push_str(&format!("\n健身 App 显示日期：{range}"));
    }
    if !challenge.alert_dates.is_empty() {
        description.push_str(&format!(
            "\nApple 提醒日期：{}",
            challenge.alert_dates.join("、")
        ));
    }
    let reference = config.get(&["references", &challenge.canonical_id]);
    if reference
        .as_mapping()
        .is_some_and(|entry| !entry.is_empty())
    {
        if let Some(note) = reference["note"].as_str().filter(|note| !note.is_empty())
            && let Some(original_rule) = reference["note_predicate"].as_str()
            && challenge.predicate_raw.as_deref() == Some(original_rule)
        {
            description.push_str(&format!("\n\n补充说明：\n{note}"));
        }
        if let Some(count) = reference["listed_stickers"].as_u64() {
            description.push_str(&format!(
                "\n\n参考资料收录{count}款贴纸，不代表完整奖励数量。"
            ));
        }
        if let Some(date) = config.string(&["reference_source", "checked_on"]) {
            description.push_str(&format!("\n资料核对日期：{date}"));
        }
    }
    if config.enabled(&["calendar", "includeRawPredicate"], true)
        && let Some(raw) = challenge
            .predicate_raw
            .as_deref()
            .filter(|raw| !raw.is_empty())
    {
        description.push_str(&format!("\n\nApple 原始规则：\n{raw}"));
    }
    let sources: Vec<_> = challenge
        .sources
        .iter()
        .map(|source| match source.as_str() {
            "current" => "ActivityChallengeAssets",
            "legacy" => "Activity.Achievements",
            other => other,
        })
        .collect();
    description.push_str(&format!(
        "\n\n挑战标识：{}\n定义来源：{}\n\n{COPYRIGHT_NOTICE}\n{INDEPENDENCE_NOTICE}",
        challenge.canonical_id,
        sources.join("、"),
    ));
    description
}

fn alarms(config: &Config) -> Vec<String> {
    if !config.enabled(&["calendar", "alarms", "enabled"], true) {
        return Vec::new();
    }
    let offsets = config.get(&["calendar", "alarms", "offsets"]);
    let raw: Vec<_> = offsets.as_sequence().map_or_else(
        || vec!["-P1D", "PT0H"],
        |values| {
            values
                .iter()
                .filter_map(serde_yaml::Value::as_str)
                .collect()
        },
    );
    raw.into_iter()
        .filter_map(|offset| {
            let duration = alarm_duration(offset);
            if duration.is_none() {
                log::warn!("invalid calendar alarm offset ignored");
            }
            duration
        })
        .collect()
}

fn alarm_duration(offset: &str) -> Option<String> {
    let parts = DURATION.captures(offset.trim())?;
    if (2..=5).all(|position| parts.get(position).is_none()) {
        return None;
    }
    let mut total = 0.0;
    for (position, multiplier) in [(2, 86400.0), (3, 3600.0), (4, 60.0), (5, 1.0)] {
        if let Some(part) = parts.get(position) {
            total += part.as_str().parse::<f64>().ok()? * multiplier;
        }
    }
    if !total.is_finite() || total >= i64::MAX as f64 {
        return None;
    }
    let mut seconds = total as u64;
    if seconds == 0 {
        return Some("PT0S".to_owned());
    }
    let sign = if parts.get(1).is_some() { "-" } else { "" };
    let days = seconds / 86400;
    seconds %= 86400;
    let mut duration = format!("{sign}P");
    if days > 0 {
        duration.push_str(&format!("{days}D"));
    }
    if seconds > 0 {
        duration.push('T');
        for (unit, size) in [('H', 3600), ('M', 60), ('S', 1)] {
            let amount = seconds / size;
            if amount > 0 {
                duration.push_str(&format!("{amount}{unit}"));
            }
            seconds %= size;
        }
    }
    Some(duration)
}

fn render_event(
    challenge: &Challenge,
    config: &Config,
    stamp: &str,
    alarms: &[String],
) -> Option<String> {
    let start = parse_date(challenge.availability_start.as_deref())?;
    let end = parse_date(challenge.availability_end.as_deref())
        .unwrap_or(start)
        .max(start);
    let end = end.checked_add_days(Days::new(1))?;
    let prefix = config
        .string(&["calendar", "titlePrefix"])
        .unwrap_or("⌚ Apple Watch｜");
    let domain = config
        .string(&["calendar", "uidDomain"])
        .unwrap_or("watch.example.com");
    let mut output = String::from("BEGIN:VEVENT\r\n");
    text_property(
        &mut output,
        "UID",
        &format!("apple-watch-challenge-{}@{domain}", challenge.canonical_id),
    );
    property(
        &mut output,
        "DTSTART;VALUE=DATE",
        &start.format("%Y%m%d").to_string(),
    );
    property(
        &mut output,
        "DTEND;VALUE=DATE",
        &end.format("%Y%m%d").to_string(),
    );
    text_property(
        &mut output,
        "SUMMARY",
        &format!("{prefix}{}", challenge_name(challenge)),
    );
    text_property(&mut output, "DESCRIPTION", &description(challenge, config));
    property(&mut output, "SEQUENCE", &challenge.sequence.to_string());
    property(&mut output, "DTSTAMP", stamp);
    property(&mut output, "LAST-MODIFIED", stamp);
    for trigger in alarms {
        output.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\n");
        text_property(&mut output, "DESCRIPTION", "Apple Watch 限定健身挑战");
        property(&mut output, "TRIGGER", trigger);
        output.push_str("END:VALARM\r\n");
    }
    output.push_str("END:VEVENT\r\n");
    Some(output)
}

fn text_property(output: &mut String, name: &str, value: &str) {
    let mut escaped = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\r' | '\n' => {
                if character == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                escaped.push_str("\\n");
            }
            '\\' | ';' | ',' => {
                escaped.push('\\');
                escaped.push(character);
            }
            '\t' => escaped.push(character),
            control if control.is_control() => escaped.push('\u{fffd}'),
            _ => escaped.push(character),
        }
    }
    property(output, name, &escaped);
}

fn property(output: &mut String, name: &str, value: &str) {
    output.push_str(name);
    output.push(':');
    let mut length = name.len() + 1;
    for character in value.chars() {
        let bytes = character.len_utf8();
        if length + bytes > 75 {
            output.push_str("\r\n ");
            length = 1;
        }
        output.push(character);
        length += bytes;
    }
    output.push_str("\r\n");
}

fn validate(content: &str, expected_events: usize) -> Result<()> {
    let body = content
        .strip_prefix("BEGIN:VCALENDAR\r\n")
        .and_then(|tail| tail.strip_suffix("END:VCALENDAR\r\n"))
        .context("missing calendar envelope")?;
    let mut depth = 0;
    let mut events = 0;
    let mut event_required = 0u8;
    let mut previous_property = false;
    for line in body.split_terminator("\r\n") {
        ensure!(
            !line.is_empty() && line.len() <= 75 && !line.contains(['\r', '\n']),
            "invalid content line"
        );
        if line.starts_with(' ') {
            ensure!(previous_property, "unexpected folded line");
            continue;
        }
        let (property, value) = line.split_once(':').context("invalid property")?;
        previous_property = !matches!(property, "BEGIN" | "END");
        match (depth, property, value) {
            (0, "BEGIN", "VEVENT") => {
                depth = 1;
                event_required = 0;
            }
            (1, "END", "VEVENT") => {
                ensure!(
                    event_required == 15,
                    "missing required calendar event property"
                );
                depth = 0;
                events += 1;
            }
            (1, "BEGIN", "VALARM") => depth = 2,
            (2, "END", "VALARM") => depth = 1,
            (_, "BEGIN" | "END", _) => anyhow::bail!("invalid calendar component structure"),
            (1, "UID", value) if !value.is_empty() => event_required |= 1,
            (1, "DTSTART;VALUE=DATE", value)
                if NaiveDate::parse_from_str(value, "%Y%m%d").is_ok() =>
            {
                event_required |= 2
            }
            (1, "DTEND;VALUE=DATE", value)
                if NaiveDate::parse_from_str(value, "%Y%m%d").is_ok() =>
            {
                event_required |= 4
            }
            (1, "DTSTAMP", value) if value.len() == 16 && value.ends_with('Z') => {
                event_required |= 8
            }
            _ => {}
        }
    }
    ensure!(
        depth == 0 && events == expected_events,
        "expected {expected_events} events, generated {events}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config(output_dir: &std::path::Path) -> Config {
        Config::load(
            Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config")),
            None,
            Some(output_dir.to_owned()),
        )
        .unwrap()
    }

    fn china() -> Challenge {
        Challenge {
            canonical_id: "CHINA_FITNESS_DAY_2026".to_owned(),
            title_zh: Some("全民健身日挑战".to_owned()),
            availability_start: Some("2026-08-08".to_owned()),
            availability_end: Some("2026-08-08".to_owned()),
            visibility_start: Some("2026-08-06".to_owned()),
            visibility_end: Some("2026-08-08".to_owned()),
            alert_dates: vec!["2026-08-07".to_owned()],
            scope_type: "regional".to_owned(),
            country_codes: vec!["CN".to_owned()],
            predicate_raw: Some("workout.duration >= 1170".to_owned()),
            predicate_human: Some("完成一次至少20分钟的任意体能训练".to_owned()),
            sources: vec!["current".to_owned()],
            sequence: 3,
            ..Challenge::default()
        }
    }

    #[test]
    fn preserves_subscriptions_and_publishes_all_feeds() {
        let tmp = tempfile::tempdir().unwrap();
        let config = make_config(tmp.path());
        let today = NaiveDate::from_ymd_opt(2026, 8, 8).unwrap();
        let global = Challenge {
            canonical_id: "HISTORY".to_owned(),
            scope_type: "global".to_owned(),
            availability_start: Some("2020-03-07".to_owned()),
            availability_end: Some("2020-05-01".to_owned()),
            ..Challenge::default()
        };
        let unknown = Challenge {
            canonical_id: "UNKNOWN".to_owned(),
            scope_type: "unknown".to_owned(),
            ..china()
        };
        let unusable = Challenge {
            canonical_id: "NO_DATE".to_owned(),
            availability_start: None,
            ..china()
        };
        let paths = generate(&config, &[china(), global, unknown, unusable], today).unwrap();
        assert_eq!(paths.len(), FEEDS.len());
        assert_eq!(tmp.path().read_dir().unwrap().count(), FEEDS.len());
        for (name, count, has_china, has_history, has_unknown) in [
            ("all", 3, true, true, true),
            ("history", 1, false, true, false),
            ("upcoming", 2, true, false, true),
            ("global", 1, false, true, false),
            ("cn", 2, true, true, false),
            ("us", 1, false, true, false),
        ] {
            let path = tmp.path().join(format!("{name}.ics"));
            let content = fs::read_to_string(&path).unwrap();
            validate(&content, count).unwrap();
            let unfolded = content.replace("\r\n ", "");
            assert_eq!(
                unfolded
                    .contains("UID:apple-watch-challenge-CHINA_FITNESS_DAY_2026@watch.example.com"),
                has_china
            );
            assert_eq!(
                unfolded.contains("UID:apple-watch-challenge-HISTORY@"),
                has_history
            );
            assert_eq!(
                unfolded.contains("UID:apple-watch-challenge-UNKNOWN@"),
                has_unknown
            );
            assert!(!unfolded.contains("NO_DATE"));
            if has_china {
                for field in [
                    "DTSTART;VALUE=DATE:20260808",
                    "DTEND;VALUE=DATE:20260809",
                    "SEQUENCE:3",
                    "TRIGGER:-P1D",
                    "TRIGGER:PT0S",
                    "健身 App 显示日期：2026-08-06 至 2026-08-08",
                    "仅限中国（CN）",
                    "参考资料收录4款贴纸",
                    "资料核对日期：2026-10-10",
                    "ActivityChallengeAssets",
                    COPYRIGHT_NOTICE,
                    INDEPENDENCE_NOTICE,
                ] {
                    assert!(unfolded.contains(field), "{field}");
                }
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    fs::metadata(path).unwrap().permissions().mode() & 0o777,
                    0o644
                );
            }
        }
    }

    #[test]
    fn folds_and_escapes_text_and_requires_exact_match_for_reference_note() {
        let tmp = tempfile::tempdir().unwrap();
        let config = make_config(tmp.path());
        let mut challenge = Challenge {
            canonical_id: "NEW_YEAR_2026".to_owned(),
            predicate_raw: Some("currentStreakForAllActivity >= 7".to_owned()),
            ..china()
        };
        assert!(description(&challenge, &config).contains("在1月内连续7天达标"));
        challenge.predicate_raw = Some("other\r\nBEGIN:VEVENT;foo,bar\\baz".to_owned());
        let event = render_event(&challenge, &config, "20260808T080000Z", &[]).unwrap();
        assert!(!event.contains("在1月内连续7天达标"));
        let unfolded = event.replace("\r\n ", "");
        assert!(unfolded.contains("other\\nBEGIN:VEVENT\\;foo\\,bar\\\\baz"));
        assert_eq!(event.matches("\r\nBEGIN:VEVENT\r\n").count(), 0);
        assert!(event.split("\r\n").all(|line| line.len() <= 75));
        assert!(validate("NOT A CALENDAR", 1).is_err());
    }
}
