import subprocess,resource,time,sys,statistics as S,os
R='/home/claude/p/compilador'; f=sys.argv[1]; n=int(sys.argv[2]); chk=sys.argv[3] if len(sys.argv)>3 else '/tmp/e/chk'
C={'nexo':['/tmp/e/chk2','fmt',f,'q'],'rust':[R+'/target/release/nexo','formato',f,'q']}; T={k:[] for k in C}; M={k:0 for k in C}
for i in range(n):
    for k in (list(C) if i%2 else list(C)[::-1]):
        t=time.perf_counter(); p=subprocess.Popen(C[k],stdout=subprocess.DEVNULL); _,st,ru=os.wait4(p.pid,0); T[k].append(time.perf_counter()-t); M[k]=max(M[k],ru.ru_maxrss)
        assert st==0,(k,st)
for k in C: v=sorted(T[k]); print(f"{k}: mediana {S.median(v)*1000:.1f} ms  p95 {v[min(len(v)-1,int(.95*len(v)))]*1000:.1f} ms  memoria {M[k]/1024:.0f} MB")
print('razón %.2f'%(S.median(T['nexo'])/S.median(T['rust'])))
