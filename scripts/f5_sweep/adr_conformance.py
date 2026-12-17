"""Read F0-0005 Markdown fixtures and compare public check/run JSON.

The ADR supplies source, diagnostics and outputs. This reader refuses an ID
without a source instead of silently shrinking the fixture universe.
"""
from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

ADR = Path("docs/adr/F0-0005-operators-control-collections.md")
PROFILE = "f0-0005-b-v1"
ID = re.compile(r"F5-([ABNPHSTQO])\d\d")
SPAN = re.compile(r"\[(\d+),(\d+)\)")


def sections(markdown: str) -> dict[str, str]:
    result = {}
    for match in re.finditer(r"^## (\d+)\. ", markdown, re.M):
        end = re.search(r"^## \d+\. ", markdown[match.end():], re.M)
        result[match.group(1)] = markdown[match.start(): match.end() + end.start() if end else len(markdown)]
    return result


def rows(markdown: str):
    for line in markdown.splitlines():
        if line.startswith("| "):
            yield [part.strip() for part in line.strip().strip("|").split("|")]


def json_fixtures(markdown: str):
    return {
        name: json.loads(body)
        for name, body in re.findall(r"^(F5-[BHS]\d\d):\s*\n\s*```json\n(.*?)\n```", markdown, re.M | re.S)
    }


def source_rows(markdown: str):
    out = {}
    for row in rows(markdown):
        if row and ID.fullmatch(row[0]) and len(row) > 2:
            source = re.search(r"`(fn |const |pub const |gen fn )(.*?)`", row[1])
            if source:
                out.setdefault(row[0], (source.group(1) + source.group(2), row))
    return out


def span(start: int, end: int):
    return {"file": "case.n", "start": start, "end": end}


def approval(source: str, stdout: str | None = None, pending: str | None = None, profile: str = PROFILE):
    return {"source": source, "expected": None, "stdout": stdout, "pending": pending, "profile": profile}


def diagnostic_case(source: str, expected: dict, pending: str | None = None, profile: str = PROFILE):
    return {"source": source, "expected": expected, "stdout": None, "pending": pending, "profile": profile}


def positive_source(name: str, source: str, markdown: str):
    # The table supplies the source; this map implements its local edit,
    # guarded by an exact fragment assertion. No program is copied here.
    edits = {
        "F5-O01": ("*2;", "*1;"), "F5-O02": ("7/0", "7/2"),
        "F5-O03": ("/-1", "/1"), "F5-O04": ("7%0", "7%2"),
        "F5-O05": ("let x=-9223372036854775808", "let x=-1"),
        "F5-O06": ("true*2", "1*2"), "F5-O07": ("not 1", "not true"),
        "F5-O08": ("and 1", "and false"), "F5-O09": ("true<false", "0<1"),
        "F5-O10": ("1 and", "true and"), "F5-O11": ("1 or", "true or"),
        "F5-O12": ("-true", "-1"),
        "F5-O13": ("9223372036854775808", "9223372036854775807"),
        "F5-A01": ("let a=[]", "let a:Array<I64>=[]"),
        "F5-A02": ("a,true", "a,2"), "F5-A03": ("a,true", "a,2"),
        "F5-B01": ("in a{", "in [1]{"), "F5-B02": ("+=a[0]", "+=2"),
        "F5-B03": ("in true", "in 0"), "F5-B04": ("let a", "var a"),
        "F5-B05": (" with no_alloc", ""), "F5-B06": ("a=2", "let x=2"),
        "F5-B07": ("MockResource", "I64"), "F5-B08": ("for edit", "for"),
        "F5-B09": ("..<true", "..<3"), "F5-B10": (" with no_alloc", ""),
        "F5-N01": ("in true", "in [true]"), "F5-N02": ("const k:I64=comptime 2", "const j:I64=comptime 2"),
        "F5-N03": ("Option<I64>=comptime Some(1)", "I64=comptime 1"),
        "F5-N04": ("comptime 1", "1"), "F5-N05": ("[f]", "Some(f)"),
        "F5-N06": ("pub ", ""), "F5-N07": ("Print(1)", "()"),
        "F5-N08": ("move k", "k"), "F5-N09": ("F(edit k)", "F(edit v)"),
        "F5-N10": ("/=0", "/=2"),
    }
    direct = re.search(rf"Positivo {re.escape(name)}: `([^`]+)`", markdown)
    if direct:
        return direct[1]
    if name not in edits:
        return None
    before, after = edits[name]
    if source.count(before) != 1:
        raise ValueError(f"{name}: expected one edit site for {before!r}")
    return source.replace(before, after, 1)


