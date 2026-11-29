# C2 D14: perfil y rendimiento

Base `9d74beb` (`origin/i07c-rediseno-impl`); rama de trabajo
`i07c-rediseno-c2-perf`. El reproductor portátil es `c2_perf_probe.py`.
Ejecuta `check --profile f0-0003-b-v1 --format json`, compara código de
salida y bytes completos de stdout/stderr, y termina cada invocación a los
300 segundos.

## Línea base, sin cambio de solver

Medición en la máquina compartida mientras `rd-d-c2` usaba el cerrojo para
`validate.sh`. Los tiempos de pared son orientativos; las seis fuentes y
binarios están identificados por SHA-256 en `c2-perf-d14-baseline.json`.

| Fuente | main release | C2 release | Igualdad de bytes |
|---|---:|---:|---|
| 327 B | 1,025 s | 5,582 s | Sí |
| 148 B | 0,489 s | 1,730 s | Sí |
| `MockOpen` + 4.000 pares | 0,241 s | 0,245 s | Sí |
| `q=[r];r=[q];` × 800 | 0,695 s | 22,260 s | Sí |
| `q=[r];r=[q];` × 1.600 | 2,673 s | 110,444 s | Sí |
| `q=[r];r=[q];` × 3.200 | 14,476 s | >300 s | No evaluable por timeout |

De 800 a 1.600 pares, main crece 3,85× (exponente 1,94) y C2
crece 4,96× (exponente 2,31). A 3.200, C2 excede 300 s; el exponente
de ese tramo no puede calcularse con la medición censurada.

## Atribución por contadores

Sobre el binario release de `9d74beb`, una instrumentación temporal contó
operaciones en `capture_read_context`, `published_component_closure`, el
barrido de igualdades anteriores, el barrido de lecturas y los clones de
`Checker` por `AtomicSnapshot`. Se retiró antes de compilar el cambio.

| Fuente | Capturas / nodos visitados | Visitas del cierre | Registros anteriores | Lecturas barridas | Clones |
|---|---:|---:|---:|---:|---:|
| 148 B | 1.747 / 60.315 | 22.865.566 | 1.874 | 8.701 | 0 |
| 327 B | 3.967 / 114.986 | 80.695.392 | 8.330 | 38.272 | 0 |
| ciclo × 800 | 10.405 / 41.614 | 103.876.876 | 2.883.605 | 19.214.398 | 0 |
| ciclo × 1.600 | 20.805 / 83.214 | 415.113.676 | 11.527.205 | 76.828.798 | 0 |

Al duplicar el ciclo, capturas y nodos visitados crecen 2×; las tres
rutas de publicación crecen 4×. El cierre reexplora aristas ya publicadas:
es el mayor recuento. `ReadContext` no copia el mapa global por igualdad;
los clones de `Checker` no participan en estos cuatro repros. El barrido
de `read_contexts` solo insertaba en `invalidated_read_contexts`, campo
sin lector en producción ni en tests.

## Optimización mecánica

Cada igualdad publicada une los componentes que leyó o escribió en un
índice de conjuntos disjuntos con unión por tamaño. El cierre consulta sus
miembros, en vez de recorrer todas las igualdades publicadas en cada
consulta. Solo se calcula un cierre si existe un registro de igualdad
anterior. Si ningún miembro conectado tiene un tipo concreto, no puede
llenarse ninguna solución pendiente y se omite el barrido de registros.
El índice se modifica solo al publicar; un `AtomicSnapshot` clona también
el índice y conserva la reversión. La regresión nueva limita el trabajo
del cierre al número de miembros pese a cientos de aristas repetidas.
Con unión por tamaño, cada miembro cambia de conjunto como máximo
`O(log V)` veces para `V` componentes publicados; una consulta enumera
`O(V)` miembros, independientemente del número de aristas históricas.
En el ciclo medido hay `O(n)` publicaciones y componentes, de modo que
esta ruta queda acotada por `O(n²)` en los tamaños del repro, igual que
la curva observada de `main`.

La primera variante con índice, antes de omitir el barrido sin testigo
concreto, dio 47,260 s para el ciclo × 3.200, frente a 10,779 s de main;
seguía fuera de D14. La variante completa dio:

| Fuente | main release | C2 optimizado | C2/main | Bytes idénticos |
|---|---:|---:|---:|---|
| 327 B | 1,666 s | 1,778 s | 1,07× | Sí |
| 148 B | 0,764 s | 0,899 s | 1,18× | Sí |
| `MockOpen` + 4.000 pares | 0,376 s | 0,398 s | 1,06× | Sí |
| ciclo × 800 | 1,031 s | 1,907 s | 1,85× | Sí |
| ciclo × 1.600 | 4,094 s | 6,670 s | 1,63× | Sí |
| ciclo × 3.200 | 13,006 s | 27,881 s | 2,14× | Sí |

