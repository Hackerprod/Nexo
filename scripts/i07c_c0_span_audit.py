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
    # Range continuation looks up the upper endpoint's ResultStatus, as
    # resume_non_match does for its child; migrate with OccurrenceId if resumed.
    ("src/check/types.rs", "resume_range_for", "let result_status = span_key(upper.span());", 1),
    # Array intrinsic ENTER/RESUME look up argument ResultStatus by span,
    # analogous to resume_non_match and resume_range_for; migrate with
    # OccurrenceId if that deferred work is resumed.
    ("src/check/types.rs", "enter_array_intrinsic", "span_key(child.span()),", 1),
    ("src/check/types.rs", "resume_array_intrinsic", "span_key(child.span()),", 1),
    # F5-L06b records the iterable site for inferred Array iteration. This
    # key feeds InferredTypes.array_fors, not solver status.
    ("src/check/types.rs", "prepare_for_type", "let iterable_site = span_key(iterable.span());", 1),
    # F5-L08 retains an Array intrinsic's partial result under its call site.
    # Both keys are the same expression occurrence; later Push constraints
    # complete the element while the source site remains available to lower.
    ("src/check/types.rs", "retain_array_intrinsic_result", "self.graph.expr_vars.insert(span_key(span), variable);", 1),
    ("src/check/types.rs", "retain_array_intrinsic_result", "self.graph.mark(span_key(span), OccurrenceFlag::Deferred);", 1),
}
# The stack-only enter_if extraction moves one FactId site from the driver.
# Its argument is the same condition expression previously held in `inner`.
REVIEWED_RELOCATION = (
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
    actual = [("src/check/types.rs", function, expression, ordinal) for function, expression, ordinal, _ in sites(root / "src/check/types.rs")]
    reviewed = [site for site in actual if site in REVIEWED_R1_SITES]
    if set(reviewed) != REVIEWED_R1_SITES or len(reviewed) != len(REVIEWED_R1_SITES):
        raise SystemExit(f"reviewed R1 span_key sites differ: {reviewed}")
    original = [site for site in actual if site not in REVIEWED_R1_SITES]
    old, new = REVIEWED_RELOCATION
    if expected.count(old) != 1 or original.count(new) != 1:
        raise SystemExit(f"reviewed span_key relocation missing or duplicated: {old!r} -> {new!r}")
    expected_rest = [site for site in expected if site != old]
    original_rest = [site for site in original if site != new]
    if original_rest != expected_rest:
        for index, pair in enumerate(zip(expected_rest, original_rest)):
            if pair[0] != pair[1]:
                raise SystemExit(f"unreviewed or changed span_key at site {index + 1}: expected {pair[0]!r}, got {pair[1]!r}")
        if len(original_rest) > len(expected_rest):
            raise SystemExit(f"unreviewed or changed span_key at site {len(expected_rest) + 1}: got {original_rest[len(expected_rest)]!r}")
        raise SystemExit(f"span_key site count changed: expected {len(expected_rest)}, got {len(original_rest)}")
    if len(original) != inventory["total"]:
        raise SystemExit(f"inventory total mismatch: expected {inventory['total']}, got {len(original)}")
    return len(original)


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
        before_helper, helper_and_rest = source.split("fn enter_if", 1)
        changed_source = before_helper + "fn enter_if" + helper_and_rest.replace(
            "span_key(condition.span()),", "span_key(expr.span()),", 1
        )
        assert changed_source != source
        target.write_text(changed_source, encoding="utf-8")
        try:
            audit(root)
        except SystemExit as error:
            assert "relocation missing or duplicated" in str(error), error
        else:
            raise AssertionError("changed enter_if span_key passed the audit")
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
        print(f"G3 span_key audit passed: {audit()} sites (+{len(REVIEWED_R1_SITES)} reviewed additional sites)")