def data_from_text(raw: str):
    data = {}
    json_data = re.search(r"\bdata\s*=\s*(\{[^}]*\})", raw)
    if json_data:
        data.update(json.loads(json_data[1]))
    for key in ("expected_type", "found_type", "pending_scope", "reason", "declaration_kind"):
        match = re.search(rf"\b{key}\s*(?:=| )\s*([\w:.-]+)", raw)
        if match:
            data[key] = match.group(1)
    for key in ("origin", "binding", "loan", "active_permission", "requested_access",
                "effect_model", "effect_evidence", "required_effect"):
        match = re.search(rf"\b{key}=([\w:.-]+)", raw)
        if match:
            data[key] = match.group(1)
    for key, kind in (("origin", "binding"), ("binding", "binding"), ("loan", "loan")):
        if key in data:
            data[key] = {"kind": kind, "id": data[key]}
    contract = re.search(r"contract_origin=Span\s*\[(\d+),(\d+)\)", raw)
    if contract:
        data["contract_origin"] = span(int(contract[1]), int(contract[2]))
    if "unresolved_components" in raw:
        match = re.search(r"unresolved_components\s*=\s*(\[[^]]*\])", raw)
        if match:
            data["unresolved_components"] = json.loads(match.group(1))
    if "cycle" in raw:
        match = re.search(r"cycle\s*(?:=|\s)\s*(\[[^]]*\])", raw)
        if match:
            data["cycle"] = json.loads(match.group(1))
    return data


def basic_expected(name: str, row: list[str], metadata: str):
    code_field = row[2]
    match = re.search(r"(NX-E\d{4}|R\d{4})(?:/([\w_]+))?", code_field)
    if not match:
        raise ValueError(f"{name}: no diagnostic code")
    span = SPAN.search(code_field)
    if not span:
        raise ValueError(f"{name}: no primary span")
    code, subcause = match.groups()
    detail = " ".join(row[3:]) + " " + metadata
    stage = "runtime" if code.startswith("R") else "types"
    explicit = re.search(r"\b(parse|names|types|ownership|effects|lower|runtime)/(?:[\w.]+)", detail)
    if explicit:
        stage = explicit.group(1)
    elif name.startswith("F5-B"):
        stage = {"F5-B01": "ownership", "F5-B02": "ownership", "F5-B04": "ownership",
                 "F5-B05": "effects", "F5-B06": "ownership", "F5-B08": "parse"}.get(name, stage)
    elif code == "NX-E1105":
        stage = "ownership"
    elif name == "F5-C01":
        stage = "ownership"
    data = data_from_text(detail)
    if name == "F5-A03":
        data = {"expected_type": "I64", "found_type": "Bool"}
    feature = re.search(r"feature(?:_id)?\s*(?:=| )\s*([\w_]+)", detail)
    return {"code": code, "subcause": subcause, "stage": stage,
            "primary_span": {"file": "case.n", "start": int(span[1]), "end": int(span[2])},
            "data": data, "feature_id": feature.group(1) if feature and feature.group(1) != "null" else None}


def invoke(binary: Path, verb: str, source: str, profile: str = PROFILE):
    with tempfile.TemporaryDirectory(prefix="f5-adr-") as temp:
        directory = Path(temp)
        (directory / "case.n").write_bytes(source.encode("utf-8"))
        result = subprocess.run([str(binary), verb, "case.n", "--profile", profile, "--format", "json"],
                                cwd=directory, capture_output=True, timeout=120)
    try:
        return result.returncode, json.loads(result.stdout)
    except (ValueError, UnicodeDecodeError):
        return result.returncode, {"invalid_json": result.stdout.decode("utf-8", "replace")[:500]}


