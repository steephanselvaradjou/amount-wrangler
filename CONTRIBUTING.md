# Contributing

## Report a wrong reading

This is the most useful thing you can send. Use the
[wrong reading form](https://github.com/steephanselvaradjou/amount-wrangler/issues/new?template=wrong_reading.yml):
the text, its header and row name if it came from a table, and the answer you expected. Leave out
anything private; the shape of the text is enough.

## The rules

1. **A wrong answer is worse than no answer.** If a text or a header may mean two things, or may hold
   a unit that is not understood, raise.
2. **`confidence` 1.0 means everything was written.** Anything assumed gets a note.
3. **The case comes before the fix.** Every wrong reading becomes a permanent case, with the answer
   worked out by hand from the [rules](benchmark/README.md), before the code changes.
4. **No answer changes silently.** Each changed answer goes in the changelog under *Changes answers*,
   with the text, the old answer and the new one. See
   [What counts as a breaking change](README.md#what-counts-as-a-breaking-change).
5. **The scope stays narrow.** The README lists what is left out. Please open an issue before
   working on any of it. The core takes no dependencies.

## Set up

Python 3.10 or newer.

```bash
git clone https://github.com/steephanselvaradjou/amount-wrangler
cd amount-wrangler
pip install -e ".[dev,mcp,pandas]"
```

## Fix a wrong reading

1. Add a line to `REVIEW` in `benchmark/build_corpus.py`. The top of that file explains the format.
   Never edit `heldout.jsonl`: it is kept as it was first scored.
2. Run `python benchmark/build_corpus.py`, then `pytest`, and see the case fail.
3. Fix the code. Where the fix is a rule, add a case that must still work next to it: `Employees`
   is a count, and `Employee benefits expense` is money.
4. Compare every answer with the last release, and read each difference:

   ```bash
   git archive -o old.tar "$(git tag --sort=-v:refname | head -1)" src && mkdir old && tar -xf old.tar -C old
   python scripts/answer_sweep.py old/src src
   ```
5. Add the change to the changelog, under Unreleased.

## Before a pull request

```bash
ruff check src tests benchmark scripts
mypy
pytest
python benchmark/speed.py    # before and after, if you touched the parser
```

CI runs the same on Python 3.10 to 3.14, on Linux, Windows and macOS.

The actions in `.github/workflows` are pinned to a commit, with the version in a comment. To update
one, change both.
