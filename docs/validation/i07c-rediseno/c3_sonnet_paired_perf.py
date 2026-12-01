import hashlib, json, statistics, sys
from pathlib import Path
sys.path.insert(0, 'C:/projects/Nexo-i07c-impl/docs/validation/i07c-rediseno')
import c2_perf_probe
c2 = Path('D:/nexo-work/luna-c2perf/candidate-perf12.exe')
c3 = Path(sys.argv[1])
out = Path('D:/nexo-work/sonnet-c3/paired-perf.json')
tmp = Path('D:/nexo-work/sonnet-c3/pp-case.n')
srcs = c2_perf_probe.sources()
srcs['reads8000'] = Path('D:/nexo-work/luna-c3/reads8000.n').read_bytes()
N = 7
report = {'c2_sha256': hashlib.sha256(c2.read_bytes()).hexdigest(), 'c3_sha256': hashlib.sha256(c3.read_bytes()).hexdigest(), 'pairs': N, 'cases': {}}
for name, src in srcs.items():
    tmp.write_bytes(src)
    vals = {'c2': [], 'c3': []}; ok = True
    for i in range(N):
        order = ('c2', 'c3') if i % 2 == 0 else ('c3', 'c2')
        r = {}
        for lab in order:
            r[lab] = c2_perf_probe.run(c2 if lab == 'c2' else c3, tmp, 300)
        same = all(r['c2'].get(k) == r['c3'].get(k) for k in ('exit', 'stdout_sha256', 'stderr_sha256')) and not r['c2'].get('timeout') and not r['c3'].get('timeout')
        ok &= same
        vals['c2'].append(r['c2']['seconds']); vals['c3'].append(r['c3']['seconds'])
    med = {k: statistics.median(v) for k, v in vals.items()}
    ratio = med['c3'] / med['c2']
    report['cases'][name] = {'bytes': len(src), 'sha256': hashlib.sha256(src).hexdigest(), 'c2_seconds': vals['c2'], 'c3_seconds': vals['c3'], 'medians': med, 'ratio': round(ratio, 4), 'ratio_of_min': round(min(vals['c3'])/min(vals['c2']), 4), 'bytes_identical_all_pairs': ok}
    print(name, len(src), med, round(ratio, 4), 'identical' if ok else 'DIFFERENT', flush=True)
    out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
