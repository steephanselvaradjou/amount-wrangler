import re
from pathlib import Path

import amount_wrangler

ROOT = Path(__file__).parents[2]


def test_the_readme_repeats_no_version_number():
    """PyPI shows the released version above the README, and a copy in it goes stale. Tables are
    left out: they name the versions of the other libraries that were measured."""
    lines = (ROOT / "README.md").read_text(encoding="utf-8").splitlines()
    stale = [line for line in lines
             if not line.startswith("|") and re.search(r"(?<![\d.,])\d+\.\d+\.\d+(?![\d.,])", line)]
    assert not stale


def test_the_changelog_has_this_version():
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    version = re.escape(amount_wrangler.__version__)
    assert re.search(rf"^## {version} — \d{{4}}-\d\d-\d\d$", changelog, re.MULTILINE)


def test_no_text_on_the_project_page_is_taken_for_a_formula():
    """PyPI and GitHub show what stands between two dollar signs as mathematics, outside code."""
    project = (ROOT / "python/pyproject.toml").read_text(encoding="utf-8")
    description = re.search(r'^description = "(.*)"$', project, re.MULTILINE)
    assert description and description[1].count("$") < 2
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    prose = re.sub(r"`[^`]*`", "", re.sub(r"```.*?```", "", readme, flags=re.DOTALL))
    assert not [p for p in prose.split("\n\n") if p.count("$") > 1]
