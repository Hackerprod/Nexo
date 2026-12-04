"""Run the F4-focused generated corpus through the shared F5 sweep runner."""
from __future__ import annotations
import argparse, hashlib, json
from pathlib import Path
from . import classify, runner
from . import f4_gen


def sha(path: str) -> str:
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main(argv=None):
    ap = argparse.ArgumentParser()
    for key in ("base-debug", "base-release", "cand-debug", "cand-release"):
        ap.add_argument("--" + key, required=True)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--limit", type=int, default=20_000)
    ap.add_argument("--out", required=True)
    ap.add_argument("--transitions", default=str(Path(__file__).with_name("transitions.json")))
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args(argv)
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    bins = {"base-debug": a.base_debug, "base-release": a.base_release,
            "cand-debug": a.cand_debug, "cand-release": a.cand_release}
    items = list(f4_gen.programs(a.seed, a.limit))
    meta = {"generator": "f4_gen", "seed": a.seed, "limit": a.limit,
            "count": len(items), "corpus_sha256": f4_gen.corpus_sha(items),
            "binaries": {key: {"path": value, "sha256": sha(value)} for key, value in bins.items()}}
    (out / "meta.json").write_text(json.dumps(meta, indent=1, sort_keys=True), encoding="utf-8")
    with (out / "results.jsonl").open("w", encoding="utf-8") as stream:
        results = list(runner.run_all(items, bins, "f0-0005-b-v1", out / "work", a.jobs))
        for row in results:
            stream.write(json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n")
    transitions = json.loads(Path(a.transitions).read_text(encoding="utf-8"))
    report = classify.report(results, transitions)
    (out / "report.json").write_text(json.dumps(report, indent=1, ensure_ascii=False), encoding="utf-8")
    (out / "report.md").write_text(classify.to_md(report, meta), encoding="utf-8")
    print(json.dumps({"count": len(items), "sha256": meta["corpus_sha256"],
                      "classes": report["conteo"], "out": str(out)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
