"""F0-0005 section 10 accounting sources and independent boundary expectations.

The expected limits, full candidate observations, and spans are transcribed
from the ADR. This module does not query the compiler to build its oracle.
"""
from __future__ import annotations

from dataclasses import dataclass

NORMAL = "f0-0005-b-v1"
STORAGE = "f0-0005-b-test-storage-96-v1"
ALLOCATION = "f0-0005-b-test-allocation-96-v1"
WORK = "f0-0005-b-test-work-1000000-v1"


@dataclass(frozen=True)
class Case:
    id: str
    source: str
    profile: str
    fault: str | None = None
    kind: str | None = None
    limit: int | None = None
    observed: int | None = None
    primary: tuple[int, int] | None = None
    work_consumed: int | None = None


def _literal(n: int) -> str:
    return "fn Main(){let a=[" + ",".join(["0"] * n) + "]; }".replace("; }", ";}")


def _growth(n: int) -> str:
    return "fn Main(){var a=[0];" + "".join(
        f"Push(edit a,{i});" for i in range(1, n + 1)
    ) + "}"


def _q02(last: int) -> str:
    body = "".join(
        f"var a{j}:Array<I64>=[];for i in 0..<{last if j == 7 else 32768}"
        f"{{Push(edit a{j},0);}}for i in 0..<{last if j == 7 else 32768}"
        f"{{Pop(edit a{j});}}"
        for j in range(8)
    )
    return "fn Main(){" + body + "}"


def _q03(iterations: int) -> str:
    return f"fn Main(){{for i in 0..<{iterations}{{let a=[" + ",".join(["0"] * 1024) + "];}}"


def _work(iterations: int, blocks: int) -> str:
    return (f"fn Main(){{var i=0;while i<{iterations}{{i=i+1;}}"
            + "{}" * blocks + "}")


def cases() -> list[Case]:
    out: list[Case] = []
    for profile, kind in ((STORAGE, "array_storage_bytes"),
                          (ALLOCATION, "array_allocation_bytes")):
        for n in (2, 3, 4):
            source = _literal(n)
            out.append(Case(f"q01-{kind}-literal-{n}", source, profile,
                            "R0002" if n == 4 else None,
                            kind if n == 4 else None,
                            96 if n == 4 else None,
                            128 if n == 4 else None,
                            (16, 25) if n == 4 else None))
        for n in (1, 2):
            source = _growth(n)
            start = source.rfind("Push(")
            end = source.rfind(";")
            out.append(Case(f"q01-{kind}-growth-{n}", source, profile,
                            "R0002" if n == 2 else None,
                            kind if n == 2 else None,
                            96 if n == 2 else None,
                            (192 if kind == "array_storage_bytes" else 224) if n == 2 else None,
                            (start, end) if n == 2 else None))
    for last in (16384, 32768):
        out.append(Case(f"q02-{last}", _q02(last), NORMAL,
                        "R0002" if last == 32768 else None,
                        "array_storage_bytes" if last == 32768 else None,
                        8_388_608 if last == 32768 else None,
                        8_912_896 if last == 32768 else None,
                        (680, 695) if last == 32768 else None))
    for iterations in (2047, 2048, 2049):
        out.append(Case(f"q03-{iterations}", _q03(iterations), NORMAL,
                        "R0002" if iterations == 2049 else None,
                        "array_allocation_bytes" if iterations == 2049 else None,
                        67_108_864 if iterations == 2049 else None,
                        67_141_632 if iterations == 2049 else None,
                        (34, 2083) if iterations == 2049 else None))
    for profile, iterations, blocks, limit in (
        (WORK, 71_427, 7, 1_000_000),
        (WORK, 71_427, 8, 1_000_000),
        (WORK, 71_427, 9, 1_000_000),
        (NORMAL, 1_142_856, 1, 16_000_000),
        (NORMAL, 1_142_856, 2, 16_000_000),
        (NORMAL, 1_142_856, 3, 16_000_000),
    ):
        source = _work(iterations, blocks)
        total = 14 * iterations + 14 + blocks
        assert total in (limit - 1, limit, limit + 1)
        out.append(Case(f"work-{limit}-{total}", source, profile,
                        "R0001" if total > limit else None,
                        "work" if total > limit else None,
                        limit if total > limit else None,
                        total if total > limit else None,
                        (len(source) - 1, len(source)) if total > limit else None,
                        limit if total > limit else None))
    # Separate generated regression axes exercise repeated growth and Push/Pop.
    for capacity in (1, 2, 3, 4, 7, 8, 15, 16):
        source = ("fn Main(){var a=[0];for i in 0..<" + str(capacity)
                  + "{Push(edit a,i);}for i in 0..<" + str(capacity)
                  + "{Pop(edit a);}}")
        out.append(Case(f"loop-push-pop-{capacity}", source, NORMAL))
    assert len({case.id for case in out}) == len(out)
    return out


def selftest() -> None:
    by_id = {case.id: case for case in cases()}
    assert len(by_id) == 29
    assert by_id["q02-32768"].source.index("Push(edit a7") == 680
    assert by_id["q03-2049"].source.index("[", 30) == 34
    assert len(by_id["q03-2049"].source) == 2086
    assert by_id["work-16000000-16000001"].primary is not None


if __name__ == "__main__":
    selftest()
    print("accounting generator selftest ok")
