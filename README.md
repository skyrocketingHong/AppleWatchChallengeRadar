<p align="center">
  English | <a href="README_ZH.md">简体中文</a>
</p>

<h1 align="center">AppleWatchChallengeRadar</h1>

<p align="center">
  Dual-source Apple Watch Limited Edition Challenge monitoring, ICS feeds, and change notifications
</p>

<p align="center">
  <a href="https://github.com/skyrocketingHong/AppleWatchChallengeRadar/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/skyrocketingHong/AppleWatchChallengeRadar/ci.yml?branch=main&amp;label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/Rust-1.94%2B-93450A?logo=rust&amp;logoColor=white" alt="Rust 1.94 or later">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0 license"></a>
</p>

AppleWatchChallengeRadar monitors Apple MobileAsset definitions for Apple Watch Limited Edition Challenges. It keeps the Current and Legacy sources independent, normalizes and merges their results into SQLite, publishes stable ICS calendar feeds, and notifies you when a challenge is added, materially updated, or withdrawn before it starts.

A Rust service runs the updates in Docker Compose. The repository can be deployed independently or managed from FuyaoManager. Caddy continues to serve the generated calendar files.

## Highlights

- Processes the Current and Legacy MobileAsset sources independently, so one failed source never overwrites successful data from the other.
- Represents challenges with a canonical model for identifiers, date ranges, regional availability, completion rules, and triggers.
- Prefers Current fields and uses Legacy to fill missing values, while recording conflicts.
- Describes workout duration and distance, daily totals, ring goals, consecutive days, and complete AND/OR conditions in Chinese. Unknown branches retain the original rule.
- Adds verified challenge names, listed sticker counts, and participation notes. Calendar entries also show when the challenge appears in the Fitness app.
- Publishes six stable feeds: <code>all</code>, <code>history</code>, <code>upcoming</code>, <code>global</code>, <code>cn</code>, and <code>us</code>.
- Uses atomic ICS writes, stable UIDs, and incrementing SEQUENCE values to work reliably with calendar clients.
- Deduplicates notifications with a persistent <code>event_key</code>; Bootstrap records history without sending historical alerts.
- Supports generic Webhook, Bark, and ntfy providers. A provider failure does not stop the update pipeline.

## Apple Data Sources

The runtime uses the following public Apple MobileAsset catalog endpoints. They are configuration defaults, not a documented Apple public API; Apple may change their schema, availability, or contents without notice.

| Source | Asset type | Runtime catalog |
| :--- | :--- | :--- |
| Legacy | <code>com.apple.MobileAsset.Activity.Achievements</code> | [Activity.Achievements catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_Activity_Achievements/com_apple_MobileAsset_Activity_Achievements.xml) |
| Current | <code>com.apple.MobileAsset.ActivityChallengeAssets</code> | [ActivityChallengeAssets catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_ActivityChallengeAssets/com_apple_MobileAsset_ActivityChallengeAssets.xml) |

The Current source provides challenge definitions. Legacy uses its own adapter. Catalog entries without a recognized challenge identifier remain visible in source inspection and cannot withdraw stored records.

## Design Principles

- Current and Legacy use separate adapters and schemas; source-specific behavior stays out of calendar, storage, and notification code.
- Both sources use a stable <code>canonical_id</code>. Aliases require explicit configuration. Names never determine whether records are merged.
- Current fields take precedence over Legacy fields. Conflicts are logged. The readable condition and parse status always belong to the selected original rule.
- Asset changes are detected per source before comparing canonical records. Changes to local names, parsing, or reference data refresh calendars without sending challenge-change notifications.
- A source may mark records removed only after a successful fetch and parse. A failed request leaves prior records intact.
- Unknown conditions, workout types, and regional scope retain their original values or an explicit unknown label. Missing region data never means global availability.
- ICS writes use a temporary file, validation, <code>fsync</code>, and atomic replacement. UIDs remain stable; business changes increment SEQUENCE.
- Notifications report discoveries and changes. Calendar alarms provide upcoming reminders. Bootstrap establishes the baseline without historical notifications.

## Planning and Research References

The two MESU catalogs above are the runtime network inputs. Supplementary challenge data is stored locally with a review date. See [challenge coverage and interpretation](docs/CHALLENGE_REFERENCE.md) for the snapshot, conversion rules, and differences between published descriptions and raw definitions.

