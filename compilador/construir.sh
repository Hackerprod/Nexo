#!/bin/sh
# Construye `nexo` en Linux y macOS. Solo hace falta un compilador de C. Queda en `hecho/nexo`.
#
#   sh construir.sh             tarda un par de minutos: el compilador de C lo optimiza entero
#   sh construir.sh --rapido    sin optimizar, en segundos: para probar un cambio
#   sh construir.sh --semilla   además, guarda el resultado como semilla
#
# La semilla es este mismo compilador, de la última versión, ya pasado a C. Hace el de este código, y ese se hace a sí mismo: así lo que queda está escrito
# por el código de aquí y no por el de la semilla. `CC` elige el compilador de C, y `NEXO_REVISION` dice la revisión si no hay Git.
set -eu
cd "$(dirname "$0")"
rapido=
semilla=
for a in "$@"; do
  case $a in
    --rapido) rapido=--debug ;;
    --semilla) semilla=1 ;;
    *) echo "uso: sh construir.sh [--rapido] [--semilla]" >&2; exit 2 ;;
  esac
done
if [ -z "${CC:-}" ]; then
  for c in clang gcc cc; do
    if command -v $c > /dev/null 2>&1; then CC=$c; break; fi
  done
fi
if [ -z "${CC:-}" ]; then echo "No encuentro un compilador de C: instala clang o gcc, o di cuál con CC=…" >&2; exit 1; fi
mkdir -p hecho
export NEXO_INTERNO=1 NEXO_STD="$PWD/std" NEXO_RT="$PWD/rt"
echo "1 de 3: la semilla, con $CC"
gzip -dc semilla/nexo.c.gz > hecho/semilla.c
$CC -std=gnu11 -O0 -w -fno-strict-aliasing -ffp-contract=off hecho/semilla.c -o hecho/semilla -pthread -lm -ldl
echo "2 de 3: el de este código"
hecho/semilla build --debug --no-hot nexo/main.n -o hecho/etapa
echo "3 de 3: otra vez, con él mismo"
hecho/etapa build $rapido --no-hot nexo/main.n -o hecho/nexo
if [ -n "$semilla" ]; then
  hecho/nexo interno c nexo/main.n | gzip -9n > semilla/nexo.c.gz
fi
rm -f hecho/semilla.c hecho/semilla hecho/etapa
unset NEXO_INTERNO NEXO_STD NEXO_RT
hecho/nexo version --verbose
