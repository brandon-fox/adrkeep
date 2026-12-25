#!/usr/bin/env bash
# What the GitHub Action (action.yml) runs: install adrkeep, audit, and optionally comment.
#
# Settings arrive as environment variables, never as shell text, so a branch name or ADR
# title from a pull request cannot become a command.
set -euo pipefail

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
export MARKER='<!-- adrkeep:decisions -->'

base=""
if [[ -n "${GITHUB_BASE_REF:-}" ]]; then
  base="origin/$GITHUB_BASE_REF"
  if ! git rev-parse --verify --quiet "$base" >/dev/null; then
    echo "::error title=adrkeep::$base is not in this checkout. Set \`fetch-depth: 0\` on actions/checkout." >&2
    exit 2
  fi
fi

# A private environment. `-I` keeps modules in the checked-out repository from shadowing
# the standard library.
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
python3 -I -m venv "$work"
scripts="$work/bin"
[[ -d "$scripts" ]] || scripts="$work/Scripts" # Windows
"$scripts/python" -I -m pip install --quiet --disable-pip-version-check --only-binary :all: \
  -- "${ADRKEEP_PACKAGE:-adrkeep==${ADRKEEP_VERSION:-}}"

args=(audit --format github)
if [[ -n "$base" ]]; then
  args+=(--pre-merge --base "$base")
  if [[ "${ADRKEEP_CHANGED_ONLY:-}" == true ]]; then args+=(--changed-only); fi
fi
if [[ "${ADRKEEP_DENY_WARNINGS:-}" == true ]]; then args+=(--deny-warnings); fi

# Keeps one comment. A person can paste the marker, so only a bot's comment counts.
post_comment() {
  local comments="repos/$GITHUB_REPOSITORY/issues/$ADRKEEP_PR_NUMBER/comments"
  local blob="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/blob/$ADRKEEP_HEAD_SHA"
  local own='.[] | select(.user.type == "Bot" and (.body | startswith(env.MARKER))) | .id'
  local found payload
  export GH_HOST="${GITHUB_SERVER_URL#https://}" GH_ENTERPRISE_TOKEN="${GH_TOKEN:-}"

  "$scripts/adrkeep" context --diff "$base" --json --token-budget 20000 >"$work/context.json" || return 1
  found=$(gh api --paginate "$comments?per_page=100" --jq "$own") || return 1
  found=${found%%[^0-9]*}
  payload=$(python3 -I "$here/action_comment.py" "$blob" "$found" <"$work/context.json") || return 1
  if [[ -z "$payload" ]]; then return 0; fi
  if [[ -n "$found" ]]; then
    gh api --silent -X PATCH "repos/$GITHUB_REPOSITORY/issues/comments/$found" --input - <<<"$payload" || return 1
  else
    gh api --silent -X POST "$comments" --input - <<<"$payload" || return 1
  fi
  return 0
}

status=0
"$scripts/adrkeep" "${args[@]}" || status=$?
if [[ $status -eq 0 ]]; then echo "adrkeep: the audit passed."; fi
if [[ -n "$base" && "${ADRKEEP_COMMENT:-}" == true ]] && ! post_comment; then
  # Pull requests from forks get a read-only token. The audit result still stands.
  echo "::warning title=adrkeep::The decisions comment was not posted. The job needs \`pull-requests: write\`, which pull requests from forks never get." >&2
fi
exit "$status"
