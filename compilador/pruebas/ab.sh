# ab.sh ab SHA,SHA… PROG,PROG…: los mismos programas con dos versiones del generador, por turnos en la misma máquina
case "$3" in *.n) exec bash compilador/pruebas/fases.sh "$@";; esac
grep -m1 "model name" /proc/cpuinfo 2>/dev/null || sysctl -n machdep.cpu.brand_string 2>/dev/null || lscpu | grep "Model name"
R=$PWD; D=/tmp/datos; mkdir -p $D; i=0; V=porc,clang; export LC_ALL=C; [ "$(uname)" = Darwin ] && V=porc
for s in $(echo $2 | tr , ' '); do i=$((i+1)); git worktree add -f /tmp/w$i $s > /dev/null 2>&1; (cd /tmp/w$i && sed -i.bak 's/Machine()?, o.Debug)/Machine()?, true)/' compilador/nexo/toolchain.n && sh compilador/construir.sh > /tmp/w$i.log 2>&1 || tail -5 /tmp/w$i.log) & V=$V,v$i; done; wait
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
  for k in $(echo $V | tr , ' '); do w=${k#v}; m=1; cc=; [ $k = porc ] && { w=1; m=0; }; [ $k = clang ] && { w=1; m=0; cc="NEXO_CC=clang"; }; env $cc NEXO_PROPIO=$m /tmp/w$w/compilador/hecho/nexo build $F -o $D/$p.$k > /dev/null 2>&1 || echo "no construye $p $k"; done
  if [ "$4" = perf ] && [ "$(uname)" = Darwin ]; then
    clang -O2 -w -dynamiclib -o $D/pcs.dylib $R/compilador/pruebas/pcs.c
    for k in $(echo $V | tr , ' '); do w=${k#v}; m=1; [ $k = porc ] && { w=1; m=0; }; NEXO_PROPIO=$m /tmp/w$w/compilador/hecho/nexo build --no-hot $F -o $D/$p.$k.s > /dev/null 2>&1
      for i in $(seq 1 25); do PCS=$D/pcs.$i DYLD_INSERT_LIBRARIES=$D/pcs.dylib $D/$p.$k.s $A > /dev/null 2>&1; done
      python3 - $D $p $k <<'P'
import struct,sys,collections
d,p,k=sys.argv[1:]; c=collections.Counter(); N=0; out=0
for i in range(1,26):
    b=open('%s/pcs.%d'%(d,i),'rb').read(); n,base=struct.unpack('<QQ',b[:16]); n=min(n,len(b)//8-2)
    for x in struct.unpack('<%dQ'%n,b[16:16+8*n]):
        N+=1
        if 0<=x-base<1<<26: c[x-base]+=1
        else: out+=1
print('PC ===',p,k,N,'fuera',out)
for x,v in c.most_common(700): print('PC',k,'%x'%x,v)
P
      gzip -9c $D/$p.$k.s | base64 -b 300 | sed "s/^/Y$k /"
    done; continue
  fi
  if [ "$4" = perf ]; then
    which perf > /dev/null && perf --version > /dev/null 2>&1 || sudo apt-get install -y -q linux-tools-$(uname -r) linux-tools-common > /dev/null 2>&1; sudo sysctl -w kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0 > /dev/null
    for k in $(echo $V | tr , ' '); do w=${k#v}; m=1; cc=; [ $k = porc ] && { w=1; m=0; }; [ $k = clang ] && { w=1; m=0; cc="NEXO_CC=clang"; }; env $cc NEXO_PROPIO=$m /tmp/w$w/compilador/hecho/nexo build --no-hot $F -o $D/$p.$k.s > /dev/null 2>&1
      perf record -q -F 15000 -e cycles:u -o $D/p.data $D/$p.$k.s $A > /dev/null 2>&1; echo "PF === $p $k"; perf report -i $D/p.data --stdio --sort symbol 2>/dev/null | grep "%" | head -22 | sed 's/^/PF /'
      perf annotate -i $D/p.data --stdio -l 2>/dev/null > /dev/null; perf script -i $D/p.data -F ip,sym 2>/dev/null | awk '{c[$1" "$2]++; n++} END{for(k in c) if(c[k]>n*0.003) printf "PF  %.2f %s\n",100*c[k]/n,k}' | sort -k3,3 -k2,2 ; objdump -d --no-show-raw-insn $D/$p.$k.s | sed 's/^/OD '$p.$k' /' | gzip -9 | base64 -w 200 | sed 's/^/Z'$k' /'
    done; continue
  fi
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
