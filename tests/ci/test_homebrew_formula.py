"""Self-test of scripts/homebrew_formula.py: the Homebrew tap formula (#100). Run with unittest."""

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

import homebrew_formula as hf

TARGETS = [t for _, _, t in hf.TARGETS]


def sums(version="1.2.3", skip=()):
    lines = [f"{i:064x}  adrkeep-{version}-{t}.tar.gz" for i, t in enumerate(TARGETS, 1) if t not in skip]
    lines.append(f"{9:064x}  adrkeep-{version}-x86_64-pc-windows-msvc.zip")
    return hf.parse_sums("\n".join(lines))


class Formula(unittest.TestCase):
    def test_every_platform_gets_its_archive_and_checksum(self):
        out = hf.render("1.2.3", sums())
        for i, target in enumerate(TARGETS, 1):
            self.assertIn(f"/releases/download/v1.2.3/adrkeep-1.2.3-{target}.tar.gz", out)
            self.assertIn(f'sha256 "{i:064x}"', out)

    def test_arm_and_intel_blocks_pick_matching_archives(self):
        out = hf.render("1.2.3", sums())
        mac = out.split("on_macos do", 1)[1].split("on_linux do", 1)[0]
        self.assertLess(mac.index("on_arm"), mac.index("aarch64-apple-darwin"))
        self.assertLess(mac.index("on_intel"), mac.index("x86_64-apple-darwin"))
        self.assertLess(mac.index("aarch64-apple-darwin"), mac.index("on_intel"))

    def test_all_three_binaries_install_side_by_side(self):
        self.assertIn('bin.install "adrkeep", "pyadr", "git-adr"', hf.render("1.2.3", sums()))

    def test_missing_archive_fails_instead_of_shipping_a_partial_formula(self):
        with self.assertRaises(KeyError):
            hf.render("1.2.3", sums(skip=("aarch64-apple-darwin",)))

    def test_rejects_a_tag_that_is_not_a_version(self):
        with self.assertRaises(ValueError):
            hf.render("main", sums())

    def test_parses_binary_mode_checksum_lines(self):
        self.assertEqual(hf.parse_sums(f"{1:064x} *adrkeep.tar.gz\nnot a checksum line"), {"adrkeep.tar.gz": f"{1:064x}"})

    def test_cli_strips_the_v_prefix(self):
        import io
        import tempfile
        from contextlib import redirect_stdout

        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write("\n".join(f"{1:064x}  adrkeep-1.2.3-{t}.tar.gz" for t in TARGETS))
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.assertEqual(hf.main(["x", "v1.2.3", f.name]), 0)
        Path(f.name).unlink()
        self.assertIn("/v1.2.3/adrkeep-1.2.3-", buf.getvalue())

    def test_passes_brew_audit_style_rules(self):
        out = hf.render("1.2.3", sums())
        # brew scans the version from the URL; an explicit `version` is flagged as redundant.
        self.assertNotIn("\n  version ", out)
        desc = out.split('desc "', 1)[1].split('"', 1)[0]
        self.assertLessEqual(len(desc), hf.DESC_MAX)


class ReleaseJobs(unittest.TestCase):
    def setUp(self):
        import yaml

        self.jobs = yaml.safe_load((ROOT / ".github/workflows/release-verify.yml").read_text())["jobs"]

    def test_formula_is_verified_on_macos_without_the_tap_secret(self):
        job = self.jobs["homebrew-formula"]
        self.assertEqual(job["runs-on"], "macos-latest")
        self.assertNotIn("environment", job)
        run = " ".join(s.get("run", "") for s in job["steps"])
        for check in ("brew install", "brew test", "brew audit --strict --online"):
            self.assertIn(check, run)

    def test_tap_push_needs_attached_assets_and_the_homebrew_environment(self):
        job = self.jobs["homebrew-tap"]
        self.assertIn("attach-release-assets", job["needs"])
        self.assertNotIn("if", job)  # skipped with attach on dry runs
        self.assertEqual(job["environment"], "homebrew")


if __name__ == "__main__":
    unittest.main()
