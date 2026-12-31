# Security policy

## Supported versions

Security fixes go into the latest release. Older releases are not patched.

## Reporting a vulnerability

Please do not open a public issue. Report it privately through GitHub:
[**Security → Report a vulnerability**](https://github.com/steephanselvaradjou/amount-wrangler/security/advisories/new)
on this repository.

Include the input that triggers it, the version, and what you expected. You will get an
acknowledgement within seven days and a fix or a decision within thirty.

## What is in scope

- **Text that makes reading slow.** Amounts, headers and row names can come from anyone. Their
  length is capped, and the longest allowed ones are timed in the tests, but a report of a slow
  input is welcome.
- **The MCP server and the tool definition.** They take input from a model. Anything that makes
  them read a file, open a connection or run code is in scope; they should do none of those.
- **The release workflow**, which publishes to PyPI, npm and crates.io.

A wrong reading is not a vulnerability: please use the
[wrong reading form](https://github.com/steephanselvaradjou/amount-wrangler/issues/new?template=wrong_reading.yml).

The Python and the npm package need no other package to run. The `mcp` and `pandas` extras bring in
those packages and what they need. The core inside them is built from a few Rust crates, above all two for
regular expressions; `Cargo.lock` names each with its version.
