# mutar.py lista.txt carpeta cuántas semilla: programas estropeados, repetibles.
import random, sys, os, re
names = [l.strip() for l in open(sys.argv[1])]
out, n = sys.argv[2], int(sys.argv[3])
r = random.Random(int(sys.argv[4]))
os.makedirs(out, exist_ok=True)
src = [s for s in (open(x, encoding='utf-8').read() for x in names) if len(s) < 6000]
bits = ['{', '}', '(', ')', '[', ']', '<', '>', ',', ';', ':', '"', '.', '..', '..<', '=>', '->', '=', '+=', '?', '@', '&&', '|', '|x|', "'a'", '#', '^', 'ñ', 'é', '€', '\\q', '{{', '}}', '-', '>=', '<<', '_',
        ' if ', ' then ', ' else ', ' match ', ' fn ', ' let ', ' var ', ' edit ', ' move ', ' view ', ' value: ', ' with ', ' pub ', ' async ', ' gen ', ' await ', ' struct ', ' enum ', ' dyn ', ' self ', ' retains(', ' from(', ' region ', '1_0', '0x1', '5u8', '1e3', '99999999999999999999', '1.5', '//', '\n', '\u00a0', '"""', '@json(skip)', '@test(', '@storage(']
tok = re.compile(r'\w+|[^\w\s]|\s+')
paths = []
for i in range(n):
    t = tok.findall(r.choice(src))
    for _ in range(r.choice([1, 1, 1, 2, 3])):
        k = r.randrange(len(t))
        op = r.randrange(5)
        if op == 0: del t[k]
        elif op == 1: t.insert(k, r.choice(bits))
        elif op == 2: t[k] = r.choice(bits)
        elif op == 3: j = r.randrange(len(t)); t[k], t[j] = t[j], t[k]
        else: t = t[:k] if r.random() < .3 else t[:k] + t[k:k + 3] + t[k:]
        if not t: t = ['fn']
    p = os.path.join(out, f'{i}.n')
    open(p, 'w', encoding='utf-8').write(''.join(t)); paths.append(p)
open(out + '.txt', 'w').write('\n'.join(paths) + '\n')
