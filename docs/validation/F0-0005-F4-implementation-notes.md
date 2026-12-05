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

## Ampliación D41: asignaciones indexadas y elemento diferido

En el flujo de `Checker::drive`, la continuación de `AssignmentPlace` devolvía de inmediato
cualquier error del lugar asignable. Eso omitía por completo la visita del valor a la derecha,
incluidos sus diagnósticos independientes. La corrección extrae esa continuación a
`resume_assignment_place`: conserva el error del lugar, marca el hecho de asignación como tainted
y continúa con el valor usando un tipo desconocido para el lugar. La misma ruta sirve para
`z[E]=rhs`, `z[E]+=rhs`, `z[a[E]]=rhs`, `q[0][SEL]=v` y `q[SEL][0]=v`; no selecciona por forma,
operador ni texto fuente. El sitio inventariado `span_key(value.span())` continúa en
`resume_non_match`, sin aumentar el inventario C0.

La batería nueva contiene 960 variantes representativas de asignaciones simples, compuestas,
anidadas y bidimensionales: `and/or` izquierdo × cinco operadores aritméticos × cuatro defectos
del operando derecho × seis formas del lugar × valores derechos compatibles e incompatibles.
Sus JSON esperados se derivan de F0-0005 A2 §13.17 y de las prioridades locales de F0-0002 §4.1.2,
y comprueban la salida completa de `check` y `run`.

D41 permite que al recuperarse el error izquierdo aparezcan en la zona de elemento diferido los
diagnósticos que ya emite el drenaje existente: E0102 izquierdo recuperado y E0103 de `[]` cuando
el selector inválido no fija el elemento. No se añadió código en `resolve_pending_projections`,
`branch_accept` ni el drenaje. Doce casos adicionales (D01–D12) fijan JSON esperado derivado a
mano: `[]`, `[[]]`, escrituras simples/compuestas y lugares anidados, selector con `and/or` y
operando derecho defectuoso, y valor de asignación compatible/incompatible. Estos son los únicos
cambios de salida autorizados en la zona diferida; sus resultados de validación se consignan
abajo tras completar el barrido.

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

## Revalidación D41 — estado actual

La corrección en raíz conserva el diagnóstico del lugar fallido y visita el RHS mediante
`resume_assignment_place`. La causa del caso `z[E]=rhs` con arreglo concreto era perder el contexto
de tipo del elemento al convertir el lugar fallido a `Tainted`; la causa del caso `z=[]` era que
ese contexto no debe inferir una proyección cuando el selector no es válido. La regla ahora retiene
el tipo del lugar solo cuando la ruta semántica produjo un error de dominio del operando izquierdo
de una operación aritmética. `known_assignment_place_type` recupera tipos ya concretos recorriendo
el binding y los índices del lugar; no infiere tipos para proyecciones aún diferidas. El origen se
marca al producirse el diagnóstico de dominio, no mediante filtros de fuente, forma de lugar ni
nombre. Un error de lugar sin esa marca conserva la terminación anterior y no habilita nuevos
diagnósticos del valor. No se tocó `resolve_pending_projections`, `branch_accept` ni el drenaje diferido.

Se añadieron 960 pares indexados con JSON completo de `check` y `run`, y 12 casos D01–D12 de
elemento diferido con esperados transcritos manualmente de F0-0005 A2 §13.17 y F0-0002 §4.1.2,
incluido E0103 para `[]`/`[[]]` cuando el selector inválido no fija el elemento. Los ocho tests F4
dirigidos pasan, incluidos los seis roles de escritura, sus valores compatibles/incompatibles y
el control de selector Bool que no aporta contexto.

