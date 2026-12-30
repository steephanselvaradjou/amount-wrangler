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
   worked out by hand from the [rules](benchmarks/README.md), before the code changes.
4. **No answer changes silently.** Each changed answer goes in the changelog under *Changes answers*,
   with the text, the old answer and the new one. See
   [What counts as a breaking change](README.md#what-counts-as-a-breaking-change).
5. **The scope stays narrow.** The README lists what is left out. Please open an issue before
   working on any of it.
6. **A rule is written once.** All of them are in the Rust core, `crates/amount-wrangler-core`. The Python and
   JavaScript packages turn values from one language into the other and decide nothing.
   [How amounts are read](docs/behaviour-specification.md) says what the rules are.

## Where things are

| Folder | |
|---|---|
| `crates/amount-wrangler-core` | the Rust core, with every rule |
| `crates/amount-wrangler-python`, `crates/amount-wrangler-wasm` | the core as Python and as JavaScript see it |
| `python` | the Python package and its tests |
| `javascript` | the npm package and its tests |
| `tests/fixtures` | answers that every language is held to |
| `benchmarks` | texts from real reports, and the speed |
| `scripts/compare.py` | compares every answer with those of another version |

## Set up

Python 3.11 or newer, and [Rust](https://rustup.rs). `pip` builds the core; run it again after a change in
`crates/`.

```bash
git clone https://github.com/steephanselvaradjou/amount-wrangler
cd amount-wrangler
pip install -e "./python[dev,mcp,pandas]"
```

## Fix a wrong reading

1. Add a line to `REVIEW` in `benchmarks/build_corpus.py`. The top of that file explains the format.
   Never edit `heldout.jsonl`: it is kept as it was first scored.
2. Run `python benchmarks/build_corpus.py`, then `pytest` in `python/`, and see the case fail.
3. Fix the rule in `crates/amount-wrangler-core/src`. The patterns are in `patterns.rs`. Add a case that must
   still work next to it: `Employees` is a count, and `Employee benefits expense` is money.
4. Compare every answer with the last release, and read each difference:

   ```bash
   pip install --target old "amount-wrangler[pandas]"
   python scripts/compare.py ask old questions.jsonl
   python scripts/compare.py check questions.jsonl python
   python scripts/compare.py check questions.jsonl javascript/tests/answers.mjs
   ```

   If they are all meant, `python scripts/compare.py accept questions.jsonl python` writes them to
   `tests/fixtures/corrected.jsonl`, for the review and for CI. Then write the sample that all languages are
   held to: `python scripts/compare.py ask old tests/fixtures/answers.jsonl 42`.
5. Add the change to the changelog, under Unreleased.

## Before a pull request

```bash
ruff check python benchmarks scripts
(cd python && mypy && pytest)
python benchmarks/speed.py    # before and after, if you touched the parser
cargo fmt --all
cargo clippy --workspace --all-targets --features amount-wrangler/cli -- -D warnings
cargo test --workspace --features amount-wrangler/cli
```

If `Cargo.lock` changed, `python scripts/licences.py write` renews the licences that go out with the packages.
For the npm package, see [its README](javascript/README.md#building-it).

CI runs the same on Python 3.11 to 3.14, on Linux and Windows; macOS is tested when the packages are built. It also asks all three
packages about 170,000 questions, and compares the answers with those of 0.4.0, the last version written in
Python. [Releasing](docs/release-process.md) says how a version is published.

The actions in `.github/workflows` are pinned to a commit, with the version in a comment. To update
one, change both.
