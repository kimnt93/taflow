"""The skills for coding agents: front matter, pages, version, tables, installation.

Those below `skills/` are for projects that use the package. Those below
`.agents/skills/` are for work on taflow, and `AGENTS.md` lists them.

`tests/test_docs_examples.py` runs the Python examples. The Rust examples need a
project that depends on both crates; `docs/RUST.md` has its lines.
"""

import inspect
import pathlib
import re
import shutil
import subprocess
import warnings

import pytest
import taflow
import taflow.metrics
import yaml

ROOT = pathlib.Path(__file__).resolve().parent.parent
SKILL = ROOT / "skills" / "taflow"
MAIN_PAGE = (SKILL / "SKILL.md").read_text(encoding="utf-8")
SKILLS = sorted(path for path in (ROOT / "skills").iterdir())
OWN_SKILLS = sorted(path for path in (ROOT / ".agents" / "skills").iterdir())
PAGES = {path: path.read_text(encoding="utf-8") for path in sorted(SKILL.rglob("*.md"))}
MAIN = "https://github.com/kimnt93/taflow/blob/main/"


class UniqueKeys(yaml.SafeLoader):
    """PyYAML keeps the last of two equal keys; this loader refuses them."""

    def construct_mapping(self, node, deep=False):
        keys = [self.construct_object(key, deep=deep) for key, _value in node.value]
        assert len(keys) == len(set(keys)), f"a key stands twice: {keys}"
        return super().construct_mapping(node, deep)


def test_there_is_a_skill_for_users_and_one_for_each_kind_of_work():
    assert SKILLS == [SKILL]
    assert len(OWN_SKILLS) == 6
    assert not {path.name for path in SKILLS} & {path.name for path in OWN_SKILLS}


@pytest.mark.parametrize("skill", SKILLS + OWN_SKILLS, ids=lambda path: path.name)
def test_the_front_matter_has_a_name_and_a_description(skill):
    page = (skill / "SKILL.md").read_text(encoding="utf-8")
    opening, front, body = page.split("---\n", 2)
    assert opening == ""
    fields = yaml.load(front, UniqueKeys)
    assert set(fields) == {"name", "description"}
    assert fields["name"] == skill.name
    assert re.fullmatch(r"taflow(-[a-z]+)*", fields["name"])
    assert len(fields["name"]) <= 64
    assert isinstance(fields["description"], str)
    assert 0 < len(fields["description"]) < 1024
    assert "<" not in fields["description"]
    assert "Open it" in fields["description"] or skill == SKILL
    assert len(body.splitlines()) < 200


def test_a_skill_for_work_on_taflow_is_one_page():
    for skill in OWN_SKILLS:
        assert [path.name for path in skill.rglob("*")] == ["SKILL.md"], skill.name


def test_agents_md_lists_each_skill_for_work_on_taflow():
    page = (ROOT / "AGENTS.md").read_text(encoding="utf-8")
    listed = re.findall(
        r"^\| \[`([^`]+)`\]\(\.agents/skills/([^/]+)/SKILL\.md\) \| (.+) \|$",
        page,
        re.M,
    )
    assert sorted(name for name, _path, _when in listed) == [
        path.name for path in OWN_SKILLS
    ]
    for name, path, when in listed:
        assert name == path and len(when) > 20, name
    # The guide for a person leads to the same pages.
    guide = (ROOT / "CONTRIBUTING.md").read_text(encoding="utf-8")
    rows = re.findall(
        r"^\| \[[^\]]+\]\(\.agents/skills/([^/]+)/SKILL\.md\)", guide, re.M
    )
    assert sorted(rows) == [path.name for path in OWN_SKILLS]


def test_the_skill_holds_only_text_and_names_each_page():
    files = {path for path in SKILL.rglob("*") if path.is_file()}
    assert files == set(PAGES)
    references = {path for path in PAGES if path.parent.name == "references"}
    assert references | {SKILL / "SKILL.md"} == files
    for path in references:
        assert f"](references/{path.name})" in MAIN_PAGE, path.name


@pytest.mark.parametrize("path", PAGES, ids=lambda path: path.name)
def test_a_link_works_without_the_repository(path):
    links = re.findall(r"\]\(([^)]+)\)", PAGES[path])
    for link in links:
        if link.startswith(MAIN):
            name, _, anchor = link.removeprefix(MAIN).partition("#")
            document = (ROOT / name).read_text(encoding="utf-8")
            headings = re.findall(r"^#+ (.+)$", document, re.M)
            slugs = {
                re.sub(r"[^\w\- ]", "", heading.lower()).replace(" ", "-")
                for heading in headings
            }
            assert not anchor or anchor in slugs, link
        else:
            assert "://" not in link, link
            assert (path.parent / link).resolve() in PAGES, link


def test_the_skill_leads_to_the_way_to_the_newest_release():
    """`tests/release/test_packages.py` sees to it that no page names a version."""
    assert f"]({MAIN}INSTALL.md)" in MAIN_PAGE
    assert "this skill from the same release" in MAIN_PAGE


