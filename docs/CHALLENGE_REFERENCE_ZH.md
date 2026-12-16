<p align="center"><a href="CHALLENGE_REFERENCE.md">English</a> · 简体中文</p>

# 挑战资料与解析说明

2026 年 10 月 10 日，我们将 96 项公开挑战资料与 Apple Current 目录（`com.apple.MobileAsset.ActivityChallengeAssets`）里的 96 份挑战定义逐条核对。这批快照涵盖 20 类挑战和 35 种不同的 Predicate。以上数字只代表本次核对结果，不代表未来新上架的挑战也已覆盖。

## 运行时数据源

程序默认从以下两个公开的 Apple MobileAsset 目录拉取数据。它们只是配置默认值，并非 Apple 承诺稳定的公开 API：

| 数据源 | Asset Type | 目录地址 |
| --- | --- | --- |
| Legacy | `com.apple.MobileAsset.Activity.Achievements` | [Activity.Achievements Catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_Activity_Achievements/com_apple_MobileAsset_Activity_Achievements.xml) |
| Current | `com.apple.MobileAsset.ActivityChallengeAssets` | [ActivityChallengeAssets Catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_ActivityChallengeAssets/com_apple_MobileAsset_ActivityChallengeAssets.xml) |

目录里缺少可识别挑战标识的条目，依然可以在 `inspect-sources` 输出里看到，不会把已有记录误判为撤回。

## 名称与标识匹配

`config/challenge-names.yaml` 保存中英文挑战名称。匹配时优先看完整标识，其次才看类别前缀，且前缀必须卡在下划线边界（例如 `EARTH_DAY` 不会误匹配 `EARTH_DAYLIGHT_2026`）。Current 与 Legacy 之间是不是同一个挑战，只看 `config/challenge-aliases.yaml` 里的显式别名映射。

| 标识前缀 | 中文名称 |
| --- | --- |
| `NEW_YEAR` | 迎新年完美圆环挑战 |
| `HEART_MONTH` | 心脏月挑战 |
| `EARTH_DAY` | 世界地球日挑战 |
| `DANCE_DAY` | 国际舞蹈日挑战 |
| `RUNNING_DAY` | 全球跑步日挑战 |
| `YOGA_DAY` | 国际瑜伽日挑战 |
| `CHINA_FITNESS_DAY` | 全民健身日挑战 |
| `NATIONAL_PARKS` | 国家公园挑战 |
| `VETERANS_DAY` | 退伍军人节挑战 |
| `MEDITATION_DAY` | 世界冥想日挑战 |
| `MINDFUL_MONTH` | 世界心理健康日挑战 |
| `CLOSE_YOUR_RINGS_DAY` | 全球合上圆环日 |
| `WOMENS_DAY` | 国际妇女节挑战 |
| `UNITY_MONTH` | 团结挑战 |
| `LUNAR_NEW_YEAR` | 春节挑战 |
| `JAPAN_HEALTH_DAY` | 日本体育节挑战 |
| `RUSSIA_FITNESS_DAY` | 体育文化日挑战 |
| `ENVIRONMENT_DAY` | 世界环境日挑战 |
| `MOTHERS_DAY_US` | 母亲节挑战 |
| `TURKEY_TROT` | 感恩节挑战 |

## 完成条件解析

| Apple 字段 | 中文说明对应的含义 |
| --- | --- |
| `workout.duration`、`workout.kilometers` | 单次体能训练的时长或距离；同时出现时，两项必须在同一次训练中达标 |
| `workout.type` | 可计入挑战的运动类型，编号按 `config/workout-types.yaml` 查表 |
| `currentMovePercentage`、`currentExercisePercentage`、`currentStandPercentage` | 当天对应圆环目标的完成比例（`1.0` 为 100%，`2.0` 为 200%） |
| `currentMoveStreak`、`currentExerciseStreak`、`currentStreakForAllActivity` | 连续合上活动圆环、锻炼圆环或全部三个圆环的天数 |
| `todayExerciseValue` | 当天累计计入锻炼圆环的分钟数，不等同于单次训练时长 |
| `todayStandValue` | 当天达成站立目标的小时数，不要求连续站立 |
| `todayMindfulMinutesValue` | 当天累计记录的正念分钟数 |
| `dayOfWeekForToday == dayOfWeekForLastDayOfFitnessWeek` | 在健身周最后一天达标（见于 2017 年迎新年挑战） |

解析器会完整保留 `AND`、`OR` 和括号分组。只要任意分支解不出来，整条规则就标为未解析并原样保留原文。Current 和 Legacy 合并时，原始规则、中文说明和解析状态必须出自同一条被选中的数据源记录。

运动类型编号对照 [Apple HealthKit 的 HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype) 和 SDK 头文件核对过，补充了骑行、徒步、游泳、步行和轮椅步行；表里没有的编号会直接标为未识别。

### 门槛数值换算

Apple 有时会在原始规则里把门槛设得比宣传略低一点，避免用户差几秒或几米拿不到奖章。程序只对核对过的 `>=` 门槛做展示换算：

