# I07c P0 — addendum de A tras B, cierre de Tanda 1

Estado: propuesta para B, **sin PASS**. Sustituye el alcance y el arbitraje del diseño inicial. Base `origin/main` `978e138`; B examinó `ad72235` y su anexo M1–M14. D37 limita la referencia al camino de `Frame::Index`/`IndexSelector` con `deferred_element`; la unificación de `PendingProjection` y la planificación ×129 quedan fuera. Un resultado B PARCIAL es normal.

## E1–E3. Causa, deber y derivación

Los C1–C5 corregidos están en la tabla del diseño: **cada uno** exige NX-E0103 sobre el `[]` pendiente y NX-E0102 sobre el selector Bool. En C1 la escritura no fija el elemento; en C2 el acceso exterior no lo fija; en C3 el `+1` no lo fija; en C4 el `=1` no fija el elemento del `[]` interior; en C5 no existe consumidor fijador. Esto sigue F0-0002 §4.1.2, cláusula de base Array **y selector válido**, y los controles `a[true]=1`, `a[a[t]]`, `a[t]+1`, `var a=[[]];a[0][t]=1` de `main`. La identidad incluye código, subcausa, primario, `data` y relaciones; no basta contar códigos.

`var a=[]` crea ya `array_child`; sus cinco canarios **no** pasan por `PendingProjection` (`types.rs` ~14168). En `Frame::Index` (~11457–11521) la base Array con `array_child` pendiente da `deferred_child`, prepara el selector con `expected=I64` y `deferred_element=true`, y `Frame::IndexSelector` entrega su resultado. La guarda `!context.deferred_element` de `contextual_value` (~13270) evita la comparación de un selector lógico completo con I64 y produjo la omisión H1b. El deber `selector ≡ I64` nace **también** aquí, en cuanto se prueba la cabeza Array, con independencia de si el elemento es concreto. `PendingProjection` conserva su camino cuando la base todavía carece de constructor; D37 no lo cambia. No se materializa un segundo `ProjectionDuty` en el camino con `array_child`: el hecho de selector y la comparación existente son el dueño único de ese deber en la referencia recortada.

El selector tiene dos causas distintas. Si `t and t` se sintetiza bien como Bool, la comparación con I64 produce E0102 sobre la expresión lógica completa y el acceso inválido impide fijar el elemento. Si un operando lógico ya falla, por ejemplo M11 `let r=[[1]];let q=true;var a=[];let x=a[(r and q)];`, el dominio Bool de `and` rechaza `r` en `[51,52)` con `data={expected_type:Bool,found_type:Array<Array<I64>>}` y relación `found_type` en ese mismo span; `and` no tiene resultado nominal válido (F0-0002 §4.1.2, cláusula 5). Queda E0103 `[39,41)` y **no** se añade E0102/I64 sobre el selector. En `index_selector`, el operando `r` de `(r and q)` porta elemento diferido mientras las asignaciones posteriores completan su tipo; su fallo debe conservar `tainted`/`ContextRejected` y la procedencia del operando hasta `IndexSelector`. El deber depende, además de `root(base)` y del resultado del selector, de la validez de **todos los hechos internos del selector que producen su valor**. Un resultado tainted se cancela como comparación I64, sin aceptar el acceso ni inventar `expected_type=I64` en un error de dominio Bool. La regresión de H1b fue justamente un octavo E0102 espurio sobre el resultado completo al ignorar ese taint. Los errores independientes del selector siguen visibles.

Derivaciones adicionales de B, transcritas antes de tocar código (`t=true`, `a=[]` salvo la fuente indicada; spans en bytes de cada fuente completa del anexo):

