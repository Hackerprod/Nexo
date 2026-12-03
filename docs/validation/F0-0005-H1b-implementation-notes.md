# F5-H1b: valores lógicos bajo contexto fuera del operando derecho

Estado: implementación en validación. Base: `origin/f5-h1-and-or-derecho` en `a7c0a68`; rama `f5-h1b-contexto-no-operando`. No es PASS de D/D' ni aprobación de fase.

## Alcance y reproducción de base

Se completa la misma clase de F5-H1: un resultado logico completo `and/or` es Bool y debe comprobarse frente al contexto esperado incluso cuando el hecho dueno es un valor de sentencia (`let`, `var`, `return`, retorno de closure) o un selector de indice. Se reprodujeron ambos operadores en nueve roles/contextos y tres perfiles, con `check` y `run`. En `f0-0005-b-v1`, los casos fuera de "operando binario derecho" daban exit 2 e `internal_error`; `f0-0002-b-v2` y `f0-0003-b-v1` rechazan `and/or` en parse por su frontera historica, sin `internal_error`.

Programas fuente reproducidos en `f0-0005-b-v1` (cada fila se probo con `and` y `or`; los seis casos pedidos producen el mismo internal error en base):

```nexo
fn Main(){let t=true;let a=[1];let x=a[t and t];}
fn Main(){let t=true;var a=[1];a[t and t]=1;}
fn Main(){let t=true;let x:I64=t and t;}
fn Main(){let t=true;var m:I64=t and t;}
fn Main(){let t=true;match true{true=>{let y:I64=t and t;},false=>{}}}
fn G()->I64{let t=true;return t and t;}fn Main(){}
fn Main(){let t=true;let f=fn [copy t]()->I64{return t and t;};}
```

Los controles `a[t]`, `let x:I64=t`, `return 1<2` y `a[not t]` siguen produciendo el `NX-E0102` previsto; no activan `internal_error`.

El binario base instrumentado produjo estos errores exactos (stderr; todos se reprodujeron en `check` y `run`):

| Contexto | `CompileError` de base | Fuente que lo detecta |
|---|---|---|
| lectura `a[t and t]` | `InvalidIr("index type")` | `src/ir/lower.rs:7027`; `IndexValue` no puede recibir Bool |
| asignación indexada `a[t and t]=1` | `InvalidIr("lower value continuation")` | `src/ir/lower.rs:7338`; continuación de lowering queda sin rama para el valor inválido |
| `let x:I64=t and t`, `var`, y `let` dentro de `match` | `InvalidIr("write type")` | `src/ir/verify.rs:1084`, al verificar `WritePlace` contra el tipo anotado |
| `return t and t` y retorno de closure `->I64` | `InvalidIr("return type passed checker")` | `src/ir/lower.rs:10149` |

El CLI convierte estos errores internos en `driver_error/internal_error`, sin diagnóstico, en `src/main.rs:96-100`; `check` y `run` salen con 2. La instrumentación temporal solo imprimió el valor Debug de `CompileError`; se retiró y no forma parte del cambio.

## Causa raíz

`Frame::LogicalRight` termina de combinar los operandos y entrega `PrecomputedType::ContextualWhole(Bool)` a `check_against_context_one`. Ese valor marca el resultado completo: aún debe satisfacer el contexto exterior, mientras que `Whole` representa un resultado cuyo contexto ya fue consumido. Antes, el guard de `contextual_value` exigía además `FactRole::Expression`. Si el mismo valor estaba bajo un hecho `Statement` o `Selector`, la rama `ContextualWhole` elegía `ContextUse::Propagated`; no comparaba Bool con el esperado I64 y el checker dejaba pasar un valor incompatible a lower/verifier.

`Statement` es el dueño del valor que consumen declaraciones anotadas y retornos; no siempre existe allí un hijo con rol `Expression`. `Selector` es el dueño de la expresión de índice: el índice del arreglo se consume en el flujo de acceso y ese rol no es un hijo ordinario `Expression`. Esos consumidores ya conocen el contexto, pero ninguno repite una comprobación de tipo sobre el resultado lógico.

