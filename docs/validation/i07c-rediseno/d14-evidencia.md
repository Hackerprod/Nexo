# I07c D14-lecturas: evidencia de la optimización mecánica (implementador: Sonnet)

Fecha: 2026-12-01. Rama `i07c-rediseno-d14`, base C3 reducido `877832e`
(`origin/i07c-rediseno-impl`, no movida). Diseño: A,
`docs/correcciones/I07c-D14-lecturas-analisis.md` y
`docs/validation/i07c-rediseno/d14-read-tables.md` de `origin/i07c-rediseno-c3-perf-ref` @ `7e2784d`;
condiciones obligatorias de B r42 (`PASS CONDICIONADO`). Binarios, logs y JSON completos en
`D:\nexo-work\sonnet-d14\`.

## Qué se cambia (solo `src/check/types.rs` y `Cargo.toml`)

Etapa 1 (`6784658`): `finish_equality` ya no materializa `published_component_closure` ni
recorre `has_concrete`. `fill_waiting_readers` (`#[inline(never)]`) decide la pertenencia de
un slot comparando su raíz publicada (`published_root_of`) con las raíces publicadas de
`changed`; `has_concrete` era redundante porque un slot solo se rellena desde la raíz de tipo
concreta de su propio componente (un positivo obsoleto de `published_concrete_roots` solo
añadía un barrido sin efecto). La puerta previa (`records > 1` e indicador de raíz concreta)
se conserva tal cual, de modo que el estado interno no cambia ni cuando una mutación
concreta ocurre fuera de una igualdad.

Etapa 2: índice `PendingReaders` en `InferenceGraph`: `grupo publicado -> clave de clase de
tipo -> [(registro, componente)]`. Incluye los slots LISTOS (raíz de tipo ya concreta) y los
pendientes no listos.

- Registro diferido: al inicio de un evento se registran los registros `Waiting` creados desde
  el último evento (todos anteriores al registro actual). Un slot no se registra si
  `entry.concrete` o ya tiene solución.
- Evento: solo se examinan los buckets de las raíces publicadas de `changed`. Las claves cuya
  clase se ha fusionado se re-clavan a la raíz actual y los buckets se unen pequeño a grande;
  los buckets de clase concreta se rellenan y se dan de baja (cada slot se rellena una vez).
- `compatible_later_edges` recibe el `id` del evento en el que el registro obtiene su primer
  relleno: misma semántica que C3 (el slot listo espera al primer evento que toca su
  componente publicado).
- Uniones publicadas (`connect_published_components`): `merge_groups(large, small)` mueve los
  buckets del grupo pequeño al grande (pequeño a grande por número de buckets).
- `drain` (`equality_records.clear()`) y el inicio de cada pasada de función (los nodos de
  tipo se reinician) reinician el índice; se re-registra de forma diferida desde los
  registros, así que no hay estado obsoleto aunque una salida temprana omita el `drain`.
- `Checker::clone` copia el índice (es campo de `InferenceGraph`); la restauración de
  `AtomicEnd(Checker)` lo restaura.
- No se llama a `charge_solver` ni se toca `solver_steps`; no se asigna `EqualityId` ni
  `OccurrenceId`; no hay iteración ordenada observable (el resultado es un conjunto).

Diferencias entre el análisis de A y el de B (se sigue a B): `has_concrete` se elimina sin
sustituirlo por el indicador; el índice incluye los slots listos y no solo los pendientes
(B r42 §3); el comentario «positivo obsoleto => barrido completo» de PERF-5 desaparece
porque el indicador ya no activa ningún barrido.

## Verificación (todo repetido por C, no copiado de A/B)

Binarios (SHA-256): C3 `877832e` release `3b1b64a8…47b0`; candidato release (compilado
en `43f8ecf`, el mismo código de producción) `3d1403cd…e982`; candidato final del commit
publicado (`d14-final.exe`) `9e9f878e…edce` (difiere solo por los cambios `cfg(test)`/lint
posteriores; se repitió la identidad sobre él, ver más abajo); `main` `31d91db`
`main-31d91db.exe`.

### 1. Identidad de salida (código, stdout, stderr)

