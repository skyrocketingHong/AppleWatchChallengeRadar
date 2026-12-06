<p align="center">
  <a href="DEPLOYMENT.md">English</a> | 简体中文
</p>

# AppleWatchChallengeRadar 部署指南

## 准备宿主机

安装 Docker Engine 和 Compose 插件。定时服务访问 Apple MobileAsset，现有 Caddy 可继续提供公开日历。Radar 容器以 UID 和 GID `10001` 运行，无需映射端口。

| 用途 | 宿主机默认路径 | 容器路径 |
| :--- | :--- | :--- |
| 配置 | `/opt/apple-watch-challenge-radar/config` | `/config`（只读） |
| SQLite、目录快照和资源缓存 | `/var/lib/apple-watch-challenge-radar` | `/data` |
| 六个 ICS 日历 | `/var/www/apple-watch-challenges` | `/output` |

首次部署可使用仓库 `config/` 初始化配置目录。确保 UID 和 GID `10001` 能读取配置，并可写入两个持久化目录。将私有配置的访问权限限制在可信用户内。Caddy 需要能进入输出目录并读取生成的 ICS 文件。

## 构建与启动

在本仓库执行以下命令。镜像标签对应部署的提交。`CARGO_BUILD_JOBS=1` 可限制小内存主机的构建并发。若宿主机无法完成编译，可在另一台机器按宿主机平台构建，再用 `docker save` 和 `docker load` 传输镜像。

~~~bash
revision=$(git rev-parse HEAD)
export RADAR_IMAGE="apple-watch-challenge-radar:$revision"
docker build --build-arg CARGO_BUILD_JOBS=1 --label "org.opencontainers.image.revision=$revision" -t "$RADAR_IMAGE" .
docker compose -f compose.yaml config --quiet
docker compose -f compose.yaml up -d --wait
~~~

`compose.yaml` 使用宿主机已有的镜像。需要覆盖路径时，在宿主机设置 `RADAR_CONFIG_DIR`、`RADAR_STATE_DIR`、`RADAR_OUTPUT_DIR`，均使用绝对路径。Compose 项目名为 `apple-watch-challenge-radar`，服务名为 `radar`。容器探针读取配置和 SQLite，通过 `status` 另行确认最近一次 Apple 数据更新。

服务启动时运行一次，随后在每小时第 17 分钟加最多 5 分钟的随机延迟时运行。首次导入建立基线并跳过历史通知。定时与手动写入共用持久化目录内的写锁。

## 管理服务

在 FuyaoManager 的 AppleWatchChallengeRadar 部署入口使用上述 Compose 项目和路径。独立的 Radar 仓库提供镜像和 Compose 文件，管理页显示容器状态、最近日志和六个发布的 ICS 日历。SQLite、资源缓存、配置和凭据保留在宿主机。

也可在宿主机直接运维，使用启动时相同的 `RADAR_IMAGE` 和目录变量：

~~~bash
docker compose -f compose.yaml ps
docker compose -f compose.yaml logs --tail=100 radar
docker compose -f compose.yaml exec radar challenge-radar status
docker compose -f compose.yaml exec radar challenge-radar inspect-sources
docker compose -f compose.yaml exec radar challenge-radar generate
~~~

同样可通过 `challenge-radar update` 立即抓取。若写锁已被占用，可查看日志并等待当前任务结束后重试。配置更新后重启服务。更新本地名称、规则描述和参考资料后，可用 `generate` 离线刷新日历。

Webhook URL、Bark Device Key、ntfy Topic 等凭据保存在挂载的私有配置中。本机 Linux 命令仍可使用 `RADAR_WEBHOOK_URL`、`RADAR_BARK_SERVER`、`RADAR_BARK_DEVICE_KEY`、`RADAR_NTFY_SERVER` 和 `RADAR_NTFY_TOPIC` 覆盖。每个变量也支持 `_FILE` 后缀，以对应私有文件的内容作为配置值。

## 延续 Caddy 订阅地址

保留 Caddy 当前的文件根。在现有站点使用 `/calendar/` 路径托管时，配置可沿用以下结构：

~~~caddyfile
handle_path /calendar/* {
    root * /var/www/apple-watch-challenges
    header *.ics Content-Type "text/calendar; charset=utf-8"
    file_server
}
~~~

从现有订阅地址检查 `all.ics`、`history.ics`、`upcoming.ics`、`global.ics`、`cn.ics` 和 `us.ics`。

## 从 Python 定时器迁移

1. 记录旧服务、定时器、运行版本及配置、状态和输出目录的所有权。在旧检出目录之外准备 Docker 镜像和 Compose 文件。
2. 停止 `apple-watch-challenge-radar.timer`，等待 `apple-watch-challenge-radar.service` 退出。备份整个状态目录（包括存在的 SQLite 辅助文件）、已发布输出和配置。保留旧检出目录、Python 软件包、定时器和服务供回滚使用。
3. 让 UID 和 GID `10001` 可以读取配置，拥有状态和输出目录，同时保留 Caddy 对日历的访问权限。使用原状态和输出目录启动 Compose。Rust 服务复用 `challenges.db`、日历 UID 和通知去重键，并在启动时创建新增表。
4. 确认 Compose 健康、`status` 出现成功更新、六个 Caddy 订阅地址可用。确认后禁用旧定时器，防止系统重启后出现两个写入进程。
5. 回滚时先停止 Docker 服务，再恢复旧定时器，按备份恢复原配置和所有权。需要撤销切换期间的数据变化时，一并恢复状态与输出快照。Docker 版本间回滚使用预留的旧镜像及 Compose 配置。
