---
name: taflow-contributing
description: >-
  How a change of taflow becomes a pull request: which documents and generated files belong to
  it, the line in the changelog, the title of a commit, the text of the pull request. Open it
  before you change a document of taflow, commit, push, or open or update a pull request.
---

# From a change to a pull request

[CONTRIBUTING.md](../../../CONTRIBUTING.md#send-the-change) has the steps: the branch, the title of
a commit and what a pull request needs. This page has what is easy to forget.

## What belongs to the same change

| You changed | Also change |
|---|---|
| the name, a parameter, a default or a docstring of an indicator | run `scripts/gen_indicators_doc.py`; it writes `docs/INDICATORS.md` |
| the same of a metric | run `scripts/gen_metrics_doc.py`; it writes `docs/METRICS.md` |
| what a class calculates, when no library has it | its row in `docs/DEFINITIONS.md` |
| memory, NaN or the time of a bar | the lists in `docs/STREAMING.md` |
| a definition that a keyword chooses | the table in `docs/PYTHON.md`, the one in `docs/RUST.md`, and `skills/taflow/references/definitions.md` |
| how a user installs the package | `INSTALL.md`; `README.md` has its shortest command, and the other pages only link to it |
| how a user calls the package | `skills/taflow` |
| a folder, a command or a rule for work on taflow | `AGENTS.md`, or the skill in `.agents/skills` that has it |
| the version | the files in steps 1 to 3 of [Releasing](../../../docs/RELEASING.md#make-a-release), and no other document |

Do not write into the generated documents or into `verify/` by hand.

## Documents

- Run every command and every example that you write. `tests/test_docs_examples.py` runs the
  Python examples of all pages.
- An install command names an address on GitHub or a file, never only the name of the package.
  It names no version and gives the newest release, so a new release changes no page.
  `tests/release/test_packages.py` looks for both.
- `README.md` stands alone on the page of a package, so its links are whole addresses. So do
  those in `skills/`; they lead to `main`. Everything else links by path.
- A rule for agents stands in one place. The others link to it.

## Changelog

One line below `## [Unreleased]` in `CHANGELOG.md` when a user can notice the change, under
`Added`, `Changed`, `Deprecated` or `Fixed`. Say what the user gets, with a number when there is
one, and link the issue or the pull request. A change that breaks code begins with
`**Breaking:**`. A change of tests, the CI or internal code needs no line.

## Before you send it

- Run [what the CI runs](../taflow-testing/SKILL.md#what-the-ci-runs).
- Read the whole difference, and run `git diff --check`. Generated files that you did not mean to
  change do not belong in it.
- Say in the pull request which checks did not run, and why.