| Prueba | Resultado |
|---|---|
| 20 corpus, 151.188 filas / 145.049 pares únicos, release C3 vs candidato (`c2_perf_identity.py --mode corpus`) | 0 diferencias; transcript `d123e5b7…e11c` (`d14-identity-corpus.json`) |
| Fuente propia 62.000 únicas (`d14_fuzz.py`, SHA de filas `f466d796…2cce`), release | 0 diferencias (`d14-fuzz-release.json`); códigos de salida 0/1/2 = 146/61.852/2 |
| La misma muestra, 4.000 filas, DEBUG | 0 diferencias (`d14-fuzz-debug.json`) |
| Compilación de verificación `--features d14-verify` (vía lenta comparada en cada evento y en cada drain), 62.000 filas release | 0 diferencias, sin pánico (`d14-fuzz-verify-release.json`) |
| Ídem, 4.000 filas debug | 0 diferencias (`d14-fuzz-verify-debug.json`) |
| `solver_steps` | no hay llamada a `charge_solver` ni escritura de `solver_steps` en el código nuevo; la familia de cuota `f0-0002-b-test-types-32-v2` (L-1/L/L+1 con NX-E0003 en 1/7 de las filas del generador) coincide byte a byte |

El generador mezcla: uniones de componentes por lecturas, `if` que falla y revierte, asignaciones
posteriores, ciclos q/r, `Some(q)`, proyecciones, cadenas de uniones, bucles `for`, cuota baja
y 1/10 de filas con `Some(Some(..))` que clonan el `Checker` con lectores pendientes.

### 2. Comparación del estado interno (la salida no detecta un índice erróneo)

`Completion.solutions` y `compatible_later_edges` solo se escriben en producción, así que se
añadió una vía de verificación sin coste en release (`#[cfg(any(test, feature = "d14-verify"))]`):

- `shadow_fill_waiting_readers` ejecuta la vía lenta anterior (cierre `published_component_closure`
  + `has_concrete` + barrido de registros) sobre su propio `shadow_completions`, y
  `verify_against_shadow` compara por registro `solutions` y `compatible_later_edges` tras CADA
  evento; `verify_pending_index` comprueba en cada `drain` que todo slot sin resolver de los
  registros registrados está una sola vez en el índice, bajo su raíz publicada y una clave de su
  clase actual, y que el índice no contiene slots de registros ausentes.
- Está activa en todos los tests unitarios (`cfg(test)`), de modo que las pruebas existentes
  `c2_*` que cuentan trabajo de cierre (`C2_CLOSURE_WORK`) siguen pasando sin editarse, y en la
  compilación `--features d14-verify` (release y debug) usada sobre las 62.000 fuentes y las
  filas de la tabla anterior. Cero divergencias.
- Compilación de verificación sobre el corpus: ver «Verificación final» abajo.

### 3. Tests nuevos (ninguno existente editado)

En `src/check/types.rs` (módulos `quota_tests` y `d14_index_tests`, solo altas):
`d14_reads_pattern_work_is_linear_in_counters` (N=500/1.000/2.000: cierre = 0, buckets por evento
acotados, duplicar N no más que duplica registro/relleno/escaneo), `d14_reads_pattern_counter_slopes`
(tres pendientes log-log 500→2.000, 1.000→4.000 y 500→4.000 < 1,15 para slots registrados,
escaneos y rellenos), `d14_reads_pattern_work_is_linear_up_to_8000` (`#[ignore]`: N hasta 8.000, en
release), `d14_checker_clone_family_keeps_the_index_identical_to_the_slow_path` (seis fuentes
`Some(Some(..))`: el `Checker` se clona con índice no vacío; exige ≥ 4 casos con slots clonados),
`d14_generated_programs_match_the_slow_path_at_every_event` (400 programas generados),
`d14_ready_slot_waits_for_a_touching_event_and_records_its_id`,
`d14_pending_slots_follow_published_unions_in_both_orientations`,
`d14_stale_class_keys_are_joined_and_filled_together` y
`d14_checker_clone_owns_an_independent_index`.

Contadores (ejecución de `d14_reads_pattern_work_is_linear_in_counters`, todo exactamente lineal):

| N | slots registrados | escaneos de bucket | eventos de raíz | rellenos | slots movidos | visitas de cierre |
|---:|---:|---:|---:|---:|---:|---:|
| 500 | 3.000 | 4.000 | 2.000 | 1.000 | 0 | 0 |
| 1.000 | 6.000 | 8.000 | 4.000 | 2.000 | 0 | 0 |
| 2.000 | 12.000 | 16.000 | 8.000 | 4.000 | 0 | 0 |

