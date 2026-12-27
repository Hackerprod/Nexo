import sys,os,subprocess,concurrent.futures as cf,collections,re,json
sys.path.insert(0,'/tmp/e'); from cmpir import compare
R='/home/claude/p/compilador'; std=R+'/std'; os.makedirs('/tmp/e/o',exist_ok=True)
files=[l for l in subprocess.run(['git','ls-files','*.n'],cwd='/home/claude/p',capture_output=True,text=True).stdout.split('\n') if l and not l.startswith('compilador/nexo/') and not l.startswith('compilador/std/')]
def one(t):
    i,f=t; p='/home/claude/p/'+f; q=os.path.dirname(p)
    while len(q)>len('/home/claude/p/compilador'):
        if os.path.exists(q+'/nexo.toml'): return f,'paquete','',i
        q=os.path.dirname(q)
    a=f'/tmp/e/o/{i}.nx'; b=f'/tmp/e/o/{i}.rs'
    try:
        with open(a,'w') as o: r=subprocess.run(['/tmp/e/chk',std,p],stdout=o,stderr=subprocess.PIPE,timeout=60)
        if r.returncode: return f,'cae',r.stderr.decode()[-200:],i
        with open(b,'w') as o: q=subprocess.run([R+'/target/release/nexo','volcar',p],stdout=o,stderr=subprocess.PIPE,timeout=60)
        if q.returncode: return f,'rust',q.stderr.decode()[-200:],i
    except subprocess.TimeoutExpired: return f,'tiempo','',i
    s,d,bad,miss,ea,eb,fa=compare(a,b)
    if fa: k='fuera'
    elif d or miss: k='ir'
    elif set(ea)!=set(eb): k='errores'
    else: k='igual' if not eb else 'igual-malo'
    return f,k,(s,d,len(miss),len(set(ea)),len(set(eb)),fa[:1]),i
with cf.ThreadPoolExecutor(4) as ex: res=list(ex.map(one,enumerate(files)))
json.dump(res,open('/tmp/e/todo.json','w'))
print(len(files),collections.Counter(r[1] for r in res)); print('funciones',sum(r[2][0] for r in res if isinstance(r[2],tuple)),'distintas',sum(r[2][1] for r in res if isinstance(r[2],tuple)))
for r in res:
    if r[1] in('cae','tiempo','rust'): print(r[3],r[0],r[1],r[2][-120:])
print(collections.Counter(re.sub(r'`.*?`','`…`',r[2][5][0].split(' ',2)[2]) for r in res if r[1]=='fuera').most_common(12))
