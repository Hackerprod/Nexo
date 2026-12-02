import argparse
import json
from pathlib import Path


COMPARATORS = ["<", "<=", ">", ">=", "==", "!="]
LEFTS = ["1", "n", "(1+2)", "n*2"]
RIGHTS = ["t and t", "t or t", "t and (t38 or t)", "t38 and t"]
SETUP = "let t=true;let n=2;let t38=false;"
HELPERS = "fn F(a:view Bool)->Bool{return a;}fn G(a:view I64)->I64{return a;}"


def wrappers():
    result = []
    for range_op in ["..<", "..="]:
        result.append((f"for-right{range_op}", f"for i in 0{range_op}", "{}"))
        result.append((f"for-left{range_op}", "for i in ", f"{range_op}3{{}}"))
    for op in ["+", "-", "*", "/", "%"]:
        result.append((f"arith-right{op}", f"let x=1{op}", ";"))
        result.append((f"arith-left{op}", "let x=", f"{op}1;"))
    for op in ["<", "==", "!="]:
        result.append((f"cmp-right{op}", f"let x=1{op}", ";"))
        result.append((f"cmp-left{op}", "let x=", f"{op}1;"))
    result.extend(
        [
            ("let", "let x=", ";"),
            ("if", "if ", "{}"),
            ("while", "while ", "{}"),
            ("argB", "let x=F(", ");"),
            ("argI", "let x=G(", ");"),
            ("print", "Print(", ");"),
            ("and-right", "let x=t and ", ";"),
            ("or-left", "let x=", "or t;"),
            ("not", "let x=not ", ";"),
            ("neg", "let x=-", ";"),
            ("tail-for-extra", "for i in 0..<2{let y=1+", "}"),
            ("if-arith", "if 1+", "==0{}"),
        ]
    )
    assert len(result) == 32
    return result


def cases():
    for name, pre, post in wrappers():
        for left in LEFTS:
            for op in COMPARATORS:
                for right in RIGHTS:
                    for depth in [1, 2]:
                        expr = f"{left}{op}({right})"
                        expr = "(" * depth + expr + ")" * depth
                        body = f"{pre}{expr}{post}"
                        if name.startswith("if") or name == "while" or name.startswith("tail"):
                            prefix = f"fn Main(){{{SETUP}"
                        else:
                            prefix = f"{HELPERS}fn Main(){{{SETUP}"
                        yield {
                            "wrapper": name,
                            "left": left,
                            "operator": op,
                            "right": right,
                            "depth": depth,
                            "source": prefix + body + "}",
                        }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    rows = list(cases())
    Path(args.out).write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
        encoding="utf-8",
        newline="\n",
    )
    print(f"sources={len(rows)} unique={len({row['source'] for row in rows})}")


if __name__ == "__main__":
    main()
