# Install and upgrade taflow

The commands on this page always give the newest release. They name no version, and the same
commands upgrade an older taflow.

| You want | Go to |
|---|---|
| a coding agent to do it | [the instructions](#instructions-for-a-coding-agent) |
| Python | [Python](#python): a ready wheel for Linux, macOS and Windows, or a build from Git |
| Rust | [Rust](#rust) |
| your coding agent to know taflow | [the skills](#the-skills) |
| a newer release | [Upgrade](#upgrade) |

## Instructions for a coding agent

Give this to the agent in the folder of your project. It installs taflow, or upgrades it when it
is there:

```text
Install the newest release of taflow in this project, or upgrade to it, and do the same
with the skills of taflow for coding agents.

Follow this page step by step:
https://github.com/kimnt93/taflow/blob/main/INSTALL.md
If you cannot open it, get it with
git clone --depth 1 https://github.com/kimnt93/taflow
in a new temporary folder and read INSTALL.md there.
If taflow is installed already, begin with the part "Upgrade".

- Get taflow and the skills only from github.com/kimnt93/taflow, both from the same release.
- Use uv if the project uses it, else pip. Use a virtual environment. No sudo, no change of
  the Python of the system, and no download that is piped into a shell.
- The skills are the folders below skills/ of the repository. Each goes into
  .claude/skills/ or .agents/skills/ of this project. Take the one that the project has.
  If it has both or none, take the one that you read yourself. If you cannot tell, ask me.
- Overwrite no file that I changed or added. The page says how to find them. Show me the
  difference and ask.
- Change no other file of the project, except the place where it lists its
  dependencies. Tell me when you change that.
- Do the checks of the page for the package and for the skills. Then tell me what you
  installed, where, and which release, and which one was there before.
```

## How to read the steps

- Run the commands in the folder of your project, in order. Compare what a command prints with
  the page before you go on. On Windows, run them in Git Bash, which comes with git.
- A step that shows a command for uv and one for pip needs one of them. Stay with the same one.
- Write the real thing for each of these words:

  | Word | Stands for |
  |---|---|
  | `TAG` | the tag of the newest release, a `v` and its version. [Step 4](#python) prints it for the installed package, and [R2](#rust) asks GitHub for it |
  | `TEMPORARY` | the folder that [S1](#the-skills) prints |
  | `SKILLS`, `NAME` | the folder that S2 chooses, and the name of a skill |

- `.venv/bin/python` is the Python of your environment. On Windows it is
  `.venv/Scripts/python.exe`, and `py` stands for `python3`.
- An agent uses no other address than those of `github.com/kimnt93/taflow` on this page. NumPy,
  and for a build also maturin, come from the index that uv or pip is set to. No step needs
  `sudo` or `--break-system-packages`. [When an agent stops](#when-an-agent-stops) says when it
  asks the user.

## Python

You need Python 3.10 or newer.

**1. Make a virtual environment.** Skip this step if the project has one, and write the path of
its Python in the next steps.

With uv:

```bash
uv venv .venv
```

With pip:

```bash
python3 -m venv .venv
```

uv prints `Creating virtual environment at: .venv`, and `python3` prints nothing. On Debian and
Ubuntu `python3` can print `ensurepip is not available`. Then install the package that the message
names, or take uv, with `uv venv --clear .venv`.

**2. Install or upgrade.** Each release has a file with the address of its wheel for each system.
A wheel is ready to use and needs no Rust. With uv:

```bash
uv pip install --python .venv --upgrade -r https://github.com/kimnt93/taflow/releases/latest/download/taflow.txt
```

With pip:

```bash
.venv/bin/python -m pip install --upgrade -r https://github.com/kimnt93/taflow/releases/latest/download/taflow.txt
```

On Alpine, and on another Linux with musl, write `taflow-musl.txt` in place of `taflow.txt`.

There is a wheel for Linux with glibc 2.28 or newer on x86-64 and ARM64, for Linux with musl 1.2 or
newer on x86-64, for macOS 11 or newer on Apple silicon and 10.12 or newer on Intel, and for Windows
on x86-64. For another processor or system the file has the Git address of the same release, and
the command builds it: look for the tools of step 3 first.

uv prints a line that begins with `+ taflow`, and pip one that begins with
`Successfully installed`. Both name the version. Then go to step 4.

| It prints | Do this |
|---|---|
| `Checked`, or `Requirement already satisfied`, and no line about an installation | The newest release is there already. Go to step 4. |
| `Ignoring taflow: markers` | These are the lines for other systems. Go on. |
| `No module named pip` | uv made this environment: take the command for uv. |
| `is not a supported wheel on this platform`, or `incompatible with the current platform` | On Alpine, take the other file. Else look at `.venv/bin/python --version`: Python must be CPython 3.10 or newer, and not free-threaded (`python3.14t`). If it is, your glibc is older than 2.28 or your musl system is no x86-64: go to step 3. |
| `404 Client Error`, or `Error while accessing remote requirements file` | Open [the newest release](https://github.com/kimnt93/taflow/releases/latest) in a browser. If there is none yet, take the newest `main` with step 3. |
| `externally-managed-environment` | You used the Python of the system: go back to step 1. |
| another error about the network or a certificate | Try once more. |

**3. Only for a build from Git.** This is the way for a system without a wheel, and for the newest
state of `main`. Look for the tools:

```bash
git --version
cargo --version
cc --version
```

Each prints a version, and that of cargo is 1.87 or newer. [rustup](https://rustup.rs) installs
Rust, `rustup update stable` renews it. On Windows, leave `cc` out: the build names what it
misses. Do not start without cargo: the build tool, maturin, would download a Rust of its own of
about 750 MB into the cache folder of your user.

This gives the newest `main`. With uv:

```bash
uv pip install --python .venv --upgrade "git+https://github.com/kimnt93/taflow"
```

With pip:

```bash
.venv/bin/python -m pip install --upgrade "git+https://github.com/kimnt93/taflow"
```

pip keeps an older `main` that is there when its version is the same. To renew it, add
`--force-reinstall --no-deps`. uv sees the difference by itself.

For the newest release, write `@TAG` behind the address. [R2](#rust) gets the tag.

The build took 2 to 4 minutes on a desktop computer (Intel i5-14400) that was busy with other
work. Give it at least 15 minutes.

| It prints | Do this |
|---|---|
| `Cannot find command 'git'`, or `Git executable not found` | Install git, or take a wheel. |
| an error with `git checkout` or `git fetch` and the tag | Compare the tag with R2. |
| `feature 'edition2024' is required` | Rust is too old: `rustup update stable` |
| ``linker `cc` not found``, or another name in place of `cc` | Install `gcc` or `clang`. On macOS: `xcode-select --install` |

**4. Check the package.**

```bash
.venv/bin/python -c "import taflow; print('v' + taflow.__version__); print(taflow.SimpleMovingAverage(3).extend([1, 2, 3, 4]).compute())"
```

The first line is `TAG`, the tag of the release that you have. The
[newest release](https://github.com/kimnt93/taflow/releases/latest) has the same. The second line is
exactly:

```text
[nan nan  2.  3.]
```

With another tag, an older taflow is still there: do step 2 again and look at its last lines.
With `No module named 'taflow'`, another Python ran: use the one of step 2. With an error about a
`.so` file, the wheel is for another kind of Linux: remove taflow and do step 2 with the other file.

**5. List the dependency** if the project has a list. Change nothing else in the file. In an
upgrade, replace the entry that is there. First print the entry. With uv:

```bash
uv pip freeze --python .venv | grep '^taflow @'
```

With pip:

```bash
.venv/bin/python -m pip freeze | grep '^taflow @'
```

It prints one line that begins with `taflow @` and holds the address of the installed release.

| The project has | Do this |
|---|---|
| `uv.lock` | run `uv add "LINE"`, with the line in place of `LINE`; it changes `pyproject.toml` and `uv.lock` |
| `pyproject.toml` with `dependencies` | write the line into that list, in quotes and with a comma |
| `requirements.txt` | write the line into it |
| none of these | nothing |

The address of a wheel is right for one kind of system. If others use the project on
another system, write `taflow @ git+https://github.com/kimnt93/taflow@TAG`.

### With Polars and Arrow

NumPy comes with taflow. The adapters for Polars and Arrow need `polars` and `pyarrow`. With uv:

```bash
uv pip install --python .venv "polars>=0.20" "pyarrow>=12"
```

With pip:

```bash
.venv/bin/python -m pip install "polars>=0.20" "pyarrow>=12"
```

### From a checkout

For a copy of the source, with the environment active (`source .venv/bin/activate`):

```bash
git clone https://github.com/kimnt93/taflow
cd taflow
make install
```

This is the newest `main`. For a release, do `git checkout TAG` before `make install`, which needs
the tools of step 3. It builds a wheel for release and installs it into the active environment. To
change taflow itself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Rust

**R1. Look for the tools.** You need Rust 1.87 or newer and a C compiler, as in
[step 3](#python).

```bash
cargo --version
```

**R2. Get the tag of the newest release.**

```bash
curl -sSo /dev/null -w '%{redirect_url}\n' https://github.com/kimnt93/taflow/releases/latest
```

It prints the address of a page. The part behind the last `/` is `TAG`. If the address ends with
`/releases`, there is no release: leave `--tag TAG` out in R3.

**R3. Add the crates, or upgrade them.** `taflow` has the indicators and `taflow-metrics` the
metrics. Leave out the one that you do not need.

```bash
cargo add --git https://github.com/kimnt93/taflow --tag TAG taflow taflow-metrics
```

It prints `Adding taflow (git) to dependencies`, and writes the tag into `Cargo.toml`. For an older
tag that is there, it writes the new one. For the newest `main`, leave `--tag TAG` out; later,
`cargo update taflow taflow-metrics` renews it. With `failed to find tag`, do R2 again.

**R4. Check them.** Write this into `examples/taflow_check.rs`:

```rust
use taflow::indicators::ExponentialMovingAverage;
use taflow::stream::StreamingIndicator;

fn main() -> taflow::TaResult<()> {
    let close = [10.0, 11.0, 12.0, 11.0, 13.0, 14.0];

    let mut ema = ExponentialMovingAverage::new(3)?;
    let mut history = Vec::new();
    ema.extend_slice_into(&close, &mut history);
    println!("{history:?}");

    ema.append(15.0);
    println!("{:?}", ema.value());
    Ok(())
}
```

```bash
cargo run --quiet --example taflow_check
```

It prints exactly:

```text
[NaN, NaN, 11.0, 11.0, 12.0, 13.0]
Some(14.0)
```

Then delete `examples/taflow_check.rs`, and the folder `examples` if you made it.

## The skills

Each folder below `skills/` of the repository is a skill: text that tells a coding agent how to
use taflow. A skill belongs to one release, so take it from the release that you installed. The
folder `.agents/skills/` of the repository is for work on taflow itself: do not copy it.

If an older release of taflow was here before, go to [Upgrade](#upgrade).

**S1. Make a temporary folder.** Its path is `TEMPORARY`:

```bash
mktemp -d
```

**S2. Choose the folder.**

```bash
ls -d .claude/skills .agents/skills
```

| It prints | `SKILLS` is |
|---|---|
| only one of the two | that one |
| both, or none | the one that your agent reads its skills from. An agent takes the one that it reads itself. If it does not know it, it asks the user. |

A line with `No such file or directory` stands for a folder that is not there.

**S3. Get the skills of your release.** `TAG` is the first line that step 4 prints, or for Rust the
tag of R2. If you installed the newest `main`, leave `--branch TAG` out.

```bash
git clone --quiet --depth 1 --branch TAG https://github.com/kimnt93/taflow TEMPORARY/new
ls TEMPORARY/new/skills
```

It prints the name of each skill, perhaps after a note about a `detached HEAD`. Do S4 to S6 for each
name; `NAME` stands for it.

**S4. Look whether the skill is there.**

```bash
ls -d SKILLS/NAME
```

If it prints `No such file or directory`, go to S5. If it prints the folder, compare:

```bash
diff -r TEMPORARY/new/skills/NAME SKILLS/NAME
```

If that prints nothing, the skill of your release is there already: go to S6. If it prints
something, do not copy. An agent shows the difference to the user, does S7 and stops until the
user has decided.

**S5. Copy the skill.** The command makes the folder new. If the folder is there, it
stops with `File exists` and changes nothing: go back to S4.

```bash
mkdir -p SKILLS && mkdir SKILLS/NAME && cp -R TEMPORARY/new/skills/NAME/. SKILLS/NAME/
```

It prints nothing.

**S6. Check the skill** against the files of the release:

```bash
diff -r TEMPORARY/new/skills/NAME SKILLS/NAME && echo "NAME is that of the release."
```

It prints exactly this, with the name of the skill:

```text
NAME is that of the release.
```

**S7. Delete the temporary folder** of S1, and only that:

```bash
rm -rf "TEMPORARY"
```

An agent reads a new skill when it starts again.

## Upgrade

The package and its skills must be of the same release, so upgrade both. The
[changelog](CHANGELOG.md) says what changed.

**U1. Write down the tag that you have now,** before you change anything. This is `OLD`:

```bash
.venv/bin/python -c "import taflow; print('v' + taflow.__version__)"
```

For Rust it is the tag in `Cargo.toml`.

**U2. Upgrade the package:** steps 2, 4 and 5 of [Python](#python), or R2 to R4 of
[Rust](#rust). Step 4 prints the new `TAG`. If the project has no skill of taflow, or if `OLD` and
`TAG` are the same, do S1 to S7 of [the skills](#the-skills) and stop here.

**U3. Get the skills of both releases.** Do S1 first. `SKILLS` is the folder that has them now.

```bash
git clone --quiet --depth 1 --branch OLD https://github.com/kimnt93/taflow TEMPORARY/old
git clone --quiet --depth 1 --branch TAG https://github.com/kimnt93/taflow TEMPORARY/new
ls TEMPORARY/new/skills
```

Do U4 to U6 for each name that it prints. If `SKILLS/NAME` is not there, the skill is new: do S5
and S6 for it. An agent tells the user about a skill of taflow that the new release does not have,
and leaves it there.

**U4. Look for changes of the user.** Compare the skill with the release that it came from:

```bash
diff -r TEMPORARY/old/skills/NAME SKILLS/NAME
```

| It prints | Do this |
|---|---|
| nothing | Nobody changed it. Go to U5. |
| only lines that begin with `Only in SKILLS/NAME` | The user added these files. They stay where they are. Go to U5. |
| anything else, also `No such file or directory` | The user changed the skill, or it is of another release. Do not go on with this skill. An agent shows the difference and asks. The user can keep the skill as it is, or take the new one: then save the changed files elsewhere and do U5. |

**U5. Replace the files of the old release** by those of the new one. The second command does not
overwrite a file of the user:

```bash
(cd TEMPORARY/old/skills/NAME && find . -type f) | while IFS= read -r file; do rm -f "SKILLS/NAME/$file"; done
cp -Rn TEMPORARY/new/skills/NAME/. SKILLS/NAME/
```

It prints nothing, or on Linux a warning of `cp` about `-n`.

**U6. Check the skill:**

```bash
diff -r TEMPORARY/new/skills/NAME SKILLS/NAME
```

It prints nothing, or only the lines of U4 for the files that the user added. If it prints another
line, a file of the user has the name of a file of the new release: an agent shows both and asks.
At the end, do S7.

## When an agent stops

It stops, changes nothing more, and tells the user the step, the command and what it printed, when

- a tool is missing or too old: Python, git, Rust, a C compiler, or uv where a step needs it. The
  user decides about an installation;
- a step asks for a right that it does not have, or only `sudo` would help;
- a command still prints something else than this page says after one new try;
- the user changed a file of a skill, or a skill of the same name is of another release;
- uv or pip reports a conflict with a version that the project pins.

It does not look for another package or another address. At the end it tells the user

- the release of taflow, the one before it, whether it is a wheel or was built, and the
  environment that has it;
- the folder of each skill, its release, and the files of the user that stayed;
- each file of the project that it changed or made.

## Remove

With uv:

```bash
uv pip uninstall --python .venv taflow
```

With pip:

```bash
.venv/bin/python -m pip uninstall --yes taflow
```

For Rust: `cargo remove taflow taflow-metrics`. The skill is the folder `SKILLS/taflow`: look for
files of your own in it before you delete it. Also delete the entry of step 5.
