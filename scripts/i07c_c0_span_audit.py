"""Audit C0 span_key sites by function and expression, never by source line."""

import json
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "src/check/types.rs"
INVENTORY = ROOT / "docs/validation/i07c-rediseno/c0-span-key-usos.json"
INVENTORY_SHA256 = "01929eeaec2d9d25278b6d408f52dda72dc4f51559ee5faa9186935e17f4c32d"
FUNCTION = re.compile(r"^\s*(?:(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?)?fn\s+([A-Za-z_][A-Za-z_0-9]*)")
DOMAINS = {
    "Completion",
    "ConstructorDuty",
    "FactId",
    "JoinRecord",
    "OccurrenceId",
    "Pending",
    "ResultStatus",
    "span de salida",
}
DOMAIN_COUNTS = {
    "Completion": 1,
    "ConstructorDuty": 7,
    "FactId": 47,
    "JoinRecord": 1,
    "OccurrenceId": 17,
    "Pending": 42,
    "ResultStatus": 120,
    "span de salida": 5,
}
# R1's passive legacy snapshot reads the same span-keyed flags that C2 uses.
# Keep the C0 classification frozen, and review this additional use explicitly:
# it is a ResultStatus lookup scheduled for OccurrenceId migration with G3.
REVIEWED_R1_SITES = {
    ("src/check/types.rs", "finish_if_join_record", "let site = span_key(progress.expr.span());", 1),
}
# R2 compares and releases only sites already selected as E1303 primaries.
# These are diagnostic-reservation identities, not raw expression primaries;
# the frozen C0 domain table remains unchanged.
REVIEWED_R2_SITES = {
    ("src/check/types.rs", "if_finish_join", "&& self.graph.emitted_sites.insert(span_key(site))", 1),
    ("src/check/types.rs", "own_e0103_consumes_it", ".is_some_and(|site| span_key(site) == span_key(&span))", 1),
    ("src/check/types.rs", "resolve_if_join_reservations", "self.graph.emitted_sites.remove(&span_key(site));", 1),
}
# The stack-safe R2 if entry passes the condition FactId through a helper.
# It is the same child-fact key that drive took after assigning inner=condition.
RELOCATED_R2_IF_SITE = (
    ("src/check/types.rs", "resume_non_match", "span_key(inner.span()),", 20),
    ("src/check/types.rs", "enter_if", "span_key(condition.span()),", 1),
)


def normalized(expression):
    return " ".join(expression.split())


def sites(path):
    function = "(módulo)"
    ordinals = {}
    result = []
    for line_number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        found = FUNCTION.match(line)
        if found:
            function = found.group(1)
        if "span_key" in line:
            expression = normalized(line)
            key = (function, expression)
            ordinals[key] = ordinals.get(key, 0) + 1
            result.append((function, expression, ordinals[key], line_number))
    return result


