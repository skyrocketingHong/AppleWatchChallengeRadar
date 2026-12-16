<p align="center"><a href="DEPLOYMENT.md">English</a> · 简体中文</p>

# 部署指南

## 准备宿主机

在宿主机安装 Docker Engine 和 Compose 插件。容器以 UID/GID `10001` 运行，不暴露端口，只主动访问 Apple MobileAsset，并把生成的 `.ics` 文件写到宿主机目录供现有 Caddy 托管。

| 用途 | 宿主机默认路径 | 容器内路径 |
| --- | --- | --- |
| 配置文件 | `/opt/apple-watch-challenge-radar/config` | `/config`（只读） |
| SQLite、目录快照和资源缓存 | `/var/lib/apple-watch-challenge-radar` | `/data` |
| 六个 ICS 日历文件 | `/var/www/apple-watch-challenges` | `/output` |

首次部署时，直接把仓库里的 `config/` 复制到宿主机配置目录作为初始配置。给 UID/GID `10001` 配置目录的读权限，以及两个持久化目录的读写权限。私有配置只留给可信用户访问；同时确保 Caddy 能进入输出目录并读取生成的 `.ics` 文件。

## 构建与启动

在仓库根目录执行以下命令。用 Git 提交哈希打镜像标签，方便确认线上跑的是哪一版；小内存机器可以加上 `CARGO_BUILD_JOBS=1` 限制编译并发。如果宿主机不方便直接编译，可以在别的机器按目标架构编好镜像，再用 `docker save` / `docker load` 导入。

```bash
revision=$(git rev-parse HEAD)
export RADAR_IMAGE="apple-watch-challenge-radar:$revision"
docker build --build-arg CARGO_BUILD_JOBS=1 --label "org.opencontainers.image.revision=$revision" -t "$RADAR_IMAGE" .
docker compose -f compose.yaml config --quiet
docker compose -f compose.yaml up -d --wait
```

`compose.yaml` 配置了 `pull_policy: never`，只启动宿主机本地已有镜像。想换宿主机目录时，设置 `RADAR_CONFIG_DIR`、`RADAR_STATE_DIR` 和 `RADAR_OUTPUT_DIR`（均用绝对路径）。

Compose 会在 `apple-watch-challenge-radar` 项目下启动单个 `radar` 服务。容器健康检查只验证配置和 SQLite 结构是否正常，最近一次 Apple 数据有没有拉成功需要另看 `status`。

服务启动后会立刻跑一次，之后在每小时第 17 分钟加上最多 5 分钟随机延迟运行。首次导入只建立基线，不推送历史挑战。状态目录里的锁文件会防止定时任务和手动命令同时写入。

## 日常运维

接入 FuyaoManager 时，在对应部署入口填好上面的 Compose 项目名和宿主机路径即可。镜像和 `compose.yaml` 仍由本仓库独立维护，FuyaoManager 负责展示容器状态、最近日志和六个日历地址，SQLite、缓存、配置和凭据全部留在宿主机。

在宿主机直接操作容器时，先导出启动时用过的 `RADAR_IMAGE` 和目录变量：

```bash
docker compose -f compose.yaml ps
docker compose -f compose.yaml logs --tail=100 radar
docker compose -f compose.yaml exec radar challenge-radar status
docker compose -f compose.yaml exec radar challenge-radar inspect-sources
docker compose -f compose.yaml exec radar challenge-radar generate
```

- 手动触发一次拉取：用 `exec` 执行 `challenge-radar update`。如果提示写锁被占用，先看日志，等当前任务跑完再试。
- 修改宿主机 YAML 配置后，重启容器使其生效。
- 更新本地挑战名称、解析规则或补充资料后，跑一次 `generate` 即可离线刷新日历。

Webhook URL、Bark Device Key、ntfy Topic 等凭据放在挂载的私有配置里。本机直接跑 Linux 二进制时，也支持 `RADAR_WEBHOOK_URL`、`RADAR_BARK_SERVER`、`RADAR_BARK_DEVICE_KEY`、`RADAR_NTFY_SERVER`、`RADAR_NTFY_TOPIC` 环境变量，以及带 `_FILE` 后缀的凭据文件路径变量。

## Caddy 静态托管

沿用现有的 Caddy 文件根目录。在已有站点配置里通过 `/calendar/` 暴露日历时，可参考以下写法：

```caddyfile
handle_path /calendar/* {
    root * /var/www/apple-watch-challenges
    header *.ics Content-Type "text/calendar; charset=utf-8"
    file_server
}
```

配置好后，逐个检查 `all.ics`、`history.ics`、`upcoming.ics`、`global.ics`、`cn.ics` 和 `us.ics` 能否正常访问。

## 从旧版 Python 定时器迁移

1. 记录旧 systemd 服务和定时器状态、当前运行版本，以及配置、状态、输出三个目录的所有权。在旧代码目录之外准备好 Docker 镜像和 `compose.yaml`。
2. 停止 `apple-watch-challenge-radar.timer`，等 `apple-watch-challenge-radar.service` 完全退出。完整备份状态目录（包括 SQLite 可能存在的 WAL/SHM 辅助文件）、已发布的日历文件和配置。旧代码目录、Python 包、定时器和服务先保留，方便回滚。
3. 给 UID/GID `10001` 配置目录读权限，以及状态和输出目录的所有权，同时保住 Caddy 对输出文件的读权限。指向原有状态和输出目录启动 Compose。Rust 服务会直接复用 `challenges.db`、历史日历 UID 和通知去重键，并在启动时自动建好新增表。
4. 确认容器健康、`status` 显示抓取成功、六个 Caddy 订阅地址都能正常打开后，禁用旧 systemd 定时器，避免机器重启后出现两个进程同时写库。
5. **回滚**：先停掉 Docker 容器，再重新启用旧定时器，并按备份恢复原配置和目录所有权。如果要撤回切换之后的新增写入，把状态目录和输出目录备份一起还原。Docker 版本间回滚只需切回旧镜像标签和旧 `compose.yaml`。