El rol `Expression` sí se conserva: representa valores de expresión anidados en operadores y otros constructos. La comparación contextual en ese punto ancla el diagnóstico al valor lógico completo. El filtro de rol impide comparar de nuevo hechos sintéticos de `Operator` y hechos del solver, que pueden representar fronteras o propagación y cuya comparación duplicaría diagnósticos/cambiaría precedencias. Se amplía el conjunto solo a los otros dos dueños de valores fuente (`Statement`, `Selector`); no se elimina el guard. No se modifica el solver diferido de proyecciones ni se añade `span_key`.

## Esperados derivados del ADR

F0-0005 §2.1 define `and/or` como `Bool × Bool → Bool`, sin conversión de verdad ni conversión implícita Bool↔I64. En §2.2, las declaraciones y retornos deben satisfacer su tipo declarado. Para anotación o firma `I64`, el programa que exige diagnóstico tiene esperado `I64` y encontrado `Bool`; para selector, el dominio de índice es I64. §8.1 y §9.2.2 determinan `NX-E0102/type_mismatch` en `types/types.check`, `data={"expected_type":"I64","found_type":"Bool"}`, `found_type` sobre el operando lógico completo, `cause_chain=[]`, `feature_id=null`. En un tipo anotado/de retorno se relacionan además el span de `expected_type` y el `found_type`, en ese orden. El selector intrínsecamente I64 no tiene span de tipo esperado en fuente: el primario y el único `related_span` son el selector lógico completo. Las pruebas nuevas comparan JSON completo contra estos esperados transcritos, no una salida calculada por el checker.

Las asignaciones escalares usan el rol `Expression` y ya emitían NX-E0102 bajo F5-H1; se incluyen como control de la ampliación. Los controles `a[t]`, `let x:I64=t`, `return 1<2` y `a[not t]` mantienen sus diagnósticos previos. `and/or` Bool en contexto Bool llega hoy a `implementation_limit/L08` en lower (comprobado con `let x=true and true` e `if t and t{}`); por eso el positivo de no-regresión de la prueba nueva usa declaraciones Bool y selector I64 sencillos que el perfil sí acepta. La validación de esta corrección observa NX-E0102 antes de L08 en los operandos incorrectos; no afirma completar la ejecución de L08.

## Pares añadidos y límites

`tests/f0005_b1b.rs` añade pares exactos para `and` y `or`: inicializador `let` anotado, `var` anotado, `match` con `let`, retorno de función, retorno de closure, lectura indexada, asignación indexada, asignación escalar y anidamiento. Añade los controles anteriores. Son altas puras; no se modifica ningún test previo. El comentario con mojibake del test `f5_binary_right_logical_results_obey_the_enclosing_operand_domain` permanece intacto porque corregirlo exige editar un test existente.

Hallazgos F4 reproducidos contra la base, solo registrados aquí y fuera del alcance de corrección:

| Fuente | Salida observada (`check` y `run`) |
|---|---|
| `fn Main(){let t=true;let x=(t and t)/(1<t+1);}` | exit 1, NX-E0102 en el operando incompatible de la comparación `[40,41)`; se omite el error del operando lógico izquierdo `[28,35)`. |
| `fn Main(){let t=true;let x=(t or t)-(t<t+t);}` | exit 1, dos NX-E0102 dentro de la comparación (`[38,39)` y `[39,40)`); se omite el error del operando lógico izquierdo `[28,35)`. |
| `fn Main(){let t=true;let a=[1];let x=(t and t)+a[t and t];}` | exit 1, un NX-E0102 primario `[38,45)` en el lógico izquierdo; se oculta el error del selector lógico. |
| `fn Main(){let t=true;let b=true;let a=[1];let x=1*(true or t)+a[(t or b)];}` | exit 1, un NX-E0102 en el selector `[51,60)`; no hay diagnóstico para el lógico izquierdo. |

Los cuatro hallazgos F4 se reprodujeron contra la base, con las salidas y spans de la tabla precedente. F4 no se corrige aqui.

