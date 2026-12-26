# Releasing

This page is for the maintainer. A tag `v<version>` starts the workflow
[`release.yml`](../.github/workflows/release.yml). It builds and tests every package.
It publishes them after a reviewer approves.

| Destination | What it gets |
|---|---|
| PyPI, project `taflow` | six wheels and the source package |
| crates.io, crates `taflow` and `taflow-metrics` | the source of each crate |
| GitHub Releases | the same files and the section of the changelog |

A manual run and a pull request build and test the same packages and publish nothing.

## Set up once

### GitHub

The environment `release` holds the approval. Make it before the first tag. Without
it, or without a reviewer in it, the workflow stops before the builds.

1. Open **Settings**, **Environments**, **New environment**. The name is `release`.
2. Select **Required reviewers** and add yourself. One of the reviewers must approve.
3. Leave **Prevent self-review** off if you are the only reviewer and push the tag
   yourself. With it, you cannot approve your own run.
4. Deselect **Allow administrators to bypass configured protection rules**.
5. Under **Deployment branches and tags** choose **Selected branches and tags**. Add a
   rule of the type **Tag** with the pattern `v*`.
6. Save the rules.

The environment needs no secret and no variable.
[GitHub describes each setting](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments).

### PyPI

The workflow has no PyPI token. PyPI trusts the workflow itself.

1. Log in and open **Publishing** in the sidebar of your account.
2. Under **Add a new pending publisher** choose **GitHub** and fill in:

   | Field | Value |
   |---|---|
   | PyPI Project Name | `taflow` |
   | Owner | `kimnt93` |
   | Repository name | `taflow` |
   | Workflow name | `release.yml` |
   | Environment name | `release` |

The first release makes the project, and the publisher then belongs to it.
[PyPI describes pending publishers](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/).

### crates.io

crates.io accepts the workflow only for a crate that exists. So you make the first
upload of each crate by hand, from the commit of the tag:

1. Log in to crates.io with GitHub. Confirm your email address under
   **Account Settings**.
2. Make an API token there with the scope `publish-new`.
3. Upload both crates from a new clone:

   ```bash
   git clone --branch v0.2.0 https://github.com/kimnt93/taflow taflow-release
   cd taflow-release
   cargo login
   cargo publish --locked -p taflow
   cargo publish --locked -p taflow-metrics
   cargo logout
   ```

4. Revoke the token under **Account Settings**.
5. Open **Settings**, **Trusted Publishing**, **Add** of each crate and fill in:

   | Field | Value |
   |---|---|
   | Publisher | GitHub |
   | Repository owner | `kimnt93` |
   | Repository name | `taflow` |
   | Workflow filename | `release.yml` |
   | Environment name | `release` |

Until then the job `crates.io` ends well with a warning for each crate that is not
there. PyPI and the GitHub release do not wait for it.
[crates.io describes trusted publishing](https://crates.io/docs/trusted-publishing).

## Make a release

1. Choose the version. Write it into `pyproject.toml`, `Cargo.toml` (under
   `[workspace.package]`) and `python/taflow/__init__.py`.
2. Update the lock files:

   ```bash
   cargo update --workspace
   uv lock
   ```

3. In `CHANGELOG.md` put `## [<version>] - <date>` below `## [Unreleased]`, so that
   nothing is left under Unreleased. The section becomes the text of the release.
4. Compare all places:

   ```bash
   python3 tests/release/release_checks.py versions
   ```

5. Open a pull request. It changes `pyproject.toml`, so the workflow builds and tests
   every package there. Merge it when all checks are green.
6. Tag the commit on `main`:

   ```bash
   git fetch origin
   git tag v<version> origin/main
   git push origin v<version>
   ```

7. Wait for the builds and the tests. GitHub then asks for the approval.
8. Open the run and read the job **Files of the release**. Click **Review
   deployments**, select `release`, then **Approve and deploy**. A run waits for at
   most 30 days.
9. Try the result in a new environment:

   ```bash
   uv venv try-release
   uv pip install --python try-release "taflow==<version>"
   ```

## When a run stops

A run that stops before the approval has published nothing.

| The run stops because | Do this |
|---|---|
| the tag, a manifest or the changelog differs | Fix it on `main`. Then [move the tag](#move-a-tag). |
| the environment is missing or has no reviewer | [Set it up](#github). Then choose **Re-run failed jobs**. |
| a build or a test fails | Fix it on `main`. Then move the tag. |
| a download or a runner fails | Choose **Re-run failed jobs**. |

After the approval each destination has a job of its own. One can fail while the
others end well. Fix the cause and choose **Re-run failed jobs**. GitHub asks for the
approval again.

- The jobs that ended well do not run again. The failed one gets the same files.
- PyPI, crates.io and the GitHub release skip what they have.
- The GitHub release stays a draft until it holds every file.
- `No Trusted Publishing config found` in the job `crates.io` means that step 5 of
  [crates.io](#cratesio) is missing.
- `invalid-publisher` in the job `PyPI` means that the publisher of PyPI has another
  owner, repository, workflow or environment than the table above.

Do not choose **Re-run all jobs** after a part is out. It builds new files. A
destination would then hold files of two builds.

A version that is out cannot be replaced. When it is wrong, yank it on PyPI and with
`cargo yank --version <version> <crate>`, and release the next version.

### Move a tag

Only while nothing of the version is published:

```bash
git push --delete origin v<version>
git tag --delete v<version>
git fetch origin
git tag v<version> origin/main
git push origin v<version>
```

## What the workflow checks

- The tag, `pyproject.toml`, `Cargo.toml`, both lock files, `__version__` and the
  newest section of the changelog name one version.
- Each wheel and the source package is installed alone, then with the locked
  development dependencies. The test suite runs against it on its own system.
- On the two ARM targets, some comparisons with TA-Lib are left out, because its last
  digits differ there. `tests/release/left_out/` names them. A name without its test
  stops the run.
- CI compares the public Rust interface, so this workflow leaves out that test.
- Each crate is unpacked outside the repository and its tests run there.
- The SHA-256 of each file is the one that was tested. It is compared again before
  each upload.

| Target | Built in | Tested on |
|---|---|---|
| Linux x86-64 and ARM64 | manylinux 2.28 | Ubuntu 24.04 of the same processor |
| Linux x86-64 with musl | musllinux 1.2 | the same image |
| macOS on Apple silicon and on Intel | macOS 15 | macOS 15 |
| Windows x86-64 | Windows Server 2025 | Windows Server 2025 |
| Source package | Ubuntu 24.04 | Ubuntu 24.04 |

The actions, the images and rustup are pinned. To update one, change the commit or
the digest together with the version beside it.
