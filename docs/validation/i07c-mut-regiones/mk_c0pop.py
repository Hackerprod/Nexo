"""Population f5corer4: the 132 MUERTO rows that cite only c0_span_key_audit (invalid: git archive trees have no .git) plus the
4 isolated INCONCLUSOs, rebased on origin/main 7736e61 (anchor unique and identical). Output: population-f5corer4.json (+ .sha256)."""
import hashlib, json, subprocess
from pathlib import Path
d = Path(__file__).resolve().parent
def blob(path):
    return subprocess.run(["git", "show", f"7736e61:{path}"], cwd=d.parents[2], capture_output=True, check=True).stdout
pops = {c: json.loads((d / f"population-{c}.json").read_text(encoding="utf-8")) for c in ("f5core", "f5corer2", "s6cor-eff")}
src = {}
muts, skipped = [], []
def add(cut, mid, why):
    m = dict(next(x for x in pops[cut]["mutations"] if x["id"] == mid))
    f = m["file"]
    text = src.setdefault(f, blob(f))
    s = text.decode("utf-8")
    n = s.count(m["literal"])
    if n != 1:
        skipped.append({"id": f"{cut}:{mid}", "file": f, "line": m["line"], "motivo": f"ancla con {n} apariciones en 7736e61"})
        return
    m.update({"origen_poblacion": cut, "id_origen": mid, "linea_origen": m["line"], "motivo": why,
              "line": s[:s.find(m["literal"])].count("\n") + 1, "id": f"{cut}:{mid}", "order": len(muts) + 1})
    muts.append(m)
for cut, mid in (("f5corer2", "M00355"), ("f5corer2", "M00250"), ("f5core", "M00294"), ("f5core", "M00236")):
    add(cut, mid, "INCONCLUSO por timeout")
for l in (d / "marcas-c0-no-fiable.jsonl").read_text(encoding="utf-8").splitlines():
    r = json.loads(l)
    add(r["poblacion"], r["id"], "MUERTO dependiente de c0")
pop = {"base": "origin/main 7736e61", "blob_sha256": {f: hashlib.sha256(b).hexdigest() for f, b in src.items()},
       "mutations": muts, "no_aplicables": skipped}
s = json.dumps(pop, ensure_ascii=False, indent=1)
(d / "population-f5corer4.json").write_text(s, encoding="utf-8", newline="\n")
(d / "population-f5corer4.sha256").write_text(hashlib.sha256(s.encode()).hexdigest() + "  population-f5corer4.json\n", newline="\n")
print(len(muts), "mutantes;", len(skipped), "no aplicables")
