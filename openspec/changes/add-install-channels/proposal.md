# Proposal: Prebuilt install channels (Homebrew, winget, mise)

## Why
`pip install adrkeep` needs Python, and building from source needs Rust. Teams that standardize on Homebrew, winget or mise should get the prebuilt release binaries through the tool they already use (#100, #101, #118). homebrew-core and the mise registry both have popularity bars the repo does not meet, so the channels are an own tap, a winget-pkgs submission and mise's `github:` backend.

## What Changes
- `scripts/homebrew_formula.py` renders `Formula/adrkeep.rb` for `brandon-fox/homebrew-tap` from the release's `SHA256SUMS.txt`.
- `release-verify.yml` installs, tests and audits that formula on macOS on every run (dry runs included) and pushes it to the tap after the archives are attached, using `HOMEBREW_TAP_TOKEN` from a `homebrew` environment. Without the token the push is skipped with a notice.
- `packaging/winget/` holds the hand-written 0.1.0 manifests for the first winget-pkgs submission.
- README and Getting Started document `mise use github:brandon-fox/adrkeep` and the release archives.

## Impact
- **Specs:** adds one requirement to `packaging-and-compat`.
- **Code:** none in `crates/`. Release archive names become a contract that the formula script and mise rely on.
- **External steps (Brandon):** create the public tap repo, the tap token and environment, submit the winget manifest.
