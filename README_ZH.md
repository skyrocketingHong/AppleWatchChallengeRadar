<p align="center">
  <a href="README.md">English</a> | 简体中文
</p>

<h1 align="center">AppleWatchChallengeRadar</h1>

<p align="center">
  面向 Apple Watch 限定挑战的双源监控、ICS 日历订阅与变更通知服务
</p>

<p align="center">
  <a href="https://github.com/skyrocketingHong/AppleWatchChallengeRadar/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/skyrocketingHong/AppleWatchChallengeRadar/ci.yml?branch=main&amp;label=CI" alt="CI 状态"></a>
  <img src="https://img.shields.io/badge/Rust-1.94%2B-93450A?logo=rust&amp;logoColor=white" alt="Rust 1.94 或更高版本">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0 许可证"></a>
</p>

AppleWatchChallengeRadar 持续监控 Apple MobileAsset 中的 Apple Watch 限定挑战定义，将来自 Current 与 Legacy 数据源的信息规范化、合并并写入 SQLite；随后生成可订阅的 ICS 日历，并在挑战新增、业务规则变更或未来挑战撤回时推送通知。

Rust 服务通过 Docker Compose 定时更新，可以独立部署或由 FuyaoManager 管理。Caddy 继续静态托管生成的日历。

## 核心特性

- 将 Current 与 Legacy 两套 MobileAsset 数据源隔离处理；单一源失败不会影响另一源或已保存的数据。
- 以统一的 Canonical Challenge Model 管理挑战标识、日期、地区范围、完成条件与触发器。
- 合并时优先使用 Current 字段，再由 Legacy 补充缺失值，同时记录冲突。
- 将训练时长和距离、当天累计值、圆环目标、连续达标天数及完整的 AND/OR 条件转换为中文；未识别的分支保留原始规则。
- 补充经核对的挑战名称、贴纸收录数量和参与说明，日历同时显示挑战在健身 App 中的可见日期。
- 生成 <code>all</code>、<code>history</code>、<code>upcoming</code>、<code>global</code>、<code>cn</code> 与 <code>us</code> 六个稳定的 ICS Feed。
- 使用原子写入、长期稳定 UID 与递增 SEQUENCE，避免日历客户端重复事件或错误覆盖。
- 通过唯一 <code>event_key</code> 防止重复通知；首次 Bootstrap 只建立基线，不推送历史挑战。
- 支持 Webhook、Bark 与 ntfy；任一通知通道失败不会中断更新流程。

## Apple 数据源

运行时默认使用以下公开的 Apple MobileAsset catalog。它们是配置中的数据入口，并非 Apple 承诺稳定的公开 API；Apple 可能随时调整其 Schema、可用性或内容。

| 数据源 | Asset Type | 运行时 Catalog |
| :--- | :--- | :--- |
| Legacy | <code>com.apple.MobileAsset.Activity.Achievements</code> | [Activity.Achievements Catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_Activity_Achievements/com_apple_MobileAsset_Activity_Achievements.xml) |
| Current | <code>com.apple.MobileAsset.ActivityChallengeAssets</code> | [ActivityChallengeAssets Catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_ActivityChallengeAssets/com_apple_MobileAsset_ActivityChallengeAssets.xml) |

Current 提供挑战定义。Legacy 使用独立适配器，无法识别挑战标识的目录条目可在来源检查中查看，已有记录不会因此撤回。

## 设计原则

