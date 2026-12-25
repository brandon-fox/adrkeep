"""Every supported command (ADR-0008) runs in at least one feature scenario."""

import re

from support import PERSONAS, REPO_ROOT

COMMAND_LINE = re.compile(r'(?:args|I run) "([^"]*)"')


def commands_in(line: str) -> set[str]:
    """The command a line runs: its first word after the program name and global options."""
    words = [w for w in line.split() if not w.startswith("-") and w not in PERSONAS]
    return set(words[:1])


def test_a_command_name_used_as_an_argument_does_not_count():
    assert commands_in("adrkeep --json config index 'accept'") == {"config"}


def test_every_supported_command_runs_in_a_scenario(world):
    commands = world.run(["capabilities", "--json"]).json()["data"]["commands"]
    supported = {c["name"] for c in commands if c["tier"] == "supported"}
    assert supported, "capabilities lists no supported command"
    used: set[str] = set()
    for path in (REPO_ROOT / "tests" / "features").glob("*.feature"):
        for line in COMMAND_LINE.findall(path.read_text(encoding="utf-8")):
            used |= commands_in(line)
    assert sorted(supported - used) == []
