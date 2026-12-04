# I07c P0 — informe final de Tanda 3

**Veredicto único: B PARCIAL, sin PASS.** Base `main` `978e138`; diseño D37/D38 en `I07c-P0-diseno-addendum.md`. B dio PASS **condicionado** en su ronda 2 (`.scratch/val-p0/b-informe-p0-2.md`), con X1 pendiente. Tanda 2 se detuvo en el primer fallo debug; Tanda 3 resuelve X1 en sondas dirigidas, pero vuelve a fallar `index_selector` en la puerta debug. No se abre Tanda 4 ni se publica código de referencia.

La referencia recortada probó una sola modificación de `contextual_value` en `src/check/types.rs`: permitir la comparación I64 del resultado lógico con `FactRole::Selector` cuando `deferred_element=true`. El parche exacto quedó en `D:/nexo-work/p0-out/t2-first-debug-failure/reference.patch` (SHA-256 `77eb75258f2066f8d46a96a0b71f0d2dab69ec3f1e1078709ef3626677dc3193`). El binario debug de esa referencia tiene SHA-256 `9b51abc409620151a3255a3f5030c6bff0bc9f5d730c2859bbcad572d5bb02d6`. Tras el fallo, `src/check/types.rs` se restauró a HEAD: el árbol publicado no contiene el cambio que rompe la puerta.

| Conjunto | Resultado observado | Veredicto |
|---|---|---|
| C1–C5 | 5/5: E0103 sobre `[]` + E0102/I64/Bool sobre selector completo; código, subcausa, primario, `data` y relaciones conforme a derivación; `check`=`run` en debug | PASA en referencia local |
| M1, M2, M5, M9, M11 | 5/5 conforme a derivación en debug, incluidos conflicto en operando, ausencia de E0103 en M5 y E0006 de L07 en M9; `check`=`run` | PASA en referencia local |
| M6, selector `if` | solo E0103; faltan E0102 en las dos hojas `[48,55)` y `[61,68)` | FALLA, omisión previa que la referencia no resuelve |
| `index_selector` completo | el test exige conservar el conflicto causal del selector; referencia añade E0102/I64/Bool `[171,178)` y desplaza el diagnóstico `[166,180)` a `[171,172)` | FALLA, regresión de núcleo |
| `index_selector` simplificado | E0102/Bool/Array sobre `r`, sin cascada I64, en `check` y `run` | PASA solo este repro reducido |
| L07b D4/D5/R1/Pop/Push | `main` aún produce E0006 en flujos no admitidos; comparación completa de estos canarios no ejecutada tras la parada | NO EVALUADO |
| 852 fuentes con oráculo y 20 corpus (151.188 filas) | diferencial y `candidate_gate.py` no ejecutados tras la parada; el oráculo solo modela lecturas simples | NO EVALUADO |
| Puerta debug | fmt y clippy pasaron; nextest `--profile default`: 1.781 pasan, 1 falla (`i07c_s4_context_regressions::contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`), 477 no ejecutados | FALLA |
| 209 tests de `tests/` afectados y 144 unitarios de `types.rs` | la puerta se canceló tras el fallo; no se completó la comprobación separada de ambos conjuntos | NO EVALUADO |
| Release, pila TYPES, D14 ≤1,10×, `planning_calls`/`passes`, cuota L±1, mutantes, `f5_sweep` | no medidos tras primer fallo; el test debug D14 pasó, sin comparación con `main` | NO EVALUADO |

La reducción local muestra la causa: un `and` bien tipado debe enfrentar I64 incluso con elemento diferido; pero el mismo `and` puede tener un operando de tipo diferido que más tarde falla su dominio Bool. La condición local compara el resultado Bool con I64 antes de que se resuelva ese fracaso interno, de modo que fabrica una causa derivada. El repro simplificado no alcanza el mismo orden de restricciones que el test completo y no justifica aprobar la regla. Corregirlo exige conservar la validez interna del selector hasta la resolución de sus dependencias, exactamente el dato adicional previsto en E3; ya no es la modificación local única probada. M6 requiere además distribuir el contexto a las hojas `if`, también fuera de esta referencia mínima. Por la regla de parada D37 se conserva el parche y se informa B PARCIAL, sin iterar sobre el test para forzar verde.