La puerta completa sobre este árbol terminó: debug 2267/2267 (75 omitidos), release 2269/2269
(76 omitidos), `option_match126`/`result_match126` 5/5 en debug a 65 KiB. La comprobación
explícita `contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli` pasó 1/1. RD dio 152/152
pares en debug y release, snapshots informativas 0; auditoría C0: 240 sitios y cero altas.
Medición `/MAP` sobre el lib-test exacto con rustc 1.99.1: `drive=25.840 B`,
`resume_non_match=31.912 B`, pareja 57.752 B, margen canónico **+8.808 B** sobre 66.560 B
(mínimo exigido +7.400 B); ejecutable SHA-256 `312427f17f6222ae1c98ab31ad36935cfaceeba3ed89020242590ba126141486`,
mapa SHA-256 `5e296cd7751f69615161d62f8fc93ba53cf1326f14d00ca4e91ed0107fec0d8e`.
El r3 previo (seed 41, 3.845/20.000) pertenece a un árbol anterior. En r4, a 11.243/20.000,
el clasificador encontró 44 transiciones no explicadas, todas por contexto RHS en asignaciones
compuestas con selector lógico inválido sin fallo aritmético izquierdo F4. Repro mínimo:
`fn Main(){let t=true;var a=[true];let j=JoinArrays(a,a);a[t and t]+=true;}`. Base daba E0006
del lugar y E0102 del selector; la recuperación amplia añadió un E0102 para el valor. Se corrigió
la causa raíz: solo continúa con contexto RHS cuando el error del lugar coincide con el diagnóstico
de dominio izquierdo aritmético que el verificador marcó; los demás errores del lugar conservan
la terminación previa. r4 se detuvo al primer hallazgo y sus conteos no son evidencia de éxito.
El intento r5 también se descartó: la puerta usó el target local del clon y el barrido reutilizó
binarios persistentes de un árbol previo, lo que reprodujo la misma diferencia de r4 y divergió
debug/release. La puerta y el barrido r6 usan explícitamente `D:/nexo-work/target-f5-f4`; no se
atribuyen al árbol actual los conteos r5.

La repetición r6 con el arnés oficial `origin/main` `28b29e5`, bases `d326d7b`, seed 41, los siete
roles de lectura/escritura indexada y límite 20.000 terminó completa. La validación de C está cerrada
en la rama; falta la revisión independiente D/D'.

### Evidencia final C — F5-F4 D41

El barrido oficial `scripts/f5_sweep/cli.py` comparó base de `d326d7b` y arnés `origin/main` `28b29e5`
con los binarios del gate actual, seed 41, perfil `f0-0005-b-v1`, 20.000 programas únicos y roles
`widx_assign,widx_compound,widx_nested_sel,widx_2d_outer,widx_2d_first,ridx_2d_outer,ridx_2d_first`.
El SHA-256 de corpus es `63adebf6ac4048abe99b4a8cac52103251af8b6d905726e93cf8fa376ef8a2b2`; el reporte
clasifica 15.156 programas iguales y 19.376 transiciones esperadas `F4-left-diagnostic` (conteo por
salida de perfil/verbo). Hubo **0** pérdidas de diagnóstico de base, **0** `internal_error` nuevo,
**0** `correcto->distinto no explicado`, **0** divergencias debug/release y **0** divergencias check/run.
Las transiciones corresponden a la recuperación del diagnóstico F4 clasificada por el arnés. En las
1.807 fuentes únicas del barrido con contenedor `[]` o `[[]]` que difirieron, la salida solo añadió
NX-E0102 del selector y, donde el elemento pendiente se drenó, NX-E0103 del constructor vacío: 5.648
salidas diferenciales por perfil/verbo, cero diagnósticos perdidos y ningún otro código/subcausa/span
alterado. D01–D12 son los pares manuales que derivan esas reglas en los seis contextos pedidos; no se
cambió el código del drenaje. SHA-256: `meta.json`
`0c7428d9f70d10c90263f4d9c1a7f6a27153a52adcab01963f80999c04b3d7ea`, `results.jsonl`
`6fbbc35b4d998e54d317056eebb682ecec1a2e3f8825a213a8a6a46bf292d64e`, `report.json`
`d3091082452dda34eb3bca10895356b170994cfc9039e766bf2b76f9f6aedfa9`.
Binarios candidatos: debug `4c606553ad92241eeefe97bb47599e9fc216909df1031b61d567ee43ea9889d8`, release
`8b0d263fc15ca970d7d6a839a57cdb1d93a46203e30eeb25f083e9ab8eef889c`.

La puerta completa actual pasó con target persistente `D:/nexo-work/target-f5-f4`: debug 2267/2267
(75 omitidos), release 2269/2269 (76 omitidos), pila `option_match126` y `result_match126` 5/5
cada una a 65 KiB. La reserva medida se mantiene en 57.752 B para el par de marcos y margen
canónico **+8.808 B**; RD 152/152 por perfil; auditoría C0 240 sitios; la regresión explícita
`contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli` pasó 1/1.

