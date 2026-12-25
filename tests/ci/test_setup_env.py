"""scripts/setup-env.sh must install what the workspace builds (the dev container runs it).

Run: python3 -m unittest discover tests/ci
"""

import re
import unittest
from pathlib import Path

import tomllib

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = (ROOT / "scripts" / "setup-env.sh").read_text()


class SetupEnvMatchesWorkspace(unittest.TestCase):
    def setUp(self):
        self.cli = tomllib.loads((ROOT / "crates" / "adrkeep-cli" / "Cargo.toml").read_text())

    def test_builds_the_cli_crate(self):
        built = re.findall(r"cargo build .*-p (\S+)", SCRIPT)
        self.assertEqual(built, [self.cli["package"]["name"]])

    def test_installs_every_binary(self):
        installed = re.search(r"for bin_name in ([^;]+);", SCRIPT).group(1).split()
        self.assertEqual(sorted(installed), sorted(b["name"] for b in self.cli["bin"]))


if __name__ == "__main__":
    unittest.main()
