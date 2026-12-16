<p align="center"><a href="README.md">English</a> · 简体中文</p>

<h1 align="center">AppleWatchChallengeRadar</h1>

<p align="center">
  监控 Apple MobileAsset 中的 Apple Watch 限定挑战，生成六个 ICS 订阅日历并推送变更通知。
</p>

<p align="center">
  <a href="https://github.com/skyrocketingHong/AppleWatchChallengeRadar/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/skyrocketingHong/AppleWatchChallengeRadar/ci.yml?branch=main&amp;label=CI" alt="CI 状态"></a>
  <img src="https://img.shields.io/badge/Rust-1.94%2B-93450A?logo=rust&amp;logoColor=white" alt="Rust 1.94+">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0"></a>
</p>

AppleWatchChallengeRadar 定时拉取 Apple 公开的 MobileAsset 目录，跟踪 Apple Watch 限定挑战。它把 Current 和 Legacy 两套数据源分开抓取，合并存入 SQLite，生成六个可订阅的 ICS 日历，并在出现新挑战、规则变动或未开始的挑战被撤回时发送通知。

服务由 Rust 编写，通过 Docker Compose 每小时自动运行（可独立部署，也可接入 FuyaoManager），生成的 `.ics` 文件由 Caddy 静态托管。

## 功能

- **双源隔离**：Current（`com.apple.MobileAsset.ActivityChallengeAssets`）与 Legacy（`com.apple.MobileAsset.Activity.Achievements`）各自使用独立适配器。一个源拉取失败，不会影响另一个源，也不会清空已有记录。
- **合并规则明确**：优先采用 Current 字段，缺失部分再由 Legacy 补全，冲突写入日志。跨源关联只认显式配置的别名，绝不按标题模糊匹配；无法识别的规则、运动类型和地区保持原样或标为未知，不把缺失地区当成全球开放。
- **中文条件解读**：把单次训练时长和距离、当日累计值、圆环目标、连续达标天数以及嵌套的 AND/OR 条件翻成直白的中文，同时保留 Apple 原始规则方便核对。日历条目还会附带核对过的名称、贴纸收录数、健身 App 显示日期和参与提示。
- **六个稳定 ICS 订阅源**：生成 `all.ics`、`history.ics`、`upcoming.ics`、`global.ics`、`cn.ics` 和 `us.ics`。文件经临时文件校验、`fsync` 后原子替换，UID 长期固定，只有实际内容变化才递增 `SEQUENCE`。
- **防重通知**：支持通用 Webhook、Bark 和 ntfy。通过持久化的 `event_key` 去重，`bootstrap` 只建初始基线不推送历史挑战，单个通道发送失败不中断整体更新。

## 环境要求

- Rust 1.94 及以上（本地运行和测试）
- 能访问 Apple MobileAsset 目录（`mesu.apple.com`）
- Docker Engine 与 Compose 插件（容器部署）

## 快速开始

仓库 `config/` 里的示例配置默认关闭所有通知通道。

```bash
cargo test --locked
cargo run --locked -- bootstrap --config-dir ./config --state-dir ./var --output-dir ./output
cargo run --locked -- status --config-dir ./config --state-dir ./var
```

常用子命令（均支持 `--config-dir`、`--state-dir` 和 `--output-dir`）：

| 命令 | 作用 |
| --- | --- |
| `challenge-radar bootstrap` | 首次导入并建立基线，不发历史挑战通知 |
| `challenge-radar update` | 拉取目录、合并入库、发送待推通知并刷新有变动的日历 |
| `challenge-radar generate` | 离线重新应用本地名称、规则文案和补充资料，重新生成 ICS |
| `challenge-radar status` | 以 JSON 输出各数据源状态和挑战数量统计 |
| `challenge-radar inspect-sources` | 查看缓存目录中已识别和未识别的条目 |
| `challenge-radar serve` | 启动后先跑一次，之后每小时定时更新 |

## 配置与构建检查

配置目录按优先级依次查找：`--config-dir`、`CHALLENGE_RADAR_CONFIG_DIR`、`/opt/apple-watch-challenge-radar/config`、`./config`。

