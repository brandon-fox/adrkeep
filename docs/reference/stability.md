# Stability and Support

What may change between `adrkeep` releases, which releases get fixes, and how to check that a release came from this repository. The version rules come from [ADR-0019](../adr/0019-prefer-patch-releases-minor-only-for-supported-tier-breaks.md); the tiers come from [ADR-0008](../adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md).

## Public API

The semver contract covers only the **supported** tier, listed on the [home page](../index.md) and reported per command by `adrkeep capabilities --json` (`data.commands[].tier`). For those commands it covers:

* command and flag names, including the `pyadr` and `git-adr` names;
* exit codes: `0` success, `1` the check or command failed, `2` usage error;
* the `--json` envelope (`schemas/cli-envelope.schema.json`) and the payload schemas it carries;
* the ADR file formats and config files they read and write.

Not covered: human-readable text output (wording, layout, colour), and every **experimental** or **deferred** command or feature. Script against `--json`, not text.

## JSON schema versions

Every `--json` envelope carries `schema_version` (`"1.0"` today).

* **Additive change** (a new optional field): the schema minor goes up (`1.0` → `1.1`). Consumers MUST ignore fields they do not know.
* **Breaking change** (a removed or renamed field, a changed type, a new required field): the schema major goes up (`1.x` → `2.0`), and it ships in a package **minor** release while `adrkeep` is on 0.x.

## Versions while on 0.x

| Package bump | May contain |
| --- | --- |
| Patch (`0.N.P`) | Fixes, new commands and flags, additive `--json` fields, and any change to experimental or deferred features, including breaking ones. Never breaks the supported tier. |
| Minor (`0.N.0`) | Breaking changes to the supported tier, as listed in ADR-0019. Called out under **BREAKING CHANGES** in the changelog. |
| Major (`1.0.0`) | Cut on purpose when the supported tier is declared stable. These rules are revisited then. |

Pinning `adrkeep~=0.N.0` (pip) or a `0.N.x` tag is safe for the supported tier.

## Support

* Fixes, including security fixes, go into the **latest release only**. There are no backports to older release lines.
* Security updates for a release end when the next release is published. Upgrade within the same `0.N` line to stay supported without a breaking change.
* Report vulnerabilities privately as described in [`SECURITY.md`](https://github.com/brandon-fox/adrkeep/blob/main/.github/SECURITY.md).

## Verify a release

Release binaries carry GitHub build provenance, and PyPI files carry PEP 740 attestations from Trusted Publishing. Both need network access to Sigstore.

Binary from a GitHub Release (needs the [GitHub CLI](https://cli.github.com/)):

```bash
gh release download v0.1.0 --repo brandon-fox/adrkeep --pattern 'adrkeep-0.1.0-x86_64-unknown-linux-gnu.tar.gz'
gh attestation verify adrkeep-0.1.0-x86_64-unknown-linux-gnu.tar.gz --repo brandon-fox/adrkeep
```

Each release also ships `SHA256SUMS.txt` and a `.sha256` per archive for `sha256sum --check`.

Wheel or sdist from PyPI (needs [`pypi-attestations`](https://pypi.org/project/pypi-attestations/)):

```bash
python -m pip install pypi-attestations
pypi-attestations verify pypi --repository https://github.com/brandon-fox/adrkeep \
  pypi:adrkeep-0.1.0-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl
```

These blocks are fenced as `bash`, not `console`, because they need the network; the docs example tests run offline.