El arbitraje aplicado fue D36b. El oráculo RD (`d6fa0fa`) no analiza `a[(not t)]`, añade indebidamente un E0102 al `3` de RD85(a) y omite E0103 en `a[a[true]]`, `a[true]+1` y `let x:I64=a[true]`; no se usó para E0103 de selector inválido. `f5_oracle` tampoco modela elemento diferido. Los controles S1–S5 y cinco fuentes congeladas de 852 habían coincidido con el oráculo en Tanda 1, pero no validan escritura ni `and/or` de esta referencia. Las diez muestras metamórficas de D36 quedan como registro histórico y no como árbitro; los JSON locales previos están respaldados en `D:/nexo-work/p0-out/pre-addendum-20261203-190006/`.

## Tanda 3 — condición X1 y parada final

El `and/or` de F5 entra por `Frame::LogicalLeft/LogicalRight`, que produce `ContextualWhole`; dos intentos de leer el taint en el `Frame::Binary` general no se ejecutaban para esos operadores. La referencia final lee la **cabeza** del tipo de cada operando en `LogicalRight`: si es incompatible con Bool en contexto de elemento diferido, marca el hecho tainted y no compara el resultado lógico con I64. Transporta `deferred_element` a los operandos lógicos. No toca `BinaryIndependentRight`, `left_tainted`, `lower` ni la planificación ×129. Parche exacto `D:/nexo-work/p0-out/t3-final-reference.patch`, SHA-256 `49139b0a3f2af1c035bfba42db5a41c7a35312603cffa377d9520d6ecf0f31a4`; reversión comprobada con `git apply --reverse --check`.

| Conjunto | Tanda 3 | Veredicto |
|---|---|---|
| X1: N1–N7, escritura `a[(a and q)]=1` | 8/8 idénticos a `main` en debug `check`, incluyendo diagnóstico completo (`data` y relaciones); N1 solo E0103 `[16,18)`. M11 también idéntico. | PASA dirigido |
| C1–C5 y M firmados por B | C5: E0103 `[27,29)` + E0102 `[38,45)` I64/Bool; M11: E0103 + E0102 Bool/Array. C1–C4 y el resto de M no repetidos tras la parada; Tanda 2 había medido C1–C5 y M1/M2/M5/M9/M11. | PARCIAL |
| M6 | Sigue `= main`: E0103 y omite dos E0102 de hoja; defecto conocido fuera de D37. | FUERA DE ALCANCE |
| `index_selector` completo y reducción | En el original, `main` E0102 I64/Array<Array<I64>> `[166,180)`; candidato E0102 Bool/Array<Array<I64>> `[171,172)`. Reducción: `fn Main(){var r=[];let q=(if true then {return;}else{return;});r=[][[true]][[r,0]]+[r][(r and q)];r=[[1]];}`: `main` I64/Array `[83,97)`; candidato Bool/Array `[88,89)`. Sin el sumando izquierdo erróneo, ambos dan Bool/Array en el operando. El contexto de elemento diferido también llega al sumando derecho, así que la regla única de taint no conserva la causa del operador exterior. | FALLA, parada dura |
| Puerta `validate.sh` debug | fmt y clippy verdes; nextest default 1.788 pasan, 1 falla (`i07c_s4_context_regressions::contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`), 470 no ejecutadas y 75 omitidas. Log `D:/nexo-work/p0-out/t3-validate.log`, SHA-256 `9eec565b4481fc1c39461336b290f208d21401e18b10abbedf5a854551a9fe0a`. | FALLA |
| 209 pruebas de `tests/`, 144 unitarios, release, pila, RD, C0 | No completos tras primer fallo debug. | NO EVALUADO |
| `f5_sweep`, 20 corpus/D12, 852 fuentes con oráculo, identidad `check`/`run` y debug/release, cuotas, D14, mutantes | No ejecutados tras primer fallo debug; 852 solo modelan lecturas simples. | NO EVALUADO |

El defecto no admite una conclusión A VIABLE: la misma cabeza incompatible requiere suprimir una cascada en X1 y conservar la causa I64 del operador exterior en `index_selector`; esta referencia no representa esa procedencia. La Tanda 3 termina aquí por la regla de tres tandas. El código se restaura a HEAD y solo se publican informe y addendum; B puede usar el parche y los repros para decidir un nuevo diseño, sin que este informe le atribuya PASS.
