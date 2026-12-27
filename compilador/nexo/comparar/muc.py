import sys,os,re,random,subprocess,collections,time,concurrent.futures as cf
end=time.time()+float(sys.argv[1]); R='/home/claude/p/compilador'
fs=[l for l in subprocess.run(['git','ls-files','*.n'],cwd='/home/claude/p',capture_output=True,text=True).stdout.split('\n') if l]
W=re.compile(r' with (\{[^{}]*\}|[a-z_]+(, [a-z_]+)*)(?=[ ;>,)])')
T=[t for t in (open('/home/claude/p/'+f,encoding='utf8').read() for f in fs) if len(t)<40000 and (W.search(t) or 'Future<' in t)]
def one(n):
    if time.time()>end: return
    r=random.Random(n); t=r.choice(T); ms=list(W.finditer(t))
    for m in sorted(r.sample(ms,min(len(ms),r.randint(1,6))),key=lambda m:-m.start()):
        x=m.group(); ops=re.findall(r'(\w+\([^()]*\))',x)
        if len(ops)>1 and r.random()<.6: x=' with { '+', '.join(o for o in ops if r.random()<.5)+' }' ; x='' if x==' with {  }' else x
        else: x=''
        t=t[:m.start()]+x+t[m.end():]
    if r.random()<.3: t=re.sub(r'\((Future<[^()]*>)\)',r'\1',t)
    p=f'/tmp/e/m/c{n}.n'; open(p,'w',encoding='utf8',newline='').write(t)
    a=subprocess.run(['/tmp/e/chk2','contratos',p],capture_output=True,timeout=30); b=subprocess.run([R+'/target/release/nexo','contratos',p],capture_output=True,timeout=30)
    if a.returncode==0 and a.stdout==b.stdout: os.remove(p); return 'error' if a.stdout.startswith(b'error ') else 'nada' if a.stdout[:-1]==t.encode() else 'añade',n
    return 'distinto',n
with cf.ThreadPoolExecutor(3) as ex: r=[x for x in ex.map(one,range(60000)) if x]
print(len(T),len(r),collections.Counter(x[0] for x in r),[x[1] for x in r if x[0]=='distinto'][:8])
