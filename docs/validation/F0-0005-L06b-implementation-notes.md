# F0-0005 L06b — notas de implementación

Fecha: 2026-12-10. Rama `f5-b3b-l06b`, base `origin/main@61eb1395a2ffc85711f1977067732586c1558005`.
Implementación inicial: `bd43061a0de3e13039882b094a82b498e7072f7a`; corrección de código del ciclo 5: `2188b894236fc9e77a4544d95a5e78e402be45ef`.

## Alcance

`prepare_for_type` acepta `Array` y devuelve el tipo del elemento. El checker conserva los spans de iteración y clasifica `for` sobre Array con la inferencia final, incluidos alias locales cuyo tipo se resuelve más tarde. `F5Normal` habilita la iteración interna; `f5_capabilities` identifica ese `for` por metadatos inferidos y mantiene L08 como barrera pública. No se acepta fuente nueva antes de B4. La ruta de `for` generador y `for edit` se conserva.

## Regresiones

`tests/f0005_l06b.rs` cubre H1-F L06→L08, B01/B08/N01 con gemelos positivos, NX-E1104, `SuspendSafe` con `yield`, diagnóstico exacto de `for edit`, y paridad de generador For entre J y F5. Las comprobaciones fijan código, subcausa y span primario. Una prueba interna fija la identidad de iteración/alias; otra comprueba cierre de cada cuerpo antes del avance y cierre por `return`.

## Evidencia del implementador

- Foco: la prueba interna de orden de cierre pasó con `cargo nextest run --locked --offline --profile default --retries 0 --lib -E 'test(f5_internal_array_for_closes_each_body_before_advance_and_return)' --jobs 4` (1/1).
- Identidad contra `origin/main@61eb139`, en 226 fuentes × 3 perfiles × `check`/`run` × debug/release: 2712 comparaciones, cero diferencias, timeouts o `internal_error`. Perfil runtime incluido: `f0-0005-b-v1`. Corpus SHA-256 `54BC5265E03306F1DD45A53D46791572DF7AC144F9E18B8B26E8A2819CC582D2`.
- RD manual: debug y release, 152/152 pares `check/run`, cero diferencias de snapshot.
- `/MAP` con rustc 1.99.1 y perfil test con debuginfo: `drive` 22352 B, `resume_non_match` 33368 B, pareja 55720 B; margen +10840 B sobre 66560 B, igual a main.
- La primera puerta limpia completa dio exit 0 (debug 2331/2331, release 2333/2333), pero el wrapper de `heavy-lock.py` fijó seis workers. Por ello esos resultados son informativos y no se presentan como puerta válida del implementador. Repetición con cuatro workers, barrido de al menos 15000 fuentes y pasada de mutación siguen pendientes.

No se declara PASS de D/D' ni aprobación de fase. No se atribuyen resultados de campañas todavía no ejecutadas.


## Evidencia del ciclo 2 (implementador, 2026-12-10)

Arbol de codigo validado: `0b9532e5964eba99dadbf6feb224b5dbdb6cec27`; base diferencial: `origin/main@61eb1395a2ffc85711f1977067732586c1558005`. No hubo cambios de produccion en el ciclo 2.

