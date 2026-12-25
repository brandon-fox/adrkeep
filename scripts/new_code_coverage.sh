#!/usr/bin/env bash
# SonarCloud's "coverage on new code" check for scripts/, before the push.
# Needs coverage, diff-cover and pyyaml; the pre-push hook installs them.
set -euo pipefail

report=$(mktemp -d)
trap 'rm -rf -- "$report"' EXIT
export COVERAGE_FILE="$report/data"
coverage run --source=scripts -m unittest discover tests/ci
coverage xml -q -o "$report/coverage.xml"
diff-cover "$report/coverage.xml" --compare-branch="${COMPARE_BRANCH:-origin/main}" --fail-under=80
