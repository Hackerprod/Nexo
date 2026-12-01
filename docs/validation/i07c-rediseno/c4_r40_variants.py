"""Forty new nonrecursive variants derived from explicit constructor facts.

Five scalar program contexts are crossed with eight constructor shapes.
Facts are frozen before the oracle is called; it compares only.
"""
import json
from pathlib import Path

from c4_duty_reference import derive
from c4_r39_audit import oracle_batch

FAMILIES = {
    'single_empty': ('var q=[];', [], []),
    'late_i64': ('var q=[];q=[1];', [[0, 1]], [1]),
    'late_bool': ('var q=[];q=[true];', [[0, 1]], [1]),
    'nested_head': ('var q=[];var r=[q];', [], [1]),
    'two_vars': ('var q=[];var r=[];', [], []),
    'two_inner_empty': ('let a=[[],[]];', [], [0]),
    'late_nested_head': ('var q=[];var r=[q];q=[1];', [[0, 2]], [1, 2]),
    'nested_let': ('var q=[];let a=[q];', [], [1]),
}
CONTEXTS = (
    ('', ''),
    ('let pad=0;', ''),
    ('let pad=true;', ''),
    ('', 'Print(1);'),
    ('let pad=0;', 'Print(true);'),
)


def spans(src):
    stack = []
    result = []
    for i, char in enumerate(src):
        if char == '[':
            stack.append(i)
        elif char == ']':
            result.append((stack.pop(), i + 1))
    assert not stack
    return sorted(result)


def run():
    rows = {}
    for name, (body, eq, heads) in FAMILIES.items():
        for n, (before, after) in enumerate(CONTEXTS):
            src = f'fn Main(){{{before}{body}{after}}}'
            ds = spans(src)
            # The parent of [[],[]] comes first by byte start. The two
            # independent inner duties remain open.
            facts = dict(duties={f'd{i}': list(span) for i, span in enumerate(ds)},
                         compatible_equalities=[[f'd{a}', f'd{b}'] for a, b in eq],
                         published_heads=[f'd{i}' for i in heads])
            rows[f'{name}:{n}'] = dict(source=src, facts=facts,
                                       derived=derive(facts))
    answers = oracle_batch({k: v['source'] for k, v in rows.items()})
    for key, row in rows.items():
        ans = answers[key]
        row['oracle'] = (None if ans.get('unmodeled') or ans.get('no_fijado')
                         else sorted((d['code'], *d['primary']) for d in ans['diagnostics']
                                     if d['code'] == 'NX-E0103'))
        row['exact'] = row['oracle'] is not None and row['derived'] == row['oracle']
    out = dict(schema='c4-r40-variants-v1', exact=sum(x['exact'] for x in rows.values()),
               total=len(rows), rows=rows)
    Path(__file__).with_name('c4-r40-variants.json').write_text(
        json.dumps(out, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
    print(out['exact'], '/', out['total'])
    if out['exact'] != out['total']:
        raise SystemExit(1)


if __name__ == '__main__':
    run()