(La base C3 materializaba `8N²+24N` miembros y barría `N²/2+3,5N` registros; ver
`d14-read-tables.md`.) Límite honesto: ninguna fuente alcanzó la RESTAURACIÓN de
`AtomicSnapshot::Checker` (`checker_restores` = 0 en unas 35 fuentes probadas, igual que
B r42); la clonación sí se ejercita con índice no vacío y la restauración queda cubierta
solo a nivel de grafo (`d14_checker_clone_owns_an_independent_index`: la copia conserva el
índice y repite el relleno).

### 4. Mutantes sobre el índice (solo en copia, `d14_mutants.py`, `d14-mutants*.json`)

16 mutantes del código del índice; los tests/comparación del commit (filtro
`test(d14_) | test(c2_)`) matan 13: M01 sin re-clavar clases fusionadas, M02 bucket relleno no se da
de baja, M03 omitir slots listos al registrar, M04 id del registro en vez del evento,
M05 sin fusión de grupos en la unión publicada, M06 pérdida de slots al unir buckets, M08 la
sincronización salta un registro, M10 el clon pierde el índice, M11 rellenar sin comprobar
concreción, M12 registrar entradas ya concretas, M13 posición de registro errónea,
M15 registrar bajo la componente en lugar de la raíz publicada, M16 sin reinicio en `drain`
ni al empezar la función. Sobreviven tres, todos equivalentes o redundantes y justificados:
M07 (solo la primera raíz de `changed`: `connect_published_components` une todas las
componentes de `changed` en una sola raíz antes del evento, por lo que hay siempre una raíz);
M09 y M14 (quitar solo uno de los dos reinicios: cada uno cubre al otro; quitar ambos, M16,
muere).

### 5. Rendimiento D14 (release, 3 rondas intercaladas, `d14_curve.py`, `d14-perf-*.json`)

Patrón `let aI=[q[0],(if p then q else r)];` ×N + `q=[1]` (salida idéntica en todas las rondas):

| N | main s | C3 s | candidato s | cand/main | C3/main |
|---:|---:|---:|---:|---:|---:|
| 500 | 0,149 | 0,315 | 0,186 | 1,25 | 2,11 |
| 1.000 | 0,415 | 1,066 | 0,495 | 1,19 | 2,57 |
| 2.000 | 1,319 | 3,794 | 1,562 | 1,18 | 2,88 |
| 4.000 | 4,779 | 15,914 | 5,480 | 1,15 | 3,33 |
| 8.000 | 20,692 | 87,783 | 25,924 | 1,25 | 4,24 |

Exponentes por tramo (500→1.000, 1.000→2.000, 2.000→4.000, 4.000→8.000): main
1,478/1,668/1,857/2,114; C3 1,759/1,832/2,069/2,464; candidato 1,412/1,658/1,811/2,242.
El candidato queda en 1,15–1,25× `main` (objetivo ≤ 3×) y con el exponente de `main` ±0,13
(el residuo cuadrático restante es de `main`, no del índice: los contadores del índice son
lineales). Etapa 1 sola (`stage1.exe`, 2 rondas): C3 0,400/4,78/18,96 s → 0,390/4,23/16,91 s
(N = 500/2.000/4.000; ~10 %, exponente 2,0), como anticipó B r42: el paso 1 no basta, la ganancia
la da el índice con slots listos (etapa 2).

Otros patrones, candidato/C3 (criterio ≤ 1,10): `worst_327` 0,997; `reduced_148` 1,031;
`qr_800/1600/3200` 0,989/0,998/0,979; `some` ×1.000/2.000/4.000 (`q[0]=MockOpen(1)` +
`q=Some(q);q=[];`) 1,042/0,995/0,996; salida idéntica y 0 timeouts.

### 6. Pila y puertas

