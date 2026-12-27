import subprocess,collections,concurrent.futures as cf,sys
R='/home/claude/p/compilador'
files=[l for l in subprocess.run(['git','ls-files','*.n'],cwd='/home/claude/p',capture_output=True,text=True).stdout.split('\n') if l]
def one(f):
    p='/home/claude/p/'+f
    a=subprocess.run(['/tmp/e/chk2','contratos',p],capture_output=True,timeout=60); b=subprocess.run([R+'/target/release/nexo','contratos',p],capture_output=True,timeout=60)
    if a.returncode: return f,'cae '+a.stderr.decode()[-100:]
    k='error' if b.stdout.startswith(b'error ') else 'texto'
    if a.stdout==b.stdout: return f,'igual '+k
    A=a.stdout.decode(errors='replace').split('\n');B=b.stdout.decode(errors='replace').split('\n')
    d=next(((x,y) for x,y in zip(A+['']*len(B),B+['']*len(A)) if x!=y),('','')); return f,'distinto',d[0][:150],d[1][:150]
with cf.ThreadPoolExecutor(4) as ex: r=list(ex.map(one,files))
print(len(r),collections.Counter(x[1] for x in r))
for x in [x for x in r if not x[1].startswith('igual')][:12]: print(x)
