# winget manifests

Hand-written first submission for `BrandonFox.adrkeep` (issue #101), laid out as in
[microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) so the version folder copies
over as is. winget automation can only update a package that already exists there, so the
first version goes in by hand; later versions come from `komac update` or winget-releaser.

Checks before submitting:

* `winget validate --manifest <version folder>` and `winget install --manifest <version folder>`
  in Windows Sandbox, then `pyadr --version` and `git-adr --version` (the launchers must find
  `adrkeep.exe` through the winget `Links` aliases).
* `InstallerSha256` is the `.zip` line of the release's `SHA256SUMS.txt`, upper-cased.

`Microsoft.VCRedist.2015+.x64` is a dependency because the 0.1.0 executables link the MSVC
runtime dynamically. Releases built after `.cargo/config.toml` set `+crt-static` don't need it;
check with `strings adrkeep.exe | grep -i vcruntime` before dropping it.

Once the package is in winget-pkgs, this folder has served its purpose; delete it rather
than keep two copies of the manifest.
