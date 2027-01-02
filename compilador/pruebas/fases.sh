# fases.sh ab SHA PROG.n: un programa que dice cuánto tarda cada parte suya, hecho por C y por el generador, por turnos
R=$PWD; D=/tmp/datos; mkdir -p $D; grep -m1 "model name" /proc/cpuinfo 2>/dev/null || sysctl -n machdep.cpu.brand_string || lscpu | grep "Model name"
git worktree add -f /tmp/w1 $2 > /dev/null 2>&1; (cd /tmp/w1 && sed -i.bak 's/Machine()?, o.Debug)/Machine()?, true)/' compilador/nexo/toolchain.n && sh compilador/construir.sh > /tmp/w1.log 2>&1 || tail -5 /tmp/w1.log)
F=$R/compilador/pruebas/$3; A=
if [ "$3" = vistas.n ]; then F=/tmp/w1/compilador/medidas/velocidad/envios_vistas.n; A="$D/envios.csv --formato json --max-rechazos 200000 --registro error"
cat > /tmp/w1/compilador/pruebas/datos.n <<'N'
mod ayuda;
mod pares;
use std.cli;
fn Main() { pares.Shipments((cli.Args())[0], 8000000); }
N
(cd /tmp/w1/compilador && hecho/nexo run pruebas/datos.n $D/envios.csv); fi
for m in 0 1; do NEXO_PROPIO=$m /tmp/w1/compilador/hecho/nexo build $F -o $D/f$m || echo NO; done
if [ "$4" = sample ]; then
  for m in 0 1; do $D/f$m $A > /dev/null & p=$!; sample $p 7 1 -file $D/s$m > /dev/null 2>&1; kill $p 2>/dev/null; echo "SM === $m"; grep "(in f$m)" $D/s$m | cut -c1-3000 | head -80 | sed 's/^/SM /'; sed -n '/Sort by top/,$p' $D/s$m | head -20 | sed 's/^/SM /'; gzip -9c $D/f$m | base64 -b 300 | sed "s/^/B$m /"; done
  exit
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
