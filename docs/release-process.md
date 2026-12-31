# Releasing

One tag publishes the same version to PyPI, npm and crates.io. A version can be published once on each and
never replaced, so everything is built and tested first, and nothing goes out before a person approves it.

## Every release

1. **Rehearse.** The workflow **Build** builds and tests every file as it would be published, and publishes
   nothing. It runs on a pull request that changes how things are built, a version among them. Once it is on
   `main`, it can also be run by hand on any branch.
2. **Set the version** everywhere with one command, and name it with its date in `CHANGELOG.md`:

   ```bash
   python scripts/version.py set 0.5.0
   ```

   A trial version is written `0.5.0-beta.1`. Python calls it `0.5.0b1`, and so does the changelog.
3. **Merge** to `main` when CI passes, and wait until it has passed on `main` too.
4. **Tag** that commit and push the tag:

   ```bash
   git tag v0.5.0 && git push origin v0.5.0
   ```

   The workflow **Publish** stops if the commit is not on `main` or CI has not passed on it. Then it builds and
   tests all files again, from the tag.
5. **Approve.** The workflow waits before each registry. Look at the list of files in the summary of the run, then
   approve all three there at once.
6. **Check** each registry in an empty folder: `pip install amount-wrangler==0.5.0`, `npm install amount-wrangler@0.5.0`,
   `cargo add amount-wrangler@0.5.0`. Then write the release page on GitHub from the changelog.

`pip` and `npm` install a trial version only for those who ask for it: `pip install --pre amount-wrangler`,
`npm install amount-wrangler@beta`.

## What is built

| Files | Tested on |
|---|---|
| a wheel each for Linux, Alpine Linux, macOS and Windows, on x86-64 and ARM | a machine of that kind, with nothing but the wheel |
| the source package | a build without the rest of the repository |
| the npm package | Node.js 22, 24 and 26, TypeScript, Vite, webpack and Chrome |
| the crate | a build of what was packed, on the newest and the oldest Rust promised |

One wheel serves every Python from 3.11 on. There is none yet for Python without the global lock (`3.14t`), for PyPy or for
other systems: `pip` builds the source package there, which needs Rust.

GitHub cancels a job that finds no free machine within 15 minutes, which happens with macOS. Choose **Re-run failed jobs** then.

The file `release-files` at the end of the run has all of them, with `SHA256SUMS` and the commit. It is kept for 90 days.

## If one of the three fails

The other two may be out already. That is no reason for a new version.

1. **Do not move or delete the tag**, and do not try to replace what is published.
2. If the cause is outside the files, such as a registry that is down or a setting there, put it right and choose
   **Re-run failed jobs** in the same run. What is published already is passed over.
3. If that does not work, publish the missing one by hand, from `release-files` of that run and nothing else:
   `twine upload python/*`, `npm publish ./npm/*.tgz --access public --tag latest`
   (`--tag beta` for a trial version), or `cargo publish -p amount-wrangler` from the tag.
4. If the files themselves are wrong, release the next patch version on all three. Then mark the wrong one, so that nobody
   gets it: *yank* on PyPI and crates.io, and `npm deprecate amount-wrangler@0.5.0 "use 0.5.1"`.

## To set up once

**On GitHub**, in the settings of the repository under *Environments*:

- `pypi`, `npm` and `crates-io`, each with yourself as *required reviewer*. Without one, the workflow stops before
  it builds. The registries trust these three and nothing else, so nothing gets past the approval.
- Under *Rules*, a ruleset for tags `v*` that lets nobody but you create, move or delete one.

**On PyPI**, nothing: the publisher `publish.yml` with the environment `pypi` stays as it is.

**On npm and crates.io**, the first version has to be published by hand, since a publisher can only be set for a
package that exists:

1. Make an account on each. crates.io signs in with GitHub and needs a confirmed email address.
2. Push the tag of the trial version, and wait until the run asks for approval. Download `release-files`.
3. `npm login`, then `npm publish ./npm/amount-wrangler-0.5.0-beta.1.tgz --access public --tag beta`.
4. On the tag: `cargo login`, then `cargo publish --locked -p amount-wrangler`.
5. Approve the run. It passes over npm and crates.io, and publishes to PyPI.
6. In the settings of each package, set the trusted publisher: owner `steephanselvaradjou`, repository
   `amount-wrangler`, workflow `publish.yml`, environment `npm` or `crates-io`. On npm, allow `npm publish`
   too: by itself it allows staged publishing only. npm drops a publisher that is not used within 2 days, so set it
   just before the next release.
7. Look at `npm dist-tag ls amount-wrangler`: npm may have made the trial version `latest` too, since there is no
   other. The first full version puts that right.
8. Take back the tokens that you made for the first release.
9. Name both packages under *Install* in the main README.
