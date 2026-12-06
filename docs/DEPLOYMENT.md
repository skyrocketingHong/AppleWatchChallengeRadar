<p align="center">
  English | <a href="DEPLOYMENT_ZH.md">简体中文</a>
</p>

# AppleWatchChallengeRadar Deployment Guide

## Prepare the host

Install Docker Engine and the Compose plugin. The scheduled worker contacts Apple MobileAsset and uses the host's existing Caddy server for any public feeds. The Radar container runs as UID and GID `10001` without publishing a port.

| Purpose | Host path default | Container path |
| :--- | :--- | :--- |
| Configuration | `/opt/apple-watch-challenge-radar/config` | `/config` (read-only) |
| SQLite, snapshots and asset cache | `/var/lib/apple-watch-challenge-radar` | `/data` |
| Six ICS feeds | `/var/www/apple-watch-challenges` | `/output` |

Use the files in `config/` to initialize a new configuration directory. Use UID/GID `10001` to read the configuration and write the two persistent directories. Keep private configuration accessible to trusted users only. Caddy needs traversal permission on the output directory and read access to the generated ICS files.

## Build and launch

Run the following from this repository. The image tag identifies the deployed revision. `CARGO_BUILD_JOBS=1` limits concurrent build jobs on smaller hosts. If the Docker host cannot build the image, build for its platform on another machine, then transfer the image with `docker save` and `docker load`.

~~~bash
revision=$(git rev-parse HEAD)
export RADAR_IMAGE="apple-watch-challenge-radar:$revision"
docker build --build-arg CARGO_BUILD_JOBS=1 --label "org.opencontainers.image.revision=$revision" -t "$RADAR_IMAGE" .
docker compose -f compose.yaml config --quiet
docker compose -f compose.yaml up -d --wait
~~~

`compose.yaml` only starts a locally available image. Set `RADAR_CONFIG_DIR`, `RADAR_STATE_DIR`, and `RADAR_OUTPUT_DIR` on the host to use other directories. Use absolute paths. Compose runs one service named `radar` in the `apple-watch-challenge-radar` project. Its local health check reads configuration and SQLite. Use `status` to verify a successful update from Apple separately.

The worker starts an update on launch, then runs each hour at minute 17 with up to five minutes of jitter. The initial import creates the baseline without sending historical notifications. The shared state lock keeps scheduled and manual writes from running concurrently.

## Manage the service

Use the AppleWatchChallengeRadar deployment entry in FuyaoManager with the Compose project and paths above. The Radar repository supplies the image and Compose file independently. The manager shows container status, recent logs and the six published ICS feeds. The SQLite database, asset cache, configuration and credentials stay on the host.

For direct operation on the Docker host, select the same `RADAR_IMAGE` and directory variables used at launch:

~~~bash
docker compose -f compose.yaml ps
docker compose -f compose.yaml logs --tail=100 radar
docker compose -f compose.yaml exec radar challenge-radar status
docker compose -f compose.yaml exec radar challenge-radar inspect-sources
docker compose -f compose.yaml exec radar challenge-radar generate
~~~

Run `challenge-radar update` in the same way to trigger a fetch. If the state lock is held, use the logs to let the current update finish before retrying. To refresh configuration, replace the required YAML files and restart the service. `generate` rebuilds feeds offline after local names, rules or reference data change.

Notification keys such as the webhook URL, Bark device key, and ntfy topic belong in the private mounted configuration. For a native Linux run, the existing `RADAR_WEBHOOK_URL`, `RADAR_BARK_SERVER`, `RADAR_BARK_DEVICE_KEY`, `RADAR_NTFY_SERVER` and `RADAR_NTFY_TOPIC` overrides are accepted. Each also supports a `_FILE` suffix pointing to a private file whose content supplies the value.

## Keep Caddy subscription URLs

Preserve the current Caddy document root. To serve the files under `/calendar/` within an existing virtual host:

~~~caddyfile
handle_path /calendar/* {
    root * /var/www/apple-watch-challenges
    header *.ics Content-Type "text/calendar; charset=utf-8"
    file_server
}
~~~

Check `all.ics`, `history.ics`, `upcoming.ics`, `global.ics`, `cn.ics` and `us.ics` at the existing subscription URLs.

## Migrate from the Python timer

1. Record the old service, timer, running release and ownership of the configuration, state and output roots. Prepare the Docker image and Compose file alongside the existing checkout.
2. Stop `apple-watch-challenge-radar.timer` and wait for `apple-watch-challenge-radar.service` to exit. Back up the entire state directory (including SQLite sidecars if present), published output and configuration. Retain the old checkout, Python package, timer and service for rollback.
3. Allow UID/GID `10001` to read configuration and own the persistent state and output directories. Preserve Caddy's access to the published files. Launch Compose using the existing state and output paths. The Rust worker uses `challenges.db`, keeps the historical calendar UIDs and notification keys, and applies its additional tables on startup.
4. Confirm Compose health, a successful `status` update, and all six Caddy feeds. Disable the old timer after validation so an OS restart cannot start a second writer.
5. To roll back, stop the Docker service before re-enabling the old timer. Restore the saved configuration and ownership. Restore the state and output snapshot together if the cutover's changes must be rolled back. Keep the prior image and the prior Compose configuration for Docker-to-Docker rollbacks.