def rows(name, heading):
    """Return the cells of the table under a heading of a reference."""
    text = (
        (SKILL / "references" / name)
        .read_text(encoding="utf-8")
        .split(heading + "\n", 1)[1]
    )
    table = re.search(r"^\|.*(?:\n\|.*)*", text, re.M).group().splitlines()[2:]
    return [[cell.strip() for cell in row.strip("|").split("|")] for row in table]


def test_the_common_names_have_their_class_and_inputs():
    indicators = (ROOT / "docs/INDICATORS.md").read_text(encoding="utf-8")
    table = rows("choosing.md", "## Common names")
    assert len(table) == 14
    for name, cell, inputs, outputs in table:
        cls = getattr(taflow, cell.strip("`"))
        assert f"| {cell} | {name} |" in indicators, name
        parameters = inspect.signature(cls().extend).parameters.values()
        names = [p.name for p in parameters if p.default is inspect.Parameter.empty]
        assert len(names) == len(inputs.split(", ")), name
        if names not in (["values"], ["_input"], ["real"]):
            assert ", ".join(names) == inputs, name
        series = [[float(bar % 7 + 1) for bar in range(80)] for _ in names]
        result = cls().extend(*series).compute()
        count = len(result) if isinstance(result, tuple) else 1
        assert count == (1 if outputs == "one array" else len(outputs.split(", "))), (
            name
        )


def test_the_table_of_corrected_definitions_is_complete():
    """Every class with a FutureWarning has a row, and both values are quiet."""

    def warned(cls, **keywords):
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            cls(**keywords)
        return any(warning.category is FutureWarning for warning in caught)

    table = {
        cell.strip("`"): (corrected.strip("`"), before.strip("`"))
        for cell, corrected, before in rows("definitions.md", "Pass this in new code:")
    }
    classes = {name: getattr(taflow, name) for name in taflow.indicators.__all__}
    for name in taflow.metrics.__all__:
        cls = getattr(taflow.metrics, name)
        required = [
            parameter
            for parameter in inspect.signature(cls).parameters.values()
            if parameter.default is inspect.Parameter.empty
        ]
        if not required:
            classes[f"metrics.{name}"] = cls
    assert set(table) == {
        name for name, cls in classes.items() if inspect.isclass(cls) and warned(cls)
    }
    for name, values in table.items():
        for value in values:
            assert not warned(classes[name], **eval(f"dict({value})"))
        assert f"Pass {values[0].split('=')[0]}=" in warning_text(classes[name])
        if name != "SessionVolumeLevels":
            corrected = values[0].replace('"', "'")
            assert f"Pass {corrected} for the new result" in warning_text(classes[name])


def warning_text(cls):
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        cls()
    return str(caught[0].message)


def commands_of(first, last):
    """Return the commands of the install page between two of its steps."""
    page = (ROOT / "INSTALL.md").read_text(encoding="utf-8")
    text = page.split(f"\n**{first}. ")[1].split(f"\n{last}")[0]
    return re.findall(r"^```bash\n(.*?)\n```$", text, re.M | re.S)


def without_the_clones(command, *folders):
    """The tests bring these copies of the repository; the rest of the command runs."""
    *clones, rest = command.splitlines()
    assert clones == [
        f"git clone --quiet --depth 1 --branch {tag} "
        f"https://github.com/kimnt93/taflow TEMPORARY/{folder}"
        for tag, folder in folders
    ]
    return rest


def install_commands():
    commands = commands_of("S3", "## Upgrade")
    assert len(commands) == 6
    return [without_the_clones(commands[0], ("TAG", "new")), *commands[1:]]


def upgrade_commands():
    commands = commands_of("U3", "## When an agent stops")
    assert len(commands) == 4
    folders = ("OLD", "old"), ("TAG", "new")
    return [without_the_clones(commands[0], *folders), *commands[1:]]


def tree(folder):
    return {
        path.relative_to(folder).as_posix(): path.read_bytes()
        if path.is_file()
        else None
        for path in folder.rglob("*")
    }


@pytest.fixture
def run(tmp_path):
    """Return a function that runs a command of the page in a project."""
    shell = shutil.which("bash")
    if shell is None:
        pytest.skip("the page needs a shell")
    project = tmp_path / "project"
    project.mkdir()
    temporary = tmp_path / "temporary"
    for folder in ("skills", ".agents/skills"):
        shutil.copytree(ROOT / folder, temporary / "new" / folder)

    def command(text, skills=".claude/skills", name="taflow"):
        # On Windows bash would read the backslashes of a path as signs of its own.
        words = {"TEMPORARY": temporary.as_posix(), "SKILLS": skills, "NAME": name}
        for word, value in words.items():
            text = text.replace(word, value)
        return subprocess.run(
            [shell, "-c", text],
            cwd=project,
            capture_output=True,
            text=True,
            check=False,
        )

    command.project = project
    command.temporary = temporary
    return command


