<p align="center">
  <a href="CHALLENGE_REFERENCE.md">English</a> | 简体中文
</p>

# 挑战资料与解析说明

2026 年 10 月 10 日核对了 96 项公开挑战资料，并与 [Apple Current Catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_ActivityChallengeAssets/com_apple_MobileAsset_ActivityChallengeAssets.xml)中的 96 份挑战定义逐项对应。该快照包含 20 类挑战和 35 种不同的 Predicate。此范围仅说明本次核对结果，不代表未来挑战也已覆盖。

## 名称与身份

`config/challenge-names.yaml` 维护中英文名称。完整标识优先，类别前缀必须在下划线边界处匹配；例如 `EARTH_DAY` 不匹配 `EARTH_DAYLIGHT_2026`。同一挑战跨数据源的合并仍依赖 `challenge-aliases.yaml` 中的显式映射。

| 标识前缀 | 中文名称 |
| :--- | :--- |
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

## 完成条件

| Apple 字段 | 中文说明的含义 |
| :--- | :--- |
| `workout.duration`、`workout.kilometers` | 一次体能训练的时长或距离；同时出现时，两项要求必须在同一次训练中满足 |
| `workout.type` | 可计入挑战的训练类型，编号统一从 `workout-types.yaml` 读取 |
| `currentMovePercentage`、`currentExercisePercentage`、`currentStandPercentage` | 当天对应圆环的目标完成比例，`1.0` 为 100%，`2.0` 为 200% |
| `currentMoveStreak`、`currentExerciseStreak`、`currentStreakForAllActivity` | 连续合上活动圆环、锻炼圆环或全部圆环的天数 |
| `todayExerciseValue` | 当天计入锻炼圆环的累计分钟数，不等同于单次训练时长 |
| `todayStandValue` | 当天完成目标的站立小时数，不要求连续站立这么多小时 |
| `todayMindfulMinutesValue` | 当天累计记录的正念分钟数 |
| `dayOfWeekForToday == dayOfWeekForLastDayOfFitnessWeek` | 在健身周的最后一天达标，用于 2017 年迎新年挑战 |

解析器保留 AND、OR 和括号分组。任何一个分支无法解释时，整条规则标为未解析并保留原文。Current 与 Legacy 合并时，可读条件和解析状态必须来自被选中的同一条原始规则。

训练编号依据 [Apple HealthKit 的 HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype)及 SDK 头文件核对。本次补充了骑行、徒步、游泳、步行和轮椅步行，未知编号仍明确标记为尚未识别。

### 数值换算

仅对已核对的 `>=` 门槛使用展示值：570、1170、1770 秒分别显示为 10、20、30 分钟；4.98897 公里显示为 5 公里。其他数值保留精度，严格大于 `>` 不套用这些展示值。660 秒显示为 11 分钟，900 秒显示为 15 分钟，1.609 公里保留为 1.609 公里。日历默认同时保留 Apple 原始规则，便于核对实际门槛。

## 日历中的补充资料

`config/challenge-references.yaml` 按完整挑战标识保存贴纸收录数量、资料核对日期和必要的参与说明。未核实的挑战不添加推测信息。该文件为可选配置，旧安装目录缺少它时仍可运行。

日历增加健身 App 显示日期、贴纸收录数量及参与说明。挑战日期、地区、提醒日期和原始规则继续来自 Apple。参考资料不替代未知地区，也不修改原始定义。项目保存挑战事实资料，并在日历中注明素材版权和项目独立性。

贴纸数量反映核对时参考资料的收录范围，不代表完整奖励数量。它可能少于 Apple 公告中的数量。比如 [Apple 的全球合上圆环日公告](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/)分别说明了奖章、动画贴纸和动画徽章，资料收录范围可能不同。

获奖日期与需要参与的日期可能不同。2018 至 2020 年心脏月挑战的参与要求是 2 月 8 日至 14 日每天合上锻炼圆环，奖章可获得日期是 2 月 14 日。2017 年迎新年挑战要求在 1 月内完成从周一至周日的一整周。补充说明会指出这些差别，日历起止日期仍保留 Apple 定义。

### 已知来源差异

2026 年世界心理健康日的参考说明为 10 分钟冥想或体能训练。核对时 Apple 原始规则为：

```text
todayMindfulMinutesValue >= 10 OR workout.duration >= 300
```

因此程序显示当天累计至少 10 分钟正念，或一次至少 5 分钟的体能训练，并同时提示网页与原始规则的差异。参考说明通过 `note_predicate` 与核对时的规则绑定；Apple 规则改变后，程序不再附加旧说明。参与时请核对健身 App 中的实际提示。

## 更新已有日历

下一次 `update` 会重新应用名称与解析逻辑，并在展示内容变化时生成日历。此类本地调整不发送挑战变更通知，不改变 UID 或业务 SEQUENCE，也不重新下载未变化的挑战资源。

如需立即离线应用本地资料，在已配置的安装环境运行：

```bash
docker compose -f compose.yaml exec radar challenge-radar generate
```

该命令按现有配置读取数据库，更新派生的名称和可读条件，并重新生成已启用的 ICS 文件；默认配置生成六份日历，不访问网络或发送通知。执行失败时先按日志检查配置目录、数据库路径和输出目录权限，不删除状态目录。它不需要额外清理；如需恢复原文案，恢复对应代码与配置后再次生成即可。

## 回归证据

`tests/fixtures/catalog_predicates.json` 保留本次 96 个标识、35 种原始规则和逐条核对的预期说明。单元测试使用此快照离线验证名称、条件、引用对应关系及已知差异；集成测试覆盖既有数据库的离线刷新、无变化更新和通知去重。日历客户端中的显示效果与 Apple Watch 实际授奖行为需在对应设备上确认。

## 版权与独立声明

Apple Watch 健身挑战的奖章模型、纹理与贴纸版权归 Apple Inc. 所有。AppleWatchChallengeRadar 为独立项目，未经 Apple Inc. 授权、赞助或认可。
