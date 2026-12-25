"""Then steps on files in the scratch repository and on ADR records read back via `inspect`."""

import json
import os

from pytest_bdd import given, parsers, then, when
from support import TYPES


def P(text: str):
    return parsers.parse(text, extra_types=TYPES)


@then(P("file {rel:q} exists"))
@then(P("the file {rel:q} exists"))
def _(world, rel):
    assert (world.repo / rel).is_file(), f"expected file {rel} to exist"


@then(P("file {rel:q} does not exist"))
def _(world, rel):
    assert not (world.repo / rel).exists(), f"expected file {rel} not to exist"


@then(P("the file {rel:q} contains {needle:q}"))
def _(world, rel, needle):
    assert needle in world.read(rel), f"expected {needle!r} in {rel}:\n{world.read(rel)}"


@then(P("the file {rel:q} does not contain {needle:q}"))
def _(world, rel, needle):
    assert needle not in world.read(rel), f"did not expect {needle!r} in {rel}:\n{world.read(rel)}"


@then(P("the file {rel:q} contains managed adrkeep section exactly once"))
def _(world, rel):
    assert world.read(rel).count("<!-- adrkeep:agents:start -->") == 1, world.read(rel)


@then(P("the JSON file {rel:q} has server {first:q} and server {second:q}"))
def _(world, rel, first, second):
    servers = json.loads(world.read(rel))["mcpServers"]
    assert isinstance(servers.get(first), dict) and isinstance(servers.get(second), dict), servers


@then(P("{rel:q} lists {needle:q} under {heading:q}"))
def _(world, rel, needle, heading):
    raw = world.read(rel)
    marker = f"## {heading}"
    assert marker in raw, f"missing heading {marker!r} in {rel}:\n{raw}"
    section = raw.split(marker, 1)[1].split("\n## ", 1)[0]
    assert needle in section, f"expected {needle!r} under {marker!r}:\n{section}"


# --- ADR records, read back through the CLI ------------------------------------

@then(P("file {rel:q} preserves MADR 2.1.2 bullet metadata with status {status:q}"))
def _(world, rel, status):
    assert not world.read(rel).startswith("---\n"), f"unexpected YAML frontmatter in {rel}"
    record = world.inspect(rel)
    assert record["format_version"] == "v1_madr2", record
    assert record["frontmatter"]["status"] == status, record


@then(P("ADR {adr_id:q} has status {status:q} and frontmatter {key:q} equal to {expected:q}"))
def _(world, adr_id, status, key, expected):
    fm = world.inspect(adr_id)["frontmatter"]
    assert fm["status"] == status and fm.get(key) == expected, fm


@then(P("ADR {adr_id:q} has status {status:q} and frontmatter {key:q} containing {expected:q}"))
def _(world, adr_id, status, key, expected):
    fm = world.inspect(adr_id)["frontmatter"]
    assert fm["status"] == status and expected in fm.get(key, []), fm


@then(P("ADR {adr_id:q} has status {status:q} and format_version {fmt:q}"))
def _(world, adr_id, status, fmt):
    record = world.inspect(adr_id)
    assert record["frontmatter"]["status"] == status and record["format_version"] == fmt, record


@then(P("ADR {adr_id:q} remains {status:q} on disk"))
def _(world, adr_id, status):
    assert world.inspect(adr_id)["frontmatter"]["status"] == status


@then(P("file {rel:q} has the mode of a newly created file"))
def _(world, rel):
    """Compares with a file this process creates under the same umask as the binary."""
    if os.name != "posix":
        return
    target = world.repo / rel
    reference = target.parent / ".mode-reference"
    reference.write_text("")
    try:
        expected = reference.stat().st_mode & 0o777
    finally:
        reference.unlink()
    actual = target.stat().st_mode & 0o777
    assert actual == expected, f"{rel}: {oct(actual)} != {oct(expected)}"


@given(P("file {rel:q} is read-only"))
@when(P("I make file {rel:q} read-only"))
def _(world, rel):
    (world.repo / rel).chmod(0o444)


@then(P("every line of file {rel:q} ends with CRLF"))
def _(world, rel):
    data = (world.repo / rel).read_bytes()
    assert data.count(b"\r\n") == data.count(b"\n") > 0, data
