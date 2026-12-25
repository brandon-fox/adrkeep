"""Every supported command (ADR-0008) runs in at least one feature scenario."""

import re

from support import REPO_ROOT

COMMAND_LINE = re.compile(r'(?:args|I run) "([^"]*)"')


def test_every_supported_command_runs_in_a_scenario(world):
    commands = world.run(["capabilities", "--json"]).json()["data"]["commands"]
    supported = {c["name"] for c in commands if c["tier"] == "supported"}
    assert supported, "capabilities lists no supported command"
    used = set()
    for path in (REPO_ROOT / "tests" / "features").glob("*.feature"):
        for line in COMMAND_LINE.findall(path.read_text(encoding="utf-8")):
            used |= set(line.split())
    assert sorted(supported - used) == []
