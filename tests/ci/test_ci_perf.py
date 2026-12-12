"""Self-test of scripts/ci_perf.py: the CI performance report. Run with unittest."""

import json
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

import ci_perf


def job(name, start, end, conclusion="success", days=0):
    day = (datetime(2026, 10, 1, tzinfo=timezone.utc) + timedelta(days=days)).strftime("%Y-%m-%dT10:")
    return {"name": name, "started_at": f"{day}{start}Z", "completed_at": f"{day}{end}Z", "conclusion": conclusion}


def run(run_id, created="00:00", days=0):
    start = datetime(2026, 10, 1, tzinfo=timezone.utc) + timedelta(days=days)
    stamp = start.strftime("%Y-%m-%dT10:") + f"{created}Z"
    return {
        "id": run_id, "event": "pull_request", "status": "completed", "conclusion": "success",
        "created_at": stamp, "run_started_at": stamp,
    }


FULL = [job("Rust / Tests (windows-latest)", "01:30", "03:00"), job("Lint", "01:30", "02:00"), job("CI gate", "03:00", "03:10")]
SLIM = [job("Docs checks", "00:20", "01:00"), job("CI gate", "01:00", "01:10")]


class Measure(unittest.TestCase):
    def test_queue_and_run_time_are_kept_apart(self):
        got = ci_perf.measure(run(1), FULL)
        self.assertEqual(got["queue"], 90.0)  # created 00:00, first job started 01:30
        self.assertEqual(got["run"], 100.0)  # 01:30 to the gate finishing at 03:10

    def test_critical_path_ignores_the_gate(self):
        self.assertEqual(ci_perf.measure(run(1), FULL)["critical"], "Rust / Tests (windows-latest)")

    def test_queue_counts_from_run_creation_not_run_start(self):
        late = {**run(1), "run_started_at": "2026-10-01T10:00:30Z"}
        self.assertEqual(ci_perf.measure(late, FULL)["queue"], 90.0)

    def test_a_rerun_counts_from_its_own_start(self):
        rerun = {**run(1), "run_attempt": 2, "run_started_at": "2026-10-01T10:01:00Z"}
        self.assertEqual(ci_perf.measure(rerun, FULL)["queue"], 30.0)

    def test_different_job_sets_are_different_kinds(self):
        draft = [job("Rust / Format, clippy, rustdoc", "00:10", "00:40"), job("CI gate", "00:40", "00:50")]
        self.assertEqual(ci_perf.measure(run(1), FULL)["kind"], "full")
        self.assertEqual(ci_perf.measure(run(2), draft)["kind"], "draft")
        self.assertEqual(ci_perf.measure(run(3), SLIM)["kind"], "slim")

    def test_skipped_jobs_do_not_stretch_the_run(self):
        jobs = SLIM + [job("Wheel", "00:00", "09:00", conclusion="skipped")]
        self.assertEqual(ci_perf.measure(run(1), jobs)["run"], 50.0)

    def test_a_run_with_no_timed_jobs_is_skipped(self):
        self.assertIsNone(ci_perf.measure(run(1), []))


class Trend(unittest.TestCase):
    def test_growth_is_slower_and_shrinking_is_faster(self):
        self.assertEqual(ci_perf.trend(200, 180), "20 s slower (+11%)")
        self.assertEqual(ci_perf.trend(150, 180), "30 s faster (-17%)")
        self.assertEqual(ci_perf.trend(180, 180), "unchanged")

    def test_no_history_is_not_a_regression(self):
        self.assertEqual(ci_perf.trend(180, None), "no baseline yet")


class Report(unittest.TestCase):
    def measured(self, durations):
        out = []
        for i, secs in enumerate(durations):
            end = f"{secs // 60:02d}:{secs % 60:02d}"
            jobs = [job("Rust / Tests (windows-latest)", "00:00", end, days=i)]
            out.append(ci_perf.measure(run(i, days=i), jobs))
        return out

    def test_baseline_is_the_window_before_the_latest(self):
        text = ci_perf.summary(self.measured([200] * ci_perf.WINDOW + [100] * ci_perf.WINDOW))
        self.assertIn("100 s faster (-50%)", text)
        text = ci_perf.summary(self.measured([100] * ci_perf.WINDOW + [200] * ci_perf.WINDOW))
        # Days ascend, so the latest window holds the later (100 s) runs: faster than before.
        self.assertIn("100 s slower (+100%)", text)

    def test_report_states_it_opens_no_issue(self):
        self.assertIn("No issue is opened", ci_perf.summary(self.measured([120])))

    def test_empty_history_is_reported_plainly(self):
        self.assertIn("No finished CI runs", ci_perf.summary([]))

    def test_load_reads_the_files_the_workflow_downloads(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            (base / "jobs").mkdir()
            (base / "runs.json").write_text(json.dumps({"workflow_runs": [run(7), {**run(8), "conclusion": "failure"}]}))
            (base / "jobs" / "7.json").write_text(json.dumps({"jobs": FULL}))
            (base / "jobs" / "8.json").write_text(json.dumps({"jobs": FULL}))
            self.assertEqual(len(ci_perf.load(base / "runs.json", base / "jobs")), 1)


if __name__ == "__main__":
    unittest.main()
