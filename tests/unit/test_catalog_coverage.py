"""Offline checks against Apple definitions and reviewed challenge references."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

import pytest

from challenge_radar.calendar.event import build_event
from challenge_radar.config import Config
from challenge_radar.normalize.normalizer import Normalizer
from challenge_radar.sources.base import RawChallenge

ROOT = Path(__file__).resolve().parents[2]
SNAPSHOT = json.loads((ROOT / "tests/fixtures/catalog_predicates.json").read_text())
CASES = [
    (identifier, case["predicate"], case["expected"])
    for case in SNAPSHOT["cases"]
    for identifier in case["identifiers"]
]


@pytest.fixture(scope="module")
def catalog_config():
    return Config(config_dir=ROOT / "config")


@pytest.mark.parametrize(("identifier", "predicate", "expected"), CASES, ids=[c[0] for c in CASES])
def test_real_catalog_names_and_complete_conditions(catalog_config, identifier, predicate, expected):
    challenge = Normalizer(catalog_config).normalize(RawChallenge(
        source="current", identifier=identifier,
        definition={"identifier": identifier, "predicate": predicate},
    ))
    assert challenge.title_zh
    assert challenge.title_en
    assert challenge.predicate_parsed
    assert challenge.predicate_human == expected
    assert challenge.predicate_raw == predicate
    assert challenge.scope_type == "unknown"


def test_references_match_verified_identifiers(catalog_config):
    predicates = {identifier: predicate for identifier, predicate, _ in CASES}
    assert len(predicates) == 96
    assert len(SNAPSHOT["cases"]) == 35
    assert set(catalog_config.references) == set(predicates)
    for identifier, reference in catalog_config.references.items():
        assert "url" not in reference
        assert isinstance(reference["listed_stickers"], int)
        assert reference["listed_stickers"] > 0
        if reference.get("note"):
            assert reference["note_predicate"] == predicates[identifier]


def test_mindful_2026_source_disagreement_is_visible(catalog_config):
    predicate = "todayMindfulMinutesValue >= 10 OR workout.duration >= 300"
    challenge = Normalizer(catalog_config).normalize(RawChallenge(
        source="current", identifier="MINDFUL_MONTH_2026",
        definition={"predicate": predicate, "availabilityStart": "2026-10-10"},
    ))
    description = str(build_event(challenge, catalog_config)["description"])
    assert "至少5分钟的任意体能训练" in description
    assert "参考说明中的冥想或体能训练时长为10分钟" in description
    assert "两者不一致" in description
    assert predicate in description


def test_existing_installation_without_references_still_loads(tmp_path):
    for name in ("config.yaml", "challenge-names.yaml", "challenge-aliases.yaml", "workout-types.yaml"):
        shutil.copyfile(ROOT / "config" / name, tmp_path / name)
    config = Config(config_dir=tmp_path)
    assert config.references == {}
    assert config.reference_source == {}
