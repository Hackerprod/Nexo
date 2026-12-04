"""F4-focused deterministic generator with a full 5 x 2 x 4 operator matrix."""
from __future__ import annotations
import hashlib

ARITHMETIC = [("add", "+"), ("sub", "-"), ("mul", "*"), ("div", "/"), ("rem", "%")]
LOGICAL = [("and", "and"), ("or", "or")]
RIGHTS = ["comparison", "if_value", "logical_and_child", "logical_or_child"]
BOOLS = 40


def programs(seed: int = 1, limit: int = 20_000):
    if limit < 1:
        return
    declarations = "".join(f"let b{i}=true;" for i in range(BOOLS))
    pair_count = BOOLS * (BOOLS - 1)
    for n in range(limit):
        pair = (seed + n // 40) % pair_count
        left_index = pair // (BOOLS - 1)
        right_index = pair % (BOOLS - 1)
        if right_index >= left_index:
            right_index += 1
        arithmetic_name, arithmetic = ARITHMETIC[n % 5]
        logical_name, logical = LOGICAL[(n // 5) % 2]
        right_kind = RIGHTS[(n // 10) % 4]
        error_index = (pair * 17 + n // 40) % BOOLS
        second_index = (error_index + 1) % BOOLS
        if right_kind == "comparison":
            right = f"1<b{error_index}+1"
        elif right_kind == "if_value":
            right = f"if b{second_index} then b{error_index}+1 else 2"
        elif right_kind == "logical_and_child":
            right = f"b{second_index} and (1<b{error_index}+1)"
        else:
            right = f"b{second_index} or (1<b{error_index}+1)"
        left = f"b{left_index} {logical} b{right_index}"
        source = f"fn Main(){{{declarations}let x=({left}){arithmetic}({right});}}"
        axes = {"role": "f4_matrix", "expr": f"f4_{logical_name}",
                "expr_type": "I64", "container": "none", "elem": "none",
                "api": "none", "nest": 0, "arithmetic": arithmetic_name,
                "right": right_kind}
        yield {"id": hashlib.sha256(source.encode()).hexdigest()[:16], "src": source, "axes": axes}


def corpus_sha(items) -> str:
    digest = hashlib.sha256()
    for item in items:
        digest.update(item["src"].encode() + b"\n")
    return digest.hexdigest()
