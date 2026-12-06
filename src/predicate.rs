use std::sync::LazyLock;

use regex::Regex;
use serde_yaml::Value;

use crate::config::Config;

pub const UNKNOWN_HUMAN: &str = "尚未识别此挑战的完成条件，请查看原始规则和参考资料。";

static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(>=|<=|==|!=|>|<|&&|\|\||[()]|[A-Za-z_][A-Za-z0-9_.]*|[0-9]+(?:\.[0-9]+)?)")
        .expect("valid predicate token regex")
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operator {
    And,
    Or,
}

struct Comparison<'a> {
    metric: &'a str,
    op: &'a str,
    value: &'a str,
}

enum Expr<'a> {
    Compare(Comparison<'a>),
    Logical(Operator, Vec<Expr<'a>>),
}

struct Parser<'a> {
    tokens: Vec<&'a str>,
    index: usize,
}

impl<'a> Parser<'a> {
    fn parse(raw: &'a str) -> Option<Expr<'a>> {
        if raw.len() > 16_384 {
            return None;
        }
        let mut remaining = raw.trim_start();
        let mut tokens = Vec::new();
        while !remaining.is_empty() {
            let token = TOKEN.find(remaining)?.as_str();
            tokens.push(token);
            remaining = remaining[token.len()..].trim_start();
        }
        let mut parser = Self { tokens, index: 0 };
        let expr = parser.logical(Operator::Or, 0)?;
        (parser.index == parser.tokens.len()).then_some(expr)
    }

    fn take(&mut self) -> Option<&'a str> {
        let token = self.tokens.get(self.index).copied()?;
        self.index += 1;
        Some(token)
    }

    fn logical(&mut self, op: Operator, depth: u8) -> Option<Expr<'a>> {
        let term = |parser: &mut Self| match op {
            Operator::Or => parser.logical(Operator::And, depth),
            Operator::And => parser.primary(depth),
        };
        let first = term(self)?;
        let is_operator = |token: &&str| match op {
            Operator::And => *token == "&&" || token.eq_ignore_ascii_case("AND"),
            Operator::Or => *token == "||" || token.eq_ignore_ascii_case("OR"),
        };
        if !self.tokens.get(self.index).is_some_and(is_operator) {
            return Some(first);
        }
        let mut children = vec![first];
        while self.tokens.get(self.index).is_some_and(is_operator) {
            self.index += 1;
            children.push(term(self)?);
        }
        Some(Expr::Logical(op, children))
    }

    fn primary(&mut self, depth: u8) -> Option<Expr<'a>> {
        let metric = self.take()?;
        if metric == "(" {
            if depth == 64 {
                return None;
            }
            let expr = self.logical(Operator::Or, depth + 1)?;
            return (self.take()? == ")").then_some(expr);
        }
        if !identifier(metric) {
            return None;
        }
        let op = self.take()?;
        if !matches!(op, ">=" | ">" | "<=" | "<" | "==" | "!=") {
            return None;
        }
        let value = self.take()?;
        if !identifier(value) && !value.parse::<f64>().is_ok_and(f64::is_finite) {
            return None;
        }
        Some(Expr::Compare(Comparison { metric, op, value }))
    }
}

fn identifier(token: &str) -> bool {
    let first = token.as_bytes()[0];
    (first.is_ascii_alphabetic() || first == b'_')
        && !token.eq_ignore_ascii_case("AND")
        && !token.eq_ignore_ascii_case("OR")
}

impl Comparison<'_> {
    fn bound(&self) -> Option<(&'static str, f64)> {
        let qualifier = match self.op {
            ">=" => "至少",
            ">" => "超过",
            _ => return None,
        };
        let value = self.value.parse::<f64>().ok()?;
        (value.is_finite() && value >= 0.0).then_some((qualifier, value))
    }

    fn workout_type(&self) -> Option<i64> {
        if self.metric != "workout.type" || self.op != "==" {
            return None;
        }
        let (integer, fraction) = self.value.split_once('.').unwrap_or((self.value, ""));
        if fraction.bytes().any(|byte| byte != b'0') {
            return None;
        }
        integer.parse().ok()
    }
}

fn same_operator<'a, 'b>(expr: &'a Expr<'b>, op: Operator, result: &mut Vec<&'a Expr<'b>>) {
    if let Expr::Logical(child_op, children) = expr
        && *child_op == op
    {
        for child in children {
            same_operator(child, op, result);
        }
    } else {
        result.push(expr);
    }
}

