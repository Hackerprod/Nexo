# I07c — Análisis de reapertura: resolución de proyecciones en una sola pasada

Estado: **análisis de diseño, sin código ni PASS**. Base: `origin/main` `312d122`. Citas `types.rs:N` = `src/check/types.rs` en ese commit
(los números de `docs/I07c-PENDIENTE.md` §10.1 están desplazados: allí `resolve_pending_projections` aparece en 9208 y `branch_accept` en 16234).
Las ejecuciones se hicieron con el binario ya compilado de F5-H1b (`target-f5-h1b`, debug) y con el de L07b2 (`target-dp-l07b2`), perfil `f0-0005-b-v1`.

## 1. Qué hace hoy el código con una proyección `base[selector]` (base sin forma Array conocida)

**Creación (1 sitio).** En la síntesis de `Expr::Index`, si la base está `Deferred` y su raíz aún no tiene `array_child`, se crea una variable hija
y se registra `ObligationKind::Projection(PendingProjection{base,item,selector,…})` (`types.rs:14168-14188`; struct en `:1199`). El selector se
**clona** (`clone_projection_selector`) con alias de ocurrencias, porque el nodo original ya se visitó una vez en el marco de índice.

**Revisitas (4 sitios + 1 bucle).**
1. `resolve_pending_projections(false)` al cerrar cada bloque (`:11314`) y cada cuerpo de closure (`:4380`, `:4514`); `(true)` una vez al final de `Checker::function` (`:9191`).
   Dentro (`:5226-5380`) cada proyección pendiente se recorre en punto fijo y su **selector se vuelve a sintetizar** con `expr_with_visit_result`:
   una vez sin contexto (`checked_without_context`, `:5254-5262`) y otra con contexto `I64` cuando la base ya es indexable (`:5294`). El selector se tipa, pues, hasta 3 veces (nodo, sin contexto, con `I64`).
2. `branch_accept` (`:16196`) vuelve a comparar el resultado de cada rama de un `if`/`match` contra el contexto; una rama cuyo tipo es `Deferred(item)` de una proyección entra con banderas
   `PendingDomain/PartialNormal/FailedJoin` (`:16225-16260`) y puede emitir su propio `mismatch` (`record_error`, `:16279`, `:16342`) **antes** de que la proyección se resuelva.
3. Bucle de planificación: `checker.planning=true; for _ in 0..=128 { checker.function(..) }` (`:17396-17401`), con `record_error` mudo en planificación (`:5703-5705`): toda la función (y sus proyecciones) se re-ejecuta hasta 129 veces.

**Emisión (todo converge en `record_error`, `:5703`, con dedup por span `emitted_sites`, `:5732`).** Emisores concurrentes de E0102/E1303 sobre el mismo sitio: `resolve_pending_projections`
(`:5260-5370`), `branch_accept` (`:16279`, `:16342`), `if_finish_join` (`:15474`, en línea) y el drenaje de `Checker::function` (`:9294-9497`, uniones ordenadas por `found.start`, `:9305`).
Gana el primero que llegue; el diagnóstico depende de **cuándo** se visitó el sitio, no de qué obligación lo justifica.

**Causa comprobada de la competencia** (Pending `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO`, `I07c-PENDIENTE.md` §10.1): `resolve_pending_projections` corre antes del drenaje y su segunda visita alcanza `branch_accept`,
que vuelve a emitir E0102 en el mismo sitio. El experimento «drenaje como único emisor» (rama `i07c-drain-unico-spike`, `26742a4`/`58a614b`/`3381c9e`) rompió
`i07c_deferred_mutation_cases::m00218_keeps_union_code` y `i07c_s4_context_regressions::index_selector` y se descartó: la hipótesis no está refutada, solo esa implementación.
Además la guarda `!context.deferred_element` (`:13270`) impide comparar el selector con `I64` mientras el elemento está diferido; quitarla produce un 8.º diagnóstico en `tests/i07c_s4_context_regressions.rs`.