### F4 q7: salida extra del mutante (hallazgo preexistente)

Fuente: `fn Main(){let t=true;let x:Bool=(t and t) / ((true == 1) + ((t and t) >= true));}`. D compar? H1b y q7: H1b emite 2 NX-E0102, con primarios `[54,55)` (`1`) y `[70,72)` (`>=`); q7 emite esos mismos dos y a?ade un tercero en `[33,40)` (`t and t`). El mutante informa m?s errores, no es regresi?n de H1b; se registra como F4 y no se fija la omisi?n en un test de H1b. El test se a?adir? al corregir F4.

## F1: selector l?gico con elemento diferido ? bloqueado por I07c

D reprodujo en `f2d8873` y H1b `driver_error/internal_error`, exit 2, en `check` y `run`, para estos cuatro programas:

```nexo
fn Main(){var a=[];a[true and true]=1;}
var a=[];let x=a[a[t and t]];
let a=[];let x=a[t and t]+1;
var a=[[]];a[0][t and t]=1;
```

El control `var a=[];let x=a[t and t];` no se cae, pero omite NX-E0102; los controles `a[t]` y `a[(not t)]` s? lo emiten. La traza de lowering/verificaci?n acota los fallos de valor de ?ndice: las lecturas llegan a `InvalidIr("index type")` en `src/ir/lower.rs:7027`; la escritura indexada cae en la continuaci?n de lowering (`InvalidIr("lower value continuation")`, `src/ir/lower.rs:7338`). El CLI los publica como `driver_error/internal_error` en `src/main.rs:96-100`. La traza y ubicaciones corresponden a las invariantes IR que el checker dej? pasar; el informe D atribuye la familia al `!deferred_element` que evita la comparaci?n contextual del selector l?gico cuando el elemento es diferido.

Se prob? la mutaci?n q1 retirando temporalmente `!context.deferred_element` de `src/check/types.rs:13267`; el archivo se restaur? byte por byte y la prueba existente no se edit?. En `tests/i07c_s4_context_regressions.rs:59`, el caso `index_selector` contiene `...[r][(r and q)]...`; su JSON esperado (base/guarda) tiene 7 diagn?sticos. q1 produce los mismos siete m?s:

- `NX-E0102/type_mismatch`, primario `[171,178)` (`r and q`), `related_spans=[{"role":"found_type","span":{"file":"case.n","start":171,"end":178}}]`, `data={"expected_type":"I64","found_type":"Bool"}`.

Ya est? el diagn?stico de operando en `[171,172)`: esperado Bool, encontrado `Array<Array<I64>>`. El octavo diagn?stico surge porque, mientras el tipo del elemento est? diferido, el checker conserva Bool como resultado provisional de `r and q`; retirar la guarda hace comparar ese resultado provisional con el dominio I64 del selector. El esperado existente evita ese error derivado de un operando incompatible y es conforme al requisito F0-0005 ?2.1 (`and` exige Bool ? Bool ? Bool): la expresi?n no aporta un resultado Bool v?lido despu?s de que `r` se resuelve como Array. q1 falla la comparaci?n exacta `index_selector/check`; por eso no se cambia el test ni se acepta quitar la guarda a ciegas.

La correcci?n completa tendr?a que llevar la incompatibilidad del operando diferido hasta el resultado l?gico durante la resoluci?n de proyecciones/uniones. Esa propagaci?n cae en `resolve_pending_projections` (`src/check/types.rs:5226`) y/o `branch_accept` (`src/check/types.rs:16184`), dentro de los defectos I07c G1?G4 documentados en `docs/I07c-PENDIENTE.md` ?10 y ?10.1. Por la parada dura de este brief no se tocan esas funciones. H1b queda sin cambio productivo: se conserva `!context.deferred_element` en `src/check/types.rs:13267`; los cuatro repros anteriores quedan registrados como DEFECTO CONOCIDO pendiente de decisi?n/corte I07c. La bater?a de nuevos pares, mutantes, puerta completa, RD e identidad solicitada para el camino corregido no se ejecut? porque la parada aplica.

