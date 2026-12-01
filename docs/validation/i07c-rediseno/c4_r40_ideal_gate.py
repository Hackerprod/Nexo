"""Counterfactual C4 gate. The oracle labels sites; it never supplies diagnostics.

raw removes every C3 E0103 absent from the oracle. guarded removes one only
when an actual C3 non-E0103 diagnostic remains, or the oracle accepts. This
is a safety experiment, not a C4 implementation or an oracle-derived rule.
"""
import ast
import hashlib
import json
import random
from pathlib import Path

from c4_r39_audit import check, oracle_batch
from c4_safety_sweep import source, b39_sources


H = Path('C:/nexo-work/val/b40-h')
MAIN = Path('C:/nexo-work/val/c4-r40-bin/main.exe')
C3 = Path('C:/nexo-work/val/c4-r40-bin/c3.exe')


def b_sources(file, variable):
    tree = ast.parse((H / file).read_text(encoding='utf-8'))
    env = {}
    def value(node):
        if isinstance(node, ast.Constant):
            return node.value
        if isinstance(node, ast.Name):
            return env[node.id]
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
            return value(node.left) + value(node.right)
        if isinstance(node, ast.Tuple):
            return tuple(value(x) for x in node.elts)
        if isinstance(node, ast.List):
            return [value(x) for x in node.elts]
        if isinstance(node, ast.Dict):
            return {value(k): value(v) for k, v in zip(node.keys, node.values)}
        raise ValueError(ast.dump(node))
    for node in tree.body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            try:
                env[node.targets[0].id] = value(node.value)
            except (KeyError, ValueError):
                pass
    values = env[variable]
    return [x[0] if isinstance(x, tuple) else x for x in values.values()]


def freeze_external_sources():
    """One-time copy of B's sources so the published gate is standalone."""
    rows = []
    for group, sources in (
        ('b39', b39_sources(Path('C:/nexo-work/val/b39-h'))),
        ('b40-safety', b_sources('safety30.py', 'S')),
        ('b40-recursive', b_sources('rec.py', 'P')),
    ):
        rows.extend(dict(group=group, source=src) for src in sources)
    result = dict(schema='c4-r40-extra-sources-v1', counts={
        group: sum(x['group'] == group for x in rows) for group in ('b39', 'b40-safety', 'b40-recursive')},
        sources=rows)
    Path(__file__).with_name('c4-r40-extra-sources.json').write_text(
        json.dumps(result, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
    return result['counts']


def run():
    rng = random.Random(391188)
    generated = [source(rng, i) for i in range(30000)]
    frozen = json.loads(Path(__file__).with_name('c4-r40-extra-sources.json').read_text(encoding='utf-8'))
    extras = [x['source'] for x in frozen['sources']]
    all_sources = list(dict.fromkeys(generated + extras))
    counts = dict(total=len(all_sources), modeled=0, unmodeled=0,
                  main_rejected=0, raw_accept_oracle_reject=0,
                  guarded_accept_oracle_reject=0, raw_accept_oracle_accept=0,
                  guarded_retained=0, main_c3_mismatch=0)
    hazardous = []
    for start in range(0, len(all_sources), 500):
        batch = {str(i): all_sources[i] for i in range(start, min(start + 500, len(all_sources)))}
        answers = oracle_batch(batch)
        for key, src in batch.items():
            answer = answers[key]
            modeled = not answer.get('unmodeled') and not answer.get('no_fijado')
            counts['modeled' if modeled else 'unmodeled'] += 1
            main = check(MAIN, src)
            c3 = check(C3, src)
            counts['main_c3_mismatch'] += main != c3
            if not main:
                continue
            counts['main_rejected'] += 1
            if not modeled:
                continue
            oracle = {(d['code'], *d['primary']) for d in answer['diagnostics']}
            raw = [x for x in c3 if x[0] != 'NX-E0103' or x in oracle]
            # An emitted conflict, not an expected-but-missing conflict, licenses
            # the counterfactual E0103 withdrawal. Otherwise retain C3.
            compensator = any(x[0] != 'NX-E0103' for x in raw)
            guarded = raw if compensator or not oracle else c3
            if raw != guarded:
                counts['guarded_retained'] += 1
            if not raw and oracle:
                counts['raw_accept_oracle_reject'] += 1
                if len(hazardous) < 100:
                    hazardous.append(dict(index=int(key), source=src, c3=c3, oracle=sorted(oracle)))
            if not raw and not oracle:
                counts['raw_accept_oracle_accept'] += 1
            if not guarded and oracle:
                counts['guarded_accept_oracle_reject'] += 1
        print(f'{min(start+500,len(all_sources))}/{len(all_sources)}', flush=True)
    result = dict(schema='c4-r40-ideal-counterfactual-v1', seed=391188,
                  source_sha256=hashlib.sha256('\n'.join(all_sources).encode()).hexdigest(),
                  main_sha256=hashlib.sha256(MAIN.read_bytes()).hexdigest(),
                  c3_sha256=hashlib.sha256(C3.read_bytes()).hexdigest(),
                  counts=counts, hazardous=hazardous)
    out = Path(__file__).with_name('c4-r40-ideal-gate.json')
    out.write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(counts), flush=True)
    if counts['guarded_accept_oracle_reject']:
        raise SystemExit(1)


if __name__ == '__main__':
    run()
    # The small causal census shares this lock acquisition with the sweep.
    import c4_r40_ablation
    c4_r40_ablation.run()
