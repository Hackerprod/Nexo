# ab.sh ab SHA,SHA… PROG,PROG…: los mismos programas con dos versiones del generador, por turnos en la misma máquina
grep -m1 "model name" /proc/cpuinfo || lscpu | grep "Model name"
R=$PWD; D=/tmp/datos; mkdir -p $D; i=0; V=porc
for s in $(echo $2 | tr , ' '); do i=$((i+1)); git worktree add -f /tmp/w$i $s > /dev/null 2>&1; (cd /tmp/w$i && sh compilador/construir.sh > /tmp/w$i.log 2>&1 || tail -5 /tmp/w$i.log) & V=$V,v$i; done; wait
cat > /tmp/w1/compilador/pruebas/datos.n <<'N'
mod ayuda;
mod pares;
use std.cli;
fn Main() { pares.Shipments((cli.Args())[0], 1000000); }
N
cd /tmp/w1/compilador; hecho/nexo run pruebas/datos.n $D/envios.csv; B=/tmp/w1/compilador/medidas/velocidad
python3 - $D <<'P'
import random,sys
d=sys.argv[1]; r=random.Random(5)
open(d+'/r.bin','wb').write(r.randbytes(16<<20))
n=300000
import array
a=array.array('I',(r.randrange(n) for _ in range(n*8))); open(d+'/BFS.bin','wb').write(a.tobytes())
P
head -c 524288 $D/r.bin > $D/MATMUL.bin; head -c 4194304 $D/r.bin > $D/STENCIL.bin; head -c 20000 $D/r.bin | tr '\0-\377' 'ACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGT' > $D/LEV.bin; head -c 12000000 $D/r.bin > $D/RADIX.bin
E="$D/envios.csv --formato json --max-rechazos 20000 --registro error"
for p in $(echo $3 | tr , ' '); do
  case $p in envios) F=/tmp/w1/compilador/ejemplos/validacion/envios/main.n; A=$E;; envios_vistas) F=$B/$p.n; A=$E;; MATMUL) F=$B/bateria/g1/$p/main.n; A="$D/MATMUL.bin 512";; STENCIL) F=$B/bateria/g1/$p/main.n; A="$D/STENCIL.bin 2048 2048";; LEV) F=$B/bateria/g1/$p/main.n; A="$D/LEV.bin 10000 10000";; bfs) F=$B/bateria/g2/$p/main.n; A=$D/BFS.bin;; radix) F=$B/bateria/g2/$p/main.n; A=$D/RADIX.bin;; CRC32|RLE) F=$B/bateria/g3/$p/main.n; A=$D/r.bin;; *) F=$B/$p.n; A=;; esac
  for k in $(echo $V | tr , ' '); do w=${k#v}; m=1; [ $k = porc ] && { w=1; m=0; }; NEXO_PROPIO=$m /tmp/w$w/compilador/hecho/nexo build $F -o $D/$p.$k > /dev/null 2>&1 || echo "no construye $p $k"; done
  python3 - $D $p $V $A <<'P'
import os,sys
d,p,V=sys.argv[1:4]; a=sys.argv[4:]; V=V.split(','); R={k:[] for k in V}
def run(x):
    q=os.fork()
    if q==0:
        n=os.open('/dev/null',os.O_WRONLY); os.dup2(n,1); os.dup2(n,2); os.execv(x,[x]+a)
    _,s,r=os.wait4(q,0); return (r.ru_utime+r.ru_stime)*1e3,s
bad=''
for i in range(23):
    for k in (V if i%2 else V[::-1]):
        t,s=run('%s/%s.%s'%(d,p,k)); R[k].append(t); bad+=('' if s==0 else ' %s=%d'%(k,s)) if i==0 else ''
m={k:sorted(R[k][1:])[11] for k in V}
print('AB %-14s'%p,*('%s %.1f (%.3f)'%(k,m[k],m['porc']/m[k]) for k in V),bad,flush=True)
P
done