## Mutantes y cierre de evidencia

La evidencia de regresiones, mutantes inversos y heredados, diferencial de identidad, puerta completa, RD, auditoria C0, objetivos y pila se registra en las secciones siguientes. El veredicto de D/D-prima y la aprobacion de fase siguen fuera del alcance del implementador.

## Mutantes heredados evaluados

- `p2` (quitar la rama `Tainted` de `LogicalRight`): SUPERVIVIENTE nominal en la suite completa debug, 2.258/2.258, 75 skipped; SHA restaurado `85cc2f5c9ba0cc692ee6a4e44c21f39b80f209b9c31dee3431f73178606fd6fc`. Se buscaron programas dirigidos con operandos no resueltos; no se obtuvo un contraejemplo distinto entre base y mutante. No se evalua como PASS de release ni como defecto. Programas dirigidos adicionales: `1 and t`, `t and 1`, `1 and a[0]` con `a=[]`, y `1 and (if true then {return;} else {return;})`; base y p2 identicos en ambos verbos, un unico `NX-E0102` sobre el literal I64 incompatible.
- `p4` (lado izquierdo sin `check_here`): MUERTO en debug por `f5_logical_operators_check_both_bool_domains_before_lower` (1 fallo; `cargo nextest` cancelo pruebas restantes al primer fallo). SHA-256 restaurado al hash base `85cc2f5c9ba0cc692ee6a4e44c21f39b80f209b9c31dee3431f73178606fd6fc`.
- `p7` (la rama alternativa `ContextUse::ConstructorPair`): SUPERVIVIENTE en suite completa: debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); SHA restaurado al hash base. Se registra como superviviente nominal sin programa que muestre salida incorrecta.
- `p10` (sustituir la presencia de `expected` por `check_here`): SUPERVIVIENTE en suite completa: debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); SHA restaurado al hash base. No se encontro salida erronea.
- `p12` (omitir la comparacion contextual cuando el resultado trae `Err`): SUPERVIVIENTE en suite completa: debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); SHA restaurado al hash base. No se hallo programa con salida erronea.
- `p13` (incluir `ContextualWhole` en comparaciones aun cuando el elemento sea diferido): MUERTO en debug por la regresion `i07c_s4_context_regressions::contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`; SHA restaurado al hash base. Se preserva `deferred_child.is_some()` en el contexto de selector y se salta la comparacion contextual del solver diferido, sin modificar el solver.
- D confirma `q4` (sin brazo `Never`) y `q6` (mismatch?Bool) como SUPERVIVIENTES nominales tras al menos 6.000 programas sin contraejemplo. No se a?aden tests que no los distingan.

## Mutantes inversos de las regresiones nuevas

Las tres alteraciones siguientes se aplicaron una por vez y la regresion añadida `f5_logical_results_match_statement_and_selector_contexts` las mato. En cada caso `cargo nextest` ejecuto el test dirigido con el perfil default, hubo fallo reproducible y el archivo `src/check/types.rs` se restauro por SHA-256 a `85cc2f5c9ba0cc692ee6a4e44c21f39b80f209b9c31dee3431f73178606fd6fc`:

- `new-m1-statement`: excluir `FactRole::Statement`; fallo de asercion exacta.
- `new-m2-selector`: excluir `FactRole::Selector`; fallo de asercion exacta.
- `new-m3-bool-result`: cambiar el resultado de `Bool and/or Bool` por `Tainted`; MUERTO en el test dirigido (fallo de asercion exacta). SHA-256 restaurado al hash base.

## Verificacion de puerta y comparacion

