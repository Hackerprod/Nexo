# I07c — drenaje único E1303, segunda y última tanda

**Veredicto C: DESCARTADO; sin PASS.** Rama `i07c-drain-unico-spike`, base main `86be04e`, tanda 1 `58a614b`. Se detuvo en el primer fallo de `validate.sh`; D12 y las mediciones de efecto no se ejecutaron. No se cambiaron tests ni `main`.

## Causa comprobada y única corrección intentada

En `indexed_union_code_change.n`, `if_finish_join` clasifica `NX-E1303` para `ar` `[97,99)` y guarda el `Diagnostic` completo en `ObligationKind::Join` (`src/check/types.rs:15564–15565`, `:6650–6669`). Antes del drenaje, `Checker::function` llama `resolve_pending_projections` (`:9208`): esa segunda visita alcanza `branch_accept` (`:16234`) y emite `NX-E0102/type_mismatch` en **el mismo sitio**. La traza `D:/nexo-work/spike-out/t2-backtrace.txt` confirma la secuencia E1303 congelado → E0102 emitido → E1303 descartado por `emitted_sites` (`:5717`, `:9316–9317`). La clasificación inicial de E1303 era correcta; no se reclasifica ese objeto al drenar. Lo que cambia es el ganador de la deduplicación, por la nueva emisión tardía.

La única regla añadida al drenaje: un diagnóstico `Join` ya clasificado gana su sitio frente a uno derivado durante la revisión de proyecciones; el primer `Join` congelado gana entre iguales. Son 11 líneas en `src/check/types.rs:9315–9329`, sin nuevos bits `legacy`, reservas por consumidor ni libro de igualdades. En debug, `m00218_keeps_union_code` vuelve a `NX-E1303@[97,99)` y conserva `NX-E0103@[103,105)`. Parche incremental `D:/nexo-work/spike-out/t2.patch` (SHA-256 `0a80bca1c75e228fbd06e95af48e27339b7dcf82d9cdc02007f4ddd08d7be850`); parche completo desde main `t2-full.patch` (SHA-256 `b0b099d8ef136f9c00baa97ddf1f0ad7184828bde1173df700c2d936af6c58e9`).

## Puerta y parada

`validate.sh` bajo `heavy-lock` (`i07c-spike`, target D:, jobs 4): fmt y clippy verdes; nextest debug detuvo en el primer fallo después de **1.767/2.243** ejecutadas: 1.766 pasaron, una falló, 476 no se ejecutaron. No hubo release, `f5-stack65.py` ni `/MAP`. Log `D:/nexo-work/spike-out/t2-validate.log` (SHA-256 `a33fea320b20ac028688d5128ab2a286a5eeb9689845f199e63e53880c0842fa`).

El fallo es `i07c_s4_context_regressions::contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`, caso `index_selector` en `tests/i07c_s4_context_regressions.rs:43`. Main y el oráculo protegido emiten `NX-E0102/type_mismatch` en `[166,180)` con `expected_type=I64`, `found_type=Array<Array<I64>>`; el candidato lo retira y emite `NX-E0102/type_mismatch` en `[171,172)` con `expected_type=Bool`, `found_type=Array<Array<I64>>`. Los otros seis diagnósticos coinciden. Fuente y salidas JSON: `D:/nexo-work/spike-out/t2-index-selector.n`, `t2-index-main.json`, `t2-index-candidate-debug.json`. El binario release anterior a la corrección de 11 líneas produce el mismo desvío; por tanto es un fallo latente de la tanda 1, no una consecuencia de la nueva prioridad. Corregir ese cambio de sitio exige otra regla distinta de la prioridad y excede la única corrección autorizada. **Parada definitiva: no habrá tercera tanda.**

| Conjunto | Tanda 2 |
|---|---|
| Test m00218 | E1303 restaurado en debug |
| Puerta completa | FALLA en `index_selector`; release y pila no evaluados |
| D12, 20 corpus / 151.188 filas | No evaluado por parada |
| D1–D3; 17 de B; 12 residuales; 15 D6; mínimos 127/160/159/162 B | No evaluados por parada |
| Auditoría 852, barrido 100.000, D14 N=8.000 | No evaluados por parada |

No hay mejora de conjunto demostrada. El desvío de `index_selector` conserva el resultado `rejected`, pero cambia el span primario y el tipo esperado de una regla de núcleo. La hipótesis del drenaje único sigue sin medir efecto; la implementación acotada queda descartada por esta regresión reproducible.
