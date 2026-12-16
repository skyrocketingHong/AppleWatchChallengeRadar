<p align="center">English · <a href="DEPLOYMENT_ZH.md">简体中文</a></p>

# Deployment Guide

## Host Setup

Install Docker Engine and the Compose plugin. The container runs as UID/GID `10001`, does not expose any ports, fetches Apple MobileAsset catalogs outbound, and writes `.ics` files for your existing Caddy server to host.

| Purpose | Default host path | Container path |
| --- | --- | --- |
| Configuration | `/opt/apple-watch-challenge-radar/config` | `/config` (read-only) |
| SQLite database, catalog snapshots, and asset cache | `/var/lib/apple-watch-challenge-radar` | `/data` |
| Six ICS feeds | `/var/www/apple-watch-challenges` | `/output` |

Copy the defaults from `config/` to initialize a fresh config directory. Give UID/GID `10001` read access to the config directory and write access to both persistent directories. Restrict private config files to trusted users only, and make sure Caddy can traverse the output directory and read the generated `.ics` files.

## Build and Start

Run these commands from the repository root. Tagging the image with the Git commit makes it clear which revision is running. On low-memory hosts, `CARGO_BUILD_JOBS=1` keeps compilation from spiking RAM. If the server cannot compile Rust directly, build for the target architecture on another machine and move the image with `docker save` / `docker load`.

```bash
revision=$(git rev-parse HEAD)
export RADAR_IMAGE="apple-watch-challenge-radar:$revision"
docker build --build-arg CARGO_BUILD_JOBS=1 --label "org.opencontainers.image.revision=$revision" -t "$RADAR_IMAGE" .
docker compose -f compose.yaml config --quiet
docker compose -f compose.yaml up -d --wait
```

`compose.yaml` sets `pull_policy: never` and only starts a local image. To use custom host paths, set `RADAR_CONFIG_DIR`, `RADAR_STATE_DIR`, and `RADAR_OUTPUT_DIR` to absolute paths.

Compose starts a single service (`radar`) in the `apple-watch-challenge-radar` project. Its healthcheck verifies the config and SQLite schema locally; check `status` separately to confirm Apple fetches are succeeding.

The service runs once on startup, then every hour at minute 17 with up to 5 minutes of random jitter. The first import creates the baseline without sending historical notifications. A lock file in the state directory keeps scheduled and manual writes from overlapping.

## Routine Operations

If you use FuyaoManager, point its AppleWatchChallengeRadar entry at the same Compose project name and host paths. This repo builds the image and ships `compose.yaml` independently; FuyaoManager shows container status, recent logs, and the six published feeds while SQLite, caches, configs, and secrets stay on the host.

For direct CLI operations on the host (export the same `RADAR_IMAGE` and path variables used at launch):

```bash
docker compose -f compose.yaml ps
docker compose -f compose.yaml logs --tail=100 radar
docker compose -f compose.yaml exec radar challenge-radar status
docker compose -f compose.yaml exec radar challenge-radar inspect-sources
docker compose -f compose.yaml exec radar challenge-radar generate
```

- Run `challenge-radar update` via `exec` to trigger an immediate fetch. If the write lock is busy, check the logs and wait for the current run to finish.
- After editing YAML config files on the host, restart the container so it reloads them.
- After updating local challenge names, parsing rules, or reference notes, run `generate` to rebuild ICS feeds offline.

Keep webhook URLs, Bark device keys, and ntfy topics inside the private mounted config. Native Linux runs also accept `RADAR_WEBHOOK_URL`, `RADAR_BARK_SERVER`, `RADAR_BARK_DEVICE_KEY`, `RADAR_NTFY_SERVER`, and `RADAR_NTFY_TOPIC`, or their `_FILE` variants pointing to secret files.

## Serving Feeds with Caddy

Keep your existing Caddy document root. To serve the feeds under `/calendar/` inside an existing site block:

```caddyfile
handle_path /calendar/* {
    root * /var/www/apple-watch-challenges
    header *.ics Content-Type "text/calendar; charset=utf-8"
    file_server
}
```

Verify that `all.ics`, `history.ics`, `upcoming.ics`, `global.ics`, `cn.ics`, and `us.ics` are reachable at your subscription URLs.

## Migrating from the Legacy Python Timer

1. Record the existing systemd service/timer status, running version, and ownership of the config, state, and output directories. Build the Docker image and prepare `compose.yaml` outside the old checkout.
2. Stop `apple-watch-challenge-radar.timer` and wait for `apple-watch-challenge-radar.service` to exit. Back up the full state directory (including any SQLite WAL/SHM sidecar files), published ICS output, and config. Keep the old checkout, Python package, timer, and service intact for rollback.
3. Grant UID/GID `10001` read access to the config and ownership of the state and output directories while keeping Caddy's read access to the output files. Start Compose against the existing state and output paths. The Rust worker reuses `challenges.db`, preserves calendar UIDs and notification deduplication keys, and adds its new tables on startup.
4. Check Compose health, verify a successful fetch in `status`, and confirm all six Caddy URLs still serve valid feeds. Once verified, disable the old systemd timer so a reboot cannot start a second writer.
5. **Rollback**: Stop the Docker container before re-enabling the old timer, then restore the saved config and directory ownership. If you need to undo data written after cutover, restore the backed-up state and output directories together. For Docker-to-Docker rollbacks, switch back to the previous image tag and Compose file.
