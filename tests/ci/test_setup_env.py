"""scripts/setup-env.sh must install what the workspace builds (the dev container runs it).

Run: python3 -m unittest discover tests/ci
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = (ROOT / "scripts" / "setup-env.sh").read_text()


class SetupEnvMatchesWorkspace(unittest.TestCase):
    def setUp(self):
        # Python 3.10 has no tomllib, so read the name that opens each table.
        manifest = (ROOT / "crates" / "adrkeep-cli" / "Cargo.toml").read_text()
        self.names = {
            table: re.findall(rf'(?m)^\[+{table}\]+\nname = "([^"]+)"', manifest) for table in ("package", "bin")
        }

    def test_builds_the_cli_crate(self):
        built = re.findall(r"cargo build .*-p (\S+)", SCRIPT)
        self.assertEqual(built, self.names["package"])

    def test_installs_every_binary(self):
        installed = re.search(r"for bin_name in ([^;]+);", SCRIPT).group(1).split()
        self.assertEqual(sorted(installed), sorted(self.names["bin"]))


if __name__ == "__main__":
    unittest.main()
