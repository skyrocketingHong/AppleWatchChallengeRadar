"""Describe complete predicate trees without dropping unknown conditions."""

from __future__ import annotations

import logging
import math

from .parser import Comparison, Expr, Logical, type_or_group
from .workout_types import WorkoutTypeRegistry

logger = logging.getLogger(__name__)

UNKNOWN_HUMAN = "尚未识别此挑战的完成条件，请查看原始规则和参考资料。"

# These display thresholds are confirmed against Apple definitions and challenge descriptions.
_DURATION_LABELS = {570: 600, 1170: 1200, 1770: 1800}
_DISTANCE_LABELS = {4.98897: 5}
_RINGS = {
    "currentMovePercentage": "活动",
    "currentExercisePercentage": "锻炼",
    "currentStandPercentage": "站立",
}
_STREAKS = {
    "currentMoveStreak": "活动圆环",
    "currentExerciseStreak": "锻炼圆环",
    "currentStreakForAllActivity": "活动、锻炼和站立圆环",
}


def _number(value: float) -> str:
    return str(int(value)) if value == int(value) else str(value)


def _duration(seconds: float, op: str) -> str:
    if op == ">=":
        seconds = _DURATION_LABELS.get(seconds, seconds)
    minutes, remainder = divmod(seconds, 60)
    if remainder == 0:
        return f"{_number(minutes)}分钟"
    if minutes == 0:
        return f"{_number(remainder)}秒"
    return f"{_number(minutes)}分{_number(remainder)}秒"


def _bound(cmp: Comparison) -> str | None:
    # ASVS 2.2.1: reject unsupported operators and invalid numeric bounds.
    if not isinstance(cmp.value, (int, float)) or not math.isfinite(cmp.value) or cmp.value < 0:
        return None
    return {">=": "至少", ">": "超过"}.get(cmp.op)


def _children(expr: Logical) -> list[Expr]:
    result: list[Expr] = []
    for child in expr.children:
        if isinstance(child, Logical) and child.op == expr.op:
            result.extend(_children(child))
        else:
            result.append(child)
    return result


def _workout(children: list[Expr], registry: WorkoutTypeRegistry) -> str | None:
    bounds: dict[str, Comparison] = {}
    type_ids: list[int] | None = None
    for child in children:
        ids, is_type = type_or_group(child)
        if is_type:
            if type_ids is not None:
                return None
            type_ids = list(dict.fromkeys(ids))
        elif (
            isinstance(child, Comparison)
            and child.metric in {"workout.duration", "workout.kilometers"}
            and _bound(child) is not None
            and child.metric not in bounds
        ):
            bounds[child.metric] = child
        else:
            return None
    if not bounds:
        return None

    requirements: list[str] = []
    for metric, cmp in bounds.items():
        if metric == "workout.duration":
            amount = _duration(cmp.value, cmp.op)
        else:
            value = _DISTANCE_LABELS.get(cmp.value, cmp.value) if cmp.op == ">=" else cmp.value
            amount = f"{_number(value)}公里"
        requirements.append(f"{_bound(cmp)}{amount}")
    activity = "任意体能训练"
    if type_ids:
        activity = f"{registry.group_label(type_ids) or registry.display_names(type_ids)}训练"
    return f"完成一次{'且'.join(requirements)}的{activity}"


def _single(cmp: Comparison, registry: WorkoutTypeRegistry) -> str | None:
    if (
        cmp.metric == "dayOfWeekForToday" and cmp.op == "=="
        and cmp.value == "dayOfWeekForLastDayOfFitnessWeek"
    ):
        return "在健身周的最后一天达标"
    bound = _bound(cmp)
    if bound is None:
        return None
    value = cmp.value
    if cmp.metric in {"workout.duration", "workout.kilometers"}:
        return _workout([cmp], registry)
    if cmp.metric in _RINGS:
        ring = _RINGS[cmp.metric]
        if cmp.op == ">=" and value == 1:
            return f"当天合上{ring}圆环"
        percentage = value * 100
        if not math.isfinite(percentage):
            return None
        qualifier = "至少达到" if cmp.op == ">=" else "超过"
        return f"当天{ring}圆环进度{qualifier}{_number(percentage)}%"
    if cmp.metric in _STREAKS and value == int(value):
        days = _number(value)
        if cmp.op == ">":
            days = f"超过{days}"
        return f"连续{days}天合上{_STREAKS[cmp.metric]}"
    if cmp.metric == "todayMindfulMinutesValue":
        return f"当天累计记录{bound}{_number(value)}分钟正念"
    if cmp.metric == "todayExerciseValue":
        return f"当天锻炼圆环累计{bound}{_number(value)}分钟"
    if cmp.metric == "todayStandValue" and value == int(value):
        return f"当天完成{bound}{_number(value)}个站立小时"
    return None


def humanize(ast: Expr, registry: WorkoutTypeRegistry) -> str | None:
    """Return a complete description, or None when any branch is unknown."""
    if isinstance(ast, Comparison):
        return _single(ast, registry)
    children = _children(ast)
    if not children or ast.op not in {"AND", "OR"}:
        return None
    if ast.op == "AND":
        workout = _workout(children, registry)
        if workout is not None:
            return workout
        if len(children) == 3 and all(
            isinstance(c, Comparison) and c.metric in _RINGS and c.op == ">=" and c.value == 1
            for c in children
        ) and {c.metric for c in children} == set(_RINGS):
            return "当天合上活动、锻炼和站立圆环"
        # Multiple workout bounds must describe the same workout, never be
        # reformulated as independent workouts if the grouping is unsupported.
        workout_parts = [
            c for c in children
            if isinstance(c, Comparison) and c.metric.startswith("workout.")
        ]
        if len(workout_parts) > 1:
            return None
    parts: list[str] = []
    for child in children:
        text = humanize(child, registry)
        if text is None:
            return None
        if isinstance(child, Logical) and child.op != ast.op:
            text = f"（{text}）"
        parts.append(text)
    return ("，且" if ast.op == "AND" else "，或").join(parts)


def humanize_raw(raw: str, registry: WorkoutTypeRegistry) -> tuple[str | None, bool]:
    from .parser import parse_predicate

    result = parse_predicate(raw)
    if not result.ok or result.ast is None:
        if raw and raw.strip():
            logger.warning("unknown predicate syntax: %r", raw)
        return None, False
    human = humanize(result.ast, registry)
    if human is None:
        logger.warning("unknown predicate pattern: %r", raw)
        return None, False
    return human, True