- Clon limpio del commit `abfde514b4955b4f21d512927e7c5d8995d1eeaf`, tree `4a4686799d6c50e564e286e9a050858b98dd32cd`, rustc `1.99.1 (58cf8f9c3 2026-10-13)`, JOBS=4. `sh scripts/validate.sh`: fmt/clippy sin errores; debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); `f5-stack65.py`: option/result 5/5 cada una. Lib-test `/MAP` can?nico de base `f2d8873`: pareja 59.080 B, margen +7.480 B; H1b: `resume_non_match` 33.240 ? 33.320 B, pareja 59.080 ? 59.160 B, margen +7.480 ? +7.400 B ante 66.560 B. H1b conserva m?s de 1.000 B; el exe suite es informativo (58.728 B, margen +7.832 B). SHA-256 del exe release candidato: `559e75dc3700f1cb6cffd9d01090b540bd96e6126a753241ef70f5d4d2ffb39f`.
- Verificacion RD sobre el exe release candidato: filtro PASS, diferencias de snapshot 0 (informativo), normativo 152/152 pares `check`/`run`.
- `scripts/i07c_c0_span_audit.py`: `G3 span_key audit passed: 240 sites (+2 reviewed additional sites)`; este corte no agrega `span_key`.
- `scripts/objetivo.py`: 15/29. El CLI rechaza `--profile default` con `unknown_profile`; la herramienta oficial omite ese argumento para la mayoria del corpus y usa el perfil por defecto configurado. No se cambio la CLI ni el medidor por quedar fuera del plan. La comparacion propia de 20.000 fuentes contra `origin/main` f2d887330d11de872a2516ba98422320ce40864e sigue ejecutandose; el generador pasa `--profile f0-0005-b-v1` explicito a check/run.

### Resultado de diferencial propio

El generador `docs/validation/F0-0005-H1b-identity-generator.py` construyo 20.000 fuentes deterministas: 10.000 sin logica y 10.000 con `and/or` bajo contextos anotados, retorno de funcion/closure, selector, escritura indexada y `match`. Frente a `origin/main` `f2d887330d11de872a2516ba98422320ce40864e`, no hubo ninguna diferencia en las 10.000 fuentes sin logica. En las 10.000 con logica, los 20.000 pares `check`/`run` difirieron unicamente al convertir el `internal_error`/exit 2 de base en el `NX-E0102`/exit 1 esperado del ADR; cero fallos. Base SHA-256 `52f8a6bd05a42d5deacd13ef3d1dacd04a359e277daffa48a358411c14d01794`; candidato `559e75dc3700f1cb6cffd9d01090b540bd96e6126a753241ef70f5d4d2ffb39f`; perfil explicito `f0-0005-b-v1`. El JSON de resultados tiene SHA-256 `b02503382e7e6898e2d8866cf01b713aabde13f23ea1f13debc02d3a736951fb` y se conserva en el paquete de validacion fuera del repositorio.

`p2` se busco en la base exacta del commit y su mutante, con cuatro programas fuente dirigidos (taint a izquierda/derecha; derecho Bool, diferido o divergente), ambos verbos y `--profile f0-0005-b-v1`: las ocho salidas fueron identicas, cada una con un unico NX-E0102 primario sobre el literal I64 incompatible. Junto a la suite debug 2.258/2.258, queda como superviviente nominal sin contraejemplo, SHA restaurado al original.


## F5-H1b fix3: constructor roles and match coverage (2026-12-02)

This section supersedes the earlier ?H1b queda sin cambio productivo? disposition above. The deferred-selector guard and its I07c defect remain unchanged (D26); this correction neither touches `resolve_pending_projections`, `branch_accept`, union draining, nor any existing test expectation.

### Reproduction and cause

At base `f2d8873`, the array repro emits only the ADR `NX-E0102/type_mismatch` (expected `I64`, found `Bool`, primary on the complete logical expression). The `2cf580f` candidate returned exit 2 `internal_error`. Temporary instrumentation, removed byte-for-byte afterward, exposed `InvalidIr("array element type")`: lowering enters `verify_function` at `src/ir/lower.rs:1452`, which rejects the Bool array element at `src/ir/verify.rs:590`; the compiler error reaches the CLI internal-error arm in `src/main.rs:96-100`. `check` and `run` reproduced the same transition. The mismatched array element had passed the checker because `array_next` marked every concrete expected element type as `deferred_element`; H1b's existing `!deferred_element` condition then skipped the contextual comparison. The f2d8873 path did not have that new skip, so its enclosing `Expression` comparison produced the source diagnostic.