| Caso | Resultado exigido por ADR | Regla decisiva |
|---|---|---|
| M1 `a[t and 1]` | E0103 `[27,29)` + E0102 `[44,45)` Bool/I64 | falla operando derecho; sin conflicto I64 del selector |
| M2 `a[1 and t]` | E0103 + E0102 `[38,39)` Bool/I64 | falla operando izquierdo |
| M3 `a[(t and t)]` | E0103 + E0102 `[39,46)` I64/Bool | paréntesis no amplían primario |
| M4 `a[t or t]=2` | E0103 + E0102 `[32,38)` I64/Bool | escritura no fija elemento |
| M5 `a[a[0] and t]` | solo E0102 `[38,48)` I64/Bool | `and` fija α:=Bool mediante `a[0]` válido |
| M6 `a[if t then t and t else t and t]` | E0103 + dos E0102 `[48,55)`, `[61,68)` | una por hoja, N(d)/RD114 |
| M7 `a[t and t];a=[1]` | solo E0102 `[38,45)` | asignación posterior fija α:=I64 |
| M8 `a[t and t];Push(edit a,1)` | E0103 + E0102 `[38,45)` + E0006 en `main` | Push aún no está en `main` |
| M9 `a[t and t]=1;Push(edit a,1)` | E0103 `[27,29)` + E0102 `[32,39)` + E0006 en `main` | Push no fija α en `main`; el selector no se acepta |
| M10 `a=[1];a[t and 1]` | solo E0102 `[45,46)` | falla operando derecho con elemento concreto |
| M11 `a[(r and q)]` | E0103 `[39,41)` + E0102 `[51,52)` Bool/Array<Array<I64>> | taint del operando; no conflicto exterior I64 |
| M12 `a[(t and t)+1]` | E0103 + E0102 `[39,46)` I64/Bool | error en operando izquierdo de `+` |
| M13 `a[a[t and t]]` | E0103 + E0102 `[40,47)` | índice exterior no crea tercero |
| M14 `a[t and t]+1` | E0103 + E0102 `[38,45)` | consumidor no fija α |

En M8–M9 el esperado de producto L07b sigue condicionado a su ADR; sobre la base `main` se exige E0006 e identidad donde `main` no cae. Los controles de B M1, M2, M7, M10–M12 y M3 con `not` concuerdan con su derivación; M4–M6, M8–M9, M13–M14 son objetivos de la referencia, no resultados ya logrados.

## E4–E5. Superficie y atomicidad

| Punto omitido en el diseño inicial | Destino en D37 |
|---|---|
| `projection.expected=` ~13541 | intacto: solo `PendingProjection` de base sin constructor |
| `projection_expected` ~5032 y asignación ~10063 | intactos: lector de obligaciones de base sin constructor |
| `pending_operand_evidence` ~5541 | intacto: lector de proyección/taint para operadores |
| `GuardedComparison`/`FailedProjection` ~9663, ~16871 | intactos: hechos de comparación diferida y su causa |
| `if` legacy `failed_projection` ~16013 | intacto: lector para unión de ramas |
| `projected_bases` ~4668 | intacto: lector del planificador ×129 |
| `projection_items` ~14605 | intacto: lector de unión del elemento proyectado |
| drenaje `conditional_selectors` ~7010 | intacto: emisor E0102 I64/Array para base sin constructor |

También permanecen `resolve_pending_projections` y sus cargos de `type_solver_steps`, `branch_accept`, `if_finish_join`, el drenaje y el test unitario ~21395 que afirma los bits de proyección. La referencia D37 no retira ningún bit, emisor ni ruta de síntesis de `PendingProjection`; solo corrige el deber del selector cuando la base **ya tiene** `array_child`. Las escrituras de estado en `shape_plan`, `read_contexts`, `projected_bases` y `projection_items` quedan intactas y se miden `planning_calls`/`passes`.

Para una futura unificación fuera de D37, `NodeJournal` deberá guardar perezosamente el valor anterior en la primera escritura de **estado del deber**, índice de raíces y candidatos, además de `type_nodes`, `preseeded`, `failed_on_rejection` y longitud de obligaciones. Una instantánea debe restaurar los tres como unidad con las igualdades; `AtomicSnapshot::Checker` con `active_equality=None` ya clona ese estado, pero ni él ni el journal revierten `solver_steps`/`next_variable`, que siguen monótonos. `take_pending_projections` reconstruye el vector: dentro de una igualdad activa se prohíbe usarlo sin una captura completa del vector y del índice antes de la primera extracción; truncar `obligations_len` no restaura entradas retiradas. La referencia recortada no añade ese estado ni mueve `take_pending_projections`, por lo que usa el journal actual sin ampliar su superficie.

## E6. Protocolo D36b

