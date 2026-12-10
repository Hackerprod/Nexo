# F0-0005 L06b — notas de implementación

Fecha: 2026-12-10. Rama `f5-b3b-l06b`, base `origin/main@61eb1395a2ffc85711f1977067732586c1558005`.
Implementación actual: `bd43061a0de3e13039882b094a82b498e7072f7a`.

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
