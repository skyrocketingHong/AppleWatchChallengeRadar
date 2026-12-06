<p align="center">
  English | <a href="CHALLENGE_REFERENCE_ZH.md">简体中文</a>
</p>

# Challenge References and Interpretation

On October 10, 2026, 96 published challenge descriptions were matched to the 96 challenge definitions in the [Apple Current catalog](https://mesu.apple.com/assets/com_apple_MobileAsset_ActivityChallengeAssets/com_apple_MobileAsset_ActivityChallengeAssets.xml). This snapshot contains 20 challenge families and 35 distinct predicates. These counts describe the reviewed snapshot, not coverage of future challenges.

## Names and Identity

`config/challenge-names.yaml` contains Chinese and English names. Exact identifiers take precedence, and family prefixes must end at an underscore boundary: `EARTH_DAY` does not match `EARTH_DAYLIGHT_2026`. Cross-source identity still depends on explicit entries in `challenge-aliases.yaml`.

| Identifier prefix | English name |
| :--- | :--- |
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

## Completion Rules

| Apple field | Meaning of the Chinese description |
| :--- | :--- |
| `workout.duration`, `workout.kilometers` | Duration or distance of one workout; combined bounds apply to the same workout |
| `workout.type` | Eligible workout types, resolved through `workout-types.yaml` |
| `currentMovePercentage`, `currentExercisePercentage`, `currentStandPercentage` | Progress toward that day's ring goal; `1.0` means 100%, and `2.0` means 200% |
| `currentMoveStreak`, `currentExerciseStreak`, `currentStreakForAllActivity` | Consecutive days closing the Move ring, Exercise ring, or all rings |
| `todayExerciseValue` | Minutes accumulated toward that day's Exercise ring, rather than one workout's duration |
| `todayStandValue` | Hours in which the daily Stand requirement was met; not continuous hours spent standing |
| `todayMindfulMinutesValue` | Mindful minutes accumulated that day |
| `dayOfWeekForToday == dayOfWeekForLastDayOfFitnessWeek` | Achievement on the last day of the fitness week, used by the 2017 New Year challenge |

The parser preserves AND, OR, and parentheses. If any branch cannot be described, the entire rule remains unparsed with its original text intact. When merging Current and Legacy, the readable condition and parse status must come from the same selected raw rule.

Workout IDs were checked against [Apple HealthKit's HKWorkoutActivityType](https://developer.apple.com/documentation/healthkit/hkworkoutactivitytype) and its SDK header. This update adds cycling, hiking, swimming, walking, and wheelchair walking. Unknown IDs remain explicitly labeled as unidentified.

### Numeric Conversion

Only reviewed `>=` thresholds receive display values: 570, 1170, and 1770 seconds display as 10, 20, and 30 minutes; 4.98897 kilometers displays as 5 kilometers. Other values retain their precision, and strict `>` bounds do not use these substitutions. Thus 660 seconds displays as 11 minutes, 900 seconds as 15 minutes, and 1.609 kilometers remains 1.609 kilometers. Calendar entries retain the original predicate by default so the underlying threshold can be checked.

## Additional Calendar Information

`config/challenge-references.yaml` maps exact identifiers to listed sticker counts, a review date, and necessary participation notes. Unverified challenges receive no inferred information. This optional file may be absent in an older installation without preventing it from running.

Calendar entries add Fitness app visibility dates, listed sticker counts, and participation notes. Availability dates, regions, Apple alert dates, and raw rules still come from Apple. References do not fill unknown regions or replace original definitions. The project stores factual challenge metadata and includes copyright and independence notices in calendar entries.

Sticker counts reflect the reference material reviewed at the recorded date, not the complete reward set. They may be lower than the count in an Apple announcement. For example, [Apple's Global Close Your Rings Day announcement](https://www.apple.com/newsroom/2025/04/get-active-with-apple-watch/) distinguishes the award, animated stickers, and animated badge; reference coverage may differ.

Earnable dates can differ from participation dates. The 2018 through 2020 Heart Month challenges require closing the Exercise ring every day from February 8 through 14, with the award earnable on February 14. The 2017 New Year challenge requires a complete Monday-to-Sunday week in January. Contextual notes explain these distinctions while the calendar dates retain Apple's definition.

### Known Source Difference

The reference description for World Mental Health Day 2026 specifies 10 minutes of meditation or a workout. At the review date, Apple's predicate was:

```text
todayMindfulMinutesValue >= 10 OR workout.duration >= 300
```

The program therefore describes at least 10 accumulated mindful minutes that day, or one workout lasting at least 5 minutes, and includes a note about the source difference. `note_predicate` binds this note to the reviewed rule; when Apple changes the predicate, the old note is no longer appended. Check the Fitness app's actual instructions when participating.

## Refreshing Existing Calendars

The next `update` reapplies names and parsing, rebuilding calendars when their display content changes. These local changes do not send challenge-change notifications, alter UIDs or business SEQUENCE values, or redownload unchanged challenge assets.

To apply local references immediately without network access, run this in the configured installation:

```bash
docker compose -f compose.yaml exec radar challenge-radar generate
```

The command reads the configured database, refreshes derived names and readable conditions, and rebuilds the enabled ICS feeds. The default configuration produces six calendars without network requests or notifications. If it fails, use the log to check the configuration directory, database path, and output permissions; keep the state directory intact. No extra cleanup is required. To restore previous wording, restore the corresponding code and configuration, then generate again.

## Regression Evidence

`tests/fixtures/catalog_predicates.json` preserves the 96 identifiers, 35 original predicates, and individually reviewed expected descriptions. Offline unit tests cover names, complete conditions, reference mappings, and the known discrepancy. Integration tests cover refreshing an existing database, unchanged updates, and notification deduplication. Calendar-client rendering and actual Apple Watch award behavior require verification on the relevant devices.

## Copyright and Independence

Apple Watch Activity Challenge award models, textures, and stickers are copyrighted by Apple Inc. AppleWatchChallengeRadar is an independent project and is not authorized, sponsored, or endorsed by Apple Inc.
