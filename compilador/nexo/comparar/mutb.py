import sys,os,re,random,json,subprocess,collections,concurrent.futures as cf,time
sys.path.insert(0,'/tmp/e'); from cmpir import compare
seed=int(sys.argv[1]); secs=float(sys.argv[2]); rnd=random.Random(seed); R='/home/claude/p/compilador'
ok=[f for f,k,_,_ in json.load(open('/tmp/e/todo.json')) if k in('igual','igual-malo')]
D='/tmp/e/m'; os.makedirs(D,exist_ok=True); tok=re.compile(r'//[^\n]*|"(?:\\.|[^"\\])*"|\w+|[^\s\w]')
texts={f:open('/home/claude/p/'+f,encoding='utf8').read() for f in ok}
texts={f:t for f,t in texts.items() if not re.search(r'^\s*(pub )?mod ',t,re.M) and len(t)<20000}
pool=list(texts); words=['view','edit','move','let','var','I64','String','List','return','0','1','self','x','T','&','?','.','(',')','from','Copy','None','Some']
KW=set('fn let var if else for in while return match pub use mod struct enum impl trait extend with view edit move copy true false and or not is value then break continue const comptime async await'.split())
def mutant(n):
    r=random.Random(seed*1000003+n); f=r.choice(pool); t=texts[f]; ms=[m for m in tok.finditer(t) if not m.group().startswith('//')]
    if len(ms)<8: return None
    caps=['view','edit','move','','copy']
    for _ in range(r.choice([1,1,2])):
        ms=[m for m in tok.finditer(t) if not m.group().startswith('//')]; k=r.randrange(6)
        def pick(p): 
            v=[m for m in ms if re.fullmatch(p,m.group())]; return r.choice(v) if v else None
        if k<=1:
            a=pick(r'[a-z_]\w*'); b=pick(r'[a-z_]\w*')
            if not a or not b or a.group() in KW or b.group() in KW: continue
            t=t[:a.start()]+b.group()+t[a.end():]
        elif k==2:
            a=pick(r'[A-Z]\w*'); b=pick(r'[A-Z]\w*')
            if not a: continue
            t=t[:a.start()]+b.group()+t[a.end():]
        elif k==3:
            a=pick('view|edit|move')
            if not a: continue
            t=t[:a.start()]+r.choice(caps)+t[a.end():]
        elif k==4:
            a=pick(r'let|var|\d+|true|false|==|<|\+')
            if not a: continue
            g=a.group(); t=t[:a.start()]+{'let':'var','var':'let','true':'1','false':'""'}.get(g,'"x"' if g.isdigit() else '-')+t[a.end():]
        else:
            # una sentencia de sitio, o quitada
            ls=t.split('\n'); c=[i for i,l in enumerate(ls) if l.strip().endswith(';')]
            if len(c)<2: continue
            i=r.choice(c); x=ls.pop(i)
            if r.random()<.6: ls.insert(r.choice(c),x)
            t='\n'.join(ls)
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