def audit(root=ROOT):
    inventory_bytes = (root / "docs/validation/i07c-rediseno/c0-span-key-usos.json").read_bytes()
    canonical_inventory = inventory_bytes.replace(b"\r\n", b"\n")
    if hashlib.sha256(canonical_inventory).hexdigest() != INVENTORY_SHA256:
        raise SystemExit("G3 frozen classification SHA-256 mismatch")
    inventory = json.loads(canonical_inventory)
    if inventory["base"] != "31d91dbebd31c35b3cd09095c2d8e65b96c80548":
        raise SystemExit(f"unexpected G3 base commit: {inventory['base']}")
    if inventory["archivo"] != "src/check/types.rs":
        raise SystemExit(f"unexpected G3 source file: {inventory['archivo']}")
    base_source = subprocess.check_output(
        ["git", "show", f"{inventory['base']}:{inventory['archivo']}"], cwd=ROOT
    )
    if hashlib.sha256(base_source).hexdigest() != inventory["sha256_blob"]:
        raise SystemExit("G3 inventory base blob SHA mismatch")
    if len(inventory["usos"]) != inventory["total"]:
        raise SystemExit("G3 classification row count mismatch")
    counts = {}
    for row in inventory["usos"]:
        domain = row["dominio_destino"]
        counts[domain] = counts.get(domain, 0) + 1
    if counts != DOMAIN_COUNTS or set(counts) != DOMAINS:
        raise SystemExit(f"G3 classification domain counts differ from the frozen C0 table: {counts}")
    expected = [
        (row["archivo"], row["funcion"], normalized(row["expresion"]), row["ordinal_misma_expresion_en_funcion"])
        for row in inventory["usos"]
    ]
    old_if_site, new_if_site = RELOCATED_R2_IF_SITE
    if expected.count(old_if_site) != 1:
        raise SystemExit("G3 frozen if child-fact site differs")
    expected.remove(old_if_site)
    actual = [("src/check/types.rs", function, expression, ordinal) for function, expression, ordinal, _ in sites(root / "src/check/types.rs")]
    additions = REVIEWED_R1_SITES | REVIEWED_R2_SITES | {new_if_site}
    reviewed = [site for site in actual if site in additions]
    if set(reviewed) != additions or len(reviewed) != len(additions):
        raise SystemExit(f"reviewed R1/R2 span_key sites differ: {reviewed}")
    original = [site for site in actual if site not in additions]
    if original != expected:
        for index, pair in enumerate(zip(expected, original)):
            if pair[0] != pair[1]:
                raise SystemExit(f"unreviewed or changed span_key at site {index + 1}: expected {pair[0]!r}, got {pair[1]!r}")
        if len(original) > len(expected):
            raise SystemExit(f"unreviewed or changed span_key at site {len(expected) + 1}: got {original[len(expected)]!r}")
        raise SystemExit(f"span_key site count changed: expected {len(expected)}, got {len(original)}")
    if len(original) + 1 != inventory["total"]:
        raise SystemExit(f"inventory total mismatch after relocation: expected {inventory['total'] - 1}, got {len(original)}")
    return inventory["total"]


def self_test():
    with tempfile.TemporaryDirectory(prefix="i07c-c0-g3-") as directory:
        root = Path(directory)
        (root / "scripts").mkdir()
        (root / "docs/validation/i07c-rediseno").mkdir(parents=True)
        (root / "src/check").mkdir(parents=True)
        shutil.copy2(Path(__file__), root / "scripts/i07c_c0_span_audit.py")
        shutil.copy2(INVENTORY, root / "docs/validation/i07c-rediseno/c0-span-key-usos.json")
        inventory_path = root / "docs/validation/i07c-rediseno/c0-span-key-usos.json"
        frozen_inventory = inventory_path.read_bytes()
        source = SOURCE.read_text(encoding="utf-8")
        target = root / "src/check/types.rs"
        target.write_text("\n\n" + source, encoding="utf-8")
        assert audit(root) == 240, "moving all source lines must preserve the C0 audit"
        target.write_text(source + "\nfn planted_unreviewed_span() { let _ = span_key(&Span::default()); }\n", encoding="utf-8")
        try:
            audit(root)
        except SystemExit as error:
            assert "unreviewed or changed span_key" in str(error), error
        else:
            raise AssertionError("a planted raw span_key use passed the audit")
        changed = json.loads(frozen_inventory)
        changed["usos"][0]["dominio_destino"] = "Pending"
        inventory_path.write_text(json.dumps(changed), encoding="utf-8")
        try:
            audit(root)
        except SystemExit as error:
            assert "classification SHA-256 mismatch" in str(error), error
        else:
            raise AssertionError("a reclassified span_key use passed the audit")


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "--self-test":
        self_test()
        print("G3 self-test passed: line shifts accepted; planted span_key rejected")
    else:
        print(f"G3 span_key audit passed: {audit()} sites in frozen inventory (+1 R1, +3 R2, 1 relocated R2)")
