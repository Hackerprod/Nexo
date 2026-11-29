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

## Hipótesis a medir

`capture_read_context` copia solo los componentes alcanzables de los dos
operandos, no el mapa global de lecturas. `finish_equality` recalcula el
cierre de dependencias tras publicaciones y recorre todos los
`read_contexts` para insertar en `invalidated_read_contexts`. Una búsqueda
de lectores de este último campo en `src/check/types.rs` encuentra solo
inicializaciones y escrituras. También hay clones completos de `Checker`
en tres rutas de `AtomicSnapshot`. La instrumentación temporal cuenta
componentes capturados, visitas de cierre, registros y lecturas barridos,
y entradas presentes durante esos clones. Solo esos contadores permiten
atribuir el coste de cada fuente; se retirarán antes del commit de código.
