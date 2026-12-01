"""Per-site projection ablation of the frozen 49 mixed C4 sources."""
import json
import re
from pathlib import Path

from c4_r39_audit import check, oracle_batch

BASE = Path(__file__).parent
C3 = Path('C:/nexo-work/val/c4-r40-bin/c3.exe')
PR = re.compile(r'(?<=[A-Za-z0-9_])\[[0-9]\]')


def run():
    inventory = json.loads((BASE / 'c4-r40-site-inventory.json').read_text(encoding='utf-8'))
    cases = {x['id']: x['source'] for x in json.loads(
        (BASE / 'c4-constructor-cases.json').read_text(encoding='utf-8'))['rows']}
    variants = {}
    for row in inventory['sites49']:
        ident = row['id']
        src = cases[ident]
        ms = list(PR.finditer(src))
        if not ms:
            continue
        variants[ident + '|all'] = PR.sub('', src)
        if len(ms) > 1:
            for i, m in enumerate(ms):
                variants[f'{ident}|{i}'] = src[:m.start()] + src[m.end():]
    answers = oracle_batch(variants)
    rows = {}
    for key, src in variants.items():
        answer = answers[key]
        if answer.get('unmodeled') or answer.get('no_fijado'):
            rows[key] = dict(source=src, modeled=False)
            continue
        expected = {(d['code'], *d['primary']) for d in answer['diagnostics']}
        observed = set(check(C3, src))
        missing = sorted(x for x in expected - observed if x[0] != 'NX-E0103')
        extra = sorted(x for x in observed - expected if x[0] != 'NX-E0103')
        rows[key] = dict(source=src, modeled=True, missing_non103=missing,
                         extra_non103=extra, still_differs=bool(missing or extra))
    by_id = {}
    for key, row in rows.items():
        ident = key.split('|')[0]
        by_id.setdefault(ident, []).append(key)
    result = dict(schema='c4-r40-ablation-v1', variants=len(variants),
                  modeled=sum(x['modeled'] for x in rows.values()),
                  still_differ=sum(x.get('still_differs', False) for x in rows.values()),
                  by_id=by_id, rows=rows)
    (BASE / 'c4-r40-ablation.json').write_text(
        json.dumps(result, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
    print(result['variants'], result['modeled'], result['still_differ'])


if __name__ == '__main__':
    run()
