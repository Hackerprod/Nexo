# I07c P0 — obligación única de proyección (propuesta A)

Estado: **diseño para B, sin implementación ni PASS**. Base prevista: `origin/main` `978e138`. Autoridad: F0-0002 §4.1.2.1–7, §13.9 y F0-D15; `I07c-PENDIENTE` §10–10.1. La regla conserva los C independientes y rechaza toda igualdad incompatible de manera atómica. P0 no cambia F4 (operando izquierdo de `Binary`).

## Modelo y única pasada de resolución

Una ocurrencia `base[selector]` crea exactamente un `ProjectionDuty` con `OccurrenceId`, `FactId`, ruta de orden de comprobación, variables de `base` y `item`, término de resultado del selector, sitio de base, sitio de selector, procedencia del contexto y dependencias `{root(base), root(selector)}`. Su **único estado** es `WaitingBase | WaitingSelector | Ready | Rejected(causa) | Committed`; no hay bits `checked_without_context`/`selector_invalid` ni clon del AST del selector. `selector ≡ I64` es una igualdad condicional: se activa si la base tiene cabeza `Array`, incluso con elemento pendiente; una base concreta no Array produce `not_indexable` en la base y cancela solo la obligación derivada del selector. El resto de proyecciones recibe el mismo registro parametrizado por dominio y relación de resultado, sin reglas por forma de fuente.

El selector se sintetiza **una vez** en su marco normal. Sus restricciones propias se registran inmediatamente. Un token de contexto condicional `I64`, con procedencia del índice, se distribuye a sus hojas antes de sintetizarlas (§4.1.2.1, §4.7), pero no se compromete hasta probar indexabilidad; así un `if` selector conserva sus hojas y no necesita resíntesis para recibir contexto. Al concretarse una raíz se despiertan únicamente las obligaciones indexadas por esa raíz. Una evaluación intenta `selector ≡ I64` en la tabla de igualdad existente: éxito compromete la igualdad y enlaza `item` con el hijo de `Array`; fallo restaura **toda** la igualdad, deja candidato C en la ocurrencia original y marca el resultado contaminado para consumidores V, sin impedir restricciones independientes posteriores. Si faltan componentes, queda `Waiting*`; al cierre se decide una vez, se completa el tipo de un conflicto previo con igualdades posteriores compatibles y se aplica la regla de E0103 para constructores irresueltos. `Ready/Rejected/Committed` son terminales para esa ocurrencia durante la pasada final. La cola se ordena por ruta de comprobación (contexto heredado, hijos escritos, resultado), no por `span.start`.

`resolve_pending_projections` deja de clonar/resintetizar selectores (`types.rs` ~5254/5294) y pasa a ser un lector de cambios de raíz que avanza estados y deposita **candidatos**, nunca diagnósticos. `branch_accept` (~16196) y `if_finish_join` (~15474) pueden registrar obligaciones de unión y hechos de rama; si la causa pertenece a `ProjectionDuty`, no llaman a `record_error` por ella. El drenaje de `Checker::function` (~9294) es el **único emisor** de diagnósticos dependientes de proyección: decide C frente a D/V, omite V no serializable, resuelve la prioridad causal y llama una vez a `record_error`. Los emisores de errores independientes ajenos a la proyección conservan su titularidad. `record_error` (~5703) sigue como sumidero y guarda final por sitio, pero su dedup por span no decide cuál de dos causas de proyección gana; esa decisión queda hecha antes, por identidad y orden de obligación (§4.1.2.1, §13.9).

Las escrituras del deber, índice de raíces, unificaciones y candidatos participan en el journal/`AtomicSnapshot` existente: cada intento guarda marca, `commit` o `rollback` restaura tabla, estado, índice, hechos y candidatos como una unidad. No se publica diagnóstico antes del compromiso, por lo que `emitted_sites` no requiere deshacer una emisión prematura. El bucle de planificación de hasta 129 pasadas (~17396) puede seguir descubriendo formas en P0, pero cada pasada tiene generación propia y descarta sus deberes; solo la pasada definitiva emite. Retirarlo requiere medición separada: P0 no presupone que sea seguro.

