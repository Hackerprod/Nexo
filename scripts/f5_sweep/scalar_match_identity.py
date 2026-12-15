#!/usr/bin/env python3
"""Compare scalar-only failed-match programs between two Nexo binaries."""
from __future__ import annotations

import argparse
import hashlib
import json
import random
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


USES = (
    "if {name}{{}}",
    "let q={name}[0];",
    "{name}();",
    "{name}=true;",
    "let q=match {name}{{1=>{{value:1;}},_=>{{value:true;}}}};",
)
BAD_VALUES = ("1+true", "true+1", "1*false", "-true", "1<true", "true and 1")


def programs(seed: int, count: int) -> list[str]:
    rng = random.Random(seed)
    result: list[str] = []
    seen: set[str] = set()
    while len(result) < count:
        index = len(result)
        name = f"scalar_{index}"
        bad = rng.choice(BAD_VALUES)
        good = rng.randrange(2, 1000)
        use = rng.choice(USES).format(name=name)
        source = (
            f"fn Main(){{let {name}=match 1{{1=>{{value:{bad};}},"
            f"_=>{{value:{good};}}}};{use}}}"
        )
        if source not in seen:
            seen.add(source)
            result.append(source)
    return result


def invoke(binary: str, verb: str, source: Path, profile: str, timeout: float | None) -> tuple[int, object]:
    process = subprocess.run(
        [binary, verb, str(source), "--profile", profile, "--format", "json"],
        capture_output=True,
        timeout=timeout,
    )
    try:
        payload = json.loads(process.stdout.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        return process.returncode, {"invalid_json": str(error), "stdout": process.stdout.hex()}
    return process.returncode, payload


def compare(item: tuple[int, str], args: argparse.Namespace) -> dict:
    index, source = item
    path = args.work_dir / f"scalar-{index}.n"
    path.write_text(source, encoding="utf-8")
    differences = []
    for verb in ("check", "run"):
        base = invoke(args.main, verb, path, args.profile, args.timeout)
        candidate = invoke(args.candidate, verb, path, args.profile, args.timeout)
        if base != candidate:
            differences.append({"verb": verb, "main": base, "candidate": candidate})
    return {"id": index, "source": source, "differences": differences}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--main", required=True)
    parser.add_argument("--candidate", required=True)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--count", type=int, default=12_000)
    parser.add_argument("--profile", default="f0-0005-b-v1")
    parser.add_argument("--timeout", type=float, default=None)
    parser.add_argument("--jobs", type=int, default=24)
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.count < 12_000:
        parser.error("count must be at least 12000")
    if not 1 <= args.jobs <= 24:
        parser.error("jobs must be between 1 and 24")
    args.work_dir.mkdir(parents=True, exist_ok=True)
    corpus = programs(args.seed, args.count)
    corpus_hash = hashlib.sha256("\n".join(corpus).encode("utf-8")).hexdigest()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with args.output.open("w", encoding="utf-8", newline="\n") as output:
        with ThreadPoolExecutor(max_workers=args.jobs) as executor:
            for row in executor.map(lambda pair: compare(pair, args), enumerate(corpus)):
                output.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(json.dumps({
        "seed": args.seed,
        "programs": len(corpus),
        "invocations": len(corpus) * 4,
        "profile": args.profile,
        "corpus_sha256": corpus_hash,
        "results_sha256": hashlib.sha256(args.output.read_bytes()).hexdigest(),
        "differences": sum(bool(json.loads(line)["differences"]) for line in args.output.read_text(encoding="utf-8").splitlines()),
        "output": str(args.output),
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
