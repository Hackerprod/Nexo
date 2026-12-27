import sys,os,re,random,subprocess,collections,time,concurrent.futures as cf
seed=int(sys.argv[1]); end=time.time()+float(sys.argv[2]); R='/home/claude/p/compilador'
fs=[l for l in subprocess.run(['git','ls-files','*.n'],cwd='/home/claude/p',capture_output=True,text=True).stdout.split('\n') if l and not l.startswith('compilador/std')]
T=[t for t in (open('/home/claude/p/'+f,encoding='utf8').read() for f in fs) if 60<len(t)<15000]; tok=re.compile(r'//[^\n]*|"(?:\\.|[^"\\])*"|\w+|[^\s\w]')
os.makedirs('/tmp/e/m',exist_ok=True)
def one(n):
    if time.time()>end: return
    r=random.Random(seed*7919+n); t=r.choice(T)
    # espacios, saltos y comentarios donde caigan, y comas o puntos y coma de más y de menos
    for _ in range(r.randint(1,12)):
        ms=list(tok.finditer(t)); m=r.choice(ms); k=r.randrange(7)
        if m.group().startswith('//'): continue
        if k<=2: t=t[:m.end()]+r.choice([' // nota\n','\n// nota\n','\n\n// a\n\n// b\n'])+t[m.end():]
        elif k==3: t=t[:m.end()]+r.choice(['\n','\n\n\n','  ','\r\n'])+t[m.end():]
        elif k==4: 
            c=[x for x in ms if x.group() in(';',',')]
            if c: x=r.choice(c); t=t[:x.start()]+r.choice(['',';',',',';;'])+t[x.end():]
        elif k==5: t=t.replace('    ','',r.randint(1,5))
        else:
            c=[x for x in ms if x.group() in('}',')',']')]
            if c: x=r.choice(c); t=t[:x.start()]+r.choice([',',';'])+t[x.start():]
    p=f'/tmp/e/m/f{seed}_{n}.n'; open(p,'w',encoding='utf8',newline='').write(t)
    a=subprocess.run(['/tmp/e/chk2','fmt',p],capture_output=True,timeout=30); b=subprocess.run([R+'/target/release/nexo','formato',p],capture_output=True,timeout=30)
    if a.returncode==0 and a.stdout==b.stdout: os.remove(p); return 'igual '+('error' if a.stdout.startswith(b'error ') else 'cambia' if a.stdout==b'cambia\n' else 'texto'),n
    return 'distinto',n
with cf.ThreadPoolExecutor(4) as ex: r=[x for x in ex.map(one,range(60000)) if x]
print(len(r),collections.Counter(x[0] for x in r),[x[1] for x in r if x[0]=='distinto'][:8])
