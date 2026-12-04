# F5-F4 — recuperación del primer operando incompatible

## Alcance y autoridad

Esta corrección implementa el diagnóstico preexistente `F5-F4-OMISION-IZQUIERDO` de `Pending.md`, conforme a `docs/correcciones/F5-F4-omision-izquierdo-diagnostico.md`. La base es `d326d7b3d0684f744335ad23be9869e429a049b9`; el diagnóstico raíz se observó también en el estado de `types.rs` de `312d122`. La reorganización D35 deja F5-L07b en pausa; F4 no toca proyecciones ni I07c.

## Causa raíz y corrección

Un operando `and/or` aporta `ContextualWhole`. Bajo el hecho de rol `Operator`, `contextual_value` no lo compara con I64 en ese sitio, de modo que el chequeo del dominio aritmético izquierdo queda para `BinaryLeft`. Si el lado derecho contiene un defecto propio, su merge marca `tainted` antes de ejecutar `BinaryLeft`; el manejador atribuye erróneamente esa taint al izquierdo y suprime NX-E0102.

En `Frame::BinaryIndependentRight`, `merge_child(binary_fact, visit, false)` conserva la taint izquierda al preparar `BinaryLeft`. `finish_independent_binary_left` (`#[inline(never)]`) ejecuta ese chequeo y después reincorpora la taint derecha con OR; además reduce el marco de `drive` para respetar el presupuesto de pila. No filtra por operador, tipo, nombre, span o forma de fuente. No toca representación de proyecciones, selección de I07c ni `span_key`.

## Oráculo manual derivado del ADR

F0-0005 A2 §13.17 exige `I64` para `+ - * / %` y diagnostica el primer operando incompatible de izquierda a derecha; por ello `t and t` o `t or t` es el primer error de dominio. El diagnóstico NX-E0102 señala ese operando con `expected_type=I64`, `found_type=Bool` y relación `found_type`; el dominio intrínseco no añade una relación `expected_type`. F0-0002 §4.1.2 mantiene las prioridades locales: se conserva el defecto independiente del otro hijo, sin repetir el error de dominio de la misma operación.

- S1–S11: error izquierdo esperado en `[28,35)`, salvo S2 `[28,34)` y S10 `[29,35)`; más un error derecho en el span exacto transcrito en el caso.
- Q7: tres diagnósticos en orden de fuente: dominio izquierdo `[33,40)` (I64/Bool), igualdad `[54,55)` (Bool/I64, expected span `[46,50)`), y `>=` `[70,72)` (I64/Bool, found span `[61,68)`).
- C1–C4 y C6 conservan sus dos errores ADR; C5 conserva solo `[28,35)` porque no debe repetirse el error de dominio derecho.

Los esperados de test son literales JSON transcritos de esta derivación, independientes del binario probado.

## Reproducción y regresiones

Los binarios base privados de `d326d7b` tienen SHA-256 debug `733492720a16ebe300495745367f7f964a8f517b32dfeff809b4c7acb7c455b0` y release `c5db7372c65ec0d67a42feb7510af5cafb61b7bf24de5fcb3f2e64ba0521c10b`. Se ejecutaron S1–S11, Q7 y C1–C6: 18 fuentes × check/run × debug/release = 72 invocaciones. La base coincide en todos los perfiles/modos: S1–S11 omiten el diagnóstico izquierdo; Q7 produce dos y omite el tercero.

Las altas en `tests/f5_f4_omission_regressions.rs` comprueban el JSON completo en check y run para esos 18 programas. También cubren la matriz 5 aritméticos × `and/or` izquierdo × comparison/if/and-con-hijo-defectuoso/or-con-hijo-defectuoso: 40 programas, dos modos, contra base y candidato (160 invocaciones); la matriz obtuvo el error izquierdo y el derecho esperado en todos los casos de la copia candidata debug. Ningún test previo fue editado.

