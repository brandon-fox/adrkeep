---
status: accepted
date: 2026-12-12
archetype: default
owners:
- '@brandon-fox'
affects:
- scripts/ci_perf.py
- tests/ci/**
---

# Report CI speed weekly against a rolling median and open no issues

## Context

Brandon treats CI as a feature of the repo: drift and slowdown are bugs, and the goal is always as fast as possible, never a pinned number. A fixed budget (the 183 s median seen when the CI overhaul started) goes stale as the pipeline improves, and a hard threshold would fail PRs for noise such as GitHub's runner queue. The first warm-cache run after the overhaul showed the problem: 283 s wall-clock, of which 90 s was queue time and 180 s was the pipeline.

## Decision

**A weekly job reports CI speed against a rolling median and fails nothing.** Chosen by Brandon, 2026-12-12 (report only, no issues).

* `maintenance.yml` runs `scripts/ci_perf.py` every Monday over the latest successful `ci.yml` runs and writes Markdown to the job summary.
* The baseline is the median of the 20 runs before the latest 20, per kind of run (`full` includes the Windows jobs, `slim` is path-filtered). No pinned budget.
* Queue time (job start minus run start) is reported apart from run time (first job start to last job end), so a busy runner pool is not blamed on the pipeline.
* Growth is reported as slower, shrinking as faster, with the slowest job on the critical path. It opens no issue and fails no check.
* The script reads JSON the job downloads with `gh api`, so `tests/ci` covers it with synthetic data.

## Consequences

* Good: the baseline moves with the pipeline, so improvements become the new bar and slowdowns show as growth.
* Good: queue noise is visible instead of looking like a regression.
* Trade-off: nothing stops a slow PR from merging; someone has to read the weekly summary. Brandon chose that over alerts.
* Trade-off: runs from before a pipeline restructure mix into the first baselines; they age out after two windows.
* Kill criteria: drop the job if the summary goes unread for four weeks or the weekly numbers move by more than 20% with no pipeline change (too noisy to mean anything).