**Invariantes verificables:** (1) una síntesis de selector y un deber por `OccurrenceId` y generación final; (2) ninguna emisión por proyección antes del cierre, ninguna causa C sustituida por D/V; (3) una igualdad rechazada no deja ni hijo ligado ni candidato de otra generación; (4) una base no Array no presta contexto I64, pero los errores propios del selector sobreviven; (5) la primera incompatibilidad conserva su sitio y tipos completables, no se elige por dedup de span; (6) el planificador no altera la salida de la pasada final; (7) ningún `internal_error`/`InvalidIr`, divergencia debug/release o `check`/`run`. Riesgos: distribución condicional a ramas, restauración del índice al rollback, competencia con unión diferida y aumento de los dos marcos de TYPES; cada uno exige contraejemplos y la medición `/MAP`.

## Derivación previa, aún sin árbitro completo

En C1–C5 se entiende `let t=true` donde figura `t`. Por §4.1.2.3, Array ya da cabeza indexable aunque su elemento esté pendiente; `and` da Bool, incompatible con I64, por lo que el **C requerido** es NX-E0102/type_mismatch sobre la expresión lógica. El constructor `[]` mantiene E0103 solo si ningún contexto compatible determina su elemento al cierre. Son predicciones de diseño, **no** coincidencias verificadas: el oráculo vigente no analiza `and` (véase informe).

| Caso | Fuente distintiva | C exigido o resultado derivado | Razón |
|---|---|---|---|
| C1 | `var a=[];a[true and true]=1` | E0102 `[21,34)` | selector Bool; escritura puede fijar elemento I64 |
| C2 | `var a=[];let x=a[a[t and t]]` | E0102 `[40,47)` | índice interior falla; resultado exterior queda dependiente |
| C3 | `let a=[];let x=a[t and t]+1` | E0102 `[38,45)` | contexto numérico no valida selector Bool |
| C4 | `var a=[[]];a[0][t and t]=1` | E0102 `[37,44)` | segunda base tiene cabeza Array aunque elemento difiera |
| C5 | `var a=[];let x=a[t and t]` | E0102 `[38,45)`; E0103 si elemento final sigue pendiente | selector independiente del elemento |
| S1 | `var a=[];let x=a[true]` | E0103 `[16,18)`, E0102 `[27,31)` | cabeza Array; elemento sin fijador |
| S2 | `var a=[1];let x=a[true]` | E0102 `[28,32)` | selector Bool, elemento I64 |
| S3 | `var a=[];let x=a[true];a=[1]` | E0102 `[27,31)` | asignación posterior completa elemento, no borra conflicto |
| S4 | `var a=[];let x=a[0];a=[1]` | aceptado | selector I64 y elemento completado |
| S5 | `let a=1;let x=a[0]` | E0102/not_indexable `[24,25)` | base I64; selector propio válido |
| 852-1 | `c1-nueva:6737` | E0103 `[67,69)` | `q=[]` sigue irresuelto; `r[0]` toma elemento de `[3]` |
| 852-2 | `c1:21431` | E0103 `[67,69)`; E0102 `[134,136)` | `q=[]` pendiente; `r=[ar]` posterior incompatible |
| 852-3 | `c1-nueva2:522` | E0103 `[67,69)`; E0102 `[132,136)` | `q=[]` pendiente; `r=[true]` completa conflicto posterior |
| 852-4 | `b-projections-2026112403:2525` | E0103 `[52,54)`, `[61,63)`, `[70,72)` | tres constructores pendientes, `q[0]` no fija elemento |
| 852-5 | `b-projections-2026112401:1231` | E0103 `[61,63)` | `q` se completa por `ar`, `r=[]` queda pendiente |

Los S1–S5 y las cinco fuentes completas identificadas por ID en `ifjoinrecord-r2-v2-adjudication.json` coinciden 10/10 en código y primario con `scripts/i07c_rd_oracle.py` (blob `d6fa0fa`). Para C1–C5 la comparación requerida es **NO EVALUADA**; ninguna inferencia por similitud equivale a una salida del oráculo. Por la puerta de Tanda 1 no se autoriza aún `src/`.
