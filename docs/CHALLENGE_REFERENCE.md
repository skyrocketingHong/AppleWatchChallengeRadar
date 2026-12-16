<p align="center">English · <a href="CHALLENGE_REFERENCE_ZH.md">简体中文</a></p>

# Challenge References and Interpretation

On October 10, 2026, 96 published challenge descriptions were cross-checked against all 96 definitions in Apple's Current catalog (`com.apple.MobileAsset.ActivityChallengeAssets`). That snapshot covers 20 challenge families and 35 distinct predicates. These numbers describe the reviewed snapshot only, not future challenges.

## Data Sources

Runtime updates read two public Apple MobileAsset catalogs (configured as defaults, not a documented Apple API):

| Source | Asset type | Catalog URL |
| --- | --- | --- |
| Legacy | `com.apple.MobileAsset.Activity.Achievements` | [Activity.Achievements catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_Activity_Achievements/com_apple_MobileAsset_Activity_Achievements.xml) |
| Current | `com.apple.MobileAsset.ActivityChallengeAssets` | [ActivityChallengeAssets catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_ActivityChallengeAssets/com_apple_MobileAsset_ActivityChallengeAssets.xml) |

Entries without a recognized challenge ID still show up in `inspect-sources`, and never cause stored records to be marked removed.

## Challenge Names and Identity

`config/challenge-names.yaml` maps challenge identifiers to Chinese and English titles. Exact IDs win over family prefixes, and a prefix only matches at an underscore boundary (`EARTH_DAY` will not match `EARTH_DAYLIGHT_2026`). Merging the same challenge across Current and Legacy relies strictly on explicit entries in `config/challenge-aliases.yaml`.

| Identifier prefix | English name |
| --- | --- |
| `NEW_YEAR` | Ring in the New Year Challenge |
| `HEART_MONTH` | Heart Month Challenge |
| `EARTH_DAY` | Earth Day Challenge |
| `DANCE_DAY` | International Dance Day Challenge |
| `RUNNING_DAY` | Global Running Day Challenge |
| `YOGA_DAY` | International Day of Yoga Challenge |
| `CHINA_FITNESS_DAY` | National Fitness Day Challenge |
| `NATIONAL_PARKS` | National Parks Challenge |
| `VETERANS_DAY` | Veterans Day Challenge |
| `MEDITATION_DAY` | World Meditation Day Challenge |
| `MINDFUL_MONTH` | World Mental Health Day Challenge |
| `CLOSE_YOUR_RINGS_DAY` | Global Close Your Rings Day |
| `WOMENS_DAY` | International Women's Day Challenge |
| `UNITY_MONTH` | Unity Challenge |
| `LUNAR_NEW_YEAR` | Lunar New Year Challenge |
| `JAPAN_HEALTH_DAY` | Health and Sports Day Challenge |
| `RUSSIA_FITNESS_DAY` | Physical Culture Day Challenge |
| `ENVIRONMENT_DAY` | World Environment Day Challenge |
| `MOTHERS_DAY_US` | Mother's Day Challenge |
| `TURKEY_TROT` | Thanksgiving Day Challenge |

## Completion Rule Parsing

