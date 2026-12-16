<p align="center">English · <a href="README_ZH.md">简体中文</a></p>

<h1 align="center">AppleWatchChallengeRadar</h1>

<p align="center">
  Monitors Apple Watch Limited Edition Challenges from Apple MobileAsset, publishes six ICS calendar feeds, and sends change notifications.
</p>

<p align="center">
  <a href="https://github.com/skyrocketingHong/AppleWatchChallengeRadar/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/skyrocketingHong/AppleWatchChallengeRadar/ci.yml?branch=main&amp;label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/Rust-1.94%2B-93450A?logo=rust&amp;logoColor=white" alt="Rust 1.94+">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0"></a>
</p>

AppleWatchChallengeRadar watches Apple's public MobileAsset catalogs for Apple Watch Limited Edition Challenges. It fetches the Current and Legacy catalogs separately, merges them into SQLite, writes six subscribable ICS calendar feeds, and sends notifications when a challenge is added, materially changed, or pulled before it starts.

The Rust service runs on an hourly schedule inside Docker Compose (standalone or managed through FuyaoManager), while Caddy serves the generated `.ics` files.

## Features

- **Dual-source isolation**: Fetches Current (`com.apple.MobileAsset.ActivityChallengeAssets`) and Legacy (`com.apple.MobileAsset.Activity.Achievements`) through separate adapters. If one source fails, the other keeps working and stored records stay untouched.
- **Predictable merging**: Prefers Current fields and fills gaps from Legacy while logging conflicts. Aliases must be configured explicitly; titles are never used to match records. Unknown rules, workout types, and regions stay raw or marked unknown rather than guessed as global.
- **Readable Chinese rules**: Turns Apple predicates covering workout duration/distance, daily totals, ring goals, streaks, and nested AND/OR logic into plain Chinese descriptions, while keeping the raw predicate alongside it. Verified names, listed sticker counts, Fitness app visibility dates, and participation notes are added to calendar entries.
- **Six stable ICS feeds**: Publishes `all.ics`, `history.ics`, `upcoming.ics`, `global.ics`, `cn.ics`, and `us.ics` using atomic replacement (`temp file -> validate -> fsync -> rename`), stable UIDs, and `SEQUENCE` bumps only on real content changes.
- **Deduplicated notifications**: Supports generic Webhook, Bark, and ntfy. A persistent `event_key` prevents duplicate alerts, `bootstrap` builds the initial baseline without spamming history, and one failing channel never blocks the run.

## Prerequisites

- Rust 1.94 or later (for local runs and tests)
- Network access to Apple MobileAsset MESU catalogs (`mesu.apple.com`)
- Docker Engine with the Compose plugin (for containerized deployment)

## Quick Start

The tracked sample config in `config/` has all notification channels disabled.

```bash
cargo test --locked
cargo run --locked -- bootstrap --config-dir ./config --state-dir ./var --output-dir ./output
cargo run --locked -- status --config-dir ./config --state-dir ./var
```

Common CLI subcommands (`--config-dir`, `--state-dir`, and `--output-dir` apply to all of them):

| Command | What it does |
| --- | --- |
| `challenge-radar bootstrap` | Run the first import and build the baseline without sending historical alerts |
| `challenge-radar update` | Fetch catalogs, merge into SQLite, send pending notifications, and rebuild changed feeds |
| `challenge-radar generate` | Reapply local names, rule wording, and references to rebuild ICS feeds offline |
| `challenge-radar status` | Print source health and challenge counts as JSON |
| `challenge-radar inspect-sources` | Inspect recognized and unrecognized entries in the cached catalogs |
| `challenge-radar serve` | Run one update immediately, then repeat hourly |

## Configuration and Build

Configuration directory lookup order: `--config-dir`, `CHALLENGE_RADAR_CONFIG_DIR`, `/opt/apple-watch-challenge-radar/config`, then `./config`.

| File | Purpose |
| --- | --- |
| `config/config.yaml` | Source URLs, paths, feed filters, and notification settings |
| `config/challenge-names.yaml` | Chinese and English challenge names (exact ID first, then underscore-bounded prefix) |
| `config/challenge-references.yaml` | Optional verified sticker counts, review dates, and predicate-bound notes |
| `config/challenge-aliases.yaml` | Explicit Legacy-to-canonical ID mappings |
| `config/workout-types.yaml` | HealthKit workout type ID to Chinese name mapping |

Keep webhook URLs, Bark keys, and ntfy topics in private mounted configs, or pass them to the native CLI via `RADAR_*` / `RADAR_*_FILE` environment variables. Secrets are never written into ICS files or notification logs.

Checks run by GitHub Actions on pushes and pull requests to `main`:

```bash
cargo fmt --all -- --check
cargo test --locked --all-targets
RADAR_IMAGE=apple-watch-challenge-radar:check docker compose config --quiet
```

## Architecture

```text
Apple MobileAsset MESU
  ├── Legacy catalog  ──► Legacy adapter
  └── Current catalog ──► Current adapter
                             │
              Normalize / Alias / Merge (SQLite)
                      ┌──────┴──────┐
                      ▼             ▼
                ICS generator   Notifications
                      │             │
                Caddy hosting   Webhook / Bark / ntfy
```

Fetching, parsing, caching, and diffing happen inside each source independently. A source only marks a record removed after a clean fetch and parse, so transient upstream errors cannot delete known challenges. Updating local names, parsing logic, or reference notes refreshes calendars offline without firing challenge-change alerts.

## Project Structure

| Path | Description |
| --- | --- |
| `src/` | Rust CLI, pipeline, source adapters, predicate parser, SQLite storage, ICS generator, and notifiers |
| `config/` | Tracked YAML defaults for sources, names, references, aliases, and workout types |
| `tests/` | Integration tests and recorded Apple predicate fixtures (`tests/fixtures/`) |
| `docs/` | Deployment runbook and challenge parsing reference |
| `Dockerfile`, `compose.yaml` | Multi-stage image build and hourly Docker Compose service |
| `.github/workflows/` | CI checks and Docker image verification |

## Related Documentation

- [Deployment Guide](docs/DEPLOYMENT.md) ([简体中文](docs/DEPLOYMENT_ZH.md)) — Docker Compose setup, FuyaoManager integration, Caddy config, migration from the Python timer, and rollback
- [Challenge References and Interpretation](docs/CHALLENGE_REFERENCE.md) ([简体中文](docs/CHALLENGE_REFERENCE_ZH.md)) — Reviewed challenge snapshot, predicate conversion rules, known source differences, and research links
- [Changelog](CHANGELOG.md) ([简体中文](CHANGELOG_ZH.md)) — Release history

## License and Independence

Licensed under [AGPL-3.0](LICENSE). If you run a modified version as a network service, you must provide its corresponding source code under AGPL-3.0.

Apple Watch Activity Challenge award models, textures, and stickers are copyrighted by Apple Inc. AppleWatchChallengeRadar is an independent project and is not authorized, sponsored, or endorsed by Apple Inc. The default MESU catalog URLs are public endpoints used by Apple devices, not a documented public API, and Apple may change them at any time.

## AI-Assisted Development

This project was developed with assistance from generative AI.

[![Vibe PR](https://raw.githubusercontent.com/fenxer/llm-things/main/stickers/vibe-pr.svg)](https://github.com/fenxer/llm-things/blob/main/stickers/vibe-pr.svg)
