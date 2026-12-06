use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_yaml::{Mapping, Value};

const FILES: [&str; 5] = [
    "config.yaml",
    "challenge-names.yaml",
    "challenge-aliases.yaml",
    "workout-types.yaml",
    "challenge-references.yaml",
];

const OVERRIDES: [(&str, &[&str]); 5] = [
    (
        "RADAR_WEBHOOK_URL",
        &["notifications", "providers", "webhook", "url"],
    ),
    (
        "RADAR_BARK_SERVER",
        &["notifications", "providers", "bark", "server"],
    ),
    (
        "RADAR_BARK_DEVICE_KEY",
        &["notifications", "providers", "bark", "deviceKey"],
    ),
    (
        "RADAR_NTFY_SERVER",
        &["notifications", "providers", "ntfy", "server"],
    ),
    (
        "RADAR_NTFY_TOPIC",
        &["notifications", "providers", "ntfy", "topic"],
    ),
];

pub struct Config {
    values: Mapping,
    pub state_dir: PathBuf,
    pub output_dir: PathBuf,
}

impl Config {
    pub fn load(
        dir: Option<PathBuf>,
        state: Option<PathBuf>,
        output: Option<PathBuf>,
    ) -> Result<Self> {
        let dir = dir
            .or_else(|| env_path("CHALLENGE_RADAR_CONFIG_DIR"))
            .unwrap_or_else(|| {
                let production = PathBuf::from("/opt/apple-watch-challenge-radar/config");
                if production.is_dir() {
                    production
                } else {
                    PathBuf::from("config")
                }
            });
        let mut values = Mapping::new();
        for file in FILES {
            let path = dir.join(file);
            let reader = match File::open(&path) {
                Ok(reader) => reader,
                Err(err)
                    if file == "challenge-references.yaml"
                        && err.kind() == std::io::ErrorKind::NotFound =>
                {
                    continue;
                }
                Err(err) => return Err(err).with_context(|| format!("open {}", path.display())),
            };
            // Do not print a YAML decoder error with source text (it can contain notifications secrets).
            match serde_yaml::from_reader::<_, Value>(reader) {
                Ok(Value::Mapping(mapping)) => values.extend(mapping),
                Ok(Value::Null) => {}
                _ => bail!("invalid YAML mapping in {}", path.display()),
            }
        }
        for (key, path) in OVERRIDES {
            let file_key = format!("{key}_FILE");
            let secret = if let Some(path) = env_path(&file_key) {
                let secret = std::fs::read_to_string(path)
                    .with_context(|| format!("read secret referenced by {file_key}"))?;
                Some(secret.trim_end_matches(['\r', '\n']).to_string())
            } else {
                env::var(key).ok().filter(|value| !value.is_empty())
            };
            if let Some(value) = secret {
                assign(&mut values, path, Value::String(value));
            }
        }
        let state_dir = state
            .or_else(|| env_path("CHALLENGE_RADAR_STATE_DIR"))
            .unwrap_or_else(|| {
                configured_path(&values, "state", "/var/lib/apple-watch-challenge-radar")
            });
        let output_dir = output
            .or_else(|| env_path("CHALLENGE_RADAR_OUTPUT_DIR"))
            .unwrap_or_else(|| {
                configured_path(&values, "output", "/var/www/apple-watch-challenges")
            });
        Ok(Self {
            values,
            state_dir,
            output_dir,
        })
    }

    pub fn get(&self, path: &[&str]) -> &Value {
        let Some((first, tail)) = path.split_first() else {
            return &Value::Null;
        };
        tail.iter().fold(
            self.values.get(*first).unwrap_or(&Value::Null),
            |value, key| &value[*key],
        )
    }

    pub fn string(&self, path: &[&str]) -> Option<&str> {
        self.get(path).as_str()
    }

    pub fn enabled(&self, path: &[&str], default: bool) -> bool {
        self.get(path).as_bool().unwrap_or(default)
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn configured_path(values: &Mapping, name: &str, default: &str) -> PathBuf {
    let path = values
        .get("paths")
        .and_then(|paths| paths[name].as_str())
        .unwrap_or(default);
    Path::new(path).to_owned()
}

fn assign(values: &mut Mapping, path: &[&str], value: Value) {
    if let Some((key, tail)) = path.split_first() {
        if tail.is_empty() {
            values.insert(Value::String(key.to_string()), value);
        } else {
            let node = values
                .entry(Value::String(key.to_string()))
                .or_insert(Value::Null);
            if !node.is_mapping() {
                *node = Value::Mapping(Mapping::new());
            }
            if let Value::Mapping(mapping) = node {
                assign(mapping, tail, value);
            }
        }
    }
}
