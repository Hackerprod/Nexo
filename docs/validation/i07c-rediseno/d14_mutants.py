#!/usr/bin/env python3
"""Mutation run over the D14 pending-reader index (only on a COPY of the tree).

Each mutant is one textual replacement in a copy of `src/check/types.rs`; the
unit tests selected by --filter must FAIL (kill) for it to count. A mutant that
survives is reported with its name so a program or test can be added.
Usage: d14_mutants.py --tree <copy of the repo> --target-dir <cargo target>
"""

import argparse
import json
import os
import subprocess
import time
from pathlib import Path

MUTANTS = [
    ("M01-no-stale-rekey",
     "(current != *key).then_some((*key, current))",
     "(false).then_some((*key, current))"),
    ("M02-keep-filled-bucket",
     "let slots = buckets.remove(&key).unwrap();",
     "let slots = buckets.get(&key).unwrap().clone();"),
    ("M03-omit-ready-slots-at-registration",
     "                let key = type_root_of(&self.type_nodes, *component);\n                let group",
     "                let key = type_root_of(&self.type_nodes, *component);\n"
     "                if self.type_nodes.get(&key).is_some_and(|node| node.concrete.is_some()) {\n"
     "                    continue;\n                }\n                let group"),
    ("M04-edge-id-of-record",
     "                .compatible_later_edges\n                .insert(id);",
     "                .compatible_later_edges\n                .insert(record_id);"),
    ("M05-no-group-merge-on-union",
     "self.pending_readers.merge_groups(large, small);",
     "let _ = (large, small);"),
    ("M06-lose-slots-on-bucket-join",
     "target.append(&mut slots);",
     "let _ = &mut slots;"),
    ("M07-only-first-root",
     "roots.dedup();",
     "roots.dedup();\n        roots.truncate(1);"),
    ("M08-sync-skips-a-record",
     "self.pending_readers.synced = end;",
     "self.pending_readers.synced = end + 1;"),
    ("M09-no-reset-at-drain",
     "self.graph.equality_records.clear();\n        self.graph.pending_readers.reset();",
     "self.graph.equality_records.clear();"),
    ("M10-clone-drops-index",
     "groups: self.groups.clone(),",
     "groups: HashMap::new(),"),
    ("M11-fill-without-concrete-check",
     ".is_some_and(|node| node.concrete.is_some())\n                })\n                .collect();",
     ".is_some()\n                })\n                .collect();"),
    ("M12-register-concrete-entries",
     "if entry.concrete.is_some() || record.completion.solutions.contains_key(component) {\n                    continue;\n                }\n                let key",
     "if record.completion.solutions.contains_key(component) {\n                    continue;\n                }\n                let key"),
    ("M13-wrong-record-position",
     ".partition_point(|record| record.id.0 < record_id.0);\n                    let record",
     ".partition_point(|record| record.id.0 <= record_id.0);\n                    let record"),
    ("M14-no-reset-at-function-start",
     "        // but the class keys of the index belong to the cleared nodes.\n        self.graph.pending_readers.reset();\n",
     "        // but the class keys of the index belong to the cleared nodes.\n"),
    ("M16-no-reset-at-drain-nor-function-start",
     ["self.graph.equality_records.clear();\n        self.graph.pending_readers.reset();",
      "        // but the class keys of the index belong to the cleared nodes.\n        self.graph.pending_readers.reset();\n"],
     ["self.graph.equality_records.clear();",
      "        // but the class keys of the index belong to the cleared nodes.\n"]),
    ("M15-registration-ignores-published-group",
     "let group = published_root_of(&self.published_parents, *component);",
     "let group = *component;"),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tree", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--filter", default="test(d14_) | test(c2_)")
    parser.add_argument("--only", nargs="*")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    source = args.tree / "src/check/types.rs"
    original = source.read_text(encoding="utf-8")
    env = dict(os.environ, CARGO_TARGET_DIR=str(args.target_dir),
               CARGO_BUILD_JOBS="4", NEXTEST_TEST_THREADS="4")
    results = []
    try:
        for name, old, new in MUTANTS:
            if args.only and name not in args.only:
                continue
            olds, news = (old, new) if isinstance(old, list) else ([old], [new])
            count = min(original.count(item) for item in olds)
            if count != 1 or any(original.count(item) != 1 for item in olds):
                results.append({"mutant": name, "status": "not-applicable", "matches": count})
                print(name, "NOT APPLICABLE", count, flush=True)
                continue
            mutated = original
            for item, replacement in zip(olds, news):
                mutated = mutated.replace(item, replacement)
            source.write_text(mutated, encoding="utf-8", newline="")
            start = time.time()
            done = subprocess.run(
                ["cargo", "nextest", "run", "--lib", "--no-fail-fast", "-E", args.filter],
                cwd=args.tree, env=env, capture_output=True, text=True)
            output = done.stdout + done.stderr
            if "error[" in output or "could not compile" in output:
                status = "compile-error"
            elif done.returncode == 0:
                status = "SURVIVED"
            else:
                status = "killed"
            failing = sorted({line.split()[-1] for line in output.splitlines()
                              if line.strip().startswith("FAIL")})[:6]
            results.append({"mutant": name, "status": status, "seconds": round(time.time() - start),
                            "killed_by": failing})
            print(name, status, failing[:3], flush=True)
            args.output.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    finally:
        source.write_text(original, encoding="utf-8", newline="")
    killed = sum(1 for r in results if r["status"] == "killed")
    print(f"killed {killed}/{len(results)}")
    args.output.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