Con la variante completa, los factores de duplicación de C2 son 3,50× y
4,18× (exponentes 1,81 y 2,06); main da 3,97× y 3,18× en la misma
pasada. No se observa crecimiento asintótico peor que main en los tamaños
medidos. La tabla es una pasada de pared en máquina compartida, con timeout
de 300 s, no un microbenchmark aislado. Fuentes, binarios, exits y hashes
de salida están en `c2-perf-d14-optimized.json`.

## Puertas completadas sobre la variante optimizada

`sh scripts/validate.sh` terminó verde con `rustc 1.99.1`: formato,
Clippy `-D warnings`, 2.228/2.228 pruebas ejecutables debug y
2.230/2.230 release. El incremento de una prueba por perfil es la
regresión de trabajo del cierre. Las sondas de pila a 65 KiB dieron
5/5 tanto para `option_match126` como para `result_match126`.
`verify_r9_contract.py` conservó la estructura R6/R9, y la
verificación RD del binario debug dio 152/152 pares `check`/`run`.

La puerta release de 20 corpus y 151.188 filas terminó sin fallos:
62.755 OK, 71.753 U, 16.678 C y 2 H; cero A, D o A-unmodeled.
`class_by_row` y el resto del informe coinciden exactamente con el
congelado v15f salvo el SHA-256 del binario candidato. La iteración
histórica conservó 120 filas y cero miembros; el sondeo de 5.000
programas únicos conservó 4.993 iguales y siete mejoras, sin fallos.
El fuzz B cubrió 18.000 casos y 17.850 pares únicos, con el informe
idéntico al congelado salvo los SHA-256 de los ejecutables.

Las puertas owned C2 debug y release dieron cada una 8/74 dirigidos,
0/45 de matriz y 2/13 congelados, con cero fallos y F06 idéntico a
main. Los 34 pares discriminadores dieron cero fallos en ambos
perfiles. La comparación adicional de bytes completos con el C2 de
Luna sobre B cubrió 18.000 filas y 17.850 pares únicos: cero
diferencias de código de salida, stdout y stderr.

La comparación byte a byte de los 20 corpus ejecutó 151.188 filas y
145.049 pares `(perfil, fuente)` distintos contra el binario release
de Luna (`5152b0db`) y el optimizado (`f3bc1270`): cero diferencias
de código de salida, stdout o stderr. El SHA-256 del transcript es
`fbfe11690bf459a2c196981e7749bd7209113d9c40c19cf61113fad389e88763`.

La medición `/MAP` del perfil test con debuginfo y `rustc 1.99.1`
registró `drive` = 27.584 B y `resume_non_match` = 32.936 B; suma
60.520 B y margen +6.040 B ante 66.560 B. El par ejecutable/mapa
midió SHA-256 `e2e23fc1d9ea4ca7edcd6f08042a21c91504684efbd35df83ac2506528d4ca50`
y `8db25137088005b04de4713c7108620b6532e718118458195430665e869d4743`.

El fuzz variado D12 completó 60.100 casos (60.087 fuentes únicas),
60.005 salidas iguales y 95 mejoras, con cero fallos duros. Su informe
es idéntico al congelado v15f salvo los SHA-256 de los dos binarios
candidatos. Los informes completos, incluidos el cross comprimido y
la iteración comprimida, están junto a esta nota bajo el prefijo
`c2-perf-d14-`. `c2_perf_probe.py` reproduce los seis patrones con
timeout de 300 s; `c2_perf_identity.py` compara bytes con Luna y
`c2_perf_cross_gate.py` coteja los informes con v15f.

La comparación byte a byte del variado terminó con 60.100 filas y
60.087 pares únicos, cero diferencias; SHA-256 del transcript
`41ff4c0b5bb1632ca72e268a701a6f4c7bb733b5d5ee8ab0e5f9cc0658046330`.
El overlay `c2_perf_cross_gate.py` sobre los informes publicados dio
`complete=true`, 151.188 filas, cero fallos, cero miembros históricos
y cero A/D/A-unmodeled. Su salida es `c2-perf-d14-cross-gate.json`.
Los tres informes de identidad comparan código de salida y bytes
completos de stdout/stderr contra el mismo binario C2 de Luna
(`5152b0db`) y el candidato optimizado (`f3bc1270`); ninguno
encontró diferencias.
Los SHA-256 de los ocho informes en el overlay se comprobaron contra
sus blobs del índice de Git, para evitar la conversión CRLF de Windows.