Mutantes de núcleo, todos ejecutados con `--profile default` y suite completa, sin filtrar ejecutables;
cada corrida restauró `src/check/types.rs` al SHA-256 `26ba758ac3f5c6baef9ce600e5bf52218970846d4666f2217f158d29f4a4bc16`.
Omitir `|= right_tainted`, invertir a `|= !right_tainted`, limitar el merge a `result.is_ok()`, y el
mutante `only_division` murieron con pruebas F4 nuevas. Los mutantes D' de omisión e inversión también
murieron, incluido el contraejemplo exacto de taint derecho con comparación posterior. La mutación de
asignación directa `= right_tainted` falló primero una regresión preexistente no relacionada cuando se
usó fail-fast; se repitió la suite completa sin fail-fast, con resultado 2262/2267 y cinco fallos,
incluida `f4_merges_right_taint_without_erasing_left_taint` (regresión nueva que exhibe el mutante).
La suite base del gate completo pasa sin esos fallos. Evidencia bruta de mutantes fuera del árbol:
`D:/nexo-work/f5-f4-out/mutations-r6/`.

Estado de C: implementación, evidencia, barrido, mutación y puerta mecánica completos; lista para D/D'.
No se declara PASS de D/D', integración a main ni aprobación de fase.

### Cierre D r2 — n7, mutantes muertos y pérdidas L1–L3

La regresión `f4_recovered_selector_preserves_concrete_assignment_place_type` añade el contraejemplo n7
como alta pura. El `a[0]=true` previo fija el elemento a Bool; por ello la salida normativa completa
conserva el diagnóstico de selector izquierdo `[43,50)` (I64/Bool), el hijo derecho independiente
`[55,56)` (I64/Bool) y el conflicto posterior de asignación `[61,62)` (Bool/I64, origen relacionado
`true` `[35,39)`). El esperado se transcribió de A2 §13.17 y §4.1.2.3, no se tomó del candidato.
Se comprueba en `check` y `run`. n7 se mutó para no recuperar el tipo concreto y la prueba aislada
falló como se esperaba (nextest exit 100: faltaba el tercer diagnóstico). Tras restaurarlo,
`src/check/types.rs` volvió exactamente a SHA-256 `B3012DA4CB9150038FE3E2772E701672271D791A6D6F12C4DC5E4F59F3AE6FFB`;
el diff de la mutación quedó guardado fuera del árbol versionado.

Se retiró la recuperación redundante `.or(recovered_place_type)` del tipo esperado y su condición
correspondiente en `expected_span`. En la ruta alcanzable, el tipo concreto o la proyección esperada
ya determina esos campos; n10 y n11 no cambiaron ninguna salida en 2.994 programas. El tipo
recuperado sigue alimentando el RHS y el tipo de la asignación, por lo que se elimina solo la
alternativa no alcanzable. La puerta completa se repite tras esta reducción.

Lagunas preexistentes que quedan para `Pending.md` del coordinador, sin cambios en este corte:

- n16: `fn Main(){let t=true;let b=false;var z=[];z[0]=true;z[0][(t or b)-(t<t+t)]=1+true;}`.
  El mutante «cualquier sitio recuperable» conserva el contexto suficiente para informar el defecto
  independiente del RHS; el candidato lo pierde. Esa conservación sigue mejor §4.1.2.5, que obliga
  a recorrer hijos independientes y no suprimir C por contaminación de otra ocurrencia.
- m13: `fn Main(){let t=true;let b=false;let n=3;let x=((n and ((b or t)+1)) or (1<t));}`.
  Forzar la taint hace aparecer el diagnóstico independiente de `<` que el candidato omite; ese
  comportamiento del mutante es más conforme a §4.1.2.5. No se corrige aquí.

