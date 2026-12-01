"""B r40 homogeneous generator/fact extractor, copied for local reproduction.

The oracle is consulted only after derivation. No product code is modified.
"""
import sys, random, json, re
from pathlib import Path
from c4_r39_audit import oracle_batch
from c4_duty_reference import derive

def oracle(srcs):
    answers = oracle_batch(srcs)
    return {k: (sorted((d['code'], *d['primary']) for d in v['diagnostics'])
                if not (v.get('unmodeled') or v.get('no_fijado')) else ('UNMODELED',))
            for k, v in answers.items()}

rng = random.Random(4040)
V = ['q', 'r', 's']


def lit(d=0):
    if d >= 2 or rng.random() < 0.25:
        return '[]'
    n = rng.choice([1, 1, 2, 2, 3])
    es = []
    for _ in range(n):
        c = rng.random()
        es.append(rng.choice(V) if c < 0.55 else (rng.choice(['1', 'true']) if c < 0.75 else lit(d + 1)))
    return '[' + ','.join(es) + ']'


def gen():
    st = []
    for v in V:
        st.append('var %s=%s;' % (v, lit() if rng.random() < 0.3 else '[]'))
    for _ in range(rng.choice([1, 2, 2, 3])):
        st.append('%s=%s;' % (rng.choice(V), lit()))
    return 'fn Main(){' + ''.join(st) + '}'


def parse_lit(s, i):
    assert s[i] == '['
    j = i + 1
    kids = []
    while s[j] != ']':
        if s[j] == '[':
            k, j = parse_lit(s, j)
            kids.append(k)
        else:
            m = re.match(r'[a-z0-9]+', s[j:])
            w = m.group(0)
            j += len(w)
            kids.append(('var', w) if w in V else ('prim', 'int' if w == '1' else 'bool'))
        if s[j] == ',':
            j += 1
    return (i, j + 1, kids), j + 1


class T:
    def __init__(s, k, a=None):
        s.k = k
        s.a = a
        s.ref = None


ALL = []


def mk(k, a=None):
    t = T(k, a)
    ALL.append(t)
    return t


def find(t):
    while t.k == 'v' and t.ref is not None:
        t = t.ref
    return t


def occurs(v, t):
    t = find(t)
    return t is v or (t.k == 'arr' and occurs(v, t.a))


def unify(a, b):
    a = find(a)
    b = find(b)
    if a is b:
        return True
    if a.k == 'v':
        if occurs(a, b):
            return False
        a.ref = b
        return True
    if b.k == 'v':
        return unify(b, a)
    if a.k != b.k:
        return False
    if a.k == 'arr':
        return unify(a.a, b.a)
    return True


def atomic(a, b):
    snap = [(t, t.ref) for t in ALL]
    if unify(a, b):
        return True
    for t, r in snap:
        t.ref = r
    return False


def model(src):
    ALL.clear()
    duties = {}
    elem = {}
    events = []
    vt = {}
    vdecl = {}
    flag = {'hetero': False}

    def tlit(node, order):
        st, en, kids = node
        el = None
        for k in kids:
            if k[0] == 'var':
                ty = vt[k[1]]
            elif k[0] == 'prim':
                ty = mk(k[1])
            else:
                ty = tlit(k, order)
            if el is None:
                el = ty
            else:
                if not atomic(el, ty):
                    flag['hetero'] = True
        if el is None:
            el = mk('v')
        d = len(duties)
        duties[d] = [st, en]
        elem[d] = el
        order.append(d)
        return mk('arr', el)

    i = len('fn Main(){')
    while i < len(src) - 1:
        isvar = src.startswith('var ', i)
        if isvar:
            i += 4
        name = src[i]
        i += 2
        node, i = parse_lit(src, i)
        i += 1
        order = []
        ty = tlit(node, order)
        if isvar:
            vt[name] = ty
            vdecl[name] = order[-1]
        else:
            prev = vdecl[name]
            ok = atomic(vt[name], ty)
            if not ok:
                selfocc = name in re.findall(r'[qrs]', src[node[0]:node[1]])
                events.append((prev, selfocc))
            vdecl[name] = order[-1]
    return duties, elem, events, flag['hetero']


def verdict(src, rule):
    duties, elem, events, het = model(src)
    if het: return 'HET'
    heads = [d for d in duties if find(elem[d]).k != 'v']
    roots = {d: id(find(elem[d])) for d in duties}
    idn = {d: 'd%d' % d for d in duties}
    byroot = {}
    for d in duties:
        byroot.setdefault(roots[d], []).append(d)
    eqs = []
    for r, ds in byroot.items():
        for x in ds[1:]:
            eqs.append([idn[ds[0]], idn[x]])
    facts = dict(duties={idn[d]: duties[d] for d in duties}, compatible_equalities=eqs,
                 published_heads=[idn[d] for d in heads],
                 rejected_recursive_assignments=[dict(target=idn[t], rhs_self_occurrences=[idn[t]] if so else [])
                                                 for t, so in events])
    if rule == 'A':
        return derive(facts)
    exempt = set()
    for t, so in events:
        if not so:
            continue
        others = [d for d in duties if roots[d] == roots[t] and d != t and d not in heads and d not in exempt]
        if others:
            exempt.add(t)
    return sorted(('NX-E0103', *duties[d]) for d in duties if d not in heads and d not in exempt)


if __name__ == '__main__':
    N = int(sys.argv[1])
    srcs = {}
    while len(srcs) < N:
        s = gen()
        if s not in srcs.values():
            srcs['g%d' % len(srcs)] = s
    extra = {'V8': 'fn Main(){var r=[];var s=[];r=[s,r];s=[r,s];}',
             'V10': 'fn Main(){var r=[];var s=[];s=[r];r=[s,r];}',
             'V11': 'fn Main(){var r=[];var s=[];r=[s,r];r=[];}'}
    allsrc = {**srcs, **extra}
    o = oracle(allsrc)
    stat = {'A': [0, 0], 'alt': [0, 0]}
    bad = []
    unm = 0
    for k, s in allsrc.items():
        ora = o[k]
        if isinstance(ora, tuple):
            unm += 1
            continue
        O = sorted(('NX-E0103', a, b) for c, a, b in ora if c == 'NX-E0103')
        for rule in ('A', 'alt'):
            try:
                got = verdict(s, rule)
                if got == 'HET':
                    stat.setdefault('het', set()).add(k)
                    continue
            except Exception as e:
                got = ('EXC', str(e))
            stat[rule][1] += 1
            if got == O:
                stat[rule][0] += 1
            else:
                bad.append((rule, k, s, got, O))
    print('unmodeled', unm, stat)
    for b in bad[:40]:
        print(b)
    stat['het'] = len(stat.get('het', []))
    output = Path(__file__).with_name('c4-r40-refgen.json')
    output.write_text(json.dumps(dict(stat=stat, bad=bad), indent=1) + '\n', encoding='utf-8')
