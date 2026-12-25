"""Git fixtures and checks. Each repo gets a local identity and unsigned commits."""

import shlex

from pytest_bdd import given, parsers, then, when
from support import TYPES


def P(text: str):
    return parsers.parse(text, extra_types=TYPES)


def git_init(world, branch: str, name: str, email: str) -> None:
    world.git("init")
    world.git("symbolic-ref", "HEAD", f"refs/heads/{branch}")
    world.git("config", "user.name", name)
    world.git("config", "user.email", email)
    world.git("config", "commit.gpgsign", "false")


@given(P("an initialized git repository with branch {branch:q}"))
def _(world, branch):
    world.fresh_repo()
    git_init(world, branch, "ADR Tester", "adr@example.com")
    world.git("commit", "--allow-empty", "-m", "chore: initial commit")


@given("an empty git repository")
def _(world):
    git_init(world, "main", "Test User", "test@example.com")


@given(P("committed git repository state on {branch:q}"))
def _(world, branch):
    world.git("add", "-A")
    world.git("commit", "-m", "chore: baseline")
    assert world.git("rev-parse", "--abbrev-ref", "HEAD") == branch


@when(P("I commit all files on branch {branch:q}"))
def _(world, branch):
    world.git("checkout", "-B", branch)
    world.git("add", "-A")
    world.git("commit", "--allow-empty", "-m", "fixture commit")


@when(P("I commit all files with message {message:q}"))
def _(world, message):
    world.git("add", "-A")
    world.git("commit", "--allow-empty", "-m", message)


@when(P("I create and checkout git branch {branch:q}"))
def _(world, branch):
    world.git("checkout", "-b", branch)


@given(P("I create git tag {tag:q}"))
@when(P("I create git tag {tag:q}"))
def _(world, tag):
    world.git("tag", "-a", tag, "-m", f"Release {tag}")


@then(P("git branch is {branch:q}"))
def _(world, branch):
    assert world.git("rev-parse", "--abbrev-ref", "HEAD") == branch


@then(P("git latest commit subject contains {needle:q}"))
def _(world, needle):
    subject = world.git("log", "-1", "--pretty=%s")
    assert needle in subject, subject


@then(P("git tag {tag:q} exists"))
def _(world, tag):
    assert world.git("rev-parse", "--verify", f"refs/tags/{tag}")


@given(P("file {rel:q} is staged in git"))
def _(world, rel):
    world.git("add", "--", rel)


@then(P("git latest commit does not include {rel:q}"))
def _(world, rel):
    files = world.git("show", "--name-only", "--format=", "HEAD").split()
    assert rel not in files, files


@then(P("git does not track {rel:q}"))
def _(world, rel):
    assert not world.git("ls-tree", "--name-only", "HEAD", "--", rel).strip()


@then(P("git still has {rel:q} staged"))
def _(world, rel):
    staged = world.git("diff", "--cached", "--name-only").split()
    assert rel in staged, staged


@then("git has nothing staged")
def _(world):
    staged = world.git("diff", "--cached", "--name-only")
    assert staged == "", staged


@given(P("I run git {args:q}"))
@when(P("I run git {args:q}"))
def _(world, args):
    world.git(*shlex.split(args))


@given(parsers.re(r"everything is committed on (?P<day>[\d-]+)"))
@when(parsers.re(r"everything is committed on (?P<day>[\d-]+)"))
def _(world, monkeypatch, day):
    if not (world.repo / ".git").exists():
        git_init(world, "main", "Test User", "test@example.com")
    monkeypatch.setenv("GIT_COMMITTER_DATE", f"{day}T12:00:00")
    world.git("add", "-A")
    world.git("commit", "-m", f"state of {day}")
