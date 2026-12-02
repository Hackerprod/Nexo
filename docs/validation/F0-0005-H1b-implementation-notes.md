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

## Mutantes y cierre de evidencia

La evidencia de regresiones, mutantes inversos y heredados, diferencial de identidad, puerta completa, RD, auditoria C0, objetivos y pila se registra en las secciones siguientes. El veredicto de D/D-prima y la aprobacion de fase siguen fuera del alcance del implementador.

## Mutantes heredados evaluados

- `p2` (quitar la rama `Tainted` de `LogicalRight`): SUPERVIVIENTE nominal en la suite completa debug, 2.258/2.258, 75 skipped; SHA restaurado `85cc2f5c9ba0cc692ee6a4e44c21f39b80f209b9c31dee3431f73178606fd6fc`. Se buscaron programas dirigidos con operandos no resueltos; no se obtuvo un contraejemplo distinto entre base y mutante. No se evalua como PASS de release ni como defecto. Programas dirigidos adicionales: `1 and t`, `t and 1`, `1 and a[0]` con `a=[]`, y `1 and (if true then {return;} else {return;})`; base y p2 identicos en ambos verbos, un unico `NX-E0102` sobre el literal I64 incompatible.
- `p4` (lado izquierdo sin `check_here`): MUERTO en debug por `f5_logical_operators_check_both_bool_domains_before_lower` (1 fallo; `cargo nextest` cancelo pruebas restantes al primer fallo). SHA-256 restaurado al hash base `85cc2f5c9ba0cc692ee6a4e44c21f39b80f209b9c31dee3431f73178606fd6fc`.
- `p7` (la rama alternativa `ContextUse::ConstructorPair`): SUPERVIVIENTE en suite completa: debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); SHA restaurado al hash base. Se registra como superviviente nominal sin programa que muestre salida incorrecta.
- `p10` (sustituir la presencia de `expected` por `check_here`): SUPERVIVIENTE en suite completa: debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); SHA restaurado al hash base. No se encontro salida erronea.
- `p12` (omitir la comparacion contextual cuando el resultado trae `Err`): SUPERVIVIENTE en suite completa: debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); SHA restaurado al hash base. No se hallo programa con salida erronea.
- `p13` (incluir `ContextualWhole` en comparaciones aun cuando el elemento sea diferido): MUERTO en debug por la regresion `i07c_s4_context_regressions::contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`; SHA restaurado al hash base. Se preserva `deferred_child.is_some()` en el contexto de selector y se salta la comparacion contextual del solver diferido, sin modificar el solver.

## Mutantes inversos de las regresiones nuevas

Las tres alteraciones siguientes se aplicaron una por vez y la regresion añadida `f5_logical_results_match_statement_and_selector_contexts` las mato. En cada caso `cargo nextest` ejecuto el test dirigido con el perfil default, hubo fallo reproducible y el archivo `src/check/types.rs` se restauro por SHA-256 a `85cc2f5c9ba0cc692ee6a4e44c21f39b80f209b9c31dee3431f73178606fd6fc`:

- `new-m1-statement`: excluir `FactRole::Statement`; fallo de asercion exacta.
- `new-m2-selector`: excluir `FactRole::Selector`; fallo de asercion exacta.
- `new-m3-bool-result`: cambiar el resultado de `Bool and/or Bool` por `Tainted`; MUERTO en el test dirigido (fallo de asercion exacta). SHA-256 restaurado al hash base.

## Verificacion de puerta y comparacion

- Clon limpio del commit `abfde514b4955b4f21d512927e7c5d8995d1eeaf`, tree `4a4686799d6c50e564e286e9a050858b98dd32cd`, rustc `1.99.1 (58cf8f9c3 2026-10-13)`, JOBS=4. `sh scripts/validate.sh`: fmt/clippy sin errores; debug 2.258/2.258 (75 omitidos), release 2.260/2.260 (76 omitidos); `f5-stack65.py`: option/result 5/5 cada una. Lib-test `/MAP` canonico informado por H1: pareja 59.080 B, margen +7.480 B ante 66.560 B; el exe suite es informativo (58.728 B, margen +7.832 B). Ambos conservan mas de 1.000 B. SHA-256 del exe release candidato: `559e75dc3700f1cb6cffd9d01090b540bd96e6126a753241ef70f5d4d2ffb39f`.
- Verificacion RD sobre el exe release candidato: filtro PASS, diferencias de snapshot 0 (informativo), normativo 152/152 pares `check`/`run`.
- `scripts/i07c_c0_span_audit.py`: `G3 span_key audit passed: 240 sites (+2 reviewed additional sites)`; este corte no agrega `span_key`.
- `scripts/objetivo.py`: 15/29. El CLI rechaza `--profile default` con `unknown_profile`; la herramienta oficial omite ese argumento para la mayoria del corpus y usa el perfil por defecto configurado. No se cambio la CLI ni el medidor por quedar fuera del plan. La comparacion propia de 20.000 fuentes contra `origin/main` f2d887330d11de872a2516ba98422320ce40864e sigue ejecutandose; el generador pasa `--profile f0-0005-b-v1` explicito a check/run.

### Resultado de diferencial propio

El generador `docs/validation/F0-0005-H1b-identity-generator.py` construyo 20.000 fuentes deterministas: 10.000 sin logica y 10.000 con `and/or` bajo contextos anotados, retorno de funcion/closure, selector, escritura indexada y `match`. Frente a `origin/main` `f2d887330d11de872a2516ba98422320ce40864e`, no hubo ninguna diferencia en las 10.000 fuentes sin logica. En las 10.000 con logica, los 20.000 pares `check`/`run` difirieron unicamente al convertir el `internal_error`/exit 2 de base en el `NX-E0102`/exit 1 esperado del ADR; cero fallos. Base SHA-256 `52f8a6bd05a42d5deacd13ef3d1dacd04a359e277daffa48a358411c14d01794`; candidato `559e75dc3700f1cb6cffd9d01090b540bd96e6126a753241ef70f5d4d2ffb39f`; perfil explicito `f0-0005-b-v1`. El JSON de resultados tiene SHA-256 `b02503382e7e6898e2d8866cf01b713aabde13f23ea1f13debc02d3a736951fb` y se conserva en el paquete de validacion fuera del repositorio.

`p2` se busco en la base exacta del commit y su mutante, con cuatro programas fuente dirigidos (taint a izquierda/derecha; derecho Bool, diferido o divergente), ambos verbos y `--profile f0-0005-b-v1`: las ocho salidas fueron identicas, cada una con un unico NX-E0102 primario sobre el literal I64 incompatible. Junto a la suite debug 2.258/2.258, queda como superviviente nominal sin contraejemplo, SHA restaurado al original.
