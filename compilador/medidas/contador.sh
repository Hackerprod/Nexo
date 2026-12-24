#!/bin/sh
# Lo que costaría contar con atómicos lo que comparten varias copias (D09). Con un solo hilo Nexo no los usa.
# sh medidas/contador.sh [nexo]
set -e
nexo=${1:-nexo}; aqui=$(dirname "$0"); dir=$(mktemp -d); trap 'rm -r "$dir"' EXIT
"$nexo" build "$aqui/versiones.n" --emit-c -o "$dir/v.c"
cc -O2 -DNDEBUG -w -o "$dir/normal" "$dir/v.c" -lm -lpthread
cc -O2 -DNDEBUG -w -DNX_ATOMIC -o "$dir/atomico" "$dir/v.c" -lm -lpthread
for que in normal atomico normal atomico; do echo "== $que"; "$dir/$que"; done