For `match ([[]] and t)`, base emits only `NX-E0103` on the unresolved empty array. The old candidate emitted a spurious `NX-E1304/non_exhaustive` on the match plus that `NX-E0103`. The added `LogicalRight` fallback turned two already-diagnosed incompatible operands into `Type::Tainted`; the logical result then reached coverage as a tainted scrutinee and produced the extra E1304. Restoring the established Bool result for this already-diagnosed operand mismatch retains the original constructor diagnostic and prevents the derived coverage error. No operator/name/span/type filter was added.

### Root correction and regressions

`array_next` now sets `deferred_element` only when its element expectation is unresolved (`Type::Deferred`) or an unresolved pending shape exists. A concrete expectation such as `I64` remains an ordinary constructor context, so `!deferred_element` continues to protect genuinely deferred selector elements while concrete array elements still reach the contextual whole-value check. The `Expression | Statement | Selector` owner set remains as needed for direct sentence and selector values; array elements enter as `Expression` children, and the constructor context is no longer mislabeled deferred. This scopes the behavior by the type-state meaning of the existing flag, not by source spelling or syntax case.

The new test is an additive test in `tests/f0005_b1b.rs`: exact ADR JSON for `and` and `or` across array literal, nested array, `Some`, `Ok`, `Err`, assignment, function and closure returns, call arguments, and an `if` value; exact `NX-E0103` for the constructor match; and controls for `[t]`, `[1,t]`, a valid Bool match, `+`, `<`, and `not`. The test compares `check` and `run`; no test already present was edited or relaxed. Three SHA-restored mutants were killed: concrete array context incorrectly marked deferred (the new constructor test), mismatched logical result changed back to Tainted (the exact coverage test), and Statement/Selector removed from the owner roles (the existing statement/selector test). Source SHA after each restoration: `56aebd76c86b531b9a9daee02a7df50dc34ad480887942c44197a8ccde9384af`.

### Final verification

`sh scripts/validate.sh` exited 0: fmt and clippy `-D warnings` passed; debug 2,259/2,259 (75 profile-skipped) and release 2,261/2,261 (76 profile-skipped); `f5-stack65.py` passed Option and Result 5/5 each. RD was 152/152 `check`/`run` pairs with 0 snapshot differences. C0 remained 240 sites (+2 reviewed additions); no `span_key` was added. Objective corpus remained 15/29.

The final deterministic differential compared 20,000 sources against the exact `f2d8873` release binary under explicit profile `f0-0005-b-v1`, in `check` and `run`. All 10,000 sources without logical operators were byte-identical. Of 10,000 logical sources, 6,815 were identical; the other 3,185 source programs (6,370 verb results) changed only from base `internal_error` to the ADR `NX-E0102` in the seven direct statement/selector roles (455 sources and 910 verb results per role). Constructor and coverage roles had zero differences: 455 each for array literal, nested array, Some, array assignment, and function return of an array; 454 each for closure return of an array, array argument, if-array value, logical match value, constructor match scrutinee, `+`, `<`, `not`, `Ok`, and `Err`. The generator reported zero failures. Base executable SHA-256: `52f8a6bd05a42d5deacd13ef3d1dacd04a359e277daffa48a358411c14d01794`; final release candidate SHA-256: `c5db7372c65ec0d67a42feb7510af5cafb61b7bf24de5fcb3f2e64ba0521c10b`.

Canonical lib-test `/MAP` and prologue measurement with rustc 1.99.1 and `f5-frame-sizes.py`: `drive` 25,840 B + `resume_non_match` 33,320 B = 59,160 B, margin +7,400 B against 66,560 B; the margin is unchanged from the prior H1b candidate and remains above the required +1,000 B. Both original FAIL repro families now match base in check/run and in debug/release: array case yields only NX-E0102; constructor match yields only NX-E0103.

Implementation commit: `557b4ab` (`F5-H1b: preserve constructor logical contexts`).
