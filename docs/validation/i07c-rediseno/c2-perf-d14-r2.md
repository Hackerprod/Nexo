# C2 D14, segunda pasada de rendimiento (PERF-5)

Base C2 de Luna: `9d74beb`; primera optimización: `9f9a6d3` (PERF-3);
segunda optimización: `02657c7` (PERF-5). Ningún resultado de esta nota
constituye un veredicto B/D/D'.

## Reproductor y causa medida

`c2_perf_probe.py` genera exactamente el caso de Luna:
`fn Main(){var q=[];q[0]=MockOpen(1);` seguido de N copias de
`q=Some(q);q=[];` y `}`. Para N=4.000 son 60.037 bytes y SHA-256 de
fuente `c22872aa0ceb65d913b23ec7f9fdc359ecc9928a5f1973609fb5492a2f9b4214`.
También genera el ciclo `q=[r];r=[q];` × 800/1.600/3.200, las fuentes de
327/148 B y el caso MockOpen con 4.000 pares de bindings independientes.

Perfil temporal de PERF-3, con contadores insertados solo para medir y
retirados antes de PERF-5. La visita de miembros en
`published_component_closure` para N=500/1.000/2.000/4.000 creció hasta
aproximadamente 5/20/80/320 millones; los valores de N=2.000 y 4.000
fueron 79.927.953 y 319.855.953 al último bloque de 1.000 igualdades.
Los tiempos del binario
instrumentado fueron 0,493/1,899/7,729/33,523 s: exponente observado
aproximado 2,0. El binario PERF-3 sin instrumentar tardó 28,502 s para
N=4.000 frente a 1,943 s de main en la medición de Luna.
Una segunda pasada con el PERF-3 sin instrumentar, bajo la carga de la
comparación masiva, midió 0,588/2,303/7,811/36,909 s para
N=500/1.000/2.000/4.000 (main 0,142/0,281/0,854/1,734 s).
El exponente PERF-3 entre extremos es 1,99, frente a 1,20 de main
en esa pasada; todas las salidas son byte a byte iguales. Registro:
`c2-perf-d14-r2-perf3.json`. La carga compartida cambia los tiempos
absolutos, no la fuente ni el binario medido.

Los contadores de escaneo de `Waiting` y de componentes de sus
`ReadContext` quedaron en cero para los cuatro tamaños: se construía
el cierre completo para descubrir que no había testigo concreto. La
cantidad de registros vivos llegó a 498/998/1.998/3.998 en los puntos
de muestreo; ese crecimiento no implicó replay. En q/r ×800/1.600,
PERF-3 visitó 4.679.701/18.639.501 miembros al último bloque muestreado,
con cero escaneos `Waiting`. Las capturas de contexto y entradas de journal
son por igualdad; no explican los cientos de millones de visitas observadas.

PERF-5 mantiene un bit de presencia de testigo concreto por raíz del índice
de componentes publicados. Lo actualiza al publicar y al unir componentes.
Un positivo obsoleto solo activa el recorrido anterior; un componente sin
testigo no materializa el cierre. La regresión crea 64 alias sin concreto,
comprueba cero visitas y luego comprueba que un `I64` despierta al lector
pendiente. El test dirigido pasó con `nextest --profile default`.

Una instrumentación temporal adicional sobre PERF-5 contó las rutas que
quedaban sin medir. Se compiló en un worktree descartable; ninguna marca
`PERF` quedó en el commit de producto. En los siete programas instrumentados,
el SHA-256 de stdout fue idéntico al binario PERF-5 normal; stderr contiene
solo las marcas de medición. Registro íntegro:
`c2-perf-d14-r2-counters.json`.

| Fuente | Capturas / nodos | Entradas de journal | Conexiones publicadas | Pico de registros | Visitas de cierre / `AtomicEnd` / replay `Waiting` / comparaciones de contexto / reactivaciones |
|---|---:|---:|---:|---:|---:|
| Some/[] ×500 | 4.501 / 14.966 | 11.958 | 13.455 | 500 | 0 / 0 / 0 / 0 / 0 |
| Some/[] ×1.000 | 9.001 / 29.966 | 23.958 | 26.955 | 1.000 | 0 / 0 / 0 / 0 / 0 |
| Some/[] ×2.000 | 18.001 / 59.966 | 47.958 | 53.955 | 2.000 | 0 / 0 / 0 / 0 / 0 |
| Some/[] ×4.000 | 36.001 / 119.966 | 95.958 | 107.955 | 4.000 | 0 / 0 / 0 / 0 / 0 |
| q/r ×800 | 10.200 / 33.665 | 23.265 | 28.001 | 800 | 0 / 0 / 0 / 0 / 0 |
| q/r ×1.600 | 20.400 / 67.333 | 46.533 | 56.003 | 1.600 | 0 / 0 / 0 / 0 / 0 |
| q/r ×3.200 | 40.800 / 134.665 | 93.065 | 112.001 | 3.200 | 0 / 0 / 0 / 0 / 0 |

