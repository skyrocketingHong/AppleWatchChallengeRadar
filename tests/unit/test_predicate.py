"""Predicate interpretation, unit conversion, and unknown-rule regressions."""

from __future__ import annotations

import pytest

from challenge_radar.predicate.formatter import humanize, humanize_raw
from challenge_radar.predicate.parser import Comparison, Logical, parse_predicate
from challenge_radar.predicate.workout_types import WorkoutTypeRegistry

from ..conftest import make_config

REGISTRY = WorkoutTypeRegistry(make_config().workout_types)


def _human(raw: str) -> str | None:
    human, parsed = humanize_raw(raw, REGISTRY)
    return human if parsed else None


# ---- parser basics ----

def test_parse_simple_duration():
    result = parse_predicate("workout.duration >= 1170")
    assert result.ok
    assert isinstance(result.ast, Comparison)
    assert result.ast.metric == "workout.duration"
    assert result.ast.op == ">="
    assert result.ast.value == 1170


def test_parse_and_with_types():
    result = parse_predicate("workout.kilometers >= 4.98897 AND (workout.type == 37 OR workout.type == 71)")
    assert result.ok
    assert isinstance(result.ast, Logical)
    assert result.ast.op == "AND"
    assert len(result.ast.children) == 2


def test_parse_ampersand_and():
    result = parse_predicate("workout.duration >= 570 && workout.type == 57")
    assert result.ok
    assert isinstance(result.ast, Logical)
    assert result.ast.op == "AND"


def test_parse_unknown_metric_ok():
    result = parse_predicate("someNewMetric >= 123")
    assert result.ok


def test_parse_garbage_fails_gracefully():
    result = parse_predicate("workout.duration ??? 1170")
    assert not result.ok
    assert result.error


def test_parse_empty_fails():
    result = parse_predicate("")
    assert not result.ok


# ---- document expectations (102-108) ----

def test_china_fitness_day_human():
    assert _human("workout.duration >= 1170") == "完成一次至少20分钟的任意体能训练"


def test_running_day_human():
    assert (
        _human("workout.kilometers >= 4.98897 AND (workout.type == 37 OR workout.type == 71)")
        == "完成一次至少5公里的跑步或轮椅跑步训练"
    )


def test_yoga_day_human():
    assert _human("workout.duration >= 570 && workout.type == 57") == "完成一次至少10分钟的瑜伽训练"


def test_dance_day_human():
    assert (
        _human("workout.duration >= 1170 AND (workout.type == 14 OR workout.type == 77 OR workout.type == 78)")
        == "完成一次至少20分钟的舞蹈类训练"
    )


def test_earth_day_human():
    assert _human("workout.duration >= 1770") == "完成一次至少30分钟的任意体能训练"


def test_heart_month_human():
    assert _human("currentExercisePercentage >= 1.0") == "当天合上锻炼圆环"


def test_new_year_human():
    assert _human("currentStreakForAllActivity >= 7") == "连续7天合上活动、锻炼和站立圆环"


# ---- unknown handling ----

def test_unknown_predicate_returns_none():
    assert humanize_raw("someNewMetric >= 123", REGISTRY) == (None, False)


def test_unknown_workout_type_still_formats():
    # 99 is not in the registry; the formatter must not crash and keeps going.
    human = _human("workout.duration >= 1170 && workout.type == 99")
    assert human is not None
    assert "类型99" in human


def test_duration_tolerance_rounding():
    # 570s -> 10 min, 1170s -> 20 min, 1770s -> 30 min
    assert _human("workout.duration >= 570") == "完成一次至少10分钟的任意体能训练"
    assert _human("workout.duration >= 1170") == "完成一次至少20分钟的任意体能训练"
    assert _human("workout.duration >= 1770") == "完成一次至少30分钟的任意体能训练"


def test_humanize_ast_direct():
    result = parse_predicate("workout.duration >= 1170")
    assert humanize(result.ast, REGISTRY) == "完成一次至少20分钟的任意体能训练"


@pytest.mark.parametrize(("seconds", "display"), [
    (300, "5分钟"), (660, "11分钟"), (900, "15分钟"),
    (1200, "20分钟"), (1800, "30分钟"), (3000, "50分钟"),
    (61, "1分1秒"), (1171, "19分31秒"), (30, "30秒"),
])
def test_duration_does_not_add_tolerance_to_exact_values(seconds, display):
    assert _human(f"workout.duration >= {seconds}") == f"完成一次至少{display}的任意体能训练"


@pytest.mark.parametrize("rule", [
    "workout.duration >= 1170 AND (mystery == 1 OR mystery == 2)",
    "workout.duration >= 1170 AND (workout.type == 57 OR mystery == 2)",
    "workout.duration >= 1170 OR mystery >= 1",
    "workout.duration >= 1170 AND (workout.duration >= 1200 AND mystery >= 1)",
    "workout.duration >= 1170 AND workout.duration < 1800",
    "workout.duration >= 1170 AND workout.type == 37.5",
    "workout.duration >= 1170 AND workout.type == someType",
    "currentMoveStreak >= 7.5",
    "workout.duration >= 1170 AND workout.duration >= 1200",
    "dayOfWeekForToday == unknownWeekday",
])
def test_unknown_or_unsupported_branch_keeps_entire_rule_unparsed(rule):
    assert humanize_raw(rule, REGISTRY) == (None, False)


def test_duration_and_distance_apply_to_one_workout():
    assert _human("workout.duration >= 1200 AND workout.kilometers >= 5 AND workout.type == 37") == (
        "完成一次至少20分钟且至少5公里的跑步训练"
    )


def test_strict_comparisons_and_precise_distance():
    assert _human("workout.duration > 570") == "完成一次超过9分30秒的任意体能训练"
    assert _human("workout.kilometers >= 1.609") == "完成一次至少1.609公里的任意体能训练"
    assert _human("workout.kilometers > 4.98897") == "完成一次超过4.98897公里的任意体能训练"
    assert _human("currentExercisePercentage >= 2") == "当天锻炼圆环进度至少达到200%"


def test_nested_known_logic_keeps_grouping():
    assert _human(
        "(todayMindfulMinutesValue >= 5 OR workout.duration >= 300) AND currentExercisePercentage >= 1"
    ) == "（当天累计记录至少5分钟正念，或完成一次至少5分钟的任意体能训练），且当天合上锻炼圆环"


@pytest.mark.parametrize("rule", [
    "1 >= 2", "workout.duration >= " + "9" * 400,
    "(" * 500 + "workout.duration >= 600" + ")" * 500,
    " " * 16385 + "workout.duration >= 600",
])
def test_invalid_or_oversized_input_does_not_raise(rule):
    assert not parse_predicate(rule).ok
