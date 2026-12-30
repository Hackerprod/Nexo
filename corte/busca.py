# ¿Quién tiene abierto cada copia?
import os,sys,time
end=time.time()+20
seen={}
while time.time()<end:
    for p in os.listdir('/proc'):
        if not p.isdigit(): continue
        try:
            for f in os.listdir(f'/proc/{p}/fd'):
                try: t=os.readlink(f'/proc/{p}/fd/{f}')
                except OSError: continue
                if '/copia' in t:
                    k=(open(f'/proc/{p}/comm').read().strip(),t); seen[k]=seen.get(k,0)+1
        except OSError: pass
for k,v in sorted(seen.items(),key=lambda x:-x[1])[:20]: print(v,k)