| Category | References retained from planning |
| :--- | :--- |
| Apple platform and asset research | [The Apple Wiki: asset types](https://theapplewiki.com/wiki/List_of_asset_types), [The Apple Wiki: MobileAssets](https://theapplewiki.com/wiki/MobileAssets), [NewOSXBook: activityawardsd entitlements](https://newosxbook.com/ent.php?exec=activityawardsd), [Apple Developer: HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype), [Apple Support: Activity ring goals](https://support.apple.com/guide/watch/adjust-your-activity-ring-goals-apd29b30023c/watchos) |
| Official challenge announcements | [Apple Newsroom: Get active with Apple Watch (2025)](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/), [Apple Newsroom: New Year (2026)](https://www.apple.com/newsroom/2026/01/stay-active-in-the-new-year-with-apple-watch/) |
| Challenge history cross-checks | [9to5Mac: Yoga Day 2026](https://9to5mac.com/2026/06/16/this-sundays-apple-watch-activity-challenge-celebrates-international-day-of-yoga/), [9to5Mac: National Fitness Day 2026](https://9to5mac.com/2026/08/04/apple-watch-national-fitness-day-challenge-returns-this-weekend/), [MacRumors Activity Challenge guide](https://www.macrumors.com/guide/activity-challenge/), [Kyle Seth Gray’s special-achievement archive](https://kylesethgray.com/a-list-of-apple-watch-special-achievements/), [Peter Wunder’s achievements archive](https://projects.peterwunder.de/achievements/) |

## Technology

| Area | Main technologies |
| :--- | :---------------- |
| Runtime | Rust 1.94+, Cargo |
| Sources | Apple MobileAsset MESU, Current and Legacy adapters |
| Storage | SQLite |
| Calendar output | RFC 5545 |
| Configuration | YAML and environment variable overrides |
| Scheduling and hosting | Docker Compose and Caddy |
| Quality | Rust tests and GitHub Actions |

## Quick Start

Install Rust 1.94 or later. Network access to Apple MobileAsset is required for updates. The tracked sample configuration has disabled notification providers.

~~~bash
cargo test --locked
cargo run --locked -- bootstrap --config-dir ./config --state-dir ./var --output-dir ./output
cargo run --locked -- status --config-dir ./config --state-dir ./var
~~~

Use [the deployment guide](docs/DEPLOYMENT.md) for Docker Compose, FuyaoManager, and migration of existing state and feeds.

## Commands

| Command | Purpose |
| :--- | :--- |
| `challenge-radar bootstrap` | Perform a first import without historical notifications |
| `challenge-radar update` | Fetch, parse, merge, persist, notify, and regenerate affected feeds |
| `challenge-radar generate` | Refresh names and conditions, then regenerate ICS files offline |
| `challenge-radar status` | Show source and challenge statistics as JSON |
| `challenge-radar inspect-sources` | Show discovery results for the stored catalogs |
| `challenge-radar serve` | Run immediately and then once an hour |

The CLI accepts `--config-dir`, `--state-dir` and `--output-dir`.

## Architecture

~~~text
Apple MobileAsset MESU
        │
        ├── Legacy Source ──► Legacy Adapter
        └── Current Source ─► Current Adapter
                                 │
                    Canonical Normalize / Alias / Merge
                                 │
                              SQLite
                         ┌───────┴────────┐
                         ▼                ▼
                    ICS Generator   Notification Manager
                         │                │
                    Caddy hosting    Webhook / Bark / ntfy
                         │
                    Calendar clients
~~~

Fetching, parsing, caching, and change detection are bounded by each source. Canonical merging therefore only uses successful input and avoids deleting known challenges because of a transient upstream failure.

## Configuration and Security

The configuration directory is selected by `--config-dir`, `CHALLENGE_RADAR_CONFIG_DIR`, `/opt/apple-watch-challenge-radar/config`, then `./config` in priority order.

| File | Purpose |
| :--- | :--- |
| <code>config/config.yaml</code> | Source, path, feed, and notification settings |
| <code>config/challenge-names.yaml</code> | Chinese and English names, matched by exact identifier or prefix ending at an underscore boundary |
| <code>config/challenge-references.yaml</code> | Optional listed sticker counts, review dates, and notes tied to verified identifiers and rules |
| <code>config/challenge-aliases.yaml</code> | Legacy-to-canonical identifier mappings |
| <code>config/workout-types.yaml</code> | Workout type number to Chinese name mappings |

Keep notification credentials in private configuration or pass them to the native CLI through `RADAR_*_FILE` or the existing `RADAR_*` environment variables. The runtime never writes them into the calendars or notification logs.

## Quality Checks

~~~bash
cargo fmt --all -- --check
cargo test --locked --all-targets
RADAR_IMAGE=apple-watch-challenge-radar:check docker compose config --quiet
~~~

GitHub Actions runs these checks and builds the Docker image on pushes and pull requests targeting `main`.

## Project Layout

~~~text
.github/workflows/     GitHub Actions validation and image build
config/                Shared, version-controlled YAML configuration
src/                   Rust pipeline, CLI, source adapters, storage, calendars, notifications
tests/fixtures/        Recorded Apple predicate data
Cargo.toml             Package metadata and dependencies
Cargo.lock             Locked Rust dependencies
Dockerfile             Multi-stage image build
compose.yaml           Scheduled service, read-only config, persistent state and output
docs/                  Deployment guides and challenge references
~~~

## Documentation

| Document | Contents |
| :--- | :--- |
| [DEPLOYMENT.md](./docs/DEPLOYMENT.md) | Docker Compose, FuyaoManager, Caddy, migration and rollback |
| [DEPLOYMENT_ZH.md](./docs/DEPLOYMENT_ZH.md) | 简体中文部署、运维、升级与故障排查指南 |
| [CHANGELOG.md](./CHANGELOG.md) | Release history |
| [CHALLENGE_REFERENCE.md](./docs/CHALLENGE_REFERENCE.md) | Challenge coverage, rule interpretation, reference data, and known source differences |
| [CHALLENGE_REFERENCE_ZH.md](./docs/CHALLENGE_REFERENCE_ZH.md) | 挑战名称、条件解析、补充资料与已知来源差异 |

## License

This project is licensed under the [GNU Affero General Public License v3.0](./LICENSE). If you run a modified version as a network service, you must make the corresponding source code available to its users under AGPL-3.0.

## Copyright and Independence

Apple Watch Activity Challenge award models, textures, and stickers are copyrighted by Apple Inc. AppleWatchChallengeRadar is an independent project and is not authorized, sponsored, or endorsed by Apple Inc.

## AI-Assisted Development

Generative AI was used to assist with coding during the development of this project.

[![Vibe PR](https://raw.githubusercontent.com/fenxer/llm-things/main/stickers/vibe-pr.svg)](https://github.com/fenxer/llm-things/blob/main/stickers/vibe-pr.svg)
