#!/bin/sh
# comparar.sh lista.txt [prueba]: los dos volcados de cada archivo, a la vez.
d=$(mktemp -d); p=${2:-/tmp/e/prueba}; r=$(dirname "$0")/referencia/target/release/referencia
for m in tokens arbol; do
  "$r" $m "$1" "$d/r.$m" & "$p" $m "$1" "$d/n.$m" & wait
  if cmp -s "$d/r.$m" "$d/n.$m"; then echo "$m: iguales, $(wc -c < "$d/r.$m") bytes"; else echo "$m: distintos"; diff "$d/r.$m" "$d/n.$m" | grep -c '^<'; diff "$d/r.$m" "$d/n.$m" | cut -c1-400 | head -${3:-12}; fi
done
