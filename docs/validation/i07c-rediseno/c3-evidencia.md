# I07c C3 reducido — evidencia de porte (implementador: Sonnet)

Fecha: 2026-11-30. Rama `i07c-rediseno-impl`, base `f668043` (C2 perf, validada por D/D').
Referencia validada: `origin/i07c-rediseno-c3-ref` @ `4e6e2ba` (cierre
`docs/correcciones/I07c-C3-reducido-cierre.md`). Binarios, logs y JSON
completos en `D:\nexo-work\sonnet-c3\` (el JSON del gate cruzado, con 151.188
clases por fila, no se versiona; SHA-256 `7a93a69a83b0aaf92c7b9203e5beea493aca3fbe9c3d36d7a4bb9d7146eafd64`).

## Qué se porta y qué no

Alcance: registro pasivo de unión R1 + H1 heredada de C2 + vista D5 (no-op
observable). NO se porta G1/G2/G3/G4 (ramas `c3-g1g2-ref`, `c3-r2-candidate`
rechazadas); defecto conocido declarado.

Verificación por blob contra `4e6e2ba` (todos los ficheros del índice coinciden
bit a bit con la referencia; `git diff f668043 4e6e2ba -- src tests scripts`
solo toca estos cinco ficheros):

| Fichero | blob Git | SHA-256 |
|---|---|---|
| `src/check/types.rs` | `c263dcda0767680ce76534d7de3b3b7806089a24` | `7f2c485ea5b93cc725d4902b4b8ba4b1261d0a186bd6b20c9a0f3c1fc149dafe` |
| `scripts/i07c_c0_span_audit.py` | `326df5b5adc0605d1d7e3c0c117c76acc2e1842f` | `46116022a14f5c518fa4c89bb901545da3319b99badcdce6f79974075b53bbe6` |
| `tests/i07c_c3_d5.rs` (nuevo, 1 test) | `181c2e2a4d3c2764f184f4a2d200a2dcb99777c6` | `a13099eb06ec518b9d5bc5324c32a20a7322c2feada6f9e2895487aec8cd1da3` |
| `tests/suite.rs` (+2 líneas de registro) | `28526d0d379c802b0be71996d80cc878f378feb9` | `aaf88a159529869ae68c4f5d57103167d708b563e7185ba61cd138c7c79e1a52` |
| `tests/i07c_deferred_constraints.rs` (+99, solo altas: 4 tests, 1 `#[ignore]`) | `7099d5c857bad5d710ba8e2fb713ddfd61a84d95` | `f4504d5c0cdcd164890271361d7d536dac18d6cdad9b931beccf2293474e570a` |

Corrección frente al árbol preparado por Luna: faltaban los 4 tests nuevos de
`tests/i07c_deferred_constraints.rs` de la referencia (por eso Luna medía
2.230/2.232 y la referencia 2.233/2.235); se importaron del blob de `4e6e2ba`
(ninguna línea existente editada: `git diff` sin líneas eliminadas). Además se
importan los runners C3/D5 y evidencias pequeñas de la referencia
(`c3_*.py`, `ifjoinrecord*`, `c3-c87-*.json`, etc.).

## Puertas (repetidas por C, no copiadas de A/B)

| Puerta | Resultado |
|---|---|
| `sh scripts/validate.sh` (heavy-lock, `CARGO_TARGET_DIR=D:/nexo-work/target-luna-c0`) | exit 0; debug 2.233/2.233, release 2.235/2.235 (74/75 omitidos); fmt y clippy `-D warnings` incluidos; log `D:\nexo-work\sonnet-c3\validate.log` |
| Pila 65 KiB (`f5-stack65.py`) | `option_match126` 5/5 y `result_match126` 5/5, exit 0 |
| `/MAP` (`f5-frame-sizes.py`) | `drive` + `resume_non_match` = 58.824 B sobre 66.560 B: margen +7.736 B (requisito >= +1.000 B); exe SHA-256 `7066cf4b69ec1e7c14550be062163d6477c05700b592f4b5f0cc3e10852b0829`, MAP SHA-256 `e57ee9d9ff49443c6955d444a4ea9eb7632966b91d8f7f1b3d449599aa0ddb23` (rustc 1.99.1, perfil test con debuginfo, `--lib --no-run`) |
| `owned_rows_gate.py --commit C1` | 3/74, 0/45, 0/13, F06 = main, 0 fallos |
| `owned_rows_gate.py --commit C2` | 8/74, 0/45, 2/13, F06 = main, 0 fallos |
| `c2_discriminator_gate.py` | 34 casos de perfil, 0 fallos |
| D5 dirigido (`c3_d5_directed.py`) | 103 comprobados, 0 fallos |
| H1 C2 vs C3 (`c3_h1_compare.py`) | 10/10: C2 == C3 == R1; main menos C3 solo E0103 |
| Gate cruzado D12 (`c3_candidate_gate_parallel.py`, `--previous` C2-PERF) | 20 corpus, 151.188 filas; A = D = A-unmodeled = H-divergent = 0; clases OK 62.755 / C 16.678 / U 71.753 / H 2; mapa de clases por fila == C2-PERF fila a fila; únicos fallos: las 15 D6 `match` (5,7,37,57,59,62,65,67,68,69,71,72,78,79,102), declaradas como defecto conocido (idénticas a C2) |
| Identidad byte a byte C2-PERF vs C3 (`c2_perf_identity.py --mode corpus`) | 151.188 filas / 145.049 únicas: 0 diferencias de código de salida/stdout/stderr |
| `verify_r9_contract.py` | `R6 contract structure OK` |

## Rendimiento D14 (C3 / C2-PERF, release, intercalado, mismos bytes)

Criterio: <= 1,10 por patrón. Medianas de pares intercalados (orden alternado),
salida idéntica (código, stdout y stderr SHA-256) en TODOS los pares de todos
los patrones. C2-PERF = `candidate-perf12.exe` (SHA `27cad58a…eec7`), C3 = `nexo-release.exe`
(SHA `46a12abb…f8e5`). Ejecución 1: 7 pares por patrón
(`c3-sonnet-perf-run1.json`, script `c3_sonnet_paired_perf.py`).

| Patrón | bytes | mediana C2 s | mediana C3 s | C3/C2 | razón de mínimos |
|---|---|---|---|---|---|
| `worst_327` | 327 | 0,931 | 0,948 | 1,0183 | 1,0088 |
| `reduced_148` | 148 | 0,452 | 0,456 | 1,0088 | 1,0137 |
| `mock_4000` | 116707 | 0,207 | 0,225 | 1,0870 | 1,0253 |
| `qr_800` | 9629 | 0,780 | 0,799 | 1,0244 | 0,9627 |
| `qr_1600` | 19229 | 2,726 | 3,140 | 1,1519 | 0,9973 |
| `qr_3200` | 38429 | 11,827 | 12,056 | 1,0194 | 0,9855 |
| `some_empty_500` | 7537 | 0,133 | 0,132 | 0,9925 | 1,0424 |
| `some_empty_1000` | 15037 | 0,282 | 0,303 | 1,0745 | 1,0543 |
| `some_empty_2000` | 30037 | 0,664 | 0,672 | 1,0120 | 1,0129 |
| `some_empty_4000` | 60037 | 1,737 | 1,796 | 1,0340 | 0,9877 |
| `reads8000` | 302936 | 88,258 | 88,223 | 0,9996 | 0,9276 |

Aviso `qr_1600` (1,15 en la ejecución 1) resuelto por repetición: en esa
serie los tiempos de C2 caen de 3,2 a 2,6 s a mitad de serie (deriva de la
máquina; valores crudos en el JSON). Con 11 pares (`c3-sonnet-perf-run2.json`,
máquina cargada por otra sesión): 0,9383; con 25 pares
(`c3-sonnet-perf-run3.json`): 1,0217. Razón de mínimos 0,997 / 1,036. NO es
estable por encima de 1,10; el patrón de 8.000 lecturas da 0,9996.

`mock_4000` (0,2 s absolutos, ruido de arranque): 1,087 (7 pares), 1,120 (11
pares, máquina cargada), 1,104 (25 pares; medianas 0,240 vs 0,265 s, 25 ms).
La mediana de razones por par es 1,044, la razón de medias 1,047 y la de
mínimos 1,033 (25 pares); el exceso sobre 1,10 de las medianas de grupo es de
una décima de 25 ms y depende de la carga. Se declara no estable (< 1,10 por
razón por par/medias/mínimos), pero queda anotado para el revisor.

## Defecto conocido declarado (sin parche C3)

Las 15 filas D6 `match` y las cinco T5-array (1089, 1217, 1373, 1421, 1559)
fallan como en C2 (dependen de G1–G4). G1/G2/G3/G4 y proyecciones quedan fuera
de I07c según `I07c-C3-reducido-cierre.md`. Nada de eso se arregla aquí.

### 16.º defecto conocido (test `#[ignore]`)

`tests/i07c_deferred_constraints.rs` recibe 4 tests nuevos, no 3; el cuarto,
`invalid_if_condition_does_not_lend_branch_type_to_outer_union`, está
`#[ignore = "C4: ..."]`. Fuente: `(if true then (if 1 then true else false) else 2)`.
main, C2 y C3 emiten E0102 más una E1303 extra de la unión exterior; el test exige
solo E0102. No es regresión (idéntico en main y C2) y está ligado a G1/G2, ya
declarado fuera de I07c. Es un defecto conocido adicional a las 15 filas D6.

Recuento exacto de lo que añade C3 (`git diff f668043..877832e -- tests`): 5
`#[test]` en total y 1 `#[ignore]`: `tests/i07c_c3_d5.rs` (fichero nuevo) 1 `#[test]`;
`tests/i07c_deferred_constraints.rs` 4 `#[test]`, de ellos 1 `#[ignore]`;
`tests/suite.rs` solo +2 líneas de registro (0 tests). Las cifras 2.233/2.235
de nextest cuentan los ejecutados; el ignorado se omite.

Nota sobre D5: la vista sirve a toda rama cuyo valor sea un `if` (`if` o `match`),
no solo a brazos de `match`, y D5 es un NO-OP observable en C3 (controles de
conservación).

