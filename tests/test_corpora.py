"""Every case file, one test a case. A wrong answer here is the failure that matters most."""

import json

import build_corpus
import pytest
import run

FILES = (
    "corpus.jsonl", "heldout.jsonl", "filings.jsonl", "review.jsonl", "annual_reports.jsonl",
    "languages.jsonl", "european_reports.jsonl", "german_reports.jsonl",
)
CASES = [(n, c) for n in FILES for c in run.load(n)]
READ = run.amount_wrangler()


@pytest.mark.parametrize("case", [pytest.param(c, id=f"{n[:4]}-{c['id']}") for n, c in CASES])
def test_case(case):
    answer = READ(case)
    assert run.outcome(case, answer) == "right", f"{case} gave {answer}"


@pytest.mark.parametrize(("name", "source"), [
    ("corpus.jsonl", build_corpus.CASES), ("filings.jsonl", build_corpus.FILINGS),
    ("review.jsonl", build_corpus.REVIEW), ("languages.jsonl", build_corpus.LANGUAGES),
])
def test_the_file_matches_its_source(name, source):
    assert run.load(name) == json.loads(json.dumps(build_corpus.build(source)))


def test_there_are_enough_cases():
    assert len(run.load("corpus.jsonl")) >= 500
