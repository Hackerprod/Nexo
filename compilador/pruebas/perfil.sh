# Dónde se va el tiempo de cada uno, por instrucción.
cd pruebas/.medidas/generador || exit 1
E="envios.csv --formato json --max-rechazos 20000 --registro error"
M=$(uname -m); [ "$M" = x86_64 ] && M=i386:x86-64
for x in *-propio.exe *-porc.exe; do
  case $x in envios_*) A=$E;; *MATMUL*) A="MATMUL.bin 512";; *STENCIL*) A="STENCIL.bin 2048 2048";; *LEV*) A="LEV.bin 10000 10000";; *kmp*) A="KMP.bin KMP.pat";; *bfs*) A=BFS.bin;; *radix*) A=RADIX.bin;; *MAP*) A=MAP.bin;; *CRC32*) A=CRC32.bin;; *RLE*) A=RLE.bin;; *) A=;; esac
  perf stat -r 5 -e cycles:u,instructions:u,branch-misses:u ./$x $A 2>&1 > /dev/null | grep -E "cycles|instr|branch|elapsed"
  for g in stall_frontend:u,stall_backend:u,l1i_cache_refill:u,l1d_cache_refill:u l2d_cache_refill:u,itlb_walk:u,dtlb_walk:u,l1d_tlb_refill:u stall_slot_frontend:u,stall_slot_backend:u,op_spec:u,op_retired:u ld_spec:u,st_spec:u,ldst_align_lat:u,cpu_cycles:u page-faults,cycles:k,instructions:k L1-dcache-load-misses:u,L1-icache-load-misses:u,dTLB-load-misses:u,iTLB-load-misses:u; do perf stat -r 3 -e $g ./$x $A 2>&1 > /dev/null | grep -E "[0-9] +[a-zA-Z0-9_-]+(:u|:k|faults)" | grep -v "not supp" | awk -v x=$x '{print "CUENTA",x,$1,$2}'; done
  perf record -q -F 20000 -e cycles:u -o p.data ./$x $A > /dev/null 2>&1
  echo "=== $x"
  perf script -i p.data -F ip,sym,dso --show-mmap-events 2>/dev/null > p.txt
  python3 - $x $M <<'P'
import sys,re,subprocess,collections
x,m=sys.argv[1:3]; c=collections.Counter(); base=None; other=collections.Counter(); n=0
maps=[]
for l in open('p.txt'):
    if 'PERF_RECORD_MMAP' in l:
        k=re.search(r'\[(0x[0-9a-f]+)\((0x[0-9a-f]+)\) @ (0x[0-9a-f]+|0) .*\]: \S+ (\S+)',l)
        if k: maps.append((int(k[1],16),int(k[2],16),int(k[3],16),k[4]))
        continue
    w=l.split()
    if not w: continue
    try: a=int(w[0],16)
    except ValueError: continue
    n+=1
    for s,z,o,f in maps:
        if s<=a<s+z:
            if f.endswith(x): c[a-s+o]+=1
            else: other[f.split('/')[-1]+' '+(w[1] if len(w)>1 else '')]+=1
            break
d={}
for l in subprocess.run(['objdump','-D','-b','binary','-m',m,'--no-show-raw-insn',x],capture_output=True,text=True).stdout.splitlines():
    k=re.match(r'^\s*([0-9a-f]+):\t(.*)$',l)
    if k: d[int(k[1],16)]=k[2]
print('muestras',n,'propias',sum(c.values()),other.most_common(6))
hot=sorted(a for a in c if c[a]>=n*0.004); show=set()
keys=sorted(d); import bisect
for a in hot:
    i=bisect.bisect_left(keys,a)
    for j in range(max(0,i-3),min(len(keys),i+4)): show.add(keys[j])
last=None
for a in sorted(show):
    if last is not None and a-last>8 and keys[bisect.bisect_left(keys,a)-1]!=last: print('   --')
    last=a; print('%5.2f %x %s'%(100*c[a]/n,a,d[a][:70]))
P
done
