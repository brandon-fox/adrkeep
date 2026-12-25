"""Every OpenSpec requirement has a running test, and every `@req:` tag names a requirement.

A test claims a requirement with `@req:<capability>/<requirement-slug>`: as a tag on a scenario
in tests/features/, or, where a black-box scenario cannot reach the behavior, as a comment
directly above a Rust or Python test. `@pending` scenarios do not count.

Run: python3 -m unittest discover tests/ci
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPECS = ROOT / "openspec" / "specs"
TAG = re.compile(r"@req:([a-z0-9-]+/[a-z0-9-]+)")
SCENARIO = re.compile(r"^\s*(Scenario|Scenario Outline):")
RUST_FUNCTION = re.compile(r"^\s*fn \w+\(")
# unittest methods, and `main` of tests/wheel_smoke.py, which CI runs as a script.
PYTHON_TEST = re.compile(r"^\s*def (test_\w+|main)\(")
# What may stand between a claim and its test function.
ABOVE_TEST = re.compile(r"^\s*(//|#)")


def slug(heading):
    return re.sub(r"[^a-z0-9]+", "-", heading.lower()).strip("-")


def requirements(spec_text):
    return {slug(name) for name in re.findall(r"^### Requirement:(.*)$", spec_text, re.MULTILINE)}


def feature_claims(text):
    """(requirement, runs) for each tagged scenario of one feature file."""
    claims, tags, feature_tags = [], "", ""
    for line in text.splitlines():
        if line.strip().startswith("@"):
            tags += f" {line}"
        elif line.strip().startswith("Feature:"):
            feature_tags, tags = tags, ""
        elif SCENARIO.match(line):
            tags += f" {feature_tags}"
            runs = "@pending" not in tags.split()
            claims += [(req, runs) for req in TAG.findall(tags)]
            tags = ""
        elif line.strip() and not line.strip().startswith("#"):
            tags = ""
    return claims


def code_claims(text):
    """(requirement, runs) for each `@req:` comment; it runs only when it sits on a test function."""
    claims, above = [], []
    for line in text.splitlines():
        if ABOVE_TEST.match(line):
            above.append(line.strip())
            continue
        rust_test = "#[test]" in above and not any(a.startswith("#[ignore") for a in above)
        runs = bool(PYTHON_TEST.match(line) or (RUST_FUNCTION.match(line) and rust_test))
        claims += [(req, runs) for req in TAG.findall("\n".join(above))]
        above = []
    return claims


def capability_specs():
    return {path.parent.name: path.read_text(encoding="utf-8") for path in SPECS.glob("*/spec.md")}


def all_claims():
    claims = []
    for path in (ROOT / "tests" / "features").glob("*.feature"):
        claims += feature_claims(path.read_text(encoding="utf-8"))
    code = [
        *(ROOT / "crates").rglob("*.rs"),
        ROOT / "tests" / "wheel_smoke.py",
        ROOT / "tests" / "ci" / "test_action.py",
    ]
    for path in code:
        claims += code_claims(path.read_text(encoding="utf-8"))
    return claims


class SpecCoverage(unittest.TestCase):
    def setUp(self):
        self.required = {
            f"{capability}/{name}"
            for capability, text in capability_specs().items()
            for name in requirements(text)
        }
        self.claims = all_claims()

    def test_every_requirement_has_a_running_test(self):
        covered = {req for req, runs in self.claims if runs}
        self.assertEqual(sorted(self.required - covered), [], "tag a test with @req:<capability>/<slug>")

    def test_every_tag_names_a_requirement(self):
        planned = {
            f"{path.parent.name}/{name}"
            for path in (ROOT / "openspec" / "changes").glob("*/specs/*/spec.md")
            for name in requirements(path.read_text(encoding="utf-8"))
        }
        claimed = {req for req, _ in self.claims}
        self.assertEqual(sorted(claimed - self.required - planned), [], "renamed or removed requirement")

    def test_specs_live_only_under_openspec(self):
        stray = [
            str(path)
            for folder in ROOT.iterdir()
            if folder.is_dir() and folder.name not in {".git", "target", "node_modules", "openspec"}
            for path in folder.rglob("spec.md")
        ]
        stray += [
            str(path)
            for path in (ROOT / "openspec").rglob("spec.md")
            if path.relative_to(ROOT).parts[1] not in {"specs", "changes"}
        ]
        self.assertEqual(stray, [])


class ClaimParsing(unittest.TestCase):
    def test_pending_scenarios_do_not_run(self):
        text = "  @pending @req:cap/a\n  Scenario: x\n    Given y\n\n  @issue-1 @req:cap/b\n  Scenario Outline: z\n"
        self.assertEqual(feature_claims(text), [("cap/a", False), ("cap/b", True)])

    def test_a_comment_counts_only_directly_above_a_test_function(self):
        rust = "    // @req:cap/a\n    #[test]\n    fn checks_a() {}\n\n// @req:cap/b\nconst X: u8 = 1;\n"
        self.assertEqual(code_claims(rust), [("cap/a", True), ("cap/b", False)])

    def test_helpers_and_ignored_tests_do_not_run(self):
        ignored = "#[test]\n// @req:cap/a\n#[ignore = \"slow\"]\nfn checks_a() {}\n"
        helper = "// @req:cap/b\nfn helper() {}\n\n# @req:cap/c\ndef helper():\n"
        self.assertEqual(code_claims(ignored + helper), [("cap/a", False), ("cap/b", False), ("cap/c", False)])

    def test_scenarios_inherit_feature_tags(self):
        text = "@pending @req:cap/a\nFeature: f\n\n  Scenario: x\n    Given y\n\n  @req:cap/b\n  Scenario: z\n"
        self.assertEqual(feature_claims(text), [("cap/a", False), ("cap/b", False), ("cap/a", False)])


if __name__ == "__main__":
    unittest.main()