| Puerta | Resultado |
|---|---|
| `sh scripts/validate.sh` (heavy-lock, `CARGO_TARGET_DIR=D:/nexo-work/target-luna-c0`) | exit 0; nextest debug 2.241/2.241 (75 omitidos), release 2.243/2.243 (76 omitidos) = C3 (2.233/2.235) + 8 tests nuevos; fmt y clippy `--all-targets -D warnings` incluidos; `f5-stack65.py` 5/5 (`option_match126`, `result_match126`) |
| `/MAP` (`f5-frame-sizes.py`) | `drive` + `resume_non_match` = 58.824 B sobre 66.560 B: margen +7.736 B (igual que C3; requisito ≥ +1.000 B); exe SHA-256 `611b75b2…0c47`, MAP SHA-256 `b0811a73…2d07` |
| `owned_rows_gate.py --commit C1` / `--commit C2` | 3/74, 0/45, 0/13 y 8/74, 0/45, 2/13; F06 = main; 0 fallos |
| `c2_discriminator_gate.py` | 34 casos de perfil, 0 fallos |
| `verify_r9_contract.py` | `R6 contract structure OK` |
| Gate cruzado D12 (`c3_candidate_gate_parallel.py --commit C3`, `--previous` C2-PERF `c2-perf12-gate-exact.json`) | 20 corpus, 151.188 filas: clases OK 62.755 / C 16.678 / U 71.753 / H 2; A = D = A-unmodeled = H-divergent = 0; mapa de clases por fila IGUAL al de C3 en las 151.188 filas; únicos fallos: las 15 D6 `match` ya declaradas (idénticas a C3); JSON 4.302.106 B no versionado (`d14-cross.json.gz` comprimido, SHA-256 del JSON `3be517b8…798be`) |

## Qué se midió y qué no

- No se midió el rendimiento en depuración del patrón de 8.000 lecturas (solo release); el
  índice no cambia el coste de depuración por construcción de contadores lineales.
- La restauración real de `AtomicSnapshot::Checker` con índice no vacío no se alcanzó con
  fuentes (`checker_restores` = 0); está cubierta a nivel de grafo, no de fuente.
- El `debug_assert`/vía lenta no se ejecuta en la compilación de producción; su validez se
  sostiene por las compilaciones `cfg(test)` y `d14-verify` descritas arriba.
- Los 2 reinicios del índice (M09/M14) son redundantes entre sí a propósito (el de `drain` y
  el del inicio de pasada, por si una salida temprana omite el `drain`).