def compare(expected, result, verb):
    exit_code, payload = result
    if expected is None:
        kind = "checked" if verb == "check" else "unit"
        return [] if exit_code == 0 and payload.get("outcome", {}).get("kind") == kind \
            and not payload.get("diagnostics") else [f"expected {kind}/0, got {payload.get('outcome')} exit {exit_code}"]
    actual = (payload.get("diagnostics") or [{}])[0]
    errors = [f"{field}: expected {value!r}, got {actual.get(field)!r}"
              for field, value in expected.items() if actual.get(field) != value]
    if code := expected.get("code"):
        wanted_exit = 0 if code.startswith("R") and verb == "check" else 1
        if exit_code != wanted_exit:
            errors.append(f"exit: expected {wanted_exit}, got {exit_code}")
        if code.startswith("R") and verb == "check":
            errors = compare(None, result, verb)
    if len(payload.get("diagnostics", [])) != (0 if expected["code"].startswith("R") and verb == "check" else 1):
        errors.append(f"diagnostic count: {len(payload.get('diagnostics', []))}")
    return errors


def make_fixtures(markdown: str):
    parts = sections(markdown)
    sources = source_rows(parts["9"] + parts["8"])
    json_oracles = json_fixtures(parts["9"])
    metadata = {row[0]: " ".join(row[1:]) for row in rows(parts["9"])
                if row and re.fullmatch(r"F5-B\d\d", row[0]) and len(row) > 3
                and not re.search(r"`(?:fn |const )", row[1])}
    fixtures = {}
    for name, (source, row) in sources.items():
        if name[3] not in "ABNO":
            continue
        fixtures[name] = diagnostic_case(source, basic_expected(name, row, metadata.get(name, "")))
        positive = positive_source(name, source, parts["9"])
        if positive is not None:
            fixtures[name]["positive"] = positive
    # Complete JSON in the ADR takes precedence over abbreviated table prose.
    for name, diagnostic in json_oracles.items():
        if name in fixtures:
            fixtures[name]["expected"] = {key: diagnostic.get(key) for key in
                                           ("code", "subcause", "stage", "primary_span", "data", "feature_id")}
    # A03 is in the later §9.2.2 table and must be included even if a prior
    # table parser does not encounter its row first.
    if "F5-A03" not in fixtures:
        raise ValueError("F5-A03 is missing from the ADR table")
    for row in rows(parts["8"]):
        line = " ".join(row)
        match = re.search(r"JSON (F5-H\d\d)", line)
        source = re.search(r"`((?:fn |const ).*?)`", line)
        if not match or not source:
            continue
        name = match[1]
        if name in ("F5-H01", "F5-H02", "F5-H06", "F5-H07", "F5-H08"):
            fixtures[name] = approval(source[1])
        elif name == "F5-H04":
            oracle = json_oracles["F5-H05"]
            fixtures[name] = diagnostic_case(source[1], {key: oracle.get(key) for key in
                                                     ("code", "subcause", "stage", "primary_span", "data", "feature_id")})
        elif name in json_oracles:
            oracle = json_oracles[name]
            fixtures[name] = diagnostic_case(source[1], {key: oracle.get(key) for key in
                                                     ("code", "subcause", "stage", "primary_span", "data", "feature_id")})
    const_source = re.search(r"`(const k:I64=comptime 1;fn Main\(\)\{\})`", parts["8"])
    if not const_source:
        raise ValueError("§8 const scalar source missing")
    for name in ("F5-H09", "F5-H10", "F5-H11"):
        oracle = json_oracles[name]
        pending = None if name == "F5-H09" else "L09/L10: §8.2 gives a later const state"
        fixtures[name] = diagnostic_case(const_source[1], {key: oracle.get(key) for key in
                                                    ("code", "subcause", "stage", "primary_span", "data", "feature_id")}, pending)
    b10 = re.search(r"\| Negativo JoinArrays \| `([^`]+)`", parts["9"])
    if not b10:
        raise ValueError("F5-B10 source missing")
    oracle = json_oracles["F5-B10"]
    fixtures["F5-B10"] = diagnostic_case(b10[1], {key: oracle.get(key) for key in
                                           ("code", "subcause", "stage", "primary_span", "data", "feature_id")})
    fixtures["F5-B10"]["positive"] = positive_source("F5-B10", b10[1], parts["9"])
    for name in ("F5-S14", "F5-S15", "F5-S16", "F5-S17", "F5-S18"):
        source = sources[name][0]
        oracle = json_oracles[name]
        fixtures[name] = diagnostic_case(source, {key: oracle.get(key) for key in
                                                  ("code", "subcause", "stage", "primary_span", "data", "feature_id")})
    for row in rows(parts["12"]):
        match = re.match(r"(F5-S(?:0[1-9]|1[0-3])),\s*`([^`]+)`", row[0]) if row else None
        if row and row[0].startswith("F5-S07, misma fuente CRLF"):
            location = SPAN.search(row[1])
            fixtures["F5-S07"] = diagnostic_case(fixtures["F5-S06"]["source"].replace("\n", "\r\n"),
                {"code": "NX-E0002", "subcause": None, "stage": "parse",
                 "primary_span": span(int(location[1]), int(location[2])), "data": {}, "feature_id": None})
            continue
        if not match:
            continue
        name, source = match.groups()
        if name == "F5-S06":
            tail = re.search(r"`(fn Main\(\) \{\} ignored)`", row[0])
            source += "\n" + tail[1]
        if name == "F5-S07":
            source = fixtures["F5-S06"]["source"].replace("\n", "\r\n")
        location = SPAN.search(row[1])
        if not location:
            raise ValueError(f"{name}: syntax span missing")
        fixtures[name] = diagnostic_case(source, {"code": "NX-E0002", "subcause": None,
                                                 "stage": "parse", "primary_span": span(int(location[1]), int(location[2])),
                                                 "data": {}, "feature_id": None})
    for row in rows(parts["9"]):
        if row and re.fullmatch(r"F5-T\d\d", row[0]):
            source = re.search(r"`([^`]+)`", row[1])
            if not source:
                raise ValueError(f"{row[0]}: no source")
            fixtures[row[0]] = approval(source[1])
    for match in re.finditer(r"^### (F5-P\d\d) .*?\n\s*```nexo\n(.*?)\n```\s*\n\s*Salida: `([^`]+)`", parts["11"], re.M | re.S):
        name, source, stdout = match.groups()
        pending = "L09/L10: §10 leaves const evaluation for later subtasks" if source.lstrip().startswith("const ") else None
        fixtures[name] = approval(source + "\n", stdout.replace("\\n", "\n"), pending)
    # Q01–Q03 are materialized from the numeric recipes in §9.4–9.5.
    q01 = re.search(r"F5-Q01.*?`(fn Main\(\)\{let a=\[0,0,0\];\})`", parts["9"], re.S)
    if not q01:
        raise ValueError("F5-Q01 literal missing")
    fixtures["F5-Q01"] = [approval(q01[1], profile=f"f0-0005-b-test-{kind}-96-v1")
                           for kind in ("storage", "allocation")]
    fixtures["F5-Q01"] += [approval(q01[1].replace("[0,0,0]", "[0,0]"), profile=f"f0-0005-b-test-{kind}-96-v1")
                            for kind in ("storage", "allocation")]
    for kind in ("storage", "allocation"):
        profile = f"f0-0005-b-test-{kind}-96-v1"
        source = q01[1].replace("[0,0,0]", "[0,0,0,0]")
        expected = {"code": "R0002", "subcause": None, "stage": "runtime",
                    "primary_span": span(16, 25), "data": {"runtime_budget_kind": f"array_{kind}_bytes", "limit": 96, "observed": 128},
                    "feature_id": None}
        fixtures["F5-Q01"].append(diagnostic_case(source, expected, profile=profile))
    q02 = re.search(r"F5-Q02.*?j=0…(\d).*?0\.\.<(\d+)\{Push", parts["9"], re.S)
    if not q02:
        raise ValueError("F5-Q02 recipe missing")
    last_index, original_limit = map(int, q02.groups())
    q02_cases = []
    for final_limit in (16384, original_limit):
        body = "".join(f"var a{j}:Array<I64>=[];for i in 0..<{final_limit if j == last_index else original_limit}"
                       f"{{Push(edit a{j},0);}}for i in 0..<{final_limit if j == last_index else original_limit}"
                       f"{{Pop(edit a{j});}}" for j in range(last_index + 1))
        source = "fn Main(){" + body + "}"
        expected = None if final_limit != original_limit else {"code": "R0002", "subcause": None,
            "stage": "runtime", "primary_span": span(680, 695),
            "data": {"runtime_budget_kind": "array_storage_bytes", "limit": 8388608, "observed": 8912896},
            "feature_id": None}
        q02_cases.append(diagnostic_case(source, expected))
    fixtures["F5-Q02"] = q02_cases
    q03 = re.search(r"F5-Q03.*?`fn Main\(\)\{for i in 0\.\.<(\d+)\{let a=\[` \+ (\d+) ceros", parts["9"], re.S)
    if not q03:
        raise ValueError("F5-Q03 recipe missing")
    iterations, zeros = map(int, q03.groups())
    q03_cases = []
    for count in (iterations - 1, iterations):
        source = f"fn Main(){{for i in 0..<{count}{{let a=[" + ",".join("0" for _ in range(zeros)) + "];}}"
        expected = None if count != iterations else {"code": "R0002", "subcause": None,
            "stage": "runtime", "primary_span": span(34, 2083),
            "data": {"runtime_budget_kind": "array_allocation_bytes", "limit": 67108864, "observed": 67141632},
            "feature_id": None}
        q03_cases.append(diagnostic_case(source, expected))
    fixtures["F5-Q03"] = q03_cases
    for name in ("F5-Q04", "F5-Q05", "F5-Q06"):
        fixtures[name] = approval("", pending="L09/L10: §9.5 requires const evaluation")
    all_ids = set(re.findall(r"F5-[ABNPHSTQO]\d\d", markdown))
    missing = sorted(all_ids - fixtures.keys())
    if missing:
        raise ValueError(f"fixtures without extracted source: {missing}")
    return fixtures


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--debug", type=Path, required=True)
    parser.add_argument("--release", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    markdown = ADR.read_text(encoding="utf-8")
    fixtures = make_fixtures(markdown)
    report = []
    for name, cases in sorted(fixtures.items()):
        if not isinstance(cases, list):
            cases = [cases]
        if name in {"F5-N02", "F5-N03", "F5-N06", "F5-N07", "F5-N08", "F5-N09", "F5-B06"}:
            for case in cases:
                case["pending"] = "L09/L10: §8.2 reserva la comprobación const hasta esas subtareas"
        results = []
        positive_results = []
        failures = []
        pending = next((case["pending"] for case in cases if case["pending"]), None)
        for case in cases:
            if not case["source"]:
                continue
            for mode, binary in (("debug", args.debug), ("release", args.release)):
                for verb in ("check", "run"):
                    exit_code, output = invoke(binary, verb, case["source"], case["profile"])
                    results.append({"source_sha256": hashlib.sha256(case["source"].encode()).hexdigest(),
                                    "profile": case["profile"], "mode": mode, "verb": verb,
                                    "exit": exit_code, "outcome": output.get("outcome"),
                                    "diagnostics": output.get("diagnostics")})
                    if not case["pending"]:
                        problems = compare(case["expected"], (exit_code, output), verb)
                        if case["stdout"] is not None and verb == "run" and output.get("stdout") != case["stdout"].splitlines():
                            problems.append(f"stdout: expected {case['stdout'].splitlines()!r}, got {output.get('stdout')!r}")
                        failures.extend(f"{mode}/{verb}: {problem}" for problem in problems)
                    if case.get("positive") and not case["pending"]:
                        pexit, positive = invoke(binary, verb, case["positive"], case["profile"])
                        positive_results.append({"source_sha256": hashlib.sha256(case["positive"].encode()).hexdigest(),
                                                 "mode": mode, "verb": verb, "exit": pexit,
                                                 "outcome": positive.get("outcome"),
                                                 "diagnostics": positive.get("diagnostics")})
                        failures.extend(f"{mode}/{verb}/positive: {problem}" for problem in
                                        compare(None, (pexit, positive), verb))
        status = "PENDIENTE-NORMATIVO" if pending else "FALLA" if failures else "PASA"
        report.append({"id": name, "status": status, "reason": pending, "cases": cases,
                       "failures": failures, "results": results, "positive_results": positive_results})
        print(f"{name} {status}", flush=True)
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    counts = Counter(entry["status"] for entry in report)
    print(json.dumps(dict(counts), ensure_ascii=False))
    return 1 if counts["FALLA"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