- `570`、`1170`、`1770` 秒分别显示为 10、20、30 分钟；
- `4.98897` 公里显示为 5 公里。

其他数值全部保留原精度，严格大于 `>` 的条件也不套用换算：例如 `660` 秒显示为 11 分钟，`900` 秒显示为 15 分钟，`1.609` 公里保持 `1.609` 公里。日历正文默认同时附上 Apple 原始规则，方便自行核对。

## 日历里的补充资料

`config/challenge-references.yaml` 按完整标识可选提供贴纸收录数、核对日期和参与说明。没核实过的挑战不瞎猜，旧环境就算缺了这个文件也能正常跑。

日历条目会额外展示健身 App 可见日期、贴纸收录数和参与说明；挑战日期、开放地区、提醒日期和原始规则仍然完全以 Apple 为准，不用外部资料补全未知地区或覆盖官方定义。

- **贴纸数量**：只代表核对当天参考资料收录的数量，不一定等于全部奖励。例如 [Apple 全球合上圆环日公告](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/)把奖章、动画贴纸和动画徽章分开计算，第三方归档的统计口径可能更少。
- **参与日期与获奖日期**：有些挑战需要提前几天开始。例如 2018 至 2020 年心脏月挑战要求 2 月 8 日至 14 日每天合上锻炼圆环，奖章只在 2 月 14 日发放；2017 年迎新年挑战要求在 1 月内完成完整的一周（周一至周日）。补充说明会点出这类差别，但日历起止时间保持 Apple 原始定义。

### 已知来源差异

2026 年世界心理健康日的公开网页说明写的是“10 分钟冥想或体能训练”，但核对时 Apple 的原始规则是：

```text
todayMindfulMinutesValue >= 10 OR workout.duration >= 300
```

因此程序按原始规则翻译为“当天累计至少 10 分钟正念，或单次至少 5 分钟体能训练”，同时提示网页说明与官方规则存在出入。这条提示通过 `note_predicate` 与当时的规则绑定，一旦 Apple 改了规则，旧提示就会自动消失。实际参与请以健身 App 的提示为准。

## 离线刷新已有日历

下一次定时 `update` 会自动重新套用本地名称、解析规则和补充资料，只在展示内容有变化时重写日历，不发挑战变更通知，不动 UID 和业务 `SEQUENCE`，也不会重新下载未变资源。

如果想立刻离线生效，在部署目录执行：

```bash
docker compose -f compose.yaml exec radar challenge-radar generate
```

这条命令只读 SQLite，刷新派生名称和可读条件并重写已启用的 ICS（默认全部六份），不联网也不发通知。如果报错，先按日志查配置路径、数据库路径和输出目录权限，不要删状态目录。要回退文案改动，恢复对应的代码或配置后再跑一次 `generate` 即可。

## 回归样本与测试

`tests/fixtures/catalog_predicates.json` 存着本次快照的全部 96 个挑战标识、35 条原始规则和逐条人工核对的预期译文。单元测试离线校验名称匹配、完整条件解析、补充资料绑定和已知差异；集成测试覆盖离线刷新、无变化更新和通知去重。日历客户端的实际渲染和 Apple Watch 真实授奖仍需在设备上确认。

## 调研与参考链接

| 类别 | 参考链接 |
| --- | --- |
| Apple 平台与 Asset 格式 | [The Apple Wiki：Asset Types](https://theapplewiki.com/wiki/List_of_asset_types)、[The Apple Wiki：MobileAssets](https://theapplewiki.com/wiki/MobileAssets)、[NewOSXBook：activityawardsd entitlements](https://newosxbook.com/ent.php?exec=activityawardsd)、[Apple Developer：HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype)、[Apple Support：活动圆环目标](https://support.apple.com/guide/watch/adjust-your-activity-ring-goals-apd29b30023c/watchos) |
| 官方挑战公告 | [Apple Newsroom：Get active with Apple Watch（2025）](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/)、[Apple Newsroom：New Year（2026）](https://www.apple.com/newsroom/2026/01/stay-active-in-the-new-year-with-apple-watch/) |
| 历史挑战归档 | [9to5Mac：Yoga Day 2026](https://9to5mac.com/2026/06/16/this-sundays-apple-watch-activity-challenge-celebrates-international-day-of-yoga/)、[9to5Mac：National Fitness Day 2026](https://9to5mac.com/2026/08/04/apple-watch-national-fitness-day-challenge-returns-this-weekend/)、[MacRumors Activity Challenge guide](https://www.macrumors.com/guide/activity-challenge/)、[Kyle Seth Gray 特殊成就归档](https://kylesethgray.com/a-list-of-apple-watch-special-achievements/)、[Peter Wunder 成就归档](https://projects.peterwunder.de/achievements/) |

## 版权与独立声明

Apple Watch 健身挑战的奖章模型、纹理和贴纸版权归 Apple Inc. 所有。AppleWatchChallengeRadar 是独立项目，未获 Apple Inc. 授权、赞助或认可。