- `tests/i07c_s4_context_regressions.rs`: PASS 1/1.
- Pruebas dirigidas `boundary_` de `check_against_context_one`: PASS 17/17.
- Mutantes del parche final, perfil `default`, suite F4 sin fail-fast: `revert` (SHA mutante `81c09c8d0819d02de370c4a51a576aced85e8bb601e19560fb0ed8fcc15273c3`), `only_and` (`c79d9eb439241bbacabc89ce00b33ce659ffbc1dba2977f063dcdba4b797468d`) y `only_division` (`8ccdeebac2a8aa327a90385cc1a139406866512565ed91a09dd12a44e2c7aa6d`) fueron muertos por los pares F4 (exit 100). Después de cada mutante se restauró exactamente `types.rs` al SHA-256 `68f103c6522204d8e5874b4cb262a9b235f6898dd716a78c37be5957b9dac756`.
- RD sobre binario candidato privado: 152/152 pares normativos; diferencias de snapshots informativas 0. (El `target/debug/nexo.exe` no se usó para este veredicto porque el target se recompiló con árboles mutantes.)

## Barrido diferencial

`transitions.json` admite la transición explícita `F4-operando-izquierdo-logico`: solo los diagnósticos recuperados de esta familia de expresiones rechazadas explican diferencias. `scripts/f5_sweep/f4_gen.py` genera 20.000 fuentes propias únicas, cubriendo los cinco operadores, `and/or` a izquierda y cuatro clases de defecto derecho; `f4_campaign.py` las compara en base/candidato, debug/release. La campaña final compara binarios base `733492720a16ebe300495745367f7f964a8f517b32dfeff809b4c7acb7c455b0` / `c5db7372c65ec0d67a42feb7510af5cafb61b7bf24de5fcb3f2e64ba0521c10b` y candidatos `33a24a62773c315f8b28dfe1bce0be6113d0f99472c5c463fa15b9406984ac2d` / `4d2f5f9f2b7fd7000b011a8b7fd87fa4a41ffcd79c75efa3aa6d4e9520a8dfa9`. SHA del corpus propio: `88ea878a57b1eda86a9521a232acf21878768ac14ccaa9295de33907bce97902`.

El barrido estándar completo procesó 30.600 fuentes (seed 1; corpus SHA-256 `952bd37a02834d3643027087f749951b9a9dc851a25d6b84d29152c246fea4a3`): 27.194 iguales y 13.600 transiciones F4 esperadas; cero `correcto->distinto no explicado` y cero diferencias inexplicadas. El corpus también contiene 80 fuentes preexistentes que producen `internal_error` idéntico en base y candidato (640 invocaciones); no hubo ningún `internal_error` nuevo. La primera ejecución tuvo seis timeouts de 20 s en seis fuentes; el clasificador contó dos como `internal_error nuevo`, cuatro como mejoras (el candidato devolvió diagnóstico mientras base expiró) y seis divergencias debug/release. Conservé ese informe. Repetí aisladas esas seis fuentes para base/candidato, debug/release y check/run (48 invocaciones, límite 60 s): 0 timeout; cada salida fue rechazada con el mismo diagnóstico en los cuatro binarios y ambos verbos. La evidencia de seguimiento confirma que las seis diferencias del primer informe fueron temporales; no las presento como PASS silencioso ni como defectos nuevos. Informe bruto y reproducción aislada permanecen junto a los binarios y resultados de esta sesión fuera del árbol versionado.

## Validación completa y límites

- `scripts/validate.sh`: PASS sobre el código final; debug 2.261/2.261 (75 omitidos) y release 2.263/2.263 (76 omitidos). Incluye fmt, clippy `-D warnings`, selección nextest y pila TYPES 65 KiB 5/5 para `option_match126` y `result_match126`.
- `f5-frame-sizes.py` con rustc 1.99.1, perfil test por defecto, `/MAP` y prólogo: `drive` 25.840 B, `resume_non_match` 33.160 B, pareja 59.000 B, margen **+7.560 B** sobre 66.560 B (mínimo +7.400 B). SHA del ejecutable lib-test `22abb93d60954728e4af770cce1eaeb01f53c093841be36535bc49d85a4bf6b3`.
- RD normativo: debug y release 152/152 pares cada uno; diferencias de snapshots 0 (informativas). Objetivo 15/29. Auditor C0: 240 sitios, sin altas de `span_key` por este cambio. El barrido propio y el estándar no exhibieron cambios de programa no explicados; el único incidente operativo del barrido estándar fueron seis timeouts transitorios que no reaparecieron en las repeticiones aisladas.
- Fuera de alcance: no se resuelven otros hallazgos o lagunas; no se amplía F4 a proyecciones, temporales u orden de cierre.


