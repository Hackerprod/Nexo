"""Runner diferencial base vs candidato: check/run x debug/release, JSON."""
from __future__ import annotations
import json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def invoke(binary: str, verb: str, src: Path, profile: str, timeout: float | None = None) -> dict:
    cmd = [binary, verb, str(src), "--profile", profile, "--format", "json"]
    try:
        r = subprocess.run(cmd, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return {"kind": "timeout"}
    try:
        d = json.loads(r.stdout.decode("utf-8"))
    except ValueError:
        return {"kind": "non_json", "exit": r.returncode, "err": r.stderr.decode("utf-8", "replace")[:200]}
    out = d.get("outcome", {})
    diags = [{"code": x.get("code"), "sub": x.get("subcause"), "stage": x.get("stage"),
              "span": (x.get("primary_span") or {}).get("start"),
              "end": (x.get("primary_span") or {}).get("end")}
             for x in d.get("diagnostics", [])]
    kind = out.get("kind")
    if kind == "driver_error":
        kind = "internal_error" if out.get("reason") == "internal_error" else "driver_error:" + str(out.get("reason"))
    return {"kind": kind, "exit": r.returncode, "diags": diags, "stdout": d.get("stdout", [])}


def run_one(item: dict, bins: dict, profile: str, workdir: Path) -> dict:
    p = workdir / f"{item['id']}.n"
    p.write_text(item["src"], encoding="utf-8")
    res = {}
    for label, exe in bins.items():            # label p.ej. base-debug, cand-release
        for verb in ("check", "run"):
            res[f"{label}:{verb}"] = invoke(exe, verb, p, profile)
    return {**item, "results": res}


def run_all(items, bins: dict, profile: str, workdir: Path, jobs: int = 24):
    workdir.mkdir(parents=True, exist_ok=True)
    if not 1 <= jobs <= 24:
        raise ValueError("jobs must be between 1 and 24")
    with ThreadPoolExecutor(max_workers=jobs) as ex:
        yield from ex.map(lambda it: run_one(it, bins, profile, workdir), items)
