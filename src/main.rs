mod calendar;
mod config;
mod model;
mod normalize;
mod notify;
mod pipeline;
mod predicate;
mod source;
mod storage;

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use rusqlite::Connection;
use serde_json::json;

use crate::config::Config;
use crate::source::Source;

#[derive(Parser)]
#[command(name = "challenge-radar", version, about)]
struct Cli {
    #[arg(short, long, global = true)]
    verbose: bool,
    #[arg(long, global = true)]
    config_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    state_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    output_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Import a baseline without historical notifications.
    Bootstrap,
    /// Fetch catalogs, publish changes, and deliver pending notifications.
    Update,
    /// Publish the calendars from SQLite without network access.
    Generate,
    /// Report pipeline health and challenge counts.
    Status,
    /// Summarize the stored Apple catalogs without network access.
    InspectSources,
    /// Run one update at startup, then update every hour.
    Serve,
    /// Check configuration and read the initialized SQLite schema.
    #[command(hide = true)]
    Healthcheck,
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or(if cli.verbose {
            "challenge_radar=debug"
        } else {
            "info"
        }),
    )
    .format_timestamp_secs()
    .init();
    match run(cli) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            log::error!("{error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let config = Config::load(cli.config_dir, cli.state_dir, cli.output_dir)?;
    match cli.command {
        Command::Bootstrap => {
            with_writer(&config, |db| pipeline::update(&config, db, true, &|| true))
        }
        Command::Update => {
            with_writer(&config, |db| pipeline::update(&config, db, false, &|| true))
        }
        Command::Generate => with_writer(&config, |db| {
            for path in pipeline::generate(&config, db)? {
                log::info!("published {}", path.display());
            }
            Ok(())
        }),
        Command::Status => status(&config),
        Command::InspectSources => {
            let report: serde_json::Map<_, _> = Source::ALL
                .into_iter()
                .map(|source| (source.name().into(), source.inspect(&config)))
                .collect();
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        Command::Serve => serve(&config),
        Command::Healthcheck => {
            let db = storage::read_only(&config.state_dir)?;
            storage::state(&db, pipeline::BOOTSTRAP)?;
            Ok(())
        }
    }
}

fn with_writer(config: &Config, run: impl FnOnce(&mut Connection) -> Result<()>) -> Result<()> {
    fs::create_dir_all(&config.state_dir)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(config.state_dir.join("radar.lock"))?;
    lock.try_lock()
        .context("another Radar update or generation holds the state lock")?;
    let mut db = storage::open(&config.state_dir)?;
    run(&mut db)
}

fn serve(config: &Config) -> Result<()> {
    let running = Arc::new(AtomicBool::new(true));
    let active = Arc::clone(&running);
    ctrlc::set_handler(move || active.store(false, Ordering::Relaxed))
        .context("install shutdown handler")?;
    let running = || running.load(Ordering::Relaxed);
    with_writer(config, |_| {
        fs::create_dir_all(&config.output_dir)?;
        tempfile::NamedTempFile::new_in(&config.output_dir)
            .context("verify calendar output directory is writable")?;
        Ok(())
    })?;
    log::info!("scheduled Radar started");
    while running() {
        if let Err(error) = with_writer(config, |db| pipeline::update(config, db, false, &running))
        {
            log::error!("scheduled Radar update failed: {error}");
        }
        let delay = delay_to_next_run(SystemTime::now().duration_since(UNIX_EPOCH)?);
        for _ in 0..delay {
            if !running() {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    log::info!("scheduled Radar stopped");
    Ok(())
}

fn delay_to_next_run(epoch: Duration) -> u64 {
    // Match the previous timer's minute 17 and its random delay of up to five minutes.
    let position = epoch.as_secs() % 3600;
    let target = 17 * 60 + (u64::from(epoch.subsec_nanos()) % 301);
    if target > position {
        target - position
    } else {
        3600 + target - position
    }
}

fn status(config: &Config) -> Result<()> {
    let db = storage::read_only(&config.state_dir)?;
    let today = Utc::now().date_naive().to_string();
    let challenges = storage::challenges(&db)?;
    let assets = storage::assets(&db)?;
    let active = challenges.values().filter(|challenge| challenge.active);
    let upcoming = active
        .clone()
        .filter(|challenge| {
            challenge
                .availability_start
                .as_deref()
                .is_some_and(|day| day >= today.as_str())
        })
        .count();
    let regional = active
        .clone()
        .filter(|challenge| challenge.scope_type == "regional")
        .count();
    let last_changed = challenges
        .values()
        .max_by_key(|challenge| challenge.updated_at.as_ref());
    let boot = storage::state(&db, pipeline::BOOTSTRAP)?.as_deref() == Some("true");
    let report = json!({
        "bootstrap": if boot { "complete" } else { "pending" },
        "current": {
            "last_success": storage::state(&db, "last_current_success")?,
            "definitions": assets.iter().filter(|asset| asset.source == "current" && asset.content_type == "Definition").count(),
        },
        "legacy": {
            "last_success": storage::state(&db, "last_legacy_success")?,
            "assets": assets.iter().filter(|asset| asset.source == "legacy").count(),
        },
        "challenges": {"total": active.count(), "upcoming": upcoming, "regional": regional},
        "last_change": last_changed.map(|challenge| challenge.canonical_id.as_str()),
        "last_successful_update": storage::state(&db, pipeline::LAST_SUCCESS)?,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
