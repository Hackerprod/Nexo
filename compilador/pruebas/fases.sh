# fases.sh ab SHA PROG.n: un programa que dice cuánto tarda cada parte suya, hecho por C y por el generador, por turnos
R=$PWD; D=/tmp/datos; mkdir -p $D; grep -m1 "model name" /proc/cpuinfo 2>/dev/null || sysctl -n machdep.cpu.brand_string || lscpu | grep "Model name"
git worktree add -f /tmp/w1 $2 > /dev/null 2>&1; (cd /tmp/w1 && sed -i.bak 's/Machine()?, o.Debug)/Machine()?, true)/' compilador/nexo/toolchain.n && sh compilador/construir.sh > /tmp/w1.log 2>&1 || tail -5 /tmp/w1.log)
for m in 0 1; do NEXO_PROPIO=$m /tmp/w1/compilador/hecho/nexo build $R/compilador/pruebas/$3 -o $D/f$m || echo NO; done
if [ "$4" = sample ]; then
  for m in 0 1; do $D/f$m > /dev/null & p=$!; sample $p 6 1 -file $D/s$m > /dev/null 2>&1; kill $p 2>/dev/null; echo "SM === $m"; grep "(in f$m)" $D/s$m | sed 's/^[^0-9]*//; s/\[0x[0-9a-f,x.]*\]//' | cut -c1-1500 | head -60 | sed 's/^/SM /'; sed -n '/Sort by top/,$p' $D/s$m | head -20 | sed 's/^/SM /'; done
  otool -tV $D/f1 | awk '/^[^ 0-9].*:$/{on=($0 ~ /Main|append|i64|slice|cut|Montar|Partir|Words|signed|realloc/)} on' | head -2500 | sed 's/^/DD /'; exit
fi
python3 - <<'P'
import subprocess,re
R=[{},{}]
for i in range(25):
    for m in ((0,1) if i%2 else (1,0)):
        t=subprocess.run(['/tmp/datos/f%d'%m],capture_output=True,text=True).stdout
        for k,v in re.findall(r'^FASE (\S+) (\d+)',t,re.M): R[m].setdefault(k,[]).append(int(v)/1e6)
for k in R[0]:
    a=sorted(R[0][k][1:] )[12]; b=sorted(R[1][k][1:])[12]
    print('FA %-14s C %8.2f  propio %8.2f  C/p %.3f'%(k,a,b,a/b),flush=True)
P
