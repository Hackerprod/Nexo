"""Uso: python -B -m scripts.f5_sweep.cli --base-debug B.exe --base-release B.exe
   --cand-debug C.exe --cand-release C.exe --seed 1 --limit 2000 --out DIR
   [--transitions transitions.json] [--profile f0-0005-b-v1] [--jobs 2]
Reanudable: si OUT/results.jsonl existe, omite los ids ya ejecutados."""
from __future__ import annotations
import argparse, hashlib, json, sys
from pathlib import Path
from . import gen, runner, classify


def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def main(argv=None):
    ap = argparse.ArgumentParser()
    for k in ("base-debug", "base-release", "cand-debug", "cand-release"):
        ap.add_argument("--" + k, required=True)
    ap.add_argument("--seed", type=int, required=True)
    ap.add_argument("--limit", type=int)
    ap.add_argument("--roles", help="lista separada por comas; restringe el corpus a esos roles")
    ap.add_argument("--apis", help="lista separada por comas de APIs (p. ej. push_after,pop_push)")
    ap.add_argument("--exprs", help="lista separada por comas de expresiones")
    ap.add_argument("--out", required=True)
    ap.add_argument("--transitions")
    ap.add_argument("--profile", default="f0-0005-b-v1")
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args(argv)
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    bins = {"base-debug": a.base_debug, "base-release": a.base_release,
            "cand-debug": a.cand_debug, "cand-release": a.cand_release}
    roles = a.roles.split(",") if a.roles else None
    exprs = a.exprs.split(",") if a.exprs else None
    apis = a.apis.split(",") if a.apis else None
    items = list(gen.programs(a.seed, a.limit, roles, exprs, apis))
    meta = {"seed": a.seed, "limit": a.limit, "roles": a.roles, "exprs": a.exprs, "apis": a.apis, "count": len(items), "corpus_sha256": gen.corpus_sha(items),
            "profile": a.profile, "binaries": {k: {"path": v, "sha256": sha(v)} for k, v in bins.items()}}
    (out / "meta.json").write_text(json.dumps(meta, indent=1, sort_keys=True))
    res_path = out / "results.jsonl"
    done = {}
    if res_path.exists():
        for l in res_path.read_text(encoding="utf-8").splitlines():
            d = json.loads(l); done[d["id"]] = d
    todo = [i for i in items if i["id"] not in done]
    with res_path.open("a", encoding="utf-8") as f:
        for r in runner.run_all(todo, bins, a.profile, out / "src", a.jobs):
            f.write(json.dumps(r, sort_keys=True) + "\n"); f.flush(); done[r["id"]] = r
    rules = json.loads(Path(a.transitions).read_text(encoding="utf-8")) if a.transitions else []
    classify.validate_rules(rules)
    # Refresh generated axes when resuming. The source and results are keyed
    # by content, while metadata such as deferred-syntax classification can
    # improve without requiring an expensive rerun of the same invocations.
    current_rows = []
    for item in items:
        row = {**done[item["id"]], **item}
        current_rows.append(row)
    rep = classify.report(current_rows, rules)
    res_path.write_text(
        "".join(json.dumps(row, sort_keys=True) + "\n" for row in current_rows),
        encoding="utf-8",
    )
    failures = []
    for item in items:
        row = done[item["id"]]
        for prof in ("debug", "release"):
            for verb in ("check", "run"):
                base = row["results"][f"base-{prof}:{verb}"]
                cand = row["results"][f"cand-{prof}:{verb}"]
                if cand.get("kind") in classify.BAD:
                    failures.append((item["src"], f"{prof}/{verb}: candidate {cand.get('kind')}"))
                if item["axes"].get("deferred") and classify.sig(base) != classify.sig(cand):
                    failures.append((item["src"], f"{prof}/{verb}: deferred source differs from main"))
    for required_zero in (
        "internal_error nuevo", "perdida NETA (bloqueante)",
        "perdida de diagnostico de base", "correcto->distinto no explicado",
    ):
        if rep["conteo"].get(required_zero, 0):
            failures.append((required_zero, f"count={rep['conteo'][required_zero]}"))
    if failures:
        raise SystemExit("F5 sweep requirement failed: " + repr(failures[:5]))
    (out / "report.json").write_text(json.dumps(rep, indent=1, sort_keys=True))
    (out / "report.md").write_text(classify.to_md(rep, meta), encoding="utf-8")
    print(json.dumps({"total": rep["total"], **rep["conteo"]}, sort_keys=True))


if __name__ == "__main__":
    main()
