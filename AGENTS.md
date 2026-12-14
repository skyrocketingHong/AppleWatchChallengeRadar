# AGENTS.md · AppleWatchChallengeRadar

- 任务开始：先读取本文件；项目内另有 README.md / README_ZH.md 与 docs/ 文档，按需阅读。
- 新增的团队约定就近维护，避免重复。

## 版本号与升级规则
Verify baseline, batch & repo exceptions. Explicit target wins. Unpadded decimal Y.M.P. New Y=(target year+1)%100. Existing Y changes only by explicit annual/target request. Annual +1 resets M,P. Judge maturity, cumulative unreleased behavior, architecture/data compatibility, impact, risk & checks, never counts/labels.
M: present reviewable changes, old/new, basis & impact. Ask unless preapproved. Only with approval M+1,P=0. Pending: continue authorized work without bump or patch substitution. Small deliverable fix: auto P+1. Highest bump once/batch, higher fields unchanged, 9→10. No bumps for builds, retries, commits or non-product changes.
Sync manifests/locks via canonical tools. Flag conflicting automation, never bypass approval. Keep build counters/trains, versionCode, protocol/API, content and dependency versions independent. Align new release titles/commits/logs and tags. Display may omit only zero P. Preserve history. Report before/after or unchanged, authority/rationale & verification.

## 文档与发布

- 双语 README：英文 `README.md` + 简体中文 `README_ZH.md`，顶部语言切换行、居中标题、shields.io 徽章行；修改任一侧必须同一次提交内同步另一侧。
- 许可证：`AGPL-3.0-only`。
- Commit：英文 Conventional Commits；发布提交固定为 `chore(release): <营销版本>`；默认不 push，仅在用户明确要求时推送远程。
- 审查过程记录留在本地，不随业务变更提交。
- 安全红线：私钥路径、密码、别名、令牌、订阅地址等敏感信息不得写进源码、文档、日志或长期记忆。

## 项目档案

- 定位：监控 Apple MobileAsset 中 Apple Watch 限定挑战定义的双源服务，生成六个稳定 ICS Feed 并在变更时推送通知；在独立仓库构建 Rust 镜像，通过 Docker Compose 定时运行，由 FuyaoManager 管理；Caddy 继续静态托管已发布文件。
- 技术栈：Rust、Docker Compose、SQLite、ICS 生成、Webhook/Bark/ntfy 通知。

### 关键设计原则（修改时必须遵守）

- Current 与 Legacy 双源独立 Adapter，源特定逻辑不得泄漏到日历、存储、通知模块；单一源失败不影响另一源与已存数据。
- 字段合并优先级：人工 Override → Current → Legacy → 程序推导；冲突必须记录，禁止静默覆盖。
- identifier alias 只能由显式配置提供，禁止按标题模糊匹配。
- 失败不等于删除：只有抓取解析成功才允许判断记录被移除。
- 保留不确定性：未知 Predicate、运动类型、地区保留 raw 或 unknown；地区未知绝不误判为全球。
- ICS 用临时文件 + 校验 + fsync 原子替换；UID 长期稳定，业务变更才递增 SEQUENCE；Bootstrap 只建基线不推送历史。
- 通过唯一 `event_key` 防止重复通知；任一通知通道失败不中断更新流程。

### 挑战解析与补充资料

- 补充资料按核实过的完整 Apple 标识写入 `config/challenge-references.yaml`，保留核对日期和对应原始规则；不按标题关联，不以网页说明覆盖 Apple 原始规则、日期或未知地区。
- 与规则有关的参考说明绑定 `note_predicate`；原始规则改变后停止显示旧说明。网页与 Apple 定义不一致时分别注明，不静默选取一个门槛。
- Predicate 解析必须保留完整布尔关系；未知分支不能被忽略。合并时，原始规则、可读条件和解析状态必须来自同一数据源记录。
- 时长与距离仅对已核对的门槛做展示换算，保留其他数值精度；不能统一加30秒再四舍五入。扩展解析时同步补充真实规则样本和回归覆盖。
- 本地名称、解析和参考资料更新应可通过 `generate` 离线应用，并在后续 `update` 中生效；不要求删除数据库或重新下载未变资源，不因此发送挑战变更通知。
- 日历说明和 README 保留 Apple 挑战素材版权及项目独立性声明；不得将本项目描述为经 Apple 授权、赞助或认可的服务。
- 生产容器使用固定 Compose 项目 `apple-watch-challenge-radar` 和服务 `radar`，保留既有 SQLite、Caddy 输出根和六个 ICS 文件名。配置只读挂载。核对容器镜像标签、SQLite 状态和文件发布结果确认部署；从旧 timer 迁移时先停止旧写入，再启动容器。

Public-safe rules only: relative paths, sanitized examples. Keep personal settings, credentials, device IDs, internal endpoints and ops notes out. Check diff and references before commit. Preserve safety checks.
