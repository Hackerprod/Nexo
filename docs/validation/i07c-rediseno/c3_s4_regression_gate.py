#!/usr/bin/env python3
"""Guard the two reduced S4 regressions during each C3 substep."""

import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

REPRO_130 = (
    "fn Main(){var a=[];var b=[];var c=[];let a0=[c[0],b[1]];"
    "let a1=[b[1],(if false then b[1] else (if true then c else a[0]))];c=[1];}"
)
REPRO_198 = (
    "fn Main(){let x=1;var left=[];var right=[];var tail=[];"
    "let a0=[(if false then right[1] else (if true then tail else left[0])),true];"
    "let a1=[left[x],(if false then [left] else right),tail];tail=[1];}"
)
EXPECTED_130 = [
    ["NX-E1303", None, [108, 109], "I64", "Array<I64>", [84, 88], [108, 109]]
]


def evaluate(binary, source, path, verb, profile):
    path.write_bytes(source.encode("ascii"))
    result = subprocess.run(
        [str(binary), verb, str(path), "--profile", profile, "--format", "json"],
        capture_output=True, check=False, timeout=20)
    output = json.loads(result.stdout)
    if output["outcome"]["kind"] in ("driver_error", "internal_error"):
        raise RuntimeError(output["outcome"])
    diagnostics = []
    for d in output["diagnostics"]:
        relations = {rel["role"]: [rel["span"]["start"], rel["span"]["end"]]
                     for rel in d["related_spans"]}
        diagnostics.append([
            d["code"], d["subcause"],
            [d["primary_span"]["start"], d["primary_span"]["end"]],
            d["data"].get("expected_type", ""), d["data"].get("found_type", ""),
            relations.get("expected_type"), relations.get("found_type")])
    return [result.returncode, output["outcome"]["kind"], diagnostics]


def main():
    assert len(REPRO_130) == 130 and hashlib.sha256(REPRO_130.encode("ascii")).hexdigest() == (
        "c059f61a29d5d11d62d69b4823f585e8d4371977dfcab5d9376145d99e26d2a2")
    assert len(REPRO_198) == 198 and hashlib.sha256(REPRO_198.encode("ascii")).hexdigest() == (
        "68a4c3af3c8a0c5e9491162579b746b2e18c907ebb912b83a42e44e563359bc6")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--previous-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = {"schema": "i07c-c3-s4-repros-v1", "results": [], "failures": []}
    for label in ("main", "previous", "candidate"):
        binary = getattr(args, f"{label}_exe")
        report[f"{label}_sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "case.nx"
        for profile in ("f0-0002-b-v2", "f0-0003-b-v1"):
            for verb in ("check", "run"):
                for name, source in (("130", REPRO_130), ("198", REPRO_198)):
                    try:
                        main_out = evaluate(args.main_exe, source, path, verb, profile)
                        previous_out = evaluate(args.previous_exe, source, path, verb, profile)
                        candidate_out = evaluate(args.candidate_exe, source, path, verb, profile)
                        if name == "130":
                            ok = candidate_out == [1, "rejected", EXPECTED_130]
                        else:
                            ok = previous_out == main_out == candidate_out
                        key = f"{name}:{profile}:{verb}"
                        report["results"].append({"key": key, "main": main_out,
                                                  "previous": previous_out,
                                                  "candidate": candidate_out, "ok": ok})
                        if not ok:
                            report["failures"].append(key)
                    except (OSError, ValueError, KeyError, RuntimeError) as exc:
                        report["failures"].append(f"{name}:{profile}:{verb}: {exc}")
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"S4 reduced repros: {len(report['results'])} invocations, "
          f"{len(report['failures'])} failures")
    if report["failures"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
