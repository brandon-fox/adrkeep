#!/usr/bin/env python3
"""Summarise how fast CI is, against its own recent history. Report only.

Reads the JSON the weekly maintenance job downloads with `gh api` (no network here):

  runs.json   the response of GET /repos/{repo}/actions/workflows/ci.yml/runs
  jobs/<id>.json   the response of GET /repos/{repo}/actions/runs/<id>/jobs, one per run

and prints Markdown for $GITHUB_STEP_SUMMARY. It opens no issues and fails nothing:
the baseline is the trailing median of the latest runs, never a pinned number (ADR-0020).
Growth is flagged as slower, shrinking as faster, and the goal is always faster.

Queue time (GitHub had no runner for us) is kept apart from run time (our pipeline),
so a busy runner pool is not blamed on the workflows.

Usage: python3 scripts/ci_perf.py   (reads perf/runs.json and perf/jobs/ under the working directory)
"""

import json
import statistics
import sys
from datetime import datetime
from pathlib import Path

WINDOW = 20  # runs per window; the baseline is the window before the latest one
DATA = Path("perf")  # where the maintenance job downloads runs.json and jobs/
GATE = "CI gate"
KINDS = ("full", "draft", "slim")


def ts(value):
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def measure(run, jobs):
    """Return queue/run seconds, run class and the slowest job for one finished CI run, or None."""
    timed = [j for j in jobs if j.get("started_at") and j.get("completed_at") and j.get("conclusion") != "skipped"]
    if not timed:
        return None
    first = min(ts(j["started_at"]) for j in timed)
    last = max(ts(j["completed_at"]) for j in timed)
    # The wait starts when GitHub creates the run. A re-run restarts the clock, so count from its own start.
    rerun = run.get("run_attempt", 1) > 1
    created = ts((run.get("run_started_at") if rerun else None) or run["created_at"])
    # The gate waits for everything, so the slowest real job is the critical path.
    path = [j for j in timed if j["name"] != GATE]
    slowest = max(path or timed, key=lambda j: ts(j["completed_at"]))
    names = " ".join(j["name"].lower() for j in timed)
    return {
        "week": ts(run["created_at"]).strftime("%G-W%V"),
        "when": ts(run["created_at"]),
        "event": run["event"],
        "queue": max((first - created).total_seconds(), 0.0),
        "run": (last - first).total_seconds(),
        # Different job sets are different work; only like with like is comparable.
        "kind": kind(names),
        "critical": slowest["name"],
    }


def kind(names):
    """full = all three OSes, draft = Rust lint and Linux tests only, slim = docs and metadata PRs."""
    if "windows" in names:
        return "full"
    return "draft" if "clippy" in names else "slim"


def median(values):
    return statistics.median(values) if values else None


def trend(recent, before):
    """Words for the change in median seconds; growth is bad, shrinking is progress."""
    if recent is None or before is None:
        return "no baseline yet"
    delta = round(recent - before)
    if delta == 0:
        return "unchanged"
    pct = 100 * delta / before if before else 0
    word = "slower" if delta > 0 else "faster"
    return f"{abs(delta)} s {word} ({pct:+.0f}%)"


def seconds(value):
    return "n/a" if value is None else f"{round(value)} s"


def summary(measured):
    measured = sorted(measured, key=lambda m: m["when"], reverse=True)
    out = ["## CI performance (report only)", ""]
    if not measured:
        return "\n".join(out + ["No finished CI runs to measure."]) + "\n"
    out += [
        f"Baseline = median of the {WINDOW} runs before the latest {WINDOW}, per kind of run.",
        "Growth is a regression, shrinking is progress, and the goal is always faster. No issue is opened.",
        "",
        "| Run kind | Runs | Median run (latest) | Median run (before) | Change | Median queue (latest) |",
        "|---|---|---|---|---|---|",
    ]
    for name in KINDS:
        runs = [m for m in measured if m["kind"] == name]
        latest, before = runs[:WINDOW], runs[WINDOW : 2 * WINDOW]
        recent = median([m["run"] for m in latest])
        base = median([m["run"] for m in before])
        queue = median([m["queue"] for m in latest])
        out.append(
            f"| {name} | {len(runs)} | {seconds(recent)} | {seconds(base)} | {trend(recent, base)} | {seconds(queue)} |"
        )
    out += ["", "### Median run time by week", "", "| Week | " + " | ".join(KINDS) + " |", "|---|---|---|---|"]
    for week in sorted({m["week"] for m in measured}, reverse=True)[:8]:
        cells = []
        for name in KINDS:
            values = [m["run"] for m in measured if m["week"] == week and m["kind"] == name]
            cells.append(seconds(median(values)))
        out.append(f"| {week} | " + " | ".join(cells) + " |")
    counts = {}
    for m in measured[:WINDOW]:
        counts[m["critical"]] = counts.get(m["critical"], 0) + 1
    out += ["", f"### Slowest job on the critical path (latest {min(WINDOW, len(measured))} runs)", ""]
    out += [f"* {name}: {n} runs" for name, n in sorted(counts.items(), key=lambda kv: -kv[1])[:5]]
    return "\n".join(out) + "\n"


def load(runs_file, jobs_dir):
    runs = json.loads(Path(runs_file).read_text())["workflow_runs"]
    measured = []
    for run in runs:
        path = Path(jobs_dir) / f"{int(run['id'])}.json"
        if run.get("status") != "completed" or run.get("conclusion") != "success" or not path.exists():
            continue
        result = measure(run, json.loads(path.read_text())["jobs"])
        if result:
            measured.append(result)
    return measured


def main():
    sys.stdout.write(summary(load(DATA / "runs.json", DATA / "jobs")))


if __name__ == "__main__":
    main()
