# Releasing

This page is for the maintainer. A version goes out on GitHub first. PyPI and
crates.io can follow at any later time, also months later, from the same files.

| Step | Started by | Workflow | Destination | What it gets |
|---|---|---|---|---|
| [Release](#make-a-release) | a tag `v<version>` | [`release.yml`](../.github/workflows/release.yml) | GitHub Releases | six wheels, `taflow.txt` and `taflow-musl.txt`, the source package, both crates and the section of the changelog |
| [Registry](#publish-to-a-registry) | you, by hand | [`publish.yml`](../.github/workflows/publish.yml) | PyPI, project `taflow` | the wheels and the source package of the release |
| | | | crates.io, crates `taflow` and `taflow-metrics` | the source of each crate |

Both wait for your approval in the environment `release`. A manual run of
`release.yml` and a pull request build and test the same packages and publish
nothing.

## Set up GitHub

The environment `release` holds the approval. Make it before the first tag. Without
it, or without a reviewer in it, a workflow stops before it builds or sends anything.

1. Open **Settings**, **Environments**, **New environment**. The name is `release`.
2. Select **Required reviewers** and add yourself. One of the reviewers must approve.
3. Leave **Prevent self-review** off if you are the only reviewer and start the runs
   yourself. With it, you cannot approve your own run.
4. Deselect **Allow administrators to bypass configured protection rules**.
5. Under **Deployment branches and tags** choose **Selected branches and tags**. Add
   two rules:

   | Type | Pattern | For |
   |---|---|---|
   | **Tag** | `v*` | `release.yml`, which runs on the tag |
   | **Branch** | `main` | `publish.yml`, which runs on `main` |

6. Save the rules.

The environment needs no secret and no variable.
[GitHub describes each setting](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments).

Recommended: open **Settings**, **General**, and select **Enable release
immutability** under **Releases**. Nobody can then change or delete the files of a
release that is out, or move its tag. It counts for later releases only, so select it
before the first tag. `release.yml` makes the release as a draft, adds every file and
then publishes it, which is
[the order that GitHub asks for](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases).
GitHub then also makes a signed record of the tag, the commit and the files. If you
delete such a release, its tag name cannot be used again.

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
4. Change no document and no skill for the version: their commands always give the newest
   release. Only the benchmark in `README.md` says which version it measured; measure again with
   `benches/readme_benchmark.py` when you want newer numbers.
5. Compare all places. The second command fails when a page or a skill names the version in an
   install text:

   ```bash
   python3 tests/release/release_checks.py versions
   uv run pytest -q tests/release/test_packages.py tests/test_skill.py
   ```

6. Open a pull request. It changes `pyproject.toml`, so the workflow builds and tests
   every package there. Merge it when all checks are green.
7. Tag the commit on `main`:

   ```bash
   git fetch origin
   git tag v<version> origin/main
   git push origin v<version>
   ```

8. Wait for the builds and the tests. GitHub then asks for the approval.
9. Open the run and read the job **Files of the release**. Click **Review
   deployments**, select `release`, then **Approve and deploy**. A run waits for at
   most 30 days.
10. Try the result in a new folder: follow [INSTALL.md](../INSTALL.md), steps 1, 2 and 4 of
    Python. The version that it prints is the new one.

The release is complete now. No registry has to be set up for it.

## Publish to a registry

Do this for each registry on its own, at any time after the release. First set it up
once: [PyPI](#set-up-pypi), [crates.io](#set-up-cratesio). Then:

1. Open **Actions**, **Publish**, **Run workflow**. Leave the branch `main`. Type the
   tag, such as `v<version>`, and choose the registry.
2. Wait for the job **Files of the release**. It has no right to write. It refuses

   - a run on another branch, a text that is no tag, and a tag whose commit is not on
     `main`;
   - a source at the tag whose versions differ;
   - a release that is a draft or does not hold exactly the files of its version;
   - a file that a person uploaded, and one whose SHA-256 is not what GitHub shows;
   - for crates.io, a crate that it does not have yet, and another file under the same
     version.

3. Read the SHA-256 of each file in that job. The page of the release shows the same.
4. Approve the run as above. The upload compares the files with these sums again.

`taflow.txt` and `taflow-musl.txt` stay on GitHub: they hold the address of each wheel there, for
`pip install -r` and `uv pip install -r`. The job for PyPI deletes its copies of them before it
compares and uploads.

The workflow builds no wheel and no source package. It takes the files of the release,
because the artifacts of a workflow run are deleted after 90 days and a release stays.
The checks are those of `main`, so a repair there also works for an old tag.

### Set up PyPI

The workflow has no PyPI token. PyPI trusts the workflow itself.

1. Log in and open **Publishing** in the sidebar of your account.
2. Under **Add a new pending publisher** choose **GitHub** and fill in:

   | Field | Value |
   |---|---|
   | PyPI Project Name | `taflow` |
   | Owner | `kimnt93` |
   | Repository name | `taflow` |
   | Workflow name | `publish.yml` |
   | Environment name | `release` |

The first upload makes the project, and the publisher then belongs to it.
[PyPI describes pending publishers](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/).
Nobody can ask PyPI beforehand whether the publisher is right: a wrong one shows as
`invalid-publisher` after the approval, and nothing is uploaded.

After the upload, try it:

```bash
uv venv try-pypi
uv pip install --python try-pypi "taflow==<version>"
```

### Set up crates.io

crates.io accepts the workflow only for a crate that exists, and the first upload of a
crate needs a token of yours. So you make it by hand, once for each crate, from the
commit of the tag:

1. Log in to crates.io with GitHub. Confirm your email address under
   **Account Settings**.
2. Make an API token there with the scope `publish-new`.
3. Pack both crates in a new clone, with the Rust that `release.yml` names under
   `RUSTUP_TOOLCHAIN`:

   ```bash
   git clone --branch v<version> https://github.com/kimnt93/taflow taflow-release
   cd taflow-release
   export RUSTUP_TOOLCHAIN=1.98.1
   rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal
   cargo package --locked --no-verify -p taflow -p taflow-metrics
   sha256sum target/package/*.crate
   ```

   The sums must be those that the page of the release shows for the two files
   `.crate`. With another sum, stop: the workflow would later refuse that version.
4. Upload them from the same shell:

   ```bash
   cargo login
   cargo publish --locked -p taflow
   cargo publish --locked -p taflow-metrics
   cargo logout
   ```

5. Revoke the token under **Account Settings**.
6. Open **Settings**, **Trusted Publishing**, **Add** of each crate and fill in:

   | Field | Value |
   |---|---|
   | Publisher | GitHub |
   | Repository owner | `kimnt93` |
   | Repository name | `taflow` |
   | Workflow filename | `publish.yml` |
   | Environment name | `release` |

From the next version on, the workflow uploads both crates.
[crates.io describes trusted publishing](https://crates.io/docs/trusted-publishing).
cargo sends no ready file: it packs the crate again. The job does that from the source
of the tag with the Rust of that tag, and compares the result with the file of the
release before it asks for a token.

## When a run stops

A run that stops before the approval has published nothing.

### `release.yml`

| The run stops because | Do this |
|---|---|
| the tag, a manifest or the changelog differs | Fix it on `main`. Then [move the tag](#move-a-tag). |
| the environment is missing or has no reviewer | [Set it up](#set-up-github). Then choose **Re-run failed jobs**. |
| a build or a test fails | Fix it on `main`. Then move the tag. |
| a download or a runner fails | Choose **Re-run failed jobs**. |
| the job **GitHub release** fails | Fix the cause and choose **Re-run failed jobs**. GitHub asks for the approval again. |

The GitHub release stays a draft until it holds every file, and the failed job gets the
same files again.

Do not choose **Re-run all jobs** after the release is out. It builds new files, which
differ from those of the release.

### `publish.yml`

| The run stops because | Do this |
|---|---|
| it was started on another branch, or with another text than a tag | Start it again on `main`, with the tag of a release. |
| there is no published release, or files are missing | [Make the release](#make-a-release) first, or finish its run. |
| a file was uploaded by a person, or has another SHA-256 | Do not approve anything. Find out who changed the release. The files of its run are kept for 90 days. |
| a crate is not on crates.io yet | [Make its first upload](#set-up-cratesio) by hand. |
| crates.io has another file under this version | It cannot be replaced. Yank it and release the next version. |
| `Branch "main" is not allowed to deploy to release` | The environment lacks its [second rule](#set-up-github). Add it and choose **Re-run failed jobs**. |
| `invalid-publisher` in the job `PyPI` | The publisher has another owner, repository, workflow or environment than [the table](#set-up-pypi). |
| `No Trusted Publishing config found` in the job `crates.io` | Step 6 of [crates.io](#set-up-cratesio) is missing. |
| an upload breaks off | Choose **Re-run failed jobs**, or start the workflow again. It sends only what is missing. |

A version that is out cannot be replaced. When it is wrong, yank it on PyPI and with
`cargo yank --version <version> <crate>`, and release the next version.

### Move a tag

Only while nothing of the version is published, the GitHub release included:

```bash
git push --delete origin v<version>
git tag --delete v<version>
git fetch origin
git tag v<version> origin/main
git push origin v<version>
```

## What `release.yml` checks

- The tag, `pyproject.toml`, `Cargo.toml`, both lock files, `__version__` and the
  newest section of the changelog name one version.
- Each wheel and the source package is installed alone, then with the locked
  development dependencies. The test suite runs against it on its own system.
- On the two ARM targets, some comparisons with TA-Lib are left out, because its last
  digits differ there. `tests/release/left_out/` names them. A name without its test
  stops the run.
- CI compares the public Rust interface, so this workflow leaves out that test.
- Each crate is unpacked outside the repository and its tests run there.
- `taflow.txt` and `taflow-musl.txt` are written from the list of targets in
  `tests/release/release_checks.py`. Each system finds one line: its wheel, or else the
  build from the tag. A new target needs its system in `WHEEL_SYSTEMS` there.
- The SHA-256 of each file is the one that was tested. It is compared again before
  the upload.

| Target | Built in | Tested on |
|---|---|---|
| Linux x86-64 and ARM64 | manylinux 2.28 | Ubuntu 24.04 of the same processor |
| Linux x86-64 with musl | musllinux 1.2 | the same image |
| macOS on Apple silicon and on Intel | macOS 15 | macOS 15 |
| Windows x86-64 | Windows Server 2025 | Windows Server 2025 |
| Source package | Ubuntu 24.04 | Ubuntu 24.04 |

The actions, the images and rustup are pinned. To update one, change the commit or
the digest together with the version beside it.

## The nightly run

[`nightly.yml`](../.github/workflows/nightly.yml) runs the
[differential tests](../tests/differential/README.md) every night with new random
series. It sends nothing. A failure names its seed, the commit and the commands that
replay it.

GitHub stops a scheduled workflow of a public repository after 60 days without activity
in it. Open **Actions**, **Nightly**, **Enable workflow** to start it again.
[GitHub describes the event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule).
