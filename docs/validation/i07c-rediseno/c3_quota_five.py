"""Five C2/C3 TYPES quota boundaries, adapted from d563086's frozen source."""

from collections import Counter
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

PROFILE = "f0-0003-b-test-types-32-v1"
SOURCE = ("fn F(){}fn Main(){let p=true;let ar=[1];let aar=[[1]];"
          "let r3=[[[1]]];var q=[];var r=[];"
          "let a0=(if p then 1 else (if p then r else ar));")
PREFIXES = {
    "original_pending": SOURCE,
    "nested_pending": SOURCE.replace("if p then r else ar", "if p then r else (if p then ar else 1)"),
    "shared_pending": SOURCE.replace("let a0=", "let z=q;let a0="),
    "later_completed": SOURCE + "q=r;",
    "concrete_control": SOURCE.replace("var q=[];var r=[];", "let q=[1];let r=[1];"),
}


def run(binary, source, path):
    path.write_text(source, encoding="ascii")
    process = subprocess.run([str(binary), "check", str(path), "--profile", PROFILE,
                              "--format", "json"], capture_output=True, timeout=30)
    assert process.returncode in (0, 1) and not process.stderr
    return json.loads(process.stdout)


def key(diagnostic):
    value = dict(diagnostic)
    value["primary_span"] = dict(value["primary_span"])
    value["primary_span"].pop("file", None)
    for field in ("related_spans",):
        if isinstance(value.get(field), list):
            value[field] = [dict(item) if isinstance(item, dict) else item for item in value[field]]
            for item in value[field]:
                if isinstance(item, dict):
                    item.pop("file", None)
    return json.dumps(value, sort_keys=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--c2", type=Path, required=True)
    parser.add_argument("--c3", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = []
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "case.n"
        for name, prefix in PREFIXES.items():
            full = run(args.c3, prefix + "}", path)
            full_set = Counter(key(x) for x in full["diagnostics"])
            frontier = None
            for count in range(50):
                output = run(args.c3, prefix + "AssertEq(1,1);" * count + "}", path)
                if any(x["code"] == "NX-E0003" for x in output["diagnostics"]):
                    frontier = count
                    break
            assert frontier is not None and frontier >= 2
            boundaries = []
            for label, count in (("L-1", frontier - 2), ("L", frontier - 1), ("L+1", frontier)):
                source = prefix + "AssertEq(1,1);" * count + "}"
                c2 = run(args.c2, source, path)
                c3 = run(args.c3, source, path)
                assert c2 == c3, (name, label)
                quota = [x for x in c3["diagnostics"] if x["code"] == "NX-E0003"]
                assert len(quota) == (label == "L+1")
                if quota:
                    assert quota[0]["data"]["limit"] == 32 and quota[0]["data"]["observed"] == 33
                retained = Counter(key(x) for x in c3["diagnostics"] if x["code"] != "NX-E0003")
                assert not (retained - full_set), (name, label)
                boundaries.append({"label": label, "assert_eq_count": count,
                                   "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
                                   "diagnostics": [(x["code"], x["primary_span"]["start"],
                                                    x["primary_span"]["end"]) for x in c3["diagnostics"]]})
            rows.append({"name": name, "frontier": frontier, "boundaries": boundaries})
            print(name, frontier, flush=True)
    report = {"profile": PROFILE, "c2_sha256": hashlib.sha256(args.c2.read_bytes()).hexdigest(),
              "c3_sha256": hashlib.sha256(args.c3.read_bytes()).hexdigest(), "rows": rows}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
