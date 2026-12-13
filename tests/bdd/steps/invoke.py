"""When steps: run adrkeep the ways users do (entrypoint, persona link, plain command line)."""

from pytest_bdd import parsers, when
from support import TYPES, split_args

PERSONAS = ("adrkeep", "pyadr", "git-adr")


def P(text: str):
    return parsers.parse(text, extra_types=TYPES)


@when(P("I change into directory {rel:q}"))
def _(world, rel):
    (world.repo / rel).mkdir(parents=True, exist_ok=True)
    world.cwd_rel = rel


@when(P("I invoke the {persona:q} entrypoint with args {args:q}"))
def _(world, persona, args):
    world.run(split_args(args), persona=persona)


@when(P("I invoke the {persona:q} entrypoint with escaped args {args:q}"))
def _(world, persona, args):
    """Like the plain step, but `\\n`, `\\x1b` and other Python escapes in each arg are decoded."""
    decoded = [a.encode("utf-8").decode("unicode_escape") for a in split_args(args)]
    world.run(decoded, persona=persona)


@when(P("I invoke a symlink named {name:q} with args {args:q}"))
@when(P("I invoke the binary as {name:q} with args {args:q}"))
def _(world, name, args):
    world.run_as(name, split_args(args))


@when(P("I run {cmdline:q}"))
def _(world, cmdline):
    tokens = split_args(cmdline)
    assert tokens, "empty command line"
    if tokens[0] in PERSONAS:
        world.run_as(tokens[0], tokens[1:])
    else:
        world.run_as("adrkeep", tokens)