| Caso y programa | Salida de `main` | Salida del candidato | Derivación manual de §4.1.2.3 y §4.1.2.5 |
|---|---|---|---|
| L1 `fn Main(){let t=true;var z=[1,2];let y=z[(t and t)/(1<t+1)][0];}` | `NX-E0102/not_indexable` en el acceso exterior; `NX-E0102/type_mismatch` en `t` `[54,55)` | `NX-E0102/type_mismatch` en `t and t` `[42,49)` y en `t` `[54,55)` | Esperados: C izquierdo con `expected_type=I64`, `found_type=Bool`, primario `[42,49)`; C interno con `I64`/`Bool`, primario `[54,55)`. El `not_indexable` exterior necesita la validez de la selección que ya falló, así que es V y se omite. |
| L2 `fn Main(){let t=true;var z=[true];let y=-(z[(t and t)/(1<t+1)]);}` | `NX-E0102/type_mismatch` en el acceso dentro de `-`; `NX-E0102/type_mismatch` en `t` `[57,58)` | `NX-E0102/type_mismatch` en `t and t` `[45,52)` y en `t` `[57,58)` | Esperados: C izquierdo con `I64`/`Bool`, primario `[45,52)`; C interno con `I64`/`Bool`, primario `[57,58)`. El tipo de `z[S]` para el consumidor `-` depende del selector ya inválido; el mismatch exterior es V y se omite. |
| L3 `fn Main(){let t=true;let b=false;var z=[[]];z[(t and t)/(1<t+1)][0]+=z[0];}` | C en `t and t` `[47,54)`; C en `t` `[59,60)`; `NX-E0103` sobre consumidor `[0]` `[64,67)` | C en `t and t` `[47,54)`; C en `t` `[59,60)` | Esperados: esos dos C del selector, ambos `NX-E0102/type_mismatch` con `I64`/`Bool`. El `NX-E0103` perdido se ancla en el consumidor `[0]` de `z[S]`, no en el constructor `[]`; necesita el resultado/indexabilidad del acceso inválido, por lo que es V. La obligación propia de un constructor irresuelto sería C con primario sobre el constructor, preservada por §4.1.2.2; no es el diagnóstico L3 reportado. |

Las tres pérdidas de `main` son V conforme a §4.1.2.5: la primera y la segunda necesitan la validez
de una base/acceso previo; la tercera necesita el resultado de `z[S]` para comprobar el selector
exterior. No se añadió excepción para L1–L3 ni se tocó la zona diferida.

### Cierre mecánico C — F5-F4 r3

Tras retirar n10/n11, `sh scripts/validate.sh` pasó con el target persistente `D:/nexo-work/target-f5-f4`:
debug 2268/2268 (75 omitidos), release 2270/2270 (76 omitidos); pila `option_match126` y
`result_match126` 5/5 cada una a 65 KiB. Con `/MAP` y rustc 1.99.1, `drive=25.840 B`,
`resume_non_match=31.912 B`, pareja 57.752 B y margen canónico **+8.808 B** sobre 66.560 B
(mínimo +7.400 B). El ejecutable lib-test medido tiene SHA-256
`07e11174fab2c96d7e6a94eb38be14103a341dcde7cecf8991657880b344c445`; el mapa,
`d0b9fb2b6b8dfdeb8930050fe88064dcab4389a170b286533daf6fc1cbbb7eb0`. RD: 152/152 pares en
debug y release; C0: 240 sitios. Pasaron 1/1 la regresión n7 y 1/1
`contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`.

El barrido completo de 10.000 programas usó el `scripts/f5_sweep` de `origin/main`, seed 41,
perfil `f0-0005-b-v1`, roles `widx_assign,widx_compound,widx_nested_sel,widx_2d_outer,
widx_2d_first,ridx_2d_outer,ridx_2d_first`, bases SHA-256
`5bf6b80271d2c704520038bc4ff510f51d0c688bbe42589c71d055f1fed276cd` /
`67b9963c933e1935040382d770371eaad48399069a0e563d23442805386bf6a0` y candidatos
`ce4affeb52bb6015b4d0fa2aa34d833146c25a083cd61c8246261f6dafa814da` /
`2a96940b1ad06aa6bfc9323e3a3c9873facc56ce46c42cc21b6b0ce49b1984b4`. SHA-256 del corpus:
`ee00abecc22da44868130733580fe5155603b051931037f886858d4213637031`. La primera clasificación
marcó como no explicados 9.700 cambios; la inspección comprobó que cada uno agrega un
`NX-E0102` propio del selector (9.700 salidas) y que 2.948 salidas incluyen además `NX-E0103`
propio del constructor `[]` sin pérdida de ningún diagnóstico base. Se amplió únicamente la
transición `F4-operando-izquierdo-logico` a esos siete roles y a los seis patrones inválidos del
generador oficial (`bad_arith_l`, `bad_or_l`, `bad_mul_r`, `bad_mod_or`, `bad_add_r`, `q7`, más
`f4_and`/`f4_or` históricos). La reclasificación del mismo corpus quedó en 9.700 transiciones
esperadas, 7.575 iguales, **0** pérdidas, **0** `internal_error` nuevos, **0** cambios no
explicados, **0** divergencias debug/release y **0** divergencias check/run. La regla clasifica
solo los diagnósticos C nuevos del selector/constructor; L1–L3 siguen sin regla de pérdida.

Estado de C: puerta completa y evidencia mecánica completas en `f5-f4-omision-izquierdo`; no se
declara PASS de D/D', integración a `main` ni aprobación de fase.
