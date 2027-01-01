# Dónde se va el tiempo de cada uno, por instrucción.
cd pruebas/.medidas/generador || exit 1
E="envios.csv --formato json --max-rechazos 20000 --registro error"
for x in *-propio.exe *-porc.exe; do
  case $x in envios_*) A=$E;; *MATMUL*) A="MATMUL.bin 512";; *STENCIL*) A="STENCIL.bin 2048 2048";; *LEV*) A="LEV.bin 10000 10000";; *kmp*) A="KMP.bin KMP.pat";; *bfs*) A=BFS.bin;; *radix*) A=RADIX.bin;; *MAP*) A=MAP.bin;; *CRC32*) A=CRC32.bin;; *RLE*) A=RLE.bin;; *) A=;; esac
  ev=cpu-clock; perf stat -e cycles true > /dev/null 2>&1 && perf stat -e cycles true 2>&1 | grep -q "not supported" || ev=cycles
  perf stat -e cycles,instructions,branch-misses ./$x $A 2>&1 > /dev/null | grep -E "cycles|instr|branch|elapsed"
  perf record -q -F 8000 -e $ev -o p.data ./$x $A > /dev/null 2>&1
  echo "=== $x ($ev)"
  perf report -i p.data --stdio --percent-limit 1.5 2>/dev/null | grep "%" | head -14
  perf annotate -i p.data --stdio --no-source 2>/dev/null | awk '$1+0>=0.45' | head -130
done
