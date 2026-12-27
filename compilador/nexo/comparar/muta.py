import sys,os,re,random,json,subprocess,collections,concurrent.futures as cf,time
sys.path.insert(0,'/tmp/e'); from cmpir import compare
seed=int(sys.argv[1]); secs=float(sys.argv[2]); rnd=random.Random(seed); R='/home/claude/p/compilador'
ok=[f for f,k,_,_ in json.load(open('/tmp/e/todo.json')) if k in('igual','igual-malo')]
D='/tmp/e/m'; os.makedirs(D,exist_ok=True); tok=re.compile(r'//[^\n]*|"(?:\\.|[^"\\])*"|\w+|[^\s\w]')
texts={f:open('/home/claude/p/'+f,encoding='utf8').read() for f in ok}
texts={f:t for f,t in texts.items() if not re.search(r'^\s*(pub )?mod ',t,re.M) and len(t)<20000}
pool=list(texts); words=['view','edit','move','let','var','I64','String','List','return','0','1','self','x','T','&','?','.','(',')','from','Copy','None','Some']
def mutant(n):
    r=random.Random(seed*1000003+n); f=r.choice(pool); t=texts[f]; ms=[m for m in tok.finditer(t) if not m.group().startswith('//')]
    if len(ms)<8: return None
    for _ in range(r.choice([1,1,1,2])):
        ms=[m for m in tok.finditer(t) if not m.group().startswith('//')]; i=r.randrange(len(ms)-1); a=ms[i]; k=r.randrange(5)
        if k==0: t=t[:a.start()]+t[a.end():]
        elif k==1: t=t[:a.start()]+r.choice(ms).group()+t[a.end():]
        elif k==2: b=ms[i+1]; t=t[:a.start()]+b.group()+t[a.end():b.start()]+a.group()+t[b.end():]
        elif k==3: t=t[:a.start()]+r.choice(words)+t[a.end():]
        else:
            ids=[m for m in ms if re.match(r'[a-zA-Z_]\w*$',m.group())]
            if not ids: continue
            a=r.choice(ids); t=t[:a.start()]+r.choice(ids).group()+t[a.end():]
    return f,t
end=time.time()+secs
def one(n):
    if time.time()>end: return None
    m=mutant(n)
    if not m: return None
    p=f'{D}/{seed}_{n}.n'; open(p,'w',encoding='utf8').write(m[1]); a=p+'x'; b=p+'r'; code=''
    try:
        with open(a,'w') as o: q=subprocess.run(['/tmp/e/chk',R+'/std',p],stdout=o,stderr=subprocess.PIPE,timeout=20)
        with open(b,'w') as o: w=subprocess.run([R+'/target/release/nexo','volcar',p],stdout=o,stderr=subprocess.PIPE,timeout=20)
        if w.returncode: k='rust-cae'
        elif q.returncode: k='cae'
        else:
            s,d,bad,miss,ea,eb,fa=compare(a,b); k='fuera' if fa else 'ir' if d or miss else 'errores' if set(ea)!=set(eb) else 'igual'
            if eb: code=eb[0].split(' ')[2]
    except subprocess.TimeoutExpired: k='tiempo'
    if k in('igual','fuera'):
        for x in(p,a,b): os.remove(x)
    return n,k,m[0],code
with cf.ThreadPoolExecutor(4) as ex: res=[r for r in ex.map(one,range(40000)) if r]
print(len(res),collections.Counter(r[1] for r in res)); codes=collections.Counter(r[3] for r in res if r[1]=='igual'); print(len(codes),'códigos',codes.most_common(60))
for r in [r for r in res if r[1] not in('igual','fuera')][:40]: print(r[:3])
