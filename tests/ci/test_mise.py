"""mise owns the dev tool versions, locally and in CI (ADR-0013).

These fail when a workflow installs a tool mise already pins, when CI and mise.toml
disagree on a version, or when the lockfile stops being checked.
Run: python3 -m unittest discover tests/ci   (needs PyYAML)
"""

import re
import unittest
from pathlib import Path

import tomllib
import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / ".github" / "workflows"


def mise_tools():
    return tomllib.loads((ROOT / "mise.toml").read_text())["tools"]


def workflow(name):
    return (WORKFLOWS / name).read_text()


class MiseOwnsToolVersions(unittest.TestCase):
    def test_tools_ci_needs_are_pinned_exactly(self):
        tools = mise_tools()
        for name in ("python", "github:Fission-AI/OpenSpec", "lychee", "github:taiki-e/cargo-llvm-cov", "maturin"):
            self.assertIn(name, tools)
            version = tools[name]["version"] if isinstance(tools[name], dict) else tools[name]
            self.assertRegex(version, r"^\d+\.\d+(\.\d+)?$", f"{name} must be an exact pin, not {version!r}")

    def test_only_openspec_skips_github_attestations(self):
        skipping = [n for n, v in mise_tools().items() if isinstance(v, dict) and v.get("github_attestations") is False]
        self.assertEqual(skipping, ["github:Fission-AI/OpenSpec"])

    def test_lockfile_covers_every_ci_platform(self):
        settings = tomllib.loads((ROOT / "mise.toml").read_text())["settings"]
        self.assertTrue(settings["lockfile"])
        self.assertEqual(set(settings["lockfile_platforms"]), {"linux-x64", "macos-arm64", "windows-x64"})

    def test_no_workflow_hand_installs_a_mise_tool(self):
        for path in WORKFLOWS.glob("*.yml"):
            text = path.read_text()
            self.assertNotIn("releases/download", text, f"{path.name} downloads a release by hand; pin it in mise.toml")
            self.assertNotIn("taiki-e/install-action", text, f"{path.name}: cargo-llvm-cov comes from mise")

    def test_every_mise_action_step_is_sha_pinned_with_an_exact_mise(self):
        users = set()
        for path in WORKFLOWS.glob("*.yml"):
            for job in (yaml.safe_load(path.read_text()).get("jobs") or {}).values():
                for step in job.get("steps", []):
                    uses = step.get("uses", "")
                    if not uses.startswith("jdx/mise-action@"):
                        continue
                    users.add(path.name)
                    self.assertRegex(uses, r"^jdx/mise-action@[0-9a-f]{40}$", f"{path.name}: pin to a full SHA")
                    version = str(step.get("with", {}).get("version", ""))
                    self.assertRegex(version, r"^\d{4}\.\d+\.\d+$", f"{path.name}: pin mise to an exact release")
        self.assertEqual(users, {"rust.yml", "links.yml", "coverage.yml", "autofix.yml"})

    def test_ci_installs_only_the_tool_each_job_uses(self):
        # Python stays on setup-python until mise is proven on Linux (ADR-0013, Open).
        self.assertIn('install_args: "github:Fission-AI/OpenSpec"', workflow("rust.yml"))
        self.assertIn('install_args: "lychee"', workflow("links.yml"))
        self.assertIn('install_args: "github:taiki-e/cargo-llvm-cov"', workflow("coverage.yml"))

    def test_lockfile_is_checked_and_refreshed(self):
        self.assertIn("mise lock --check", workflow("rust.yml"))
        autofix = workflow("autofix.yml")
        self.assertIn("run: mise lock", autofix)
        self.assertIn('"mise.toml"', autofix)


class VersionsOutsideMiseAgree(unittest.TestCase):
    # Python and maturin are still installed by setup-python and hashed pip files in CI.
    def test_python_matches_setup_python(self):
        want = mise_tools()["python"]
        for path in WORKFLOWS.glob("*.yml"):
            for found in re.findall(r'python-version: "([\d.]+)"', path.read_text()):
                self.assertEqual(found, want, f"{path.name} uses Python {found}, mise.toml pins {want}")

    def test_maturin_matches_hashed_requirements(self):
        pinned = re.search(r"^maturin==([\d.]+)", (ROOT / ".github/requirements-ci.txt").read_text(), re.MULTILINE)
        self.assertEqual(pinned.group(1), mise_tools()["maturin"])


if __name__ == "__main__":
    unittest.main()