| Apple field | How it is described |
| --- | --- |
| `workout.duration`, `workout.kilometers` | Duration or distance of a single workout; when combined, both must be met in the same workout |
| `workout.type` | Eligible workout types, mapped through `config/workout-types.yaml` |
| `currentMovePercentage`, `currentExercisePercentage`, `currentStandPercentage` | Progress toward that day's ring goal (`1.0` = 100%, `2.0` = 200%) |
| `currentMoveStreak`, `currentExerciseStreak`, `currentStreakForAllActivity` | Consecutive days closing the Move ring, Exercise ring, or all three rings |
| `todayExerciseValue` | Total minutes credited to the Exercise ring that day (not a single workout's length) |
| `todayStandValue` | Hours in which the Stand requirement was met that day (not continuous standing) |
| `todayMindfulMinutesValue` | Total Mindful minutes logged that day |
| `dayOfWeekForToday == dayOfWeekForLastDayOfFitnessWeek` | Completed on the last day of the fitness week (used by the 2017 New Year challenge) |

The parser keeps full `AND`, `OR`, and parenthesized grouping. If any branch cannot be parsed, the whole rule stays marked unparsed and its original predicate text is kept as-is. When Current and Legacy are merged, the raw rule, readable wording, and parse status always come from the same winning source record.

Workout type IDs were checked against [Apple HealthKit `HKWorkoutActivityType`](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype) and the SDK header, adding cycling, hiking, swimming, walking, and wheelchair walking. Unmapped IDs stay explicitly labeled as unknown.

### Threshold Display Rounding

Apple sometimes stores slightly lower thresholds in predicates so users who finish just under the advertised number still earn the award. Only reviewed `>=` values are rounded for display:

- `570`, `1170`, and `1770` seconds display as 10, 20, and 30 minutes.
- `4.98897` kilometers displays as 5 kilometers.

All other numbers keep their exact value, and strict `>` bounds are never rounded: `660` seconds displays as 11 minutes, `900` seconds as 15 minutes, and `1.609` kilometers stays `1.609` kilometers. Calendar descriptions include the raw predicate by default so you can verify the exact threshold.

## Supplementary Calendar Notes

`config/challenge-references.yaml` optionally adds listed sticker counts, review dates, and participation notes by exact challenge ID. Unverified challenges get no guessed metadata, and older setups without this file continue running normally.

Calendar entries add Fitness app visibility dates, listed sticker counts, and participation notes, while availability dates, regions, alert dates, and raw rules always come from Apple. Reference entries never fill in unknown regions or override Apple definitions.

- **Sticker counts**: Reflect what the checked source listed on the review date, not necessarily the complete reward set. For instance, [Apple's Global Close Your Rings Day announcement](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/) separates the award, animated stickers, and animated badge, so third-party counts may be lower.
- **Participation vs. earnable dates**: Some challenges span more days than the earnable window. The 2018–2020 Heart Month challenges require closing the Exercise ring every day from February 8 to 14, while the award is earned on February 14. The 2017 New Year challenge requires one full Monday–Sunday week in January. Notes explain these cases without altering Apple's calendar dates.

### Known Source Difference

Published descriptions for World Mental Health Day 2026 mention 10 minutes of meditation or a workout. On the review date, Apple's predicate was:

```text
todayMindfulMinutesValue >= 10 OR workout.duration >= 300
```

The calendar description therefore reads "at least 10 accumulated mindful minutes that day, or one workout of at least 5 minutes" and flags the mismatch. Because the note is bound via `note_predicate`, it stops appearing automatically if Apple changes the rule. Always double-check the Fitness app prompt before participating.

## Applying Local Reference Changes

The next scheduled `update` automatically picks up changes to names, parsing, or reference notes and regenerates affected calendars—without sending change notifications, altering UIDs or `SEQUENCE`, or re-downloading unchanged assets.

To apply local changes right away without touching the network:

```bash
docker compose -f compose.yaml exec radar challenge-radar generate
```

This reads SQLite, recalculates names and readable rules, and rewrites the enabled `.ics` files (all six by default) with no network calls or alerts. If it fails, check the logs for config path, database path, or output directory permissions—do not delete the state directory. To roll back wording changes, restore the prior code/config and run `generate` again.

## Regression Fixtures

`tests/fixtures/catalog_predicates.json` stores all 96 challenge IDs, 35 raw predicates, and reviewed expected descriptions from the snapshot. Unit tests check name matching, full predicate parsing, reference binding, and the known mismatch offline; integration tests cover offline regeneration, no-op updates, and notification deduplication. Actual calendar-client rendering and Apple Watch awarding still need to be confirmed on real devices.

## Research and Planning References

| Category | Links |
| --- | --- |
| Apple platform and asset format | [The Apple Wiki: asset types](https://theapplewiki.com/wiki/List_of_asset_types), [The Apple Wiki: MobileAssets](https://theapplewiki.com/wiki/MobileAssets), [NewOSXBook: activityawardsd entitlements](https://newosxbook.com/ent.php?exec=activityawardsd), [Apple Developer: HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype), [Apple Support: Activity ring goals](https://support.apple.com/guide/watch/adjust-your-activity-ring-goals-apd29b30023c/watchos) |
| Official Apple announcements | [Apple Newsroom: Get active with Apple Watch (2025)](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/), [Apple Newsroom: New Year (2026)](https://www.apple.com/newsroom/2026/01/stay-active-in-the-new-year-with-apple-watch/) |
| Historical challenge archives | [9to5Mac: Yoga Day 2026](https://9to5mac.com/2026/06/16/this-sundays-apple-watch-activity-challenge-celebrates-international-day-of-yoga/), [9to5Mac: National Fitness Day 2026](https://9to5mac.com/2026/08/04/apple-watch-national-fitness-day-challenge-returns-this-weekend/), [MacRumors Activity Challenge guide](https://www.macrumors.com/guide/activity-challenge/), [Kyle Seth Gray's special-achievement archive](https://kylesethgray.com/a-list-of-apple-watch-special-achievements/), [Peter Wunder's achievements archive](https://projects.peterwunder.de/achievements/) |

## Copyright and Independence

Apple Watch Activity Challenge award models, textures, and stickers are copyrighted by Apple Inc. AppleWatchChallengeRadar is an independent project and is not authorized, sponsored, or endorsed by Apple Inc.