## 2. Qué cambiaría una resolución en una sola pasada (modelo rustc)

Fuente: `.scratch/investigacion-inferencia-rustc-informe.md` (rustc `CoerceMany` + cola única de obligaciones con `stalled_on`; ambigüedad solo al final y solo sin errores previos).
Mapeo propuesto (diseño, no probado):
- **Tabla única**: la proyección deja de re-sintetizar el selector. El selector se sintetiza **una vez**, en el nodo `Index`, y su tipo (`Bool`, `I64`, `Deferred(v)`) queda como *obligación de igualdad* `selector ≡ I64` registrada con `stalled_on = {var(selector), root(base)}`.
- **Obligaciones**: `Projection{base,item}` pasa a ser `base ≡ Array(item)` (condicional a que `base` tome forma) más `selector ≡ I64`. Nexo ya tiene el análogo de `stalled_on`: `PendingReaders` (`:2851`) y `EqualityState{Attempting,Rejected,Waiting,Committed}`.
- **Un solo emisor**: ni `branch_accept` ni `resolve_pending_projections` emiten sobre una proyección pendiente; solo el drenaje, con orden por §13.9 (no por `found.start`, ADR l.268) y silencio si ya hay error sobre el mismo sitio.
- **Se retira** la re-síntesis del selector (`:5254`, `:5294`) y, si el diseño converge, la reejecución completa (`:17396`, 129 vueltas) para este caso.

## 3. Qué casos cubriría

Verificado por ejecución (base `312d122`+H1b; `check`, `f0-0005-b-v1`):

| # | Caso | Hoy | Cubierto por una pasada |
|---|---|---|---|
| 1 | `fn Main(){var a=[];a[true and true]=1;}` | `internal_error` (exit 2) | **sí** (E0102 esperado en el selector) |
| 2 | `var a=[];let x=a[a[true and true]];` | `internal_error` | **sí** |
| 3 | `let t=true;let a=[];let x=a[t and t]+1;` | `internal_error` | **sí** |
| 4 | `var a=[[]];a[0][true and true]=1;` | `internal_error` | **sí** |
| 5 | `let t=true;var a=[];let x=a[t and t];` | solo E0103; omite el E0102 que da `a[t]` | **sí** (E0102 del selector) |
| 6 | `var b=[];let pb=Pop(edit b);Push(edit b,1);` (D31) | bloqueado: E0006/L07 (en `f5-b3b-l07b`, resultado de `Pop` con elemento diferido ligado antes de resolver T) | **parcial**: comparte el diferimiento del elemento, pero su causa es el enlace del resultado de `Pop`, no el selector |
| 7 | D1–D3 (133/126/152 B), 17 contraejemplos de B, 12/852 residuales (`I07c-PENDIENTE.md` §10) | pierden/añaden E1303 | **no medido**: son G1–G4 (unión de `if` diferido), que dependen de proyecciones *y* del ancla de unión |
| 8 | F4: `let x=(t and t)/(1<t+1);` omite el error del operando izquierdo | 1 NX-E0102 (falta el izquierdo) | **no**: no hay proyección; es contexto de operando en `Binary` (encargo aparte) |

Resumen: **5 de 5 canarios con selector lógico sobre elemento diferido** (4 `internal_error` + 1 omisión) quedarían cubiertos; 1 parcial (D31); G1–G4 sin medir; F4 no.
Mecanismo del `internal_error`: el *checker* **acepta** el programa (diagnósticos `[]`, `outcome driver_error`) porque no compara el selector `Bool` con `I64`; el IR resultante viola una invariante y `lower` devuelve `InvalidIr` (`src/main.rs:452` (`internal_error_exit`), `src/ir/lower.rs:351`: «InvalidIr es un guard, nunca un diagnóstico»). Es aceptación errónea de núcleo que escapa como `internal_error`.

## 4. Riesgo y coste

