[简体中文](CHANGELOG_ZH.md)

# Changelog

## [27] - 2026-12-24

- Adopt annual service versions while retaining feed URLs, event identities and calendar revision semantics.

## [0.2.0] - 2026-12-06

### Changed

- Replaced the Python runtime and systemd timer with a Rust CLI and scheduled Docker Compose service. The SQLite schema, configuration, six calendar filenames, calendar UIDs, and notification keys carry over.
- Added a read-only Docker health check, bounded container logs, and an exclusive writer lock shared by scheduled and manual runs.
- Kept failed notification deliveries pending and retained the successful provider receipts across retries.