- Se midió con una máquina compartida (D y D' usan el cerrojo); las tablas de rendimiento se
  tomaron con el cerrojo propio y sin otros procesos míos en marcha (la primera tanda, tomada
  junto al gate cruzado, se descartó y se repitió).

### Verificación final sobre el binario publicado (`d14-final.exe`, `9e9f878e…edce`)

| Prueba | Resultado |
|---|---|
| Muestra de corpus (1 de cada 4 pares únicos: 36.263 de 145.049), C3 vs candidato final, `d14_corpus_verify.py` | 0 diferencias |
| Muestra de corpus (1 de cada 8: 18.132 pares) con la compilación `d14-verify` release (`98f91d91…ac2b`) | 0 diferencias, sin pánico de la vía lenta |
| 62.000 fuentes propias, C3 vs candidato final | 0 diferencias (`d14-fuzz-final.json`; mismas 62.000 filas, SHA `f466d796…2cce`) |

Honestidad sobre la compilación de verificación en el corpus: la comparación de estado interno
corre sobre todo el corpus solo dentro de los tests unitarios (`cfg(test)`) y, con la feature
`d14-verify`, sobre 62.000 fuentes propias (release) + 4.000 (debug) + 18.132 pares de corpus
(release); no se ejecutó la feature sobre las 151.188 filas completas por tiempo.

## Blobs

| Fichero | blob Git |
|---|---|
| `src/check/types.rs` | `b13ab32c0a714d874f8eba26c310d248a8a437f2` (SHA-256 `0d938d3e…9fe`) |
| `Cargo.toml` (+feature `d14-verify`) | `f2d3beec0612f47455e0e6ff1d5db17739135b59` |
| `docs/validation/i07c-rediseno/d14_fuzz.py` | `a4f9d544ec45dca59c2ea373a8efbff64fd7843c` |
| `docs/validation/i07c-rediseno/d14_curve.py` | `d2e6336a474b5aadff1df72edece733b6dd73de0` |
| `docs/validation/i07c-rediseno/d14_mutants.py` | `5b29a3be7cb37e6cc16c882960ad5654cab6f24f` |
| `docs/validation/i07c-rediseno/d14_corpus_verify.py` | `c361a0608f23a5fe273026af6626bf2ae99fe1d9` |

Commits: etapa 1 `6784658`, etapa 2 `20302f5` (sobre `877832e`). Ningún test existente fue editado
ni borrado (`git diff 877832e -- src tests` solo añade tests; en `src/check/types.rs` las únicas
líneas existentes modificadas son código de producción de `finish_equality`/`connect_published_components`/
`function`/`drain`, la visibilidad `cfg` de `published_component_closure` y el contador de prueba
`checker_restores` en `AtomicEnd`).

## Cierre de las condiciones C-a, C-b y C-c de D

Estas altas de pruebas y documentación se prepararon sobre `5fe4b4d`; no cambian la salida del
compilador ni el mecanismo de producción de D14.

- **C-a, dos eventos rellenan un registro:**
  `d14_reader_filled_by_two_events_records_each_first_compatible_edge` crea un registro `Waiting`
  con dos componentes desconocidos. El primer evento rellena solo el primer slot y fija su propio
  `EqualityId` en `compatible_later_edges`; el segundo rellena el otro slot y añade su ID. La prueba
  llama a `verify_against_shadow` tras ambos eventos, que compara soluciones e IDs con la vía lenta
  independiente. Por tanto, el ID de cada slot es el primer evento que lo vuelve llenable, no el
  evento que completa el registro entero.
- **C-b, restauración de `Checker` con índice no vacío:**
  `d14_checker_restore_preserves_nonempty_pending_index_and_synced_prefix` construye un `Checker`
  con un slot indexado y `synced = 1`, clona el `Checker`, avanza el original, restaura la copia y
  comprueba igualdad de `groups`, `synced`, recuento de slots, `verify_pending_index` y
  `verify_against_shadow`; después procesa el evento y verifica el relleno restaurado contra la vía
  lenta. D no encontró una restauración por fuente con `AtomicSnapshot::Checker` y un índice no
  vacío: sus 28 restauraciones alcanzadas fueron por agotamiento de cuota y tenían cero slots; además,
  sus búsquedas dirigidas/aleatorias no alcanzaron otro error antes de `AtomicEnd`. Esta regresión
  prueba directamente la clonación y restauración del `Checker` completo a nivel de unidad, donde se
  puede fijar el estado del índice sin depender de una ruta fuente inalcanzable en la exploración.
- **N12, clone con `synced = 0`:** la misma prueba fija explícitamente `synced = 1` en el clon y
  comprueba el prefijo registrado y la correspondencia exacta del índice. En un worktree mutante
  independiente cambié solo el clon a `synced: 0`; la regresión falló en la aserción `left == right`
  (0/1), como se esperaba; el log reproducible quedó en el directorio de resultados de la sesión.
- **C-c, patrón `many_late`:** el informe de D midió en release N=1.000/2.000/4.000: `main`
  1,94/4,93/22,4 s y candidato 3,47/12,4/66,5 s. A N=4.000 el candidato queda en 2,97× `main`
  (≈3×); su exponente de curva es ≈2,4 frente a ≈2,2 de `main`. Los contadores de D14 son
  lineales (`registered=6N`, `fills=4N`, `closure=0`), por lo que el residuo cuadrático medido no
  procede del índice; es trabajo previo de C3 ajeno a esta optimización.
- **Warning de `d14-verify`:** `PendingReaders::slot_count` solo se usa desde pruebas; su guardia
  ahora es `cfg(test)`, evitando compilar una función sin uso con `--features d14-verify`. La
  representación y el comportamiento de producción no cambian.

## Verificación del cierre por C

- `cargo fmt --all -- --check`: PASS.
- `cargo build --features d14-verify`: PASS, sin warnings. Las dos pruebas nuevas también pasan con
  `--features d14-verify` (`cargo nextest run --profile default` con filtro dirigido: 2/2).
- `sh scripts/validate.sh` bajo `heavy-lock --session luna-c0c1`: las suites terminaron con debug
  2.243/2.243 y release 2.245/2.245; fmt/clippy incluidos. `f5-stack65.py`: `option_match126` y
  `result_match126`, 5/5 cada una. El par de marcos medido por D para este mismo código de
  producción es 58.824 B, margen +7.736 B sobre 66.560 B. Este cierre solo agrega pruebas y cambia
  el alcance `cfg` de un helper de test; no introduce ramas en `Checker::drive` ni
  `drive::resume_non_match`.
- Las pruebas `#[test]` existentes no se editaron ni eliminaron; las dos condiciones se cubren con
  altas puras. `src/` solo contiene esas altas y el ajuste `cfg(test)` de `slot_count` para evitar el
  warning de la feature.