Las capturas, entradas de journal, conexiones y registros de pico duplican
aproximadamente al duplicar el tamaño de fuente. `AtomicEnd` no se ejecuta
en estos programas; por ello su recorrido de journal es cero. El journal
contabilizado pertenece a las igualdades ordinarias. El índice de PERF-5
evita las visitas de cierre en estos componentes sin testigo, mientras que
PERF-3 hacía ~320 millones para Some/[] ×4.000.

## Medición release

Una pasada en la máquina compartida, `check --profile f0-0003-b-v1
--format json`. Main release SHA-256 `585880cd`; PERF-5 release
`a08eeae2`. El informe completo, con SHA-256 de fuentes y salidas, es
`c2-perf-d14-r2-release.json`.

| Fuente | main, s | PERF-5, s | Factor | Salida byte a byte |
|---|---:|---:|---:|---|
| 327 B | 0,898 | 0,999 | 1,11× | igual |
| 148 B | 0,421 | 0,489 | 1,16× | igual |
| MockOpen + bindings independientes ×4.000 | 0,209 | 0,218 | 1,04× | igual |
| q/r ×800 | 0,644 | 0,747 | 1,16× | igual |
| q/r ×1.600 | 2,181 | 2,651 | 1,22× | igual |
| q/r ×3.200 | 8,245 | 10,202 | 1,24× | igual |
| Some/[] ×500 | 0,107 | 0,115 | 1,07× | igual |
| Some/[] ×1.000 | 0,229 | 0,252 | 1,10× | igual |
| Some/[] ×2.000 | 0,552 | 0,594 | 1,08× | igual |
| Some/[] ×4.000 | 1,549 | 1,603 | 1,03× | igual |

Entre los extremos Some/[], el exponente observado es 1,28 para main y
1,27 para PERF-5. En q/r ×800→3.200 es 1,84 para main y 1,89 para
PERF-5. Todos los patrones release medidos están por debajo de 3× main.

## Medición debug del caso de Luna

En un worktree separado de main `31d91db`, debug main y PERF-5 dieron,
para Some/[] ×500/1.000/2.000/4.000: main
0,536/1,331/3,327/9,073 s y PERF-5 0,708/1,816/4,064/10,815 s.
Salidas completas idénticas en cada tamaño; ningún timeout en esta serie.
El informe bruto está en `c2-perf-d14-r2-debug.json`.

## Puertas en curso

PERF-5 está publicado en `i07c-rediseno-c2-perf`, remoto verificado.
Owned C2 (8/74, 0/45, 2/13; F06=main) y 34 discriminadores pasaron en
release y debug. La primera ejecución de `validate.sh` no llegó a los
tests: Windows negó reemplazar el ejecutable release mientras lo usaba la
comparación de 151.188 filas; se repitió en un target aislado. La puerta
completa del commit `ea21d03` en worktree limpio terminó con 2.229/2.229
tests debug y 2.231/2.231 release, fmt, clippy `-D warnings` y las sondas
TYPES `option_match126`/`result_match126` a 65 KiB 5/5 cada una.
La identidad completa, el fuzz y el gate cruzado D12 siguen en curso.
No se declara PASS.

La conformidad RD del debug optimizado dio 152/152 pares `check`/`run`;
`verify_r9_contract.py` confirmó la estructura R6/R9. La medición aislada
`/MAP` del perfil test por defecto con debuginfo y rustc 1.99.1 dio
`drive` 27.584 B y `resume_non_match` 32.936 B: suma 60.520 B y margen
+6.040 B ante 66.560 B. SHA-256 del ejecutable/mapa:
`264978498433cf5aa8553f76efad65d56419e09e929280608aa132457540f11a` /
`d5388de6eb55d2fc74f9ad32859430324da2b82cffba70542ebdf587ec409de4`.
El worktree limpio y su target aislado evitaron la colisión de Windows.