| 文件 | 用途 |
| --- | --- |
| `config/config.yaml` | 数据源地址、目录路径、日历筛选规则与通知配置 |
| `config/challenge-names.yaml` | 中英文挑战名称（优先匹配完整标识，其次匹配下划线边界前缀） |
| `config/challenge-references.yaml` | 可选，记录已核对的贴纸数量、核对日期以及绑定原始规则的参与说明 |
| `config/challenge-aliases.yaml` | Legacy 标识到统一标识的显式映射 |
| `config/workout-types.yaml` | HealthKit 运动类型编号到中文名称的映射 |

Webhook 地址、Bark 密钥、ntfy 主题等敏感信息应放在宿主机私有配置里，或本机运行时通过 `RADAR_*` / `RADAR_*_FILE` 环境变量传入，程序不会把凭据写入日历或日志。

推送到 `main` 或发起 PR 时，GitHub Actions 会执行以下检查并验证 Docker 镜像：

```bash
cargo fmt --all -- --check
cargo test --locked --all-targets
RADAR_IMAGE=apple-watch-challenge-radar:check docker compose config --quiet
```

## 架构简图

```text
Apple MobileAsset MESU
  ├── Legacy 目录  ──► Legacy 适配器
  └── Current 目录 ──► Current 适配器
                          │
            规范化 / 别名映射 / 合并（SQLite）
                    ┌─────┴─────┐
                    ▼           ▼
              ICS 生成器     通知发送
                    │           │
              Caddy 托管    Webhook / Bark / ntfy
```

抓取、解析、缓存和差异判断都在各自数据源内完成。只有当轮抓取和解析全部成功，才允许判定某条记录被移除，避免上游临时波动误删已知挑战。修改本地名称、条件解析或补充资料时，离线重生成即可刷新日历，不会触发挑战变更通知。

## 仓库结构

| 路径 | 说明 |
| --- | --- |
| `src/` | Rust 命令行、更新流水线、数据源适配、条件解析、SQLite 存储、ICS 生成与通知模块 |
| `config/` | 纳入版本控制的默认 YAML 配置（数据源、名称、补充资料、别名、运动类型） |
| `tests/` | 集成测试及采集自 Apple 的原始条件样本（`tests/fixtures/`） |
| `docs/` | 部署运维指南与挑战解析参考文档 |
| `Dockerfile`、`compose.yaml` | 多阶段镜像构建与定时运行的 Compose 编排 |
| `.github/workflows/` | CI 检查与 Docker 镜像验证 |

## 相关文档

- [部署指南](docs/DEPLOYMENT_ZH.md)（[English](docs/DEPLOYMENT.md)）——Docker Compose 部署、FuyaoManager 接入、Caddy 托管、从旧版 Python 定时器迁移及回滚
- [挑战资料与解析说明](docs/CHALLENGE_REFERENCE_ZH.md)（[English](docs/CHALLENGE_REFERENCE.md)）——核对快照、条件换算规则、已知来源差异与调研参考链接
- [更新日志](CHANGELOG_ZH.md)（[English](CHANGELOG.md)）——版本变更记录

## 许可与独立声明

项目采用 [AGPL-3.0](LICENSE) 开源许可。如果你修改代码后作为网络服务对外提供，需按 AGPL-3.0 提供对应的源代码。

Apple Watch 健身挑战的奖章模型、纹理和贴纸版权归 Apple Inc. 所有。AppleWatchChallengeRadar 是独立项目，未获 Apple Inc. 授权、赞助或认可。默认拉取的 MESU 目录是 Apple 设备使用的公开地址，并非承诺长期不变的公开 API，Apple 可能随时调整。

## AI 辅助开发

本项目在开发过程中使用生成式 AI 协助编码。

[![Vibe PR](https://raw.githubusercontent.com/fenxer/llm-things/main/stickers/vibe-pr.svg)](https://github.com/fenxer/llm-things/blob/main/stickers/vibe-pr.svg)
