"""Compare the D5 binary with C2 at the published TYPES L±1 frontier."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

PROFILE = "f0-0002-b-test-types-32-v2"
BASE = Path("C:/nexo-work/tmp")


def run(binary: Path, count: int) -> dict:
    source = "fn Main(){" + "".join(f"let value{i}:I64=0;" for i in range(count)) + "}"
    path = BASE / f"sol-c3-d23-quota-{count}.n"
    path.write_text(source, encoding="ascii")
    try:
        output = subprocess.run(
            [str(binary), "check", str(path), "--profile", PROFILE, "--format", "json"],
            capture_output=True, timeout=30, check=False,
        )
    finally:
        path.unlink()
    assert not output.stderr, output.stderr
    result = json.loads(output.stdout)
    diagnostic = result.get("diagnostics", [])
    return {
        "exit": output.returncode,
        "stdout_sha256": hashlib.sha256(output.stdout).hexdigest(),
        "outcome": result["outcome"],
        "diagnostics": diagnostic,
    }


def main() -> None:
    c2, d5, output = map(Path, sys.argv[1:4])
    rows = {}
    for count in (15, 16, 17):
        old = run(c2, count)
        new = run(d5, count)
        assert old == new, (count, old, new)
        assert old["exit"] == (1 if count == 17 else 0), (count, old)
        rows[str(count)] = old
    output.write_text(json.dumps({"profile": PROFILE, "rows": rows, "equal": True}, indent=2) + "\n", encoding="utf-8")
    print(f"quota L±1: 15/16/17 equal, output={output}")


if __name__ == "__main__":
    main()