fn workout_types(expr: &Expr<'_>, ids: &mut Vec<i64>) -> Option<()> {
    match expr {
        Expr::Compare(comparison) => {
            let id = comparison.workout_type()?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        Expr::Logical(Operator::Or, children) => {
            for child in children {
                workout_types(child, ids)?;
            }
        }
        Expr::Logical(Operator::And, _) => return None,
    }
    Some(())
}

fn duration(seconds: f64, original: &str, op: &str) -> String {
    let adjusted = if op == ">=" {
        match seconds {
            570.0 => Some("10分钟"),
            1170.0 => Some("20分钟"),
            1770.0 => Some("30分钟"),
            _ => None,
        }
    } else {
        None
    };
    if let Some(label) = adjusted {
        return label.to_owned();
    }
    let (integer, fractional) = original.split_once('.').unwrap_or((original, ""));
    let Ok(integer) = integer.parse::<u64>() else {
        return format!("{original}秒");
    };
    let minutes = integer / 60;
    let remainder = integer % 60;
    let fractional = fractional.trim_end_matches('0');
    if fractional.is_empty() && remainder == 0 {
        return format!("{minutes}分钟");
    }
    let seconds = if fractional.is_empty() {
        remainder.to_string()
    } else {
        format!("{remainder}.{fractional}")
    };
    if minutes == 0 {
        format!("{seconds}秒")
    } else {
        format!("{minutes}分{seconds}秒")
    }
}

fn workout_amount(comparison: &Comparison<'_>) -> Option<String> {
    let (bound, value) = comparison.bound()?;
    let amount = match comparison.metric {
        "workout.duration" => duration(value, comparison.value, comparison.op),
        "workout.kilometers" => {
            if comparison.op == ">=" && value == 4.98897 {
                "5公里".to_owned()
            } else {
                format!("{value}公里")
            }
        }
        _ => return None,
    };
    Some(format!("{bound}{amount}"))
}

fn workout_name(types: &Value, ids: &[i64]) -> String {
    let mapping = types.as_mapping();
    let catalog = ids.iter().map(|id| {
        mapping
            .and_then(|entries| {
                entries
                    .get(Value::from(*id))
                    .or_else(|| entries.get(id.to_string()))
            })
            .unwrap_or(&Value::Null)
    });
    if catalog.clone().all(|entry| {
        matches!(
            entry["key"].as_str(),
            Some("dance" | "cardioDance" | "socialDance")
        )
    }) {
        return "舞蹈类".to_owned();
    }
    let mut labels: Vec<_> = catalog
        .zip(ids)
        .map(|(entry, id)| {
            entry["zh"]
                .as_str()
                .filter(|name| !name.is_empty())
                .map_or_else(|| format!("运动类型{id}（尚未识别）"), str::to_owned)
        })
        .collect();
    let last = labels.pop().expect("nonempty type list");
    if labels.is_empty() {
        last
    } else {
        format!("{}或{last}", labels.join("、"))
    }
}

fn workout_group(children: &[&Expr<'_>], types: &Value) -> Option<String> {
    let mut metrics = Vec::new();
    let mut amounts = Vec::new();
    let mut ids = None;
    for child in children {
        let mut candidate = Vec::new();
        if workout_types(child, &mut candidate).is_some() {
            if ids.replace(candidate).is_some() {
                return None;
            }
        } else if let Expr::Compare(comparison) = child {
            if metrics.contains(&comparison.metric) {
                return None;
            }
            amounts.push(workout_amount(comparison)?);
            metrics.push(comparison.metric);
        } else {
            return None;
        }
    }
    if amounts.is_empty() {
        return None;
    }
    let activity = ids.map_or_else(|| "任意体能".to_owned(), |ids| workout_name(types, &ids));
    Some(format!("完成一次{}的{activity}训练", amounts.join("且")))
}

fn ring(metric: &str) -> Option<&'static str> {
    match metric {
        "currentMovePercentage" => Some("活动"),
        "currentExercisePercentage" => Some("锻炼"),
        "currentStandPercentage" => Some("站立"),
        _ => None,
    }
}

fn describe_comparison(comparison: &Comparison<'_>) -> Option<String> {
    if comparison.metric == "dayOfWeekForToday"
        && comparison.op == "=="
        && comparison.value == "dayOfWeekForLastDayOfFitnessWeek"
    {
        return Some("在健身周的最后一天达标".to_owned());
    }
    let (bound, value) = comparison.bound()?;
    if let Some(ring) = ring(comparison.metric) {
        if comparison.op == ">=" && value == 1.0 {
            return Some(format!("当天合上{ring}圆环"));
        }
        let percentage = value * 100.0;
        let qualifier = if comparison.op == ">=" {
            "至少达到"
        } else {
            bound
        };
        return percentage
            .is_finite()
            .then(|| format!("当天{ring}圆环进度{qualifier}{percentage}%"));
    }
    Some(match comparison.metric {
        "workout.duration" | "workout.kilometers" => {
            format!("完成一次{}的任意体能训练", workout_amount(comparison)?)
        }
        "todayMindfulMinutesValue" => format!("当天累计记录{bound}{value}分钟正念"),
        "todayExerciseValue" => format!("当天锻炼圆环累计{bound}{value}分钟"),
        "todayStandValue" if value.fract() == 0.0 => format!("当天完成{bound}{value}个站立小时"),
        metric if value.fract() == 0.0 => {
            let rings = match metric {
                "currentMoveStreak" => "活动圆环",
                "currentExerciseStreak" => "锻炼圆环",
                "currentStreakForAllActivity" => "活动、锻炼和站立圆环",
                _ => return None,
            };
            let qualifier = if comparison.op == ">" { bound } else { "" };
            format!("连续{qualifier}{value}天合上{rings}")
        }
        _ => return None,
    })
}

fn describe(expr: &Expr<'_>, types: &Value) -> Option<String> {
    let op = match expr {
        Expr::Compare(comparison) => return describe_comparison(comparison),
        Expr::Logical(op, _) => op,
    };
    let mut children = Vec::new();
    same_operator(expr, *op, &mut children);
    if *op == Operator::And {
        if let Some(workout) = workout_group(&children, types) {
            return Some(workout);
        }
        let mut rings = Vec::new();
        let mut workout_count = 0;
        for child in &children {
            let Expr::Compare(comparison) = child else {
                continue;
            };
            if comparison.metric.starts_with("workout.") {
                workout_count += 1;
            }
            if comparison.bound() == Some(("至少", 1.0))
                && let Some(name) = ring(comparison.metric)
                && !rings.contains(&name)
            {
                rings.push(name);
            }
        }
        if workout_count > 1 {
            return None;
        }
        if children.len() == 3 && rings.len() == 3 {
            return Some("当天合上活动、锻炼和站立圆环".to_owned());
        }
    }
    let mut parts = Vec::new();
    for child in children {
        let text = describe(child, types)?;
        parts.push(
            if matches!(child, Expr::Logical(child_op, _) if child_op != op) {
                format!("（{text}）")
            } else {
                text
            },
        );
    }
    Some(parts.join(if *op == Operator::And {
        "，且"
    } else {
        "，或"
    }))
}

pub fn format(raw: Option<&str>, config: &Config) -> (Option<String>, bool) {
    let description = raw
        .and_then(Parser::parse)
        .and_then(|expr| describe(&expr, config.get(&["types"])));
    let parsed = description.is_some();
    if raw.is_some_and(|text| !text.trim().is_empty()) && !parsed {
        log::warn!("unrecognized challenge predicate; preserved original rule");
    }
    (description, parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::load(
            Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config")),
            None,
            None,
        )
        .unwrap()
    }

    #[test]
    fn renders_every_reviewed_catalog_predicate() {
        let config = config();
        let snapshot: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/catalog_predicates.json"))
                .unwrap();
        let cases = snapshot["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 35);
        let mut identifiers = std::collections::BTreeSet::new();
        for case in cases {
            let raw = case["predicate"].as_str().unwrap();
            let (description, parsed) = format(Some(raw), &config);
            assert!(parsed, "{raw}");
            assert_eq!(description.as_deref(), case["expected"].as_str(), "{raw}");
            for id in case["identifiers"].as_array().unwrap() {
                assert!(identifiers.insert(id.as_str().unwrap()));
            }
        }
        assert_eq!(identifiers.len(), 96);
    }

    #[test]
    fn preserves_logic_and_rejects_partially_supported_conditions() {
        let config = config();
        for raw in [
            "workout.duration >= 1170 AND (workout.type == 57 OR mystery == 2)",
            "workout.duration >= 1170 AND workout.duration < 1800",
            "workout.duration >= 1170 AND workout.duration >= 1200",
            "workout.duration >= 1170 AND workout.type == 37.5",
            "currentMoveStreak >= 7.5",
            "dayOfWeekForToday == unknownWeekday",
        ] {
            assert_eq!(format(Some(raw), &config), (None, false), "{raw}");
        }
        let raw = "(todayMindfulMinutesValue >= 5 OR workout.duration >= 300) AND currentExercisePercentage >= 1";
        assert_eq!(format(Some(raw), &config), (Some("（当天累计记录至少5分钟正念，或完成一次至少5分钟的任意体能训练），且当天合上锻炼圆环".to_owned()), true));
        assert_eq!(
            format(Some("workout.duration > 570"), &config).0.as_deref(),
            Some("完成一次超过9分30秒的任意体能训练")
        );
        assert_eq!(
            format(Some("workout.duration >= 61.234"), &config)
                .0
                .as_deref(),
            Some("完成一次至少1分1.234秒的任意体能训练")
        );
        assert_eq!(
            format(
                Some("workout.duration >= 1170 && workout.type == 99"),
                &config
            )
            .0
            .as_deref(),
            Some("完成一次至少20分钟的运动类型99（尚未识别）训练")
        );
        let nested = format!(
            "{}workout.duration >= 600{}",
            "(".repeat(500),
            ")".repeat(500)
        );
        assert_eq!(format(Some(&nested), &config), (None, false));
    }
}
