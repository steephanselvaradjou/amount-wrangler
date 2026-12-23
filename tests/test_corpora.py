"""Both case files, one test a case. A wrong answer here is the failure that matters most."""

import json

import build_corpus
import pytest
import run

CASES = [(n, c) for n in ("corpus.jsonl", "heldout.jsonl") for c in run.load(n)]
READ = run.amount_wrangler()


@pytest.mark.parametrize("case", [pytest.param(c, id=f"{n[:4]}-{c['id']}") for n, c in CASES])
def test_case(case):
    answer = READ(case)
    assert run.outcome(case, answer) == "right", f"{case} gave {answer}"


def test_the_file_matches_its_source():
    assert run.load("corpus.jsonl") == json.loads(json.dumps(build_corpus.build()))


def test_there_are_enough_cases():
    assert len(run.load("corpus.jsonl")) >= 500
