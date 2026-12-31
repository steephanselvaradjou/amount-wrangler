"""The one version that the three packages share.

    python scripts/version.py                  # is it the same everywhere?
    python scripts/version.py check v0.5.0     # and is it the one of this tag?
    python scripts/version.py set 0.5.0-beta.1 # write it everywhere

It is written as Rust and npm write it. Python turns 0.5.0-beta.1 into 0.5.0b1 by itself.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION = r"\d+\.\d+\.\d+(?:-(?:alpha|beta|rc)\.\d+)?"
# Each file, and the versions in it that are ours.
PLACES = {
    "Cargo.toml": rf'(?<=\[workspace\.package\]\nversion = "){VERSION}',
    "Cargo.lock": rf'(?:(?<=name = "amount-wrangler"\nversion = ")'
    rf'|(?<=name = "amount-wrangler-python"\nversion = ")'
    rf'|(?<=name = "amount-wrangler-wasm"\nversion = ")){VERSION}',
    "javascript/package.json": rf'(?<=^  "version": "){VERSION}',
    "javascript/package-lock.json": rf'(?:(?<=^  "version": ")|(?<=^      "version": "))'
    rf'{VERSION}(?=",\n(?:  "lockfileVersion"|      "license": "MIT",\n      "devDependencies"))',
}
COUNTS = {"Cargo.toml": 1, "Cargo.lock": 3, "javascript/package.json": 1,
          "javascript/package-lock.json": 2}


def found() -> dict[str, list[str]]:
    return {
        name: re.findall(place, (ROOT / name).read_text(encoding="utf-8"), re.MULTILINE)
        for name, place in PLACES.items()
    }


def for_python(version: str) -> str:
    return re.sub(r"-(a|b|rc)[a-z]*\.", r"\1", version)


def check(tag: str = "") -> int:
    versions = found()
    wrong = [f"{name}: {len(versions[name])} versions, not {n}"
             for name, n in COUNTS.items() if len(versions[name]) != n]
    every = {version for some in versions.values() for version in some}
    if len(every) > 1:
        wrong += [f"{name}: {', '.join(some)}" for name, some in versions.items()]
    version = versions["Cargo.toml"][0] if versions["Cargo.toml"] else "none"
    if tag and tag != f"v{version}":
        wrong.append(f"the tag is {tag} and the version is {version}")
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    if tag and not re.search(rf"^## {re.escape(for_python(version))} — \d{{4}}-", changelog, re.M):
        wrong.append(f"the changelog has no date for {for_python(version)}")
    print("\n".join(wrong) or version)
    return 1 if wrong else 0


def write(version: str) -> int:
    if not re.fullmatch(VERSION, version):
        print(f"not a version such as 0.5.0 or 0.5.0-beta.1: {version}")
        return 1
    for name, place in PLACES.items():
        path = ROOT / name
        text = re.sub(place, version, path.read_text(encoding="utf-8"), flags=re.MULTILINE)
        path.write_text(text, encoding="utf-8", newline="\n")
    print(f"Now name {for_python(version)} and its date in CHANGELOG.md.")
    return check()


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    done = {"check": check, "set": write}.get(*sys.argv[1:2] or ["check"])
    raise SystemExit(done(*sys.argv[2:]) if done else __doc__)