- `sh scripts/validate.sh` en este clon D: termino **exit 0** con `CARGO_BUILD_JOBS=4`, `NEXTEST_TEST_THREADS=4`, perfil `default`: debug 2331/2331 (75 omitidos), release 2333/2333 (76 omitidos). `f5-stack65`: control de 16 KiB `0xc00000fd`; `option_match126` y `result_match126`, 65 KiB, 5/5 cada una. SHA del script `79029b0446ee4b9de768ecc911e372518909d0238d879113c418c52cdc91c94a`; ejecutable de prueba `bc24a2d7b0f1ab76ab4cd7d0a17ded6ae4d616b774d39bebb3189a296f904ada`.
- Verificaciones manuales: RD 152/152 pares `check/run`, snapshots identicos; C0 240 sitios y cuatro sitios adicionales revisados, self-test correcto; corpus objetivo 15/29.
- Barrido contra `origin/main@61eb139`, perfil `f0-0005-b-v1`, semilla 20261210: 14.900 fuentes generadas + 448 casos For Array (alias de elemento y array, alias tardio, `for edit`, `yield`/`SuspendSafe`, `break`, `return`, array vacio/anidado, mutaciones con E1105, escape E1104 y matriz de posiciones AST para `for`/`for edit`), 15.348 fuentes y 122.784 invocaciones de CLI. Corpus SHA-256 `1a26da2ee7f31140c21c9d11f6f4cd6640beb14389b73be542f5d93f2d684851`; informe SHA-256 `de40a5f15e502e0dd317456bce2172a03dafc856f776a7c9b4831e175786e708`. Conteos: iguales 15.252, mejoras 64, correcto→distinto sin regla 320, perdidas netas 0, perdidas de diagnostico de base 0, `internal_error` nuevo 0 y divergencias `check/run` o debug/release 0. El informe D adjudicó los 320 cambios como correctos con gemelo en cuatro firmas For Array: E0103×64, E1104×64, E1105×128 y E1204×64. En E0103, `origin/main` ya daba E0006+E0103; el candidato conserva E0103 y solo retira L06.
- Identidad contra los mismos binarios y la misma base, 226 fuentes por 3 perfiles por `check`/`run` por debug/release: 2712 comparaciones pareadas / 5424 invocaciones, cero diferencias o timeouts; corpus SHA-256 `b0bbae86ae6820dd88bfc4102517da7305a1dc68078678e4b4577640cda1dece`.
- Campana sobre mutantes locales solo de `src/check/types.rs` y `src/ir/lower.rs`: cinco mutantes compilables murieron por fallo de prueba; cuatro con filtro dirigido y el mutante `F5Normal.array_iteration=false` en la suite debug completa. Ninguno se conto muerto por fallo de compilacion. Cada restauracion comprobo el SHA-256 original: types `186efd1a22e8a84b2d3d271833f7687a591884274f4464e9b00271c593e2450b`, lower `22b68a46eb020012971c6cbc80abe54eb18603ca1d7017de914543ff739066f7`.
- `/MAP` del test lib con rustc 1.99.1: `drive=22352 B`, `resume_non_match=33368 B`, pareja `55720 B`; margen `+10840 B` sobre 66560 B. Ejecutable SHA-256 `9ca77e5355d0be57a97b04c980a3d4ec83dd3010b50c2524acc50c10bd663279`, mapa `02243fb700c9ec18432b6237adf6f67e869d9d45f8c631534cebe0176fc6ce66`.

## Rectificación de adjudicación D r1 y ciclo 3

El informe D r1 atribuye las 320 transiciones a las cuatro firmas ya descritas arriba y las adjudica como correctas con gemelos válidos.

El ciclo 3 corrige además el bloqueante D49 c: el alias del `for` conserva la identidad de la variable elemento de un Array diferido. Regresiones añadidas para los casos exactos de falsa E0103, `internal_error`, `[]`, alias tardío, uso posterior del elemento, inferencia por llamada/comparación/negación y mismatch de tipo en el alias. El informe D' r1 no existía al iniciar el ciclo. La puerta, sweep, campañas de mutación y validación independiente del árbol final deben registrarse aquí solo tras ejecutarse; este texto no declara PASS de D/D'.

La revisión D' r1 midió pérdidas de NX-E0103 sobre `[]`/`var a=[]`: 134 de 24.000 y 840 de 9.800 fuentes. El cuerpo del `for` ahora aporta la restricción del elemento; `main` se detenía antes en L06 sin tipar ese cuerpo. El gemelo `[][0]+1` ya era aceptado. Estas pérdidas corresponden a una transición esperada, sujeta a los ejes de barrido ampliados. El informe D r1 y D' r1 adjudicaron como correctas las cuatro firmas de las 320 diferencias: E0103×64, E1104×64, E1105×128 y E1204×64; para E0103, la base ya emitía E0006+E0103 y únicamente se retira L06.

### Evidencia parcial del ciclo 3

Árbol de código y tests: `5fa5a1901776609dd5d6b77d1039cea3a43eba08`. `cargo nextest run --profile default --test suite f0005_l06b` pasó **10/10 debug** y `--release` pasó **10/10 release**, con JOBS=4 y NEXTEST_TEST_THREADS=4. La suite cubre alias diferido y positivos, E0102 sobre el uso del alias, E0105/E0202 y `move`, orden de dos barreras, `for` anidado en generador y posiciones closure/gen/match/if-valor/while, E1105 por escritura/Push/Pop/Drop/reasignación, generador For, `for edit`, E1104/E1204 y el eje `[]`. `cargo fmt --check`, `git diff --check` y `python -B -m scripts.f5_sweep.selftest` pasaron. La puerta completa, sweep comparativo, identidad, mutación con suite completa y `/MAP` aún están pendientes; no se declara PASS de D/D'.

El ciclo 2 conservó su evidencia local y no declaró PASS de D/D' ni aprobación de fase. La adjudicación posterior de las cuatro firmas y el resultado de Sol c5 figuran en las secciones siguientes; la validación independiente del árbol final sigue pendiente.

## Ciclo 5 — Sol