La primera pasada de identidad de corpus compartió CPU con la puerta y el
arnés informó tres fallos al llegar a 70.000 pares, sin imprimir IDs ni
causas hasta el final. Se detuvo solo su PID propio. La repetición aislada de
los pares 60.000–70.000 dio 10.000/10.000 iguales; la primera pasada queda
**inconclusa**, no se contabiliza como evidencia verde. El arnés ahora
imprime cada fallo con sus filas inmediatamente. Una segunda pasada completa,
sin puerta concurrente, terminó **151.188/151.188 filas y 145.049/145.049
pares únicos, cero diferencias** de exit, stdout o stderr frente al binario
release C2 de Luna SHA-256 `5152b0db`. Informe:
`c2-perf-d14-r2-identity-corpus.json`. El SHA-256 del transcript de esa
pasada es `723ee266`; difiere del transcript anterior de PERF-3 porque el
arnés incorpora el ID de hilo al nombre temporal de fuente, y el campo
`file` de cada span imprime ese nombre. Se comprobó con dos rutas para la
misma fuente. Los dos informes usan el mismo binario de Luna, el mismo
universo congelado y cero diferencias por par.

`c2_perf_transfer.py` dejó el manifiesto
`c2-perf-d14-r2-derivation.json` y los reportes
`c2-perf-d14-r2-cross.json.gz` y `c2-perf-d14-r2-iteration.json.gz`,
derivados de los reportes PERF-3 por esa identidad completa. La
iteración histórica se ejecutó también directamente sobre PERF-5:
120 filas, cero miembros, C=46/U=74; el reporte directo comprimido
`c2-perf-d14-r2-iteration-direct.json.gz` tiene el mismo objeto JSON
que el derivado (serialización distinta).

La identidad release del fuzz variado terminó con 60.100 filas,
60.087 pares únicos y cero diferencias byte a byte frente a Luna:
`c2-perf-d14-r2-identity-varied.json`. B terminó con 18.000 filas,
17.850 pares únicos y también cero diferencias:
`c2-perf-d14-r2-identity-b.json`.

El sondeo D12 directo de 5.000 fuentes únicas dio 4.993 iguales y siete
mejoras, cero fallos duros y cero diferencias debug/release; su objeto JSON
coincide con v15f salvo los SHA-256 de los dos binarios candidatos. Informe
`c2-perf-d14-r2-survey.json`. Los fuzz grandes D12 siguen en curso.

El fuzz variado D12 directo terminó: 60.100 filas, 60.087 únicas,
60.005 iguales, 95 mejoras, cero fallos duros y cero diferencias
debug/release. El objeto JSON completo coincide con v15f salvo los SHA-256
de los binarios candidatos; informe `c2-perf-d14-r2-varied.json`.
La batería B D12 directa terminó con 18.000 casos, 17.850 fuentes únicas,
18.000 `same`, cero fallos duros y cero diferencias debug/release; informe
`c2-perf-d14-r2-b.json`. Ambos informes completos coinciden con v15f salvo
los SHA-256 de los candidatos.

`c2_perf_cross_gate.py` pasó con 151.188 filas/20 corpus, cero fallos,
clases OK 62.755/C 16.678/U 71.753/H 2 y A/D/A-unmodeled cero,
tomando cross transferido por identidad completa, iteración directa y
sondeo, variado y B ejecutados directamente. Informe
`c2-perf-d14-r2-cross-gate.json`. La transferencia se limita a cross;
el historial y los fuzz tienen reproducción directa adicional.

## Puerta final del commit de evidencia

En worktree limpio de `9f1539f`, `sh scripts/validate.sh` terminó con exit 0:
fmt, clippy `-D warnings`, 2.229/2.229 tests debug, 2.231/2.231 release,
y `option_match126`/`result_match126` a 65 KiB 5/5 cada una. Log bruto
comprimido en `c2-perf-d14-r2-validate.log.gz`; SHA-256 del log
descomprimido
`57df26af355e94277170ab7842e1201371c6d917102d1449eec338e50b5ca0d6`.
El blob Git de `scripts/validate.sh` tiene SHA-256
`3b53e7a6b1e79984dcbca82d6a8b519fd30d7df6d90c5d8eb56d862e0984fd02`,
idéntico a `origin/main`. El worktree usó `CARGO_TARGET_DIR` aislado en D:
y `CARGO_BUILD_JOBS=4` bajo el cerrojo `i07c-rediseno`.