Para selector lógico **bien tipado**, el esperado es el conjunto de diagnósticos del gemelo con elemento concreto (`var a=[1]`, comprobable en `main` con `and` literal), más E0103 del `[]` si el elemento queda sin fijador válido. Se ajustan spans por la fuente y se comprueban subcausa, `data` y relaciones. Para operando mal tipado (M1, M2, M11), selector `if` (M6), `a[a[0] and t]` (M5), escritura indexada (C1/C4/M4/M9) y L07b, arbitra la derivación a mano de ADR que B firme, más «no peor que `main`»: cero `internal_error`, cero aceptación nueva de fuente inválida, salida idéntica cuando `main` ya no cae. El gemelo concreto no arbitra esos casos. `f5_oracle` no modela elemento diferido y no arbitra aquí.

Defectos registrados de `scripts/i07c_rd_oracle.py` (blob `d6fa0fa`): (1) `a[(not t)]` queda fuera de su parser; (2) contradice RD85(a) al añadir E0102 sobre el `3` de `r=[3]`; (3) omite E0103 en `a[a[true]]`, `a[true]+1` y `let x:I64=a[true]`. Por ello nunca arbitra E0103 de selector inválido. Las 852 fuentes con oráculo solo prueban la lectura simple que este modela; no son cobertura de escritura indexada ni de `and/or`.

## E7. Salida y regla de parada

Se mide por conjunto el diagnóstico **exacto** (E0103+E0102, código, subcausa, primario, relaciones y `data`, sin `expected_type` fabricado), `check`/`run` idénticos y debug==release. Canarios obligatorios: C1–C5, M5/M9/M11 y `index_selector` simplificado; M6 se registra `= main` fuera de D37. Los de L07b se comparan con `main` y se informa cuántos cubre D37. Se ejecutan los 209 tests de `tests/` afectados **y los 144 unitarios de `types.rs`**, puerta `validate.sh` completa, `planning_calls`/`passes` y cuota `type_solver_steps` L±1/E0003; `f5_sweep` con base `main` exige cero «pasa a caída» y cero «correcto → distinto no explicado». Se revisan mutantes tocados; las 852 fuentes y 20 corpus conservan cero pérdidas/altas falsas/retiradas indebidas donde el árbitro modela el caso. Pila TYPES 65 KiB 5/5 y margen ≥1.000 B, D14 N=8.000 ≤1,10× `main`.

Decisión D38 para la última tanda: la referencia puede leer en el marco del binario lógico (`LogicalLeft`/`LogicalRight` en F5) la cabeza del tipo del operando para reconocer un constructor incompatible con `Bool` aun cuando su elemento esté pendiente. Ese fracaso interno contamina el resultado lógico antes de la comparación del selector con I64; no se deduce del diagnóstico serializado. `BinaryIndependentRight` y `left_tainted` de F4, `lower`, y el planificador ×129 quedan intactos. La regla debe ser general para `and/or`, sin condición por nombre, forma de fuente ni span.

X1 añade como discriminadores `a[(a and q)]`, `a[(q and a)]`, `a[(a or q)]`, `a[(b and q)]`, `a[0][(a and q)]` con `a=[[]]`, `a[((a and q) and q)]`, y `a[(q and q[0])]` con `q=[]`, además de la escritura `a[(a and q)]=1` y el `index_selector` completo. Los siete primeros conservan el diagnóstico exacto de `main` (en el último, también su E0102 interno), y la escritura se congela `= main` por ambigüedad del arbitraje. Se exige conservar C1–C5 y los M firmados por B.

M6 sigue omitiendo dos E0102 de hoja en `main` y en la referencia de Tanda 2: defecto conocido, **fuera de D37**. La última tanda registra `= main` para M6 y no intenta corregirlo. La referencia se detiene en el primer fallo de la puerta debug y reduce el repro. Si X1 o C1–C5 no salen de una regla general, o una regresión de núcleo exige otra regla, se entrega B PARCIAL o C DESCARTADO con parche conservado. No se abre Tanda 4 ni se declara PASS por esta propuesta.

**Resultado final de D38:** la regla de cabeza en `LogicalRight` deja N1–N7 y la escritura idénticos a `main`, pero el `index_selector` completo y su reducción con un sumando izquierdo erróneo cambian la causa I64/Array del operador exterior a Bool/Array del operando lógico. Esa procedencia no queda representada por el solo bit `deferred_element`; el parche se conserva, no se integra. Ver `I07c-P0-informe.md`.