El consumidor unario acepta el tipo diferido que el contexto de `-` o `not` acaba de concretar en la misma variable de elemento que conserva el alias del `for`. Con ello `var a=[];for x in a{let c=-x;}` y el gemelo `let x=a[0];let c=-x;` avanzan a L08 sin NX-E0103. Los negativos `for x in [true]{let c=-x;}` y `for x in [1]{let c=not x;}` conservan NX-E0102/type_mismatch sobre `x`, con `I64/Bool` y `Bool/I64` exactos. La matriz añadió `move a`, llamada, `JoinArrays`, grupo, `Array<Array>`, `[a]`, `for y in x`, `Print(x)`, la barrera dentro del cuerpo de un `for` generador, E0103 de `[]` sin testigo y el primario de J. La prueba interna de identidad de `array_fors` compara el conjunto exacto y el primario exacto.

El barrido de 15.017 fuentes (semilla 20261210, perfil `f0-0005-b-v1`, base `main@61eb139`) produjo 15.007 iguales, 24 mejoras y 16 eventos de pérdida E0103 (cuatro programas × debug/release × check/run), sin `internal_error` nuevo, divergencia ni diferencia sin explicar. Las cuatro fuentes son `let a=[];for x in a{let c=x+1;}`, el mismo iterando agrupado, lectura previa y posterior `a[0]`, y `let a=[[]];for x in a[0]{let c=x+1;}`. El clasificador genérico informa esos eventos como «pérdida NETA (bloqueante)» porque excluye la barrera E0006 de su conjunto y no modela la nueva inferencia del cuerpo; se conserva esa salida bruta. La adjudicación semántica de D' r1 para esta familia es transición esperada: F0-0002 §4.1.2 permite que el consumidor determine el elemento del Array diferido y F0-0005 §8.2 retira L06 para `For Array`; los gemelos `let c=a[0]+1` y `let c=a[0][0]+1` dan exit 0 en `main`. No se relaja el clasificador global ni se oculta su categoría.

Identidad congelada: 226 fuentes × tres perfiles × check/run × debug/release, 2.712 comparaciones (5.424 invocaciones), cero diferencias; corpus SHA-256 `b0bbae86ae6820dd88bfc4102517da7305a1dc68078678e4b4577640cda1dece`. `/MAP` con rustc 1.99.1: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja `55.720 B`, margen `+10.840 B` ante 66.560 B, idéntico a `main`. El resultado de la puerta completa `2188b89` (debug 2.334/2.334; release 2.336/2.336; pila 5/5 por sonda) precede a las dos pruebas añadidas después; la puerta final y mutación se registran al completarse.

RD manual del ciclo 5: ejecutables debug y release sobre 152/152 pares `check`/`run`, sin diferencias de snapshot. El medidor de objetivo registra 15/29 programas. El informe JSON del barrido conserva SHA-256 `06b6e51102edf692f15c9705afd3d090854d8856fddf8d68b7dbe5d442ceb5095`; resultados `f5105915157bfed5eb042711791bf0eff2ee8e421ebbb5365cfc466fd31894b4`. Los 16 eventos brutos son cuatro fuentes y no constituyen 16 causas distintas.

La pasada única de mutación del ciclo 5 mató por fallo de prueba en debug y release los quince parches `m04`, `m05`, `m15`, `m19`, `m24`, `m27`, `t05`, `t06`, `t12`, `l02`, `l03`, `l08`, `l11`, `unary_neg` y `unary_not`. `t12`, `l03` y `l11` completaron el universo `default` en ambos perfiles; los demás pararon en el primer fallo de test, sin contar compilación como muerte. Los quince archivos se restauraron por SHA-256 y el clon de mutación quedó limpio. El manifiesto de resultados y SHA-256 de logs tiene SHA-256 `c9a12bb819ee7a323b188d6785bdc243b8d60f835eabd4514a1fd9abf7ff3420`. `m19`/`l08` fueron detectados por la aceptación indebida del `for` Array interno de un `for` generador; `unary_neg`/`unary_not` reintrodujeron NX-E0103 en el alias diferido.

`sh scripts/validate.sh` sobre `db2019469d00eee5f5590fa7a3838322022b4d40` en clon limpio y con JOBS=4/NEXTEST_TEST_THREADS=4 terminó exit 0: debug 2336/2336 (75 omitidos), release 2338/2338 (76 omitidos), `option_match126` y `result_match126` 5/5 cada una a 65 KiB. Log SHA-256 `266f71a7dcf1c5f98835abf84c01f66aa1d4bfdf3ef108d5a8add4e125490515`. Este commit contiene el árbol final de código y tests; las actualizaciones documentales posteriores no lo alteran. La validación independiente de D/D' queda pendiente.