- Current 与 Legacy 使用独立的 Adapter 和 Schema，源特定逻辑不进入日历、存储和通知模块。
- 两个源使用稳定的 <code>canonical_id</code>。别名必须显式配置，名称不参与记录合并。
- Current 字段优先于 Legacy 字段，冲突写入日志。可读条件和解析状态始终对应所选的原始规则。
- 先检测各源资源变化，再比较规范化记录。修改本地名称、解析结果或补充资料会刷新日历，不发送挑战变更通知。
- 只有当轮成功抓取并解析的数据源，才能判定记录被移除。请求失败时保留既有数据。
- 未知条件、运动类型和地区保留原值或明确标记为未知；缺少地区数据不代表全球开放。
- ICS 采用临时文件、校验、<code>fsync</code> 与原子替换。UID 保持稳定，业务变更才递增 SEQUENCE。
- 通知报告挑战的发现和变更，日历闹钟提供临近提醒。首次 Bootstrap 建立基线，不发送历史通知。

## 规划与研究参考资料

上方两个 MESU Catalog 是运行时网络输入。补充资料保存为本地快照，并标注核对日期。快照范围、换算规则及公开说明与原始定义的差异见[挑战资料与解析说明](docs/CHALLENGE_REFERENCE_ZH.md)。

| 类别 | 规划阶段保留的参考资料 |
| :--- | :--- |
| Apple 平台与 Asset 研究 | [The Apple Wiki：Asset Types](https://theapplewiki.com/wiki/List_of_asset_types)、[The Apple Wiki：MobileAssets](https://theapplewiki.com/wiki/MobileAssets)、[NewOSXBook：activityawardsd entitlements](https://newosxbook.com/ent.php?exec=activityawardsd)、[Apple Developer：HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype)、[Apple Support：活动圆环目标](https://support.apple.com/guide/watch/adjust-your-activity-ring-goals-apd29b30023c/watchos) |
| 官方挑战公告 | [Apple Newsroom：Get active with Apple Watch（2025）](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/)、[Apple Newsroom：New Year（2026）](https://www.apple.com/newsroom/2026/01/stay-active-in-the-new-year-with-apple-watch/) |
| 挑战历史交叉核对 | [9to5Mac：Yoga Day 2026](https://9to5mac.com/2026/06/16/this-sundays-apple-watch-activity-challenge-celebrates-international-day-of-yoga/)、[9to5Mac：National Fitness Day 2026](https://9to5mac.com/2026/08/04/apple-watch-national-fitness-day-challenge-returns-this-weekend/)、[MacRumors Activity Challenge guide](https://www.macrumors.com/guide/activity-challenge/)、[Kyle Seth Gray 的特殊成就归档](https://kylesethgray.com/a-list-of-apple-watch-special-achievements/)、[Peter Wunder 成就归档](https://projects.peterwunder.de/achievements/) |

## 技术栈

| 范围 | 技术 |
| :--- | :--- |
| 运行时 | Rust 1.94+、Cargo |
| 数据源 | Apple MobileAsset MESU，Current 和 Legacy 适配器 |
| 存储 | SQLite |
| 日历输出 | RFC 5545 |
| 配置 | YAML 和环境变量覆盖 |
| 调度与托管 | Docker Compose、Caddy |
| 质量验证 | Rust 测试、GitHub Actions |

## 快速开始

安装 Rust 1.94 或更高版本。更新任务需要访问 Apple MobileAsset。仓库内的示例配置关闭了各通知通道。

~~~bash
cargo test --locked
cargo run --locked -- bootstrap --config-dir ./config --state-dir ./var --output-dir ./output
cargo run --locked -- status --config-dir ./config --state-dir ./var
~~~

Docker Compose、FuyaoManager 接入及现有数据迁移见[部署指南](docs/DEPLOYMENT_ZH.md)。

## 常用命令

| 命令 | 用途 |
| :--- | :--- |
| `challenge-radar bootstrap` | 建立首轮基线，跳过历史通知 |
| `challenge-radar update` | 抓取、解析、合并、落库、发送通知并刷新受影响的日历 |
| `challenge-radar generate` | 重新应用名称和条件说明，离线生成 ICS |
| `challenge-radar status` | 以 JSON 输出来源状态和挑战统计 |
| `challenge-radar inspect-sources` | 查看已保存目录的识别情况 |
| `challenge-radar serve` | 启动时运行一次，随后每小时执行 |

命令支持 `--config-dir`、`--state-dir` 和 `--output-dir`。

## 架构与数据流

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
                    Caddy 静态托管   Webhook / Bark / ntfy
                         │
                    日历客户端订阅
~~~

数据源的抓取、解析、缓存和差异检测均以源为边界独立执行。Canonical 层只在成功结果间合并，因此临时网络错误或 Apple 上游结构变化不会误删已知挑战。

## 配置与安全边界

配置目录依次按 `--config-dir`、`CHALLENGE_RADAR_CONFIG_DIR`、`/opt/apple-watch-challenge-radar/config` 和 `./config` 查找。

| 文件 | 用途 |
| :--- | :--- |
| `config/config.yaml` | 数据源、路径、日历和通知设置 |
| `config/challenge-names.yaml` | 按完整标识或下划线边界的前缀匹配中英文挑战名称 |
| `config/challenge-references.yaml` | 可选，保存贴纸数量、核对日期及与挑战标识和规则关联的说明 |
| `config/challenge-aliases.yaml` | Legacy 标识到统一标识的显式映射 |
| `config/workout-types.yaml` | 运动类型编号到中文名称的映射 |

通知凭据存放在私有配置中。本地命令也可通过 `RADAR_*_FILE` 或原有 `RADAR_*` 环境变量注入。运行时不把凭据写入日历或通知日志。

## 构建与质量检查

~~~bash
cargo fmt --all -- --check
cargo test --locked --all-targets
RADAR_IMAGE=apple-watch-challenge-radar:check docker compose config --quiet
~~~

推送至 `main` 或以 `main` 为目标发起 Pull Request 时，GitHub Actions 运行上述检查并构建 Docker 镜像。

## 项目结构

~~~text
.github/workflows/     GitHub Actions 验证和镜像构建
config/                纳入版本控制的共享 YAML 配置
src/                   Rust 流水线、命令行、来源适配、存储、日历和通知
tests/fixtures/        Apple 原始条件样本
Cargo.toml             项目信息和依赖定义
Cargo.lock             Rust 依赖锁文件
Dockerfile             多阶段镜像构建
compose.yaml           定时服务、只读配置、持久化状态和输出
docs/                  部署指南和挑战参考资料
~~~

## 文档

| 文档 | 内容 |
| :--- | :--- |
| [DEPLOYMENT.md](./docs/DEPLOYMENT.md) | Docker Compose、FuyaoManager、Caddy、迁移和回滚（英文） |
| [DEPLOYMENT_ZH.md](./docs/DEPLOYMENT_ZH.md) | Docker Compose、FuyaoManager、Caddy、迁移和回滚 |
| [CHANGELOG_ZH.md](./CHANGELOG_ZH.md) | 版本更新记录 |
| [CHALLENGE_REFERENCE.md](./docs/CHALLENGE_REFERENCE.md) | Challenge coverage, rule interpretation, reference data, and known source differences |
| [CHALLENGE_REFERENCE_ZH.md](./docs/CHALLENGE_REFERENCE_ZH.md) | 挑战名称、条件解析、补充资料与已知来源差异 |

## 许可证

本项目使用 [GNU Affero General Public License v3.0](./LICENSE)。通过网络向用户提供修改后的版本时，应遵守 AGPL-3.0 对应源代码提供义务。

## 版权与独立声明

Apple Watch 健身挑战的奖章模型、纹理与贴纸版权归 Apple Inc. 所有。AppleWatchChallengeRadar 为独立项目，未经 Apple Inc. 授权、赞助或认可。

## AI 辅助开发

本项目在开发过程中使用生成式 AI 协助编码。

[![Vibe PR](https://raw.githubusercontent.com/fenxer/llm-things/main/stickers/vibe-pr.svg)](https://github.com/fenxer/llm-things/blob/main/stickers/vibe-pr.svg)
