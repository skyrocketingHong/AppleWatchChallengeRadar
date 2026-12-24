# AGENTS.md · AppleWatchChallengeRadar

- 任务开始：先读取本文件；项目内另有 README.md / README_ZH.md 与 docs/ 文档，按需阅读。
- 新增的团队约定就近维护，避免重复。

## 版本号与升级规则
- 核对最近正式发布、当前批次、指定目标、冻结与项目特例。声明公开 API，按 [SemVer 2.0.0](https://semver.org/) 校验 `Y.M.P[-预发布][+元数据]`，首段改用年度，首个稳定版确立公开 API。沿用传统 SemVer 的项目以 0.y.z 为初期开发，1.0.0 确立公开 API。新建或获准换年按目标发布日期取 Y，1–5 月取当年末两位，6–12 月取次年末两位。既有 Y 仅明确换年或指定目标才改，换年清零 M、P。破坏兼容须说明影响与迁移方案，确认新年度或保持兼容，不得降作 M/P。
- 三段非负十进制，不补零、不进位。后缀由非空标识以点分隔，仅含 ASCII 字母、数字、连字符，纯数字预发布段禁前导零。三段逐项按数值比较，同版本预发布低于正式，预发布逐段比较，数字按值且低于非数字，其余按 ASCII，同前缀段多者高，忽略元数据。仅无后缀的展示值逐级省略末尾零段，至少保留 Y。已发布内容不可覆盖。
- 按成熟度、累计未发布行为变化、架构与数据兼容性、影响、风险及验证定级，不按数量或标签。每批只升最高一级一次。兼容新增或弃用公开功能升 M，重大内部改进可提议升 M。先给可审查变更、前后版本、依据与影响，获准才 M+1、P 清零。已授权不重问，待批继续授权工作，保持原版，禁改升 P。仅兼容修复在发版或获准升版时自动 P+1。提交、构建、重试及非产品改动不触发升版。
- 发布后未要求发版或升版，修复、开发及提交只推进适用的构建编号。上次正式 Build Train T、序号 r，后续第 k 批（从 1 起，同批只计一次）n=r+k−1。Beta 的 Build Number 拼接 T、标记 9、n。正式版去标记，升 P 沿用 T 和 n（至少 r+1），升 M 字母递增（Z 后 AA），换年数字加一并回到 A，升 M 或换年序号为 n−r+1（至少 1）。
- 按渠道识别标记，不凭数字含 9 判断。Beta 用独立包名后缀 `.beta` 和应用名后缀 ` Beta`，替代 Debug，保留正式标识和签名隔离。末版 Beta 与正式版用同一源码及发布配置，仅版本、标识和名称等分发信息不同。Android versionCode 后缀对应构建号数字部分（含 Beta 标记 9），同包递增，跨包不强求递增。
- 用项目权威工具同步清单、锁与派生文件，核对新发布标题、日志、提交与标签。项目特例优先，自动化冲突先说明。协议、API、数据、内容与依赖版本独立。交代前后版本或未改、依据与验证。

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