Riesgo: (a) el diagnóstico depende de la ruta de visita; cambiar el emisor mueve qué sitio gana cuando dos obligaciones tocan el mismo span (el spike lo mostró en 2 tests); (b) `types.rs` lo tocan F5-B3b/B4/B5 (conflicto textual y de marcos de pila: `drive` 27.536 B, margen ≥ +1.000 B sobre 66.560 B, `AGENTS.md`); (c) 3 FAIL de B y 8 rondas de A ya consumidas en G1–G4 (`I07c-PENDIENTE.md` §10); (d) el ADR ya admite emisión diferida y ordenada (§4.1.2, informe rustc §9), así que se espera sin enmienda, salvo la regla de orden (ADR l.268).

Superficie: ≈ 15 referencias a `resolve_pending_projections/branch_accept/PendingProjection` en `types.rs`; **209 `#[test]`** en 9 archivos de tests de la zona (`i07c_s5b_selector` 8, `i07c_s4_context_regressions` 1, `i07c_deferred_mutation_cases` 8, `i07c_deferred_twins` 14, `i07c_causal_obligations` 60, `i07c_pending_nominal_domain` 38, `i07c_mutant_projection_scale` 1, `i07c_mutation_regressions` 71, `i07c_normative_survivors` 8) y 144 unitarios en `types.rs`; 184 fixtures bajo `tests/fixtures/`; los 20 corpus congelados (151.188 filas) de `docs/validation/i07c-rediseno/`. Sin edición de tests existentes sin OK expreso.

Coste (estimación mía, sin medir): Flujo A de rediseño de la representación (1 addendum + 2–3 rondas de B) y 3–4 cortes de Flujo B: (P0) tabla única y obligación `selector≡I64` sin cambio observable; (P1) migrar `Index` y retirar re-síntesis; (P2) emisor único y orden §13.9; (P3) retirar bucle de planificación para proyecciones. ≈ 2–3 semanas de carril, 12–16 rondas D/D'. Referencia: R6 (C0–C3) tardó del 24-11 al 01-12 y dejó G1–G4 sin cerrar.

## 5. Criterio de decisión «reabrir sí/no»

- **Sí** si se cumplen las tres: (i) ≥ 1 programa mal tipado reproducible acaba en `internal_error`/`InvalidIr` (hoy **4** + 1 omisión; `AGENTS.md` «Qué bloquea»: `InvalidIr` bloquea siempre); (ii) un cambio acotado (guarda/orden) ya fue probado y falló (cumplido: spike, 2 tandas, 2 tests rotos; y `!deferred_element`, 8.º diagnóstico); (iii) el corte P0 puede medirse sin cambiar salida (0 diferencias en los 20 corpus / 151.188 filas, A/D 0/0/0).
- **No** si tras P0 los 5 canarios no pasan a E0102 con 0 diferencias en 852 fuentes con oráculo, o si P1 rompe > 0 de las 209 pruebas de la zona sin justificarse por ADR.
- Del cierre de I07c (49 filas abiertas, `F0-0002-I07c-defectos-abiertos.md`): las proyecciones intervienen en **≥ 6** (F06, M2, F07, F10, F15, F16; F11 y F18 sin verificar), ≈ 12–16 %. Las otras ≈ 40 dependen del ancla de unión y de la restauración atómica y **no** las cierra este cambio. Es decir, reabrir no cierra I07c; elimina el `internal_error` y G1–G4.

**Recomendación: SÍ, como proyecto aparte, después de F5-B3b** (para no pelear `types.rs`), con P0 como spike de un corte con criterio de salida numérico: los 5 canarios pasan de `internal_error` a NX-E0102, D1–D3 y 17 contraejemplos medidos por primera vez contra el oráculo, 0 diferencias nuevas en 852 fuentes y 20 corpus. Si P0 no lo logra, parar y registrar la deuda con fecha (no parchear el lowering: `InvalidIr` no debe convertirse en diagnóstico).

Límites: no se comprobó la traza exacta del `InvalidIr` (sin depurador ni compilación); el reparto de las 49 filas por dependencia es parcial; las estimaciones de cortes son de este análisis, no del coordinador.
