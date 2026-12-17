"""One mutant of population-f5corer4 in the persistent git-enabled tree (D:/nexo-work/i07c-tree, base 7736e61, verified green).
Usage: run_one_c0.py <id> <threads>. Run under scripts/heavy-lock.py (one mutant per lock, <= 35 min). Memory guard (memguard.py)
kills the largest own process by PID -> INCONCLUSO (memoria); lock-time cap 2100 s -> INCONCLUSO (limite). Results: results-f5corer4.jsonl."""
import json, os, subprocess, sys, time
from pathlib import Path
here = Path(__file__).resolve().parent
sys.path.insert(0, str(here))
import memguard
mid, thr = sys.argv[1], sys.argv[2]
tree = Path("D:/nexo-work/i07c-tree"); pop = here / "population-f5corer4.json"; results = here / "results-f5corer4.jsonl"
shard = Path("D:/nexo-work/i07c-tmp/shard-" + mid.replace(":", "_") + ".jsonl")
shard.parent.mkdir(parents=True, exist_ok=True)
if shard.exists():
    shard.unlink()
P = json.loads(pop.read_text(encoding="utf-8"))
m = next(x for x in P["mutations"] if x["id"] == mid)
env = dict(os.environ, CARGO_TARGET_DIR="D:/nexo-work/i07c-target", CARGO_BUILD_JOBS=thr, NEXTEST_TEST_THREADS=thr,
           TEMP="D:/nexo-work/i07c-tmp", TMP="D:/nexo-work/i07c-tmp", RUN_MUT_SUITE_TIMEOUT="2000")
p = subprocess.Popen([sys.executable, "-B", str(here / "run_mut.py"), str(tree), str(pop), str(shard), "--ids", mid],
                     env=env, stdout=open("D:/nexo-work/i07c-tmp/out.log", "w"), stderr=subprocess.STDOUT)
memguard.limit_job(p, 8, 16)
t0 = time.time(); why = None
while p.poll() is None:
    time.sleep(10)
    for pid, w, gb in memguard.check([p.pid], proc_gb=6, tree_gb=14, min_free_gb=6):
        memguard.kill_pid(pid); why = f"memoria: {w}"
    if time.time() - t0 > 2100 and why is None:
        subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True); why = "limite de 35 min de lock"
if shard.exists() and shard.read_text(encoding="utf-8").strip() and why is None:
    row = json.loads(shard.read_text(encoding="utf-8").splitlines()[0])
else:
    h = P["blob_sha256"][m["file"]]
    row = {"id": mid, "file": m["file"], "line": m["line"], "operator": m["operator"], "profiles": [], "verdict": "INCONCLUSO",
           "reason": why or "sin fila: " + Path("D:/nexo-work/i07c-tmp/out.log").read_text()[-300:], "seconds": round(time.time() - t0, 1),
           "sha_initial": h, "sha_restored": h}
    # the tree must be pristine after a kill: restore by SHA
    f = tree / m["file"]
    subprocess.run(["git", "checkout", "--", m["file"]], cwd=tree)
    assert __import__("hashlib").sha256(f.read_bytes()).hexdigest() == h, "tree not restored"
with results.open("a", encoding="utf-8", newline="\n") as fh:
    fh.write(json.dumps(row, ensure_ascii=False) + "\n")
print(mid, row["verdict"], row.get("reason"), flush=True)