@pytest.mark.parametrize("skills", [".claude/skills", ".agents/skills"])
@pytest.mark.parametrize("own", [False, True])
def test_the_install_page_adds_every_skill_and_nothing_else(run, skills, own):
    """Also in a project that has skills of its own, below `.agents/skills` too."""
    before = {}
    if own:
        for folder in (".claude/skills/mine", ".agents/skills/taflow-coding"):
            (run.project / folder).mkdir(parents=True)
            (run.project / folder / "SKILL.md").write_text("of the user")
        (run.project / "AGENTS.md").write_text("of the user")
        before = tree(run.project)
    list_skills, exists, _compare, copy, check, clean = install_commands()

    names = run(list_skills, skills).stdout.split()
    assert names == [path.name for path in SKILLS]
    for name in names:
        assert run(exists, skills, name).returncode != 0
        assert run(copy, skills, name).returncode == 0
        done = run(check, skills, name)
        assert done.stdout == f"{name} is that of the release.\n"
        assert tree(run.project / skills / name) == tree(ROOT / "skills" / name)
    after = tree(run.project)
    assert {path: after[path] for path in before} == before
    parents = {pathlib.PurePosixPath(skills).parent.as_posix(), skills}
    added = {
        path
        for path in after.keys() - before.keys() - parents
        if not any(path.startswith(f"{skills}/{name}") for name in names)
    }
    assert not added

    assert run(clean, skills).returncode == 0
    assert not run.temporary.exists()
    assert tree(run.project) == after


def test_the_install_page_leaves_a_changed_skill_alone(run):
    page = run.project / ".claude/skills/taflow/SKILL.md"
    page.parent.mkdir(parents=True)
    page.write_text("changed by the user")
    before = tree(run.project)
    _list, exists, compare, copy, check, _clean = install_commands()
    assert run(exists).returncode == 0
    assert "changed by the user" in run(compare).stdout
    refused = run(copy)
    assert refused.returncode != 0 and "File exists" in refused.stderr
    assert "is that of the release" not in run(check).stdout
    assert tree(run.project) == before


@pytest.fixture
def installed(run):
    """A project with the skill of an older release, which had other files."""
    old = run.temporary / "old/skills/taflow"
    shutil.copytree(run.temporary / "new/skills/taflow", old)
    (old / "SKILL.md").write_text("the older page")
    (old / "references/gone.md").write_text("only in the older release")
    (old / "references/live.md").unlink()
    run.skill = run.project / ".claude/skills/taflow"
    shutil.copytree(old, run.skill)
    return run


def only_files_of_the_user(output):
    """Say whether the page goes on after this output of the comparison in U4."""
    return all(
        line.startswith("Only in .claude/skills/taflow") for line in output.splitlines()
    )


def test_the_upgrade_brings_an_unchanged_skill_to_the_new_release(installed):
    names, compare, replace, check = upgrade_commands()
    assert installed(names).stdout.split() == ["taflow"]
    assert installed(compare).stdout == ""
    done = installed(replace)
    assert done.returncode == 0
    assert all("cp: warning: behavior of -n" in x for x in done.stderr.splitlines())
    assert installed(check).stdout == ""
    new = tree(ROOT / "skills/taflow")
    assert tree(installed.skill) == new
    assert "references/gone.md" not in new


def test_the_upgrade_keeps_the_files_that_the_user_added(installed):
    mine = {"mine.md": "one", "references/mine too.md": "two", "own/deep.md": "three"}
    for name, text in mine.items():
        (installed.skill / name).parent.mkdir(exist_ok=True)
        (installed.skill / name).write_text(text)
    _names, compare, replace, check = upgrade_commands()
    output = installed(compare).stdout
    assert output and only_files_of_the_user(output)
    assert installed(replace).returncode == 0
    output = installed(check).stdout
    assert output and only_files_of_the_user(output)
    after = tree(installed.skill)
    for name, text in mine.items():
        assert after.pop(name) == text.encode()
    after.pop("own")
    assert after == tree(ROOT / "skills/taflow")


@pytest.mark.parametrize("change", ["edited", "deleted"])
def test_the_upgrade_stops_at_a_skill_that_the_user_changed(installed, change):
    page = installed.skill / "references/data.md"
    if change == "edited":
        page.write_text(page.read_text() + "a line of the user\n")
    else:
        page.unlink()
    _names, compare, _replace, _check = upgrade_commands()
    output = installed(compare).stdout
    assert not only_files_of_the_user(output)
    assert "data.md" in output


def test_the_upgrade_shows_a_file_of_the_user_with_a_name_of_the_new_release(installed):
    mine = installed.skill / "references/live.md"
    mine.write_text("of the user")
    _names, compare, replace, check = upgrade_commands()
    assert only_files_of_the_user(installed(compare).stdout)
    installed(replace)
    assert mine.read_text() == "of the user"
    output = installed(check).stdout
    assert "live.md" in output and not only_files_of_the_user(output)


def test_the_install_page_says_which_skills_are_for_users():
    page = (ROOT / "INSTALL.md").read_text(encoding="utf-8")
    text = " ".join(page.split("\n## The skills\n")[1].split("\n## ")[0].split())
    assert "take it from the release that you installed" in text
    assert (
        "The folder `.agents/skills/` of the repository is for work on taflow itself: "
        "do not copy it."
    ) in text
    for path in SKILLS:
        assert f"`SKILLS/{path.name}`" in page.split("\n## Remove\n")[1]
