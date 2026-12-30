#!/bin/bash
# La huella de lo que construye `hecho/nexo`, para comparar dos equipos: `ci.yml` con `iguales`. Desde `compilador/`.
set -eu
suma() { if command -v sha256sum > /dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }
rm -rf hecho/huellas; mkdir -p hecho/huellas
for f in hecho/nexo hecho/nexo.exe; do [ ! -f $f ] || echo "$(suma $f) nexo"; done
NEXO_INTERNO=1 hecho/nexo interno c nexo/main.n > hecho/huellas/nexo.c
echo "$(suma hecho/huellas/nexo.c) nexo.c"
export NEXO_CACHE=no
for p in calculo registros particulas servidor cache validacion/envios/main validacion/almacen/main; do
  n=$(echo $p | tr / -)
  hecho/nexo build --emit-c ejemplos/$p.n -o hecho/huellas/$n.c > /dev/null
  hecho/nexo build --no-hot ejemplos/$p.n -o hecho/huellas/$n.exe > /dev/null
  # En macOS, uno con símbolos apunta la hora y la carpeta de paso de lo que lo formó.
  mas=
  if [ "$(uname)" != Darwin ]; then
    mas=$n-debug.exe
    hecho/nexo build --no-hot --debug ejemplos/$p.n -o hecho/huellas/$mas > /dev/null
  fi
  for x in $n.c $n.exe $mas; do echo "$(suma hecho/huellas/$x) $x"; done
done
