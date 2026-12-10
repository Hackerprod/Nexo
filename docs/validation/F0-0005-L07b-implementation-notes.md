# F5-L07b — implementación y evidencia

## Alcance

Se retiró solo la emisión temporal `L07/types` para las identidades selladas `Push`, `Pop` y `JoinArrays`. `For Array` conserva `L06/types`; la barrera de capacidades `L08/lower` continúa activa. Los cambios de producción están en `src/check/pending_f5.rs`, `src/check/types.rs` y `src/ir/lower.rs`; se añadió `tests/f0005_l07b.rs` al binario único `tests/suite.rs`. Only the D27-authorized transition expectation in tests/f0005_b1b.rs:482 changed; no other existing test was edited; `docs/baseline/`, ADR ni las rutas `resolve_pending_projections`, `branch_accept` o drenaje de uniones.

D27 test evidence: `pending_f5_destinations_and_const_have_exact_public_diagnostics`, source `fn Main(){var a=[1];Push(edit a,2);}`. Expected JSON changed from NX-E0006 `types/types.check`, L07, primary `[20,24)` to NX-E0006 `lower/ir.lower`, L08, same span and remaining fields. Authority: F5-r1 B3b/G3b and F0-0005 ADR section 8.2 L08 barrier / L07 boundary table.

El checker resuelve los argumentos por los slots del destino intrínseco ya resuelto, visita argumentos en orden escrito mediante un frame propio `#[inline(never)]`, deriva el tipo elemento para `Push`/`Pop`/`JoinArrays` y mantiene el testigo de elemento para A02/A03. Lower conecta los nombres ya resueltos con `Intrinsic::Push/Pop/JoinArrays`; la barrera L08 reconoce esas mismas identidades. `JoinArrays` conserva `alloc` en el resumen de efectos.

En lowering, la retención de préstamos de llamadas a intrínsecos ahora considera si alguno de sus parámetros es `inout`, además del número de argumentos. Esto permite `Pop(edit a)` (un argumento) y conserva el préstamo hasta cerrar la llamada. La regla original de llamadas de usuario permanece intacta.

## Evidencia ejecutada

- Los siete tests nuevos `f0005_l07b` pasan en perfil nextest `default`, con `--profile f0-0005-b-v1` en sus invocaciones CLI. Cubren A01–A03, anotación contextual, B04/B05/B07, N05/N14, efectos de `JoinArrays`, transición válida a L08 y permanencia de L06.
- Identidad: 20.000 programas del generador `generador externo historico del corpus (sustituido por scripts/f5_sweep/gen.py)`, comparados con `main` en `312d122`: 10.000 sin Array dinámico (0 diferencias) y 10.000 con Array/API (0 diferencias no explicadas). SHA-256 del corpus: `3b6dd05bb22fe4c590d686453a64432ba8c77accc85c27c57ca742cda6d79ac7`. El resumen/JSONL completo está en `resumen externo historico del diferencial` y `identity.jsonl`; la comparación usa `check`.
- G3b de referencia, antes de L07b, con el binario debug SHA-256 `733492720a16ebe300495745367f7f964a8f517b32dfeff809b4c7acb7c455b0` y release `c5db7372c65ec0d67a42feb7510af5cafb61b7bf24de5fcb3f2e64ba0521c10b`: 400 casos, 0 diferencias, manifiesto completo hasta L05b. El JSONL histórico externo no se conserva; permanecen el conteo, el manifiesto y los SHA de los binarios.
- Mutación inversa de la unificación de `Push`: A02 y A03 fallaron; se restauró `src/check/types.rs` al SHA-256 `2C731E56EF5E23C11D3D63EE7A31007EE485EC8AFFA76D22C4CEE2FA0EEA4208`. Mutación inversa de retención para el parámetro intrínseco `Pop(edit a)`: el positivo de `Pop` falló; `src/ir/lower.rs` se restauró al SHA-256 `F6041D24FD4E734FA5636FB99690E3B4AFE2AC35D8D5B1B827DD642490CA6D8D`. Ambos archivos se compararon por SHA después de restaurar.
- Marco canónico de referencia antes del corte: pareja `drive` + `resume_non_match` 59.160 B, margen +7.400 B sobre 66.560 B. Reproducido al final en rustc 1.99.1, perfil test con debuginfo, `--lib --no-run` y `/MAP`: `drive` 26.528 B + `resume_non_match` 33.560 B = 60.088 B, margen +6.472 B sobre 66.560 B (≥ +1.000 B). El ejecutable `nexo-49ce7addd662902a.exe` tiene SHA-256 `49905328c557ade5191451f1cfe2d6cb1e6f7fed8f75091f99a3efb525951039`; el mapa `f5-l07b-lib-test.map` tiene SHA-256 `79dbecd80531cccd168e5822439fada195dad38414e2663085d5432e7eb32ad9`. La pareja aumentó 928 B respecto a la línea base, conserva 6.472 B de margen. `f5-stack65.py`: `option_match126` y `result_match126`, 5/5 a 65 KiB cada una.

## Puertas aún por cerrar

La primera `scripts/validate.sh` llegó a 1.013/2.266 tests debug: 1.012 aprobaron y falló `ir::i10b_tests::runtime_index_diagnostics_use_selector_and_full_context_for_dg_cases`. La causa fue un cambio accidental de la regla de retención de préstamos para llamadas de usuario; se restauró `retain_place_loans: true` para esas llamadas. La prueba dirigida vuelve a pasar en el candidato y en el worktree limpio `312d122`; también pasan los siete tests nuevos.

La siguiente puerta completa, previa a D29, llegó a 1.825/2.266 tests debug: 1.824 pasaron y falló `i07c_structural_invariants::c0_span_key_audit_is_line_independent_and_rejects_unreviewed_uses` porque `span_key(child.span())` en `enter_array_intrinsic` no estaba registrado como alta aditiva. Nextest canceló tres tests activos tras el fallo.

Puerta completa final tras D29: `sh scripts/validate.sh` pasó fmt, clippy `-D warnings`, selección nextest, debug 2.266/2.266 (75 omitidos configurados), release 2.268/2.268 (76 omitidos configurados), y `f5-stack65.py` 5/5 para `option_match126` y `result_match126`. RD verificado por separado con ambos binarios: 152/152 check/run en debug y release. C0 audit y autoprueba pasan; inventario inalterado. No se ejecutó una campaña nueva de mutación por este registro de auditoría; la puerta ejecutó las suites completas, incluidos los tests de regresión y fuzz registrados.

### Discrepancia G3b: esquema Entity

F0-0002 §13.6 define el esquema: `Entity = { "kind": "function" | "parameter" | "binding" | "temporary" | "loan" | "intrinsic" | "type", "id": String }`. §13.15 exige que `origin`, `loan`, `binding` y `parameter` sean Entity, y para `active_borrow_conflict` requiere `origin`, `binding`, `loan`, `active_permission` y `requested_access`; P05 fija literalmente `{"origin":{"kind":"binding","id":"binding:46"},"binding":{"kind":"binding","id":"binding:46"},"loan":{"kind":"loan","id":"loan:52:0"},"active_permission":"inout","requested_access":"borrow_inout"}`. El test de `main` `tests/i01_diagnostic.rs::nx_e1105_accepts_the_four_published_permission_fixtures` construye dichos campos como objetos Entity; el test CLI F5-N14, `tests/f0005_l07b.rs::push_len_conflict`, también espera objetos completos.

La laguna de notación de F5-N14: su fila de F0-0005 §9 escribe `origin=binding:14, binding=binding:14, loan=loan:25:0` en notación abreviada de tabla y no determina forma JSON. No contradice el esquema general ni la fixture de F0-0002. D30 adjudica el CLI como correcto y el serializador del oráculo como defectuoso; el producto no se modificó.

Se corrigió `scripts/f5_oracle/diagnostics.py::borrow_conflict` para transcribir el esquema Entity de forma independiente, sin ejecutar el CLI ni importar AST/IR/lowering/checker del prototipo. La corrección cubre `origin`, `binding` y `loan` del esquema `active_borrow_conflict`; el camino de `permission_escalation` no es emitido por este diagnóstico del oráculo. Se actualizaron los seis contratos NX-E1105 de `tests/fixtures/f5_oracle_literals.json` y las huellas esperadas de corpus que dependen del JSON de datos. `scripts/f5_oracle/selftest.py::check_nx_e1105_entity_serialization` fija kind/id para las tres entidades con `fn Main(){var a=[1];Push(edit a,Len(a));}`. Self-test completo: PASA; 32 semillas, 32.000 positivos y 32.000 negativos, 52 literales negativos y 52 reparaciones positivas. La mutación inversa que serializa `Entity` como cadena falla esa regresión (`AssertionError`); se restauró `diagnostics.py` al SHA-256 `4af745a2583c8fbaabded7bbd030459552fd5f049e83a97bc95cad61b01fbf12`.

G3b repetido con oráculo corregido (400 ejecuciones, semillas 0–1, `L01b,L02b,L03b,L04b,L05b,L07b`, L06 todavía pendiente): 0 diferencias, 0 diferencias conocidas, 1.624 invocaciones físicas debug/release, `check`/`run`; manifiesto y perfil como arriba. Los 14 casos `borrow.live` coinciden ahora con Entity; no aparecieron diferencias de otros campos. El JSONL no tiene una ruta histórica conservada; se regenera con semillas 0–1 y el manifiesto descritos en esta sección, usando los binarios debug/release identificados por SHA-256 `c2eec72194674e1748da4600edee806f1e4b19828a20252d40205926baae923d` / `e61dda0dea05f8d78ca0ce231ce088cfdf934060ae25cb69522f669bc8c2e834`.

### Medición de pila

Medición reproducida con rustc 1.99.1, lib-test, perfil test por defecto con debuginfo y `/MAP`+prólogo (`scripts/f5-frame-sizes.py`): en el padre `0713731`, `drive=26.528 B` y `resume_non_match=33.560 B`, suma 60.088 B y margen +6.472 B respecto a 66.560 B. El último margen previo al corte fue +7.400 B (total 59.160 B); sus marcos eran `drive=25.840 B`, `resume_non_match=33.320 B`. Por tanto crecieron `drive` 688 B y `resume_non_match` 240 B, total +928 B. El código nuevo añade la variante `Frame::ArrayIntrinsic`, entrada desde `Checker::drive` y la continuación desde `drive::resume_non_match`, más los ayudantes de esa familia.

Se intentó extraer el predicado de detección de llamada Array a un helper local `#[inline(never)]`, conservando el mismo orden de visita y continuación. Medición de prueba: `drive=26.496 B`, `resume_non_match=33.560 B`, total 60.056 B, margen +6.504 B; solo recuperó 32 B (ejecutable SHA-256 `5c89ac2403e03ae84ffcbeb1e690fdf781b83c82b66ad69db19daf5b5f3b2a26e`, mapa `34036275131cd812b2c01dc020d2a0e86d4a69a6f01cae5396700a2a41ff28a2`). Se revirtió ese intento: mover únicamente el predicado no extrae el trabajo grande de la continuación; su efecto medido no recupera 500 B y añadiría una llamada por cada expresión visitada. No se atribuye una mejora de pila al intento. `f5-stack65.py` en la puerta completa sigue 5/5 para `option_match126` y `result_match126` a 65 KiB.

### Repetición final de puertas

Después de corregir el serializador del oráculo, `sh scripts/validate.sh` completó fmt, clippy `-D warnings`, selección y suites completas: debug 2.266/2.266 (75 omitidos configurados), release 2.268/2.268 (76 omitidos configurados), `f5-stack65.py` 5/5 por sonda; exit 0. RD después: 152/152 check/run en debug y release, cero diferencias. Auditor C0: `240 sites (+4 reviewed additional sites)`, autoprueba pasa e inventario congelado SHA-256 `01929eeaec2d9d25278b6d408f52dda72dc4f51559ee5faa9186935e17f4c32d` intacto. Identidad frente a main `312d122`: 20.000 fuentes, 10.000 sin Array + 10.000 con Array, 0 diferencias no permitidas; SHA-256 del corpus `3b6dd05bb22fe4c590d686453a64432ba8c77accc85c27c57ca742cda6d79ac7` (mismo generador propio registrado anteriormente). `resumen externo historico del diferencial` conserva el resumen completo.

## Revisión C0 de D29

Se añadieron a `REVIEWED_R1_SITES` exactamente dos sitios, ambos dentro del par de funciones Array ENTER/RESUME autorizado por D29 (2 de 4 permitidos). Se conserva el cálculo local de la clave en la continuación que consume cada argumento para crear su `FactId`; pasar una clave entre frames no elimina el lookup del argumento siguiente y agregaría estado de continuación sin cambiar la identidad por span ya usada por `ResultStatus`.

| Función | Dominio y motivo |
|---|---|
| `enter_array_intrinsic` (línea 10688) — `span_key(child.span())` | `ResultStatus`: lookup por span del resultado del primer argumento de una llamada intrínseca Array. |
| `resume_array_intrinsic` (línea 11214) — `span_key(child.span())` | `ResultStatus`: lookup por span del resultado del siguiente argumento de la misma llamada. |

La justificación común es la búsqueda por span del resultado de un elemento/argumento de `Push`, `Pop`, `Len` o `JoinArrays`, análoga a `resume_non_match` y `resume_range_for`; si se retoma la migración diferida, ambos sitios se migran con `OccurrenceId`. El test preexistente editado bajo D27 es `tests/f0005_b1b.rs:482`, `pending_f5_destinations_and_const_have_exact_public_diagnostics`: únicamente la expectativa L07/types cambia a L08/lower para `Push(edit a,2)`, conservando NX-E0006 y el span `[20,24)`. La alta del auditor es pura: comentario y dos entradas en `scripts/i07c_c0_span_audit.py`, resumen de `(+2 reviewed additional sites)` a `(+4 reviewed additional sites)`. No se cambió ningún test por D29 ni `docs/validation/i07c-rediseno/c0-span-key-usos.json`; su SHA-256 canónico LF sigue en `01929eeaec2d9d25278b6d408f52dda72dc4f51559ee5faa9186935e17f4c32d`. `python scripts/i07c_c0_span_audit.py` pasa: 240 sitios base (`+4 reviewed`).
## D31 — límite temporal de resultados diferidos (2026-12-03)

D' reprodujo F1 en los tres programas mínimos siguientes; `main` @ `312d122` entrega
diagnósticos ordinarios (NX-E0103 y NX-E0006/L07) en `check` y `run`, debug y release,
mientras que el candidato previo devolvía exit 2 y `{"kind":"driver_error","reason":"internal_error"}`
en las 12 invocaciones:

```nexo
fn Main(){var b=[];let pb=Pop(edit b);Push(edit b,1);}
fn Main(){var a=[];let c=JoinArrays(a,a);Push(edit a,1);}
fn Main(){var a=[];let q=[Pop(edit a)];Push(edit a,1);}
```

La ruta observada termina en `src/check.rs:246,250`: el brazo `Err(_)` de la creación del
worker produce `internal_error: Some("type checker worker unavailable")`. `src/ir/lower.rs:676`
lo convierte en `CompileError::InvalidIr("internal_error")`, y
`src/main.rs:452` lo normaliza a exit 2. Esa frontera descarta el error original de creación
del hilo y no deja una traza interna más específica; por eso no atribuyo ese fallo de worker
al solver como hecho medido. Separadamente, el tipo diferido que alcanza el uso posterior se
origina en la ruta de L07b, en
`src/check/types.rs::check_f5_array_intrinsic`: `Pop` forma `Option<Deferred(T)>` y
`JoinArrays` forma `Array<Deferred(T)>`; el uso posterior de `Push` enlaza T después de que
el resultado de la llamada ya haya sido incorporado. La reconciliación de esa proyección y
sus uniones requiere las rutas pendientes de I07c (`resolve_pending_projections`,
`branch_accept` y drenaje de uniones; `docs/I07c-PENDIENTE.md` §10/§10.1 y
`Pending.md` F5-H1B-SELECTOR-ELEMENTO-DIFERIDO). No se modifican esas rutas.

Se aplica la salida acotada D31: si `Pop` o `JoinArrays` produce un elemento todavía
`Deferred`, se mantiene NX-E0006/types/L07 en el nombre del intrínseco. El límite afecta
solo a resultados de esas API con T sin resolver; el resto del Array dinámico conserva el
tipado L07b y `Push(edit a,1)` sin resultado diferido sigue habilitado. Las tres regresiones
fijan JSON completo, exit y ambos verbos. Esta retirada parcial de L07 se vincula al cierre
de I07c y se retira cuando la resolución diferida admita esos resultados sin internal_error.

### Cierre de C tras D' (2026-12-03)

Se aplicó `parche frame-variant reconstruible desde el diff registrado por el SHA-256 siguiente` (SHA-256
`1f5fdae00559ebefbd428059790d8a84d5e6d0015929ba1d6dae53c07fe2bfbb`): el helper
`enter_array_intrinsic` mueve el frame y su contexto mediante referencias mutables, y la
continuación conserva `Box<ArrayIntrinsicProgress>`. Medición reproducida con `rustc 1.99.1`,
perfil `test` canónico con debuginfo, ejecutable `lib-test` y `/MAP`: `drive=25.904 B`,
`resume_non_match=33.368 B`, pareja `59.272 B`, margen `+7.288 B` frente a 66.560 B. La
pareja anterior medía 60.088 B; la extracción recupera 816 B. Sondas TYPES: 5/5 por fuente a
65 KiB en la puerta final.

La puerta completa final, sobre este árbol, terminó exit 0: fmt, clippy `-D warnings`,
selección nextest (debug 2.268 completos; release 2.270 completos), debug 2.268/2.268 con 75
omitidos configurados, release 2.270/2.270 con 76 omitidos, y `f5-stack65.py` 5/5 para
`option_match126` y `result_match126`. RD final: 152/152 check/run en cada perfil, cero
diferencias. Auditor C0: 240 sitios, `+4 reviewed`, autoprueba PASS e inventario sin cambios
(SHA-256 `01929eeaec2d9d25278b6d408f52dda72dc4f51559ee5faa9186935e17f4c32d`).

Barrido F1 final: 288 combinaciones de `Pop`, `JoinArrays`, `Push` y `Len` (elemento
diferido/concreto/mixto, 8 roles de expresión, debug/release, check/run), cero transiciones
de diagnóstico a `internal_error`. La regresión `unresolved_pop_and_join_results_remain_at_l07_until_i07c_resolves_the_element`
fija JSON completo y exit 1 para los tres programas mínimos de F1, en check y run. Se añadió
`push_rejects_a_non_array_root_even_when_its_payload_is_numeric` para M9:
`fn Main(){var x=Some(1);Push(edit x,1);}` debe producir NX-E0102/not_indexable sobre
`[29,35)`, con `domain:array` y `Option<I64>`; la puerta final pasó la regresión. La mutación
inversa de M9 (retirar la validación del dominio array) cambió ese contraejemplo de NX-E0102
a NX-E0103 en la comprobación independiente previa; los archivos mutados se restauraron por
SHA-256. La nueva regresión de C fija el diagnóstico correcto en ambos verbos.

### Defectos conocidos de diagnóstico F2–F4

F2 queda pendiente de contexto de argumento en el checker: sin anotar el valor `Some` o
`None` dentro de `Push`, su constructor ya llega tainted antes de que la comprobación de
Array pueda relacionar el tipo esperado. Casos mínimos reproducidos:
`fn Main(){var a=[1];Push(edit a,Some(1));}` y variante `Push(edit a,None)`; ambos dan
NX-E0103/types.infer, donde A2 espera NX-E0102/type_mismatch para `Some(1)` (expected `I64`,
relacionado `[17,18)`, found `Option<I64>`). Se retiró un intento local de re-clasificar el
resultado: el tipo ya está tainted y el test no cambió. La propagación correcta debe entrar
en la selección de contexto de argumentos para `Push`, también con parámetros nombrados;
no se dejó un parche parcial.

F3/F4 siguen ligados al solver diferido de I07c. Con `fn Main(){var a=[];let c=JoinArrays(a,a);let x:Array<I64>=c;}`
el resultado se queda en L07 (y `[]` conserva su NX-E0103 independiente); D' observó antes
del límite D31 un NX-E0103 falso para ese alias. El caso anidado
`fn Main(){var c=[1];var b=[[]];JoinArrays(c,b);}` oculta el NX-E0102; con
`Push(edit c,b)` ocurre lo mismo. Para `var b=[[]];Push(edit b,[])`, D' observó subcausa
`not_indexable` en vez de `type_mismatch`. No se ajustaron los drenajes de uniones ni
`resolve_pending_projections`/`branch_accept`.

## Hallazgos de D: D1, D2, D3, D4 y registros D5 (2026-12-03)

### D1: mismatch de constructor bajo el tipo esperado de Push

Derivación manual: F0-0005 §9.2, F5-A02 fija `NX-E0102/type_mismatch` en el valor de `Push`, con `expected_type` igual al elemento que fijó el Array, relación `expected_type` al primer elemento y relación `found_type` al valor incompatible. Para `fn Main(){var a=[1];Push(edit a,Some(1));}`, el tipo hallado es `Option<I64>` y los spans son `[17,18)` y `[32,39)`. Se corrige el origen pasando el tipo concreto del elemento como contexto al segundo argumento de `Push`; así `Some`/`Ok`/`Err` se completan antes de la unificación del intrinsic y el diagnóstico conserva la causa de mismatch en vez de propagar el E0103 del constructor. La regresión pasa en base y falla con el inverse de D1 (tipo fuente de HEAD `312d122`, SHA-256 `457D85181DC84539C19F94241E2D723AFBF422A92483FFE7790DA908AB0B60A7`: vuelve a E0103/types.infer en `[32,39)`). Restauración comprobada al SHA-256 `347A46DA0BC24FE32E607BEC7F81F6D655B442A506575E2D40DD6DD81FAE5750`.

### D2: límite conservador para resultados deferred

Se amplió la regresión L07 para cubrir `Pop` y `JoinArrays` en los seis roles citados por D: resultado ligado con `let`, con `var`, elemento de literal Array, dentro de closure, dentro de `gen fn` y dentro de `fn`. Cada caso lleva un `Push` posterior que resuelve T y fija NX-E0006/types/L07 sobre el nombre de `Pop` o `JoinArrays`. Se conserva el límite D31: retirar esta barrera requeriría resolver la obligación/proyección diferida en I07c; no se tocó esa maquinaria.

### D3: reserva de pila

El árbol D31 ya contiene la extracción validada aplicada desde `parche frame-variant reconstruible desde el diff registrado por el SHA-256 siguiente`: helper `#[inline(never)]` con referencias mutables para la entrada del frame y `Box<ArrayIntrinsicProgress>` en la continuación. Medición lib-test canónica rustc 1.99.1, perfil test con debuginfo y `/MAP`: `drive=25.904 B`, `resume_non_match=33.368 B`, pareja `59.272 B`, margen `+7.288 B` sobre `66.560 B`; recupera `816 B` frente a los `60.088 B` previos. La puerta incluye las sondas option/result 5/5 a 65 KiB.

### D4: búsqueda de contraejemplos para M05

M05 retira únicamente el registro de `array_element_witnesses` al fijarse T por un `Push` sobre Array diferido. Búsqueda dirigida: 2.000 fuentes únicas, semilla determinista por índice, ocho familias (Push doble, agrupación, `fn`, `gen fn`, closure, alias local, rama `if`, expresión aritmética), check con `--profile f0-0005-b-v1`, base y mutante, 0 diferencias. Los dos binarios usaron el mismo archivo de fuente para excluir variación de ruta; JSONL en `salida JSONL externa historica de M05, reconstruible con su generador dirigido y semilla determinista`, SHA-256 `6548bffc38b2feb2b66fabbb5089c33fb4e01bc9e7b0e1ffd6cdce1c4dbaa764`. Archivo mutado `types.rs` SHA-256 `F99AE07A4762A6CE488BE6E166EC27497EE4948F1EF61308B5B0B86B514E3B56`; restauración comprobada a `347A46DA0BC24FE32E607BEC7F81F6D655B442A506575E2D40DD6DD81FAE5750`. No se halló contraejemplo: M05 queda nominal por falta de evidencia, no se afirma equivalencia.

### D5: defectos reproducidos, sin cambios de comportamiento

Se reprodujeron en check con `--profile f0-0005-b-v1` (los spans son de `case.n`):

1. `fn Main(){var x=1;Push(edit x,1);}` produce `NX-E0102/not_indexable`, primario y `found_type` `[23,29)` (`edit x`), esperado `domain:array`, hallado `I64`. `Pop(edit x)` sobre el mismo `x` produce el mismo diagnóstico en `[22,28)`. `Len(x)` produce el mismo diagnóstico pero cubre solo `[22,23)`. Una llamada de usuario `fn F(x:view Array<I64>){}fn Main(){let x=1;F(x);}` produce `NX-E0102/type_mismatch`, primario `[45,46)` y esperado `Array<I64>` en `[12,22)`. Se registran las diferencias de ancla; no se corrigen aquí.
2. `fn Main(){var a=[1];Push(edit a,None);}` produce `NX-E0103/types.infer` para `None`; el análogo A2 `fn Main(){let x:I64=None;}` produce `NX-E0113` con `unresolved_components:["$.some"]`. La precedencia/resultado del caso Array no se modifica en L07b.
3. `fn Main(){var a=[];Push(edit a,1+true);}` produce dos diagnósticos: E0103 en `[]` `[16,18)` y E0102/type_mismatch en `true` `[33,37)`, expected I64/found Bool. La cascada en `[]` queda registrada, sin cambio.
4. La fila `JoinArrays([I64],[Bool])` no establece una convención `expected_type`/`found_type` para ese mismatch; M04 permanece nominal mientras el ADR no fije esos campos. No se inventa una expectativa.
5. `check_intrinsic_domain` tiene una implementación común y varias llamadas por dominio, no una segunda definición que pueda retirarse con seguridad. Se retiraron los argumentos `_expected` y `_expected_span` no usados de `check_f5_array_intrinsic` tras pasar a contexto explícito el segundo argumento de Push; cambio de firma local sin efecto de salida.

La primera validación tras D1 detectó una regresión fuera de L07b en `i07c_s4_context_regressions::contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`: completar cualquier constructor de unión bajo expectativa escalar cambiaba diagnósticos preexistentes. Se restringió la finalización al contexto marcado por el segundo argumento de `Push`, propagando la marca a los elementos de literal Array anidados. Verificación dirigida posterior: los 10 tests `f0005_l07b` pasan y el caso S4 pasa (1/1). La puerta completa del árbol restringido queda pendiente.

### Verificacion final del codigo D1-D5 (2026-12-03)

Commit de codigo verificado: `7fa39262c4d372458030809b993b41187c2c5659`. `sh scripts/validate.sh` termino con fmt/clippy limpios, debug 2.269/2.269 (75 omitidos segun perfil) y release 2.271/2.271 (76 omitidos), y `f5-stack65.py` 5/5 para cada sonda a 65 KiB. RD manual: 152/152 check/run en debug y 152/152 en release. Auditor C0: 240 sitios, `+4 reviewed`, PASS.

El diferencial de identidad frente a `312d122` se repitio con `--profile default` explicito: 20.000 fuentes (10.000 sin Array y 10.000 con Array/API), cero diferencias no permitidas; SHA-256 del corpus `3b6dd05bb22fe4c590d686453a64432ba8c77accc85c27c57ca742cda6d79ac7`. La busqueda dirigida M05 queda nominal sin contraejemplo. El primer `validate.sh` despues del cambio de D1 fallo en S4 por finalizacion global de constructores; tras acotar el contexto al valor de Push, el test S4 dirigido pasa 1/1 y la puerta completa del codigo vuelve a verde. Implementacion en validacion: faltan D/D'; no es PASS del corte ni aprobacion de fase.

## D40: guarda sintáctica previa a la inferencia (2026-12-05)

D40 sustituye los filtros D31/D34 por una sola consulta AST por función antes de sus pasadas de inferencia. `has_deferred_constructor_syntax` examina los nodos `Array` (literal vacío), `None`, llamadas a `Ok`/`Err` sin tipo `Result` en el contexto de sintaxis, y `Index` cuyo destino es un literal de Array que contiene un literal vacío; recorre bloques, asignaciones, condiciones y ramas, `match`, cierres, llamadas y expresiones anidadas. `None` se considera posible siempre; ante falta de contexto sintáctico la decisión es conservadora y mantiene la barrera L07. No consulta nombres/span ni ramas del solver. La consulta se calcula una vez por función. El helper `enter_f5_array_intrinsic` reconoce la llamada en el despacho AST. La llamada conserva su recorrido por `Frame::ArrayIntrinsic` y `FactId`; la continuación examina todos los argumentos y emite NX-E0006/L07 al completar la llamada cuando la función tiene sintaxis diferida, incluso si un argumento ya produjo un diagnóstico. Esto conserva tanto la barrera como los errores independientes que `main` produce al continuar la comprobación. Se incluye `Len` en el mismo guard aunque su resolución prelude no comparte el registro de `Push`/`Pop`/`JoinArrays`.

La intervención no modifica `resolve_pending_projections`, `branch_accept` ni el drenaje de uniones. Retira la excepción D34 que parcheaba `Deferred` en `Pop`/`JoinArrays` y la ruta de witness especial de `Push`; permanece el contexto de elemento concreto y la ruta de diagnóstico D1. El test `tests/f0005_l07b.rs` es un alta de esta rama (ausente en `origin/main`); se actualizó para reflejar que `var a=[];Push(edit a,1);` y otros cuerpos con sintaxis diferida conservan NX-E0006/L07, mientras `var a=[1];Push(edit a,2);` conserva la transición a L08. Se añadieron ejemplos para D4/D4d/D5/R1/D2, selector lógico y otros usos; el barrido comparativo contra los binarios base es la evidencia de identidad exacta.

El parche D40 proporcionado tenía SHA-256 `3008261C72630C55B2B7E29F72F3A2F090C76B0B830DA3AEECAF4105049FD8F0`, pero no era aplicable como diff (`git apply` informó “No valid patches”: el archivo no contiene saltos de línea). Se reconstruyó manualmente a partir de sus hunks concatenados; el diff resultante se revisa antes de commit. Barrido D40: 20.000 programas, cero `internal_error` nuevo, pérdida NETA, pérdida de diagnóstico base, diferencia no explicada, divergencia debug/release o divergencia check/run; informe en `F0-0005-L07b-D40-sweep-report.md`. Identidad base/candidato exacta en los casos D40 con elemento diferido. La suite dirigida y puerta completa quedan pendientes: `heavy.lock` continúa ocupado por la sesión externa viva `i07c-mut-regiones-c` (PID 86668); no se retiró el cerrojo ni se inició otro trabajo pesado. No se afirma PASS.

### Corrección de precedencia y clasificación del AST (2026-12-05)

La suite dirigida descubrió que preparar el diagnóstico antes de recorrer argumentos omitía errores independientes del propio argumento; el barrido finalizó con 5.352 pérdidas NETA, por ejemplo en `JoinArrays([],a)`. Se comprobó que `None` sin llamada se representa como `Expr::Name`; la consulta lo reconoce. La corrección mantiene el descenso normal por argumentos y agrega el pendiente L07 al finalizar la continuación del intrinsic, aun cuando un argumento haya fallado. Así el diagnóstico del intrinsic no enmascara NX-E0103 ni otros errores independientes, y conserva código, operación, span y JSON de `main`.

La regla de literal vacío se aplica independientemente de una anotación exterior. Para que el acceso a un literal Array sea su propio disparador comprobable, el recorrido por los elementos de un destino indexado no duplica esa regla: primero evalúa `literal_array_contains_empty` en el nodo `Index`, y el recorrido contextual sigue detectando `None`/`Ok`/`Err`. El par `let x:Array<I64>=[[]][0]` mantiene L07 en el `Push` posterior; la mutación inversa de la condición `Index` falla ese JSON exacto.

La suite L07b dirigida, tras estos cambios, pasa 14/14 en `--profile default` (cada invocación CLI usa explícitamente `f0-0005-b-v1`). La primera ejecución expuso los dos defectos de precedencia anteriores (12/14; no timeout); ambos quedaron con regresión. Un mutante que quitaba la rama de acceso indexado sobrevivió inicialmente porque los casos existentes también contenían un `[]` sin contexto. Se añadió el caso contextual aislado descrito arriba para que ese nodo del criterio sea observable y mate su mutante.

| Ruta de test/fixture respecto a `origin/main` | Cambio y autoridad |
| --- | --- |
| `tests/f0005_b1b.rs` | Una sola expectativa: `Push(edit a,2)` con `var a=[1]` cambia de L07/types a L08/lower, mismo primario `[20,24)`. Autorización D45; F0-0005 §8.2, fila “Push/Pop/JoinArrays pendiente”, y F5-H07 anuncian esta transición tras L07b. Ninguna expectativa de constructor diferido se editó en este archivo. |
| `tests/f0005_l07b.rs` | Alta propia de esta rama, ausente en `origin/main`; contiene pares nuevos de D40, incluido `None`, `Ok`, `Err`, `[[]][0]`, alcance por función, D4/D4d/D5/R1/D2 y selector lógico. |
| `tests/suite.rs` | Solo dos líneas de alta para registrar el módulo `f0005_l07b`; no se cambió una prueba existente. |
| `tests/fixtures/f5_oracle_literals.json`, `tests/fixtures/f5_oracle_corpus_sha.json` | Cambios heredados de D30 para corregir la serialización Entity del oráculo, no parte de D40; autoridad F0-0002 §§13.6 y 13.15, documentada arriba en “Discrepancia G3b: esquema Entity”. |

La auditoría final usa `git diff --name-status origin/main...HEAD -- tests/`: confirma que no se editó ni borró otro test de `origin/main`; las dos fixtures son archivos de datos D30 señalados arriba. El barrido anterior de 20.000 fuentes se hizo antes de esta corrección de precedencia y no acredita el árbol actual; se repite para los binarios finales.

El primer diferencial con binarios D40 dio 5.352 pérdidas NETA reproducibles; los mínimos convergen en dos causas del mismo despacho: `Push` con constructor diferido conserva el cortocircuito L07 de `main`, mientras `JoinArrays` continúa el chequeo contextual de sus argumentos y conserva errores independientes como NX-E0103 en `JoinArrays([],a)`. Se añadió el caso exacto a `deferred_api_cases_keep_the_main_diagnostic_json`; la prueba verifica ambos diagnósticos en su orden y span. La extracción de `enter_closure` para cumplir la reserva de pila conserva el `span_key(value.span())` del driver, exigido por `i07c_structural_invariants::grouped_operands_keep_one_causal_primary`.

La primera repetición completa del barrido, después de corregir `JoinArrays([],a)`, encontró 1.832 diferencias no explicadas para `JoinArrays(a,[])`: el primer argumento conserva un `Type::Deferred` directo y el segundo literal vacío se estaba comprobando como constructor independiente. Se añadió una continuación que comparte el tipo/error diferido del primer argumento solo para ese segundo literal de `JoinArrays`; la regresión exige el JSON exacto de `main`. La nueva suite dirigida pasa 14/14.

**Cierre de C, 2026-12-05 (estado final del árbol):** `sh scripts/validate.sh` completó fmt, clippy, selección, debug 2.273/2.273 y release 2.275/2.275; `f5-stack65.py` pasó 5/5 para `option_match126` y `result_match126` a 65 KiB. Los binarios de ese gate pasaron RD 152/152 check/run tanto en debug como en release. La auditoría C0 pasó con 240 sitios (+4 revisados) y el self-test pasó. Reserva `/MAP` con rustc 1.99.1 y perfil test/debuginfo: `drive` 22.352 B + `resume_non_match` 33.368 B = 55.720 B; margen +10.840 B sobre 66.560 B, sobre el mínimo de +7.400 B. Ejecutable `f3a46217ded2bcdd4b13ab0b16a80c31cdd2899e19eeddc31244297dc72a2578`, mapa `d77de9c73e5ba9a599505f13f931a86c4cfe6541abc7a65378406db6971171bf`.

El barrido final comparó 20.000 programas (`seed=44`, perfil `f0-0005-b-v1`, corpus SHA-256 `6b1ef191edae6d6bbe3195efe2d2de734c072c1480d6a3a8a731328a10a5a2e0`) con candidatos debug `128615b5231de6ff3185f6c51b0f20ea05411e11c6ad083da7de81eb2f6b7711` y release `d3f7e782cf847a390d7ea525c73c0fcb2936f9b0f5129a9b3d08f128656c3031`. Resultado: cero pérdida NETA, `internal_error`, pérdida de diagnósticos base, diferencia no explicada o divergencia debug/release y check/run; 12.923 iguales y 28.308 transiciones esperadas contabilizadas. El informe reproducible está en `F0-0005-L07b-D40-sweep-report.md` (SHA-256 `a81e0068c16340fb23517d09b337711f6e6292874731a9029b77b42c3a34c8da`). Los siete mutantes del criterio murieron; restauración SHA-256 confirmada: `pending_f5.rs` `75d97e886a6f6e7c3457de4b25cd4860695a29de567b12c3021d23b25d925384`, `types.rs` `a97afd327b5e4346a95363d417526cecc1f4921a9aa3309aa64bc1497505b85f`.

## Correcciones de D/D' r3 (2026-12-05)

**F1 — propagación de tipos contaminados.** `array_intrinsic_element` ahora devuelve `Tainted` cuando `internal_state` encuentra contaminación en cualquier profundidad del tipo raíz. Por eso `Push`, `Pop` y `JoinArrays` no ejecutan diagnósticos de dominio/elemento derivados de una inicialización que ya falló. La solución usa el estado de tipos que comparte el resto del checker; no inspecciona el texto ni la forma del programa. `array_intrinsics_propagate_tainted_root_types_without_cascades` fija los repros de D/D' y un Array anidado contaminado; cada salida es exactamente el NX-E0102 raíz, sin E0103 derivado.

**F2 - afirmacion anterior retractada tras D/D' r4.** La prueba `deferred_join_arrays_arguments_keep_main_diagnostics` solo comparaba `check` con `run`; no comparaba con `main`. La afirmacion de identidad para `JoinArrays(a,[None])` era falsa. La correccion r4 desactiva L07b en toda funcion con sintaxis diferida y conserva el flujo generico previo, incluida su emision de L07. La expectativa fija de 68 programas en `tests/fixtures/f5_l07b_deferred_main.tsv` se genero con `main-debug.exe` del commit `5ceb95a` (SHA-256 `93e2c554a67f59db9218ea4a393e5d01d3a351b8f437c808e5f1b5d930ba0c24`) y pasa en `check`/`run` en el candidato local.

### Mutantes previos de C: parche y regresión

| Mutante | Diff exacto de la edición | Regresión que lo mata |
|---|---|---|
| omit_empty_array | `if elements.is_empty() && !ignore_empty_array { return true; }` → `if false { return true; }` | `a_push_with_an_empty_array_remains_at_l07` |
| omit_none | `Expr::Name(name, _) if name == "None" => return true,` → `Expr::Name(name, _) if name == "Never" => return true,` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| omit_ok | `matches!(target_name, Some("Ok" | "Err"))` → `matches!(target_name, Some("Err"))` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| omit_err | `matches!(target_name, Some("Ok" | "Err"))` → `matches!(target_name, Some("Ok"))` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| omit_nested_empty_array_index | `if literal_array_contains_empty(target) {` → `if false && literal_array_contains_empty(target) {` | `deferred_api_cases_keep_the_main_diagnostic_json` |
| invert_guard | `if checker.deferred_constructor_syntax {` → `if !checker.deferred_constructor_syntax {` | `push_constructor_type_mismatch_uses_the_array_element_context` |
| program_wide_guard | `checker.deferred_constructor_syntax =\n    super::pending_f5::has_deferred_constructor_syntax(function);` → `checker.deferred_constructor_syntax = ast.functions.iter().any(\n    super::pending_f5::has_deferred_constructor_syntax,\n);` | `deferred_syntax_is_scoped_to_its_own_function` |

Los siete fueron muertos por las pruebas listadas en ejecuciones con `--profile default`; antes de restaurar cada árbol se guardó su diff. SHA-256 final restaurado: `pending_f5.rs` `75d97e886a6f6e7c3457de4b25cd4860695a29de567b12c3021d23b25d925384`, `types.rs` `3fd3c2f18526d8dc275651f7ae24d174d8fcb25113d67df4fe3b08391e1e5568`.

### Supervivientes reproducibles de D

| Mutante | Par de programa que lo distingue | Test aislado |
|---|---|---|
| m7, guarda global al programa | `fn F(){let q=[];}fn Main(){var a=[1];Push(edit a,true);}` conserva E0102 en `Main` y E0103 del literal en `F` | `deferred_syntax_in_other_functions_does_not_guard_main` |
| m9, cuerpo de brazos de `match` expresión | `fn Main(){let t=true;let m=match t{true=>{value:[];},false=>{value:[1];}};var a=[1];Push(edit a,true);}` | `deferred_syntax_guard_covers_expression_match_arms` |
| m10, cuerpo de `while` | `fn Main(){while false{let q=[];}var a=[1];Push(edit a,true);}` | `deferred_syntax_guard_covers_while_bodies` |
| m11, rama `else` de `if` sentencia | `fn Main(){if true{}else{let q=[];}var a=[1];Push(edit a,true);}` | `deferred_syntax_guard_covers_if_else_bodies` |
| m13, `Group` | `fn Main(){let b=([]);var a=[1];Push(edit a,true);}` | `deferred_syntax_guard_covers_group_expressions` |
| m14, operando binario | `fn Main(){let q=1+Len([]);var a=[1];Push(edit a,true);}` | `deferred_syntax_guard_covers_binary_operands` |
| m15, cuerpo de `for` | `fn Main(){for i in 0..<2{let q=[];}var a=[1];Push(edit a,true);}` | `deferred_syntax_guard_covers_for_bodies` |

Cada mutación inversa se guardó en un parche antes de restaurar. Las siete pruebas dirigidas las mataron; `pending_f5.rs` quedó restaurado al SHA-256 `75d97e886a6f6e7c3457de4b25cd4860695a29de567b12c3021d23b25d925384`, y `types.rs` al SHA-256 `3fd3c2f18526d8dc275651f7ae24d174d8fcb25113d67df4fe3b08391e1e5568`.

### Auditoría de recorrido del AST

El recorrido iterativo de `has_deferred_constructor_syntax` cubre cada variante compuesta; las variantes hoja no pueden esconder un descendiente. Esta matriz registra el nodo visitado y la regresión representativa:

| Nivel | Variantes/nodos | Descenso comprobado |
|---|---|---|
| Sentencia | `Let`, `Assign`, `Return`, `GuardControl`, `Value`, `If`, `While`, `For`, `Match`, `Block`, `Expr` | Inicializador/valor/lugar/condición, ramas, cuerpos, selección, guards y expresiones; tests L07b y el corpus dirigido `scripts/f5_sweep` |
| Expresión | `Closure`, `Array`, `Group`, `Unary`, `Neg`, `Not`, `Binary`, `Call`, `Index`, `If`, `Match` | Cuerpo/celdas/operando/argumentos/destino/selector/ramas; mutantes m9/m13/m14 y los pares de diferidos del corpus |
| Hojas | `Name`, `Integer`, `Bool`, `Unit` | Sin hijos que puedan contener sintaxis diferida; `Name(None)` se trata explícitamente como disparador |
| Contexto | `Else::Block`, `Else::If`, `IndexedTarget`, argumentos de llamada y guards de brazos | Descenso explícito; indexación de literal vacía usa `literal_array_contains_empty` y evita duplicar el diagnóstico del elemento |

Se propone para la integración una transición `L07b-barrera` con `added_codes: [NX-E0102, NX-E1105]`, limitada a cuerpos de función **sin** sintaxis diferida; autoridad F0-0005 §4.1/§9.2 (F5-A02) y §3.3/§3.3.1. No se registra aquí como transición ejecutable: el barrido usa el `scripts/f5_sweep/transitions.json` de `main`.

La nota D registró margen `+11.128 B`, pero la medida canónica reproducida por D y D' es **+10.840 B**: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja `55.720 B` respecto a `66.560 B`. El mínimo de cierre es `+7.400 B`.

Laguna menor pendiente: en E0102 de raíz no-array con `edit`, el primario incluye `edit` (`[23,29)`), frente al gemelo con función de usuario que marca solo el nombre (`[61,62)`). Dueño: F5/types. Fecha objetivo: 2026-12-12.

SHA-256 de los arboles mutados de los siete supervivientes de D, verificados antes de restaurar: m7 `a1043fb69a01e4363824fcd9ad2eb9581e9f843784327a57e97a8a8224338095` (`types.rs`); m9 `3e1072f8b9ab2e367dfc783da490da129d3263386123c228568d094afe7bb4b7`; m10 `e92391f950b3b7a7c12e1af07ec7194ffcf29362fe4b650077715d110350a02d`; m11 `372edab5fe10500cc8db7c0726c7c137d503bcd286d617cb93987adf998d0eb1`; m13 `43a5c85101cfc68bec74ac226f0cda5f0b6c04f4704e749eda5b3b0a6e2db724`; m14 `57f58bd9344b94bc93cb9bae6dfb7431c8a1c8c5d88bf01ca6db361fc49b0224`; m15 `2ec38e48d5e4f59540a9a9fbae453726544ff256ba5dbd996533f1579f04b7ee`. Los parches exactos se guardaron fuera del arbol versionado antes de restaurar; los SHA finales restaurados de `pending_f5.rs` y `types.rs` constan en la tabla anterior.

### Estado r4 del barrido dirigido

`python -B -m scripts.f5_sweep.selftest` pasa. El generador produce 20.025 fuentes para seed 44 y limite 20.000; las 25 fuentes dirigidas cubren los ejes F1/F2. El diferencial de esas 25 fuentes, contra binarios debug/release construidos desde `origin/main` en `5ceb95a`, detecta dos divergencias estrictas en funciones con sintaxis diferida: `JoinArrays(a,[])` inline agrega NX-E0103 y `JoinArrays(a,[None])` agrega NX-E0113. `main` no emite esos diagnosticos porque resuelve los constructores con el tipo del primer operando. La correccion D46 exige quitar toda resolucion contextual, lo cual produce esas diferencias. La decision entre ambos requisitos esta pendiente; no se ejecuto ni se afirma PASS del barrido de 20.000 ni de la puerta final sobre este estado.


## F5-L07b r4 correction after D/D' FAIL (2026-12-05)

D and D' reproduced three defects: additional diagnostics from `JoinArrays` in functions with deferred syntax; a derived `NX-E0103` when a tainted `Pop`/`JoinArrays` result was consumed inline; and mutation survivors at AST positions without regressions. The earlier cycle -13 F2 identity claim is retracted.

### Local design correction

- `is_f5_array_intrinsic` gates L07b once per function. When `has_deferred_constructor_syntax` is true, no Array intrinsic enters `enter_array_intrinsic` or `resume_array_intrinsic`; operands use the inherited generic dispatch. Deferred contextual-resolution branches were removed and `check_intrinsic` again emits main's generic L07 boundary.
- `Push`, `Pop`, `JoinArrays`, and `Len` propagate `Tainted` when the root or a relevant operand is tainted. Directed regressions cover inline consumption by `Push`, `JoinArrays`, and `Len`, including nested uses; the targeted test passes.
- Identity expectations now use fixed JSON rather than `check` versus `run`: 68 sources generated by `main-debug.exe` from `5ceb95a`, including `JoinArrays` with `[None]`, `[[]]`, `[1,true]`, `[Ok(1)]`, nested calls, `Push(edit a,None)`, `Pop`, `Len`, and F5-A01/A03. Fixture SHA-256: `7b604495dc53fef7c82ea307fe781ccc7f961f3d83642b3150dd7367882166e7`.

### r4 validation update (2026-12-05)

The AST-position matrix is present and the production walk has exhaustive `Expr`/`Statement` matches without wildcard arms. Final `validate-fast.sh` passed: debug 2,260/2,260 and release 2,262/2,262 (22 heavy tests excluded by the versioned fast profile). The 68 fixed-main fixtures and the F1 taint regressions passed in that run.

The local upstream `f5_sweep` generator produced 25,133 sources (corpus SHA-256 `f6461d84d1bc91229704547df540435856c4da7990a1c66efd7edcafc4d778a2`). Classification recorded 0 new `internal_error`, 0 net/base diagnostic loss, 0 unexplained transitions, and 0 debug/release or check/run signature divergences; proposed `L07b-barrera` additions were limited to `NX-E0102`/`NX-E1105` in `{bool,int,int2,none}` containers outside deferred functions. The exact JSON comparison then tested all 11,922 deferred sources with check/run in debug/release against `main` @ `5ceb95a`: 0 differences. Base/candidate debug SHA-256: `93e2c554a67f59db9218ea4a393e5d01d3a351b8f437c808e5f1b5d930ba0c24` / `c9c20838fa0b74965c186caceb6e21121c869ecdf930f8fa85b977f8050ed5da`; release: `2462efd94203cf517e0ea2d7f935e74a5b1ed82e0f4ff43284e87bb8653c3f33` / `6cb5150ff7181bb76551931853d8dfb994edbd1e478769689132d4ad2ade56c4`.

Still required before delivery: replay and enumerate the 7 C mutants, 7 r3 survivors, and 14+14 r4 mutants with exact diff and killing test; run the full clean-clone gate; commit and fast-forward push; verify remote HEAD. No PASS is claimed. The previous canonical stack measurement must also be repeated. The baseline logical-selector error with deferred array elements is reclassified as `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO`, identical in `main` and not an L07b blocker.

The previous canonical stack measurement is only a reference and must be repeated before closure. The baseline logical-selector error with deferred array elements is reclassified as `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO`: it is identical in `main` and is not an L07b blocker.

## Auditoría de mutaciones de C y validadores r4

### Mutantes propios C: 7/7 muertos

| ID | Diff de una mutación | Test que la mata |
|---|---|---|
| `omit_empty_array` | `if elements.is_empty() && !ignore_empty_array {` -> `if false {` | `unresolved_pop_and_join_results_remain_at_l07_until_i07c_resolves_the_element` |
| `omit_none` | `Expr::Name(name, _) if name == "None" => return true,` -> `Expr::Name(name, _) if name == "None" => {}` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| `omit_ok` | `if matches!(target_name, Some("Ok" \| "Err"))` -> `if matches!(target_name, Some("Err"))` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| `omit_err` | `if matches!(target_name, Some("Ok" \| "Err"))` -> `if matches!(target_name, Some("Ok"))` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| `omit_nested_empty_array_index` | `if literal_array_contains_empty(target) {` -> `if false && literal_array_contains_empty(target) {` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `invert_guard` | `if !checker.f5 \|\| checker.deferred_constructor_syntax {` -> `if !checker.f5 \|\| !checker.deferred_constructor_syntax {` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| `program_wide_guard` | `checker.deferred_constructor_syntax =; super::pending_f5::has_deferred_constructor_syntax(function);` -> `checker.deferred_constructor_syntax = ast.functions.iter().any(; super::pending_f5::has_deferred_constructor_syntax,; );` | `deferred_syntax_is_scoped_to_its_own_function` |

Restauración SHA-256 verificada por campaña: `{"src/check/pending_f5.rs": "b17a1fc69baeaa36b79f265a3a783371fbaa7fd04df797a4d7b86fcb9283496d", "src/check/types.rs": "39d85a0fe8f478ac1a7eb1643437069e1ff79171537669b2a605ceb5816e539f"}`.
### Mutantes D r4 n7–n20: 14/14 muertos

| ID | Diff de una mutación | Test que la mata |
|---|---|---|
| `n7_assign_place_skip` | `pending.push(Node::Expr(place, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n8_return_value_skip` | `if let Some(value) = value {; pending.push(Node::Expr(value, result_context, false));; }` -> `(omitido)` | `deferred_syntax_guard_covers_expression_match_arms` |
| `n9_unary_skip` | `Expr::Unary { value, .. } \| Expr::Neg { value, .. } \| Expr::Not { value, .. } => {; pending.push(Node::Expr(value, None, ignore_empty_array)); }` -> `Expr::Unary { .. } \| Expr::Neg { .. } \| Expr::Not { .. } => {}` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n10_index_selector_skip` | `pending.push(Node::Expr(index, None, ignore_empty_array));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n11_ifexpr_cond_skip` | `pending.push(Node::Expr(condition, None, ignore_empty_array));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n12_ifstmt_cond_skip` | `pending.push(Node::Expr(condition, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n13_stmtmatch_guard_skip` | `if let Some(guard) = &arm.guard {; pending.push(Node::Expr(guard, None, false));; }` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n14_literal_binary_skip` | `Expr::Binary { left, right, .. } => {; pending.push(left);; pending.push(right);; }` -> `Expr::Binary { .. } => {}` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n15_elseblock_expr_skip` | `Else::Block(block) => pending.push(Node::Block(block, context)),` -> `Else::Block(_) => {}` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n16_stmt_expr_skip` | `Statement::Expr { value, .. } => {; pending.push(Node::Expr(value, result_context, false)); }` -> `Statement::Expr { .. } => {}` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| `n17_match_scrut_stmt_skip` | `pending.push(Node::Expr(&selection.scrutinee, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n18_for_iter_skip` | `pending.push(Node::Expr(iterable, None, false));` -> `(omitido)` | `tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| `n19_while_cond_skip` | `pending.push(Node::Expr(condition, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n20_block_stmt_skip` | `Statement::Block(block) => pending.push(Node::Block(block, result_context)),` -> `Statement::Block(_) => {}` | `deferred_syntax_guard_covers_if_else_bodies` |

Restauración SHA-256 verificada por campaña: `{"src/check/pending_f5.rs": "b17a1fc69baeaa36b79f265a3a783371fbaa7fd04df797a4d7b86fcb9283496d"}`.
### Mutantes D': 7 supervivientes r3 y 18 clases r4: 25/25 muertos

| ID | Diff de una mutación | Test que la mata |
|---|---|---|
| `d1_per_program` | `super::pending_f5::has_deferred_constructor_syntax(function);` -> `ast.functions.iter().any(super::pending_f5::has_deferred_constructor_syntax);` | `deferred_syntax_is_scoped_to_its_own_function` |
| `d2_exprmatch_arms` | `pending.push(Node::Block(&arm.body, context));` -> `let _ = context;` | `deferred_syntax_guard_covers_expression_match_arms` |
| `d3_while_body` | `pending.push(Node::Block(body, None));` -> `let _ = body;` | `deferred_syntax_guard_covers_while_bodies` |
| `d4_else_stmt` | `pending.push(Node::Statement(otherwise, result_context));` -> `let _ = otherwise;` | `deferred_syntax_guard_covers_if_else_bodies` |
| `d5_group` | `pending.push(Node::Expr(inner, context, ignore_empty_array))` -> `let _ = (inner, context);` | `deferred_syntax_guard_covers_group_expressions` |
| `d6_binary_operand` | `pending.push(Node::Expr(right, None, ignore_empty_array));` -> `(omitido)` | `deferred_syntax_guard_covers_binary_operands` |
| `d7_for_body` | `pending.push(Node::Block(body, None));` -> `let _ = body;` | `deferred_syntax_guard_covers_for_bodies` |
| `n1_assign_value` | `pending.push(Node::Expr(value, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n2_assign_place` | `pending.push(Node::Expr(place, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n3_let_value` | `} => pending.push(Node::Expr(value, annotation.as_ref(), false)),` -> `} => {; let _ = (value, annotation);; }` | `deferred_syntax_guard_covers_group_expressions` |
| `n4_index_index` | `pending.push(Node::Expr(index, None, ignore_empty_array));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n5_call_args` | `pending.extend(args.iter().rev().map(\|argument\| {; Node::Expr(&argument.value, constructor_context, ignore_empty_array); }));` -> `let _ = constructor_context;` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n6_if_cond` | `pending.push(Node::Expr(condition, None, ignore_empty_array));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n7_closure_body` | `pending.push(Node::Block(&closure.body, closure.result.as_ref()));` -> `let _ = closure;` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n8_stmt_match_scrut` | `pending.push(Node::Expr(&selection.scrutinee, None, false));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n9_arm_guard` | `if let Some(guard) = &arm.guard {; pending.push(Node::Expr(guard, None, ignore_empty_array));; }` -> `let _ = &arm.guard;` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n10_else_if_chain` | `Else::If(expr) => {; pending.push(Node::Expr(expr, context, ignore_empty_array)); }` -> `Else::If(_) => {}` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n11_neg_not` | `pending.push(Node::Expr(value, None, ignore_empty_array))` -> `let _ = value;` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n12_stmt_block` | `Statement::Block(block) => pending.push(Node::Block(block, result_context)),` -> `Statement::Block(block) => {; let _ = block;; }` | `deferred_syntax_guard_covers_if_else_bodies` |
| `n13_return_guard_value` | `if let Some(value) = value {` -> `if let Some(value) = value.as_ref().filter(\|_\| false) {` | `deferred_syntax_guard_covers_expression_match_arms` |
| `n14_stmt_expr` | `pending.push(Node::Expr(value, result_context, false))` -> `let _ = (value, result_context);` | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| `n15_lit_empty_binary` | `Expr::Binary { left, right, .. } => {; pending.push(right);` -> `Expr::Binary { left, .. } => {` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n16_lit_empty_call` | `Expr::Call { target, args, .. } => {; pending.extend(args.iter().map(\|argument\| &argument.value));` -> `Expr::Call { target, .. } => {` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n17_okerr_ctx_any` | `&& !matches!(context, Some(SyntaxType::Result(_, _)))` -> `&& !matches!(context, Some(_))` | `deferred_guard_ast_position_matrix_is_exhaustive` |
| `n18_stmt_if_then` | `pending.push(Node::Block(then_block, result_context));` -> `(omitido)` | `deferred_guard_ast_position_matrix_is_exhaustive` |

Restauración SHA-256 verificada por campaña: `{"src/check/pending_f5.rs": "ad5a9d6905e74913946cc0b60b0b46f3cd1a3ea3c24f7029e99cb957e5a84a00", "src/check/types.rs": "39d85a0fe8f478ac1a7eb1643437069e1ff79171537669b2a605ceb5816e539f"}`.


### Clean-clone gate and final resource measurements (2026-12-05)

On a clean clone at commit `e185fe3fe39574c0460405b61033d6df0df59dde`, `sh scripts/validate.sh` completed successfully: fmt, clippy `-D warnings`, nextest selection, debug 2,283/2,283, release 2,285/2,285, and `f5-stack65.py` option/result probes 5/5 each. Explicit RD verification also passed 152/152 check/run pairs in debug and release, with zero snapshot differences.

With rustc 1.99.1, `/MAP` plus the exact lib-test executable and dumpbin prologue scan measured `drive=22,352 B`, `resume_non_match=33,368 B`, pair `55,720 B`, margin `+10,840 B` to 65 KiB. The measured route sums were `drive→resume_expression_match→match_advance→selection_type=31,256 B`, `drive→resume_statement_match→selection_type=26,784 B`, `drive→resume_expression_match→check_against_context_one→expr_inner=45,616 B`, and `drive→resume_non_match→check_against_context_one→expr_inner=75,832 B`. All four routes remain within the configured stack ceiling; the canonical pair improves the prior cycle's 59,160 B baseline.

The solution is published fast-forward at d33b651f47dda315865c829bd8a7550f1757e40b; local and remote HEAD match. Independent D/D-prime review remains outstanding. No phase approval is implied.

## F5-L07b r5 — correcciones en curso (2026-12-05)

D/D' r4 reportó F2' de `JoinArrays`, el cascado inline de F1 y clases AST sin regresión. La implementación actual consolida el detector en un solo recorrido exhaustivo, y la decisión por función desactiva el procesamiento L07b antes de visitar cualquier intrínseca cuando encuentra sintaxis diferida. Los argumentos vuelven al flujo genérico, incluida la salida pendiente de `main`. La expectativa fija contra `main` queda en 68 fuentes; la matriz AST añade una pareja con/sin `[]` para cada variante exhaustiva. Se evita pasar el contexto de elemento de `Push` a una llamada intrínseca anidada para que el resultado contaminado llegue a la llamada exterior.

Las 23 pruebas `f0005_l07b` pasan en debug con `--profile default` (977 tests de la suite se omiten por ser una corrida dirigida). Una primera `validate-fast.sh` terminó pero el capturador perdió su salida al decodificarla con CP1252; no se cuenta como evidencia. La repetición espera el cerrojo compartido `C:/nexo-work/heavy.lock`, retenido por la sesión `i07c-mut-regiones-c` (PID 125380). Aún faltan sweep, mutaciones, puerta completa, commit y push.


### F5-L07b r5: resultados de mutación anteriores, sustituidos por el addendum de ronda 5

Cada mutación válida se aplicó por separado y se ejecutó con `cargo nextest run --locked --offline --profile default --fail-fast`; compilación y fallos de compilación no cuentan como muerte. La campaña adicional inicial fue 33/35: `n13_push_inline_context` sobrevivió la suite completa debug y release y la matriz F1, sin programa distinguidor; su resultado no se contó como muerte. La omisión de `Tainted` sobrevivió esa primera tabla, y se repitió tras añadir la regresión unitaria directa; la repetición muere. La condición redundante se retiró. Para conservar 14 entradas válidas en D-prima, el mutante adicional de contexto se reemplazó por una omisión aislada de `Expr::Neg`, que muere por la tabla AST. Los 42 mutantes exigidos quedan: C 7/7, r3 7/7, D 14/14, D-prima 14/14. El experimento equivalente queda fuera de ese recuento. El mutante de taint se repitió tras añadir una aserción directa del resultado `Tainted`. Todos los registros de esta tabla restauraron sus SHA-256.

| Cohorte | ID | Diff aplicado | Test que lo mata |
|---|---|---|---|
| C | `omit_empty_array` | `-                        if elements.is_empty() {`<br>`+                        if false {` | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| C | `omit_none` | `-                    Expr::Name(name, _) if name == "None" => return true,`<br>`+                    Expr::Name(name, _) if name == "None" => {}` | `f0005_l07b::uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| C | `omit_ok` | `-                        if matches!(target_name, Some("Ok" | "Err"))`<br>`+                        if matches!(target_name, Some("Err"))` | `f0005_l07b::uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| C | `omit_err` | `-                        if matches!(target_name, Some("Ok" | "Err"))`<br>`+                        if matches!(target_name, Some("Ok"))` | `f0005_l07b::uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| C | `omit_nested_empty_array_index` | `-                        pending.push(Node::Expr(target, child_context, ExprMode::IndexedTarget));`<br>`+                        let _ = target;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| C | `invert_guard` | `-            if !checker.f5 || checker.deferred_constructor_syntax {`<br>`+            if !checker.f5 || !checker.deferred_constructor_syntax {` | `f0005_b1b::pending_f5_destinations_and_const_have_exact_public_diagnostics` |
| C | `program_wide_guard` | `-        checker.deferred_constructor_syntax =`<br>`-            super::pending_f5::has_deferred_constructor_syntax(function);`<br>`+        checker.deferred_constructor_syntax = ast.functions.iter().any(`<br>`+            super::pending_f5::has_deferred_constructor_syntax,`<br>`+        );` | `f0005_l07b::deferred_syntax_is_scoped_to_its_own_function` |
| r3 | `d2_exprmatch_arms` | `-                            pending.push(Node::Block(&arm.body, child_context));`<br>`+                            let _ = &arm.body;` | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| r3 | `d3_while_body` | `-                    pending.push(Node::Block(body, None));`<br>`+                    let _ = body;` | `f0005_l07b::deferred_syntax_guard_covers_while_bodies` |
| r3 | `d4_else_stmt` | `-                        pending.push(Node::Statement(otherwise, result_context));`<br>`+                        let _ = otherwise;` | `f0005_l07b::deferred_syntax_guard_covers_if_else_bodies` |
| r3 | `d5_group` | `-                    Expr::Group(inner, _) => pending.push(Node::Expr(inner, context, mode)),`<br>`+                    Expr::Group(..) => {}` | `f0005_l07b::deferred_syntax_guard_covers_group_expressions` |
| r3 | `d6_binary_operand` | `-                        pending.push(Node::Expr(left, None, mode));`<br>`-                        pending.push(Node::Expr(right, None, mode));`<br>`+                        let _ = (left, right);` | `f0005_l07b::deferred_syntax_guard_covers_binary_operands` |
| r3 | `d7_for_body` | `-                    pending.push(Node::Block(body, None));`<br>`+                    let _ = body;` | `f0005_l07b::deferred_syntax_guard_covers_for_bodies` |
| r3 | `d1_closure_body` | `-                        pending.push(Node::Block(&closure.body, closure.result.as_ref()));`<br>`+                        let _ = closure;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n1_assign_place` | `-                    pending.push(Node::Expr(place, None, ExprMode::Normal));`<br>`+                    let _ = place;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n2_assign_value` | `-                    pending.push(Node::Expr(value, None, ExprMode::Normal));`<br>`+                    let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n3_let_value` | `-                } => pending.push(Node::Expr(value, annotation.as_ref(), ExprMode::Normal)),`<br>`+                } => { let _ = (value, annotation); },` | `f0005_l07b::a_push_with_an_empty_array_remains_at_l07` |
| D | `n4_return_value` | `-                        pending.push(Node::Expr(value, result_context, ExprMode::Normal));`<br>`+                        let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n5_guard_control_value` | `-                        pending.push(Node::Expr(value, result_context, ExprMode::Normal));`<br>`+                        let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n6_value_statement` | `-                        pending.push(Node::Expr(value, result_context, ExprMode::Normal));`<br>`+                        let _ = value;` | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| D | `n7_if_statement_condition` | `-                    pending.push(Node::Expr(condition, None, ExprMode::Normal));`<br>`+                    let _ = condition;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n8_if_statement_then` | `-                    pending.push(Node::Block(then_block, result_context));`<br>`+                    let _ = then_block;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n9_while_condition` | `-                    pending.push(Node::Expr(condition, None, ExprMode::Normal));`<br>`+                    let _ = condition;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n10_for_iterable` | `-                    pending.push(Node::Expr(iterable, None, ExprMode::Normal));`<br>`+                    let _ = iterable;` | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| D | `n11_statement_match_scrutinee` | `-                    pending.push(Node::Expr(&selection.scrutinee, None, ExprMode::Normal));`<br>`+                    let _ = &selection.scrutinee;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n12_statement_match_guard` | `-                            pending.push(Node::Expr(guard, None, ExprMode::Normal));`<br>`+                            let _ = guard;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n13_index_selector` | `-                        pending.push(Node::Expr(index, None, mode));`<br>`+                        let _ = index;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n14_call_arguments` | `-                        pending.extend(args.iter().rev().map(|argument| {`<br>`-                            Node::Expr(&argument.value, constructor_context, mode)`<br>`-                        }));`<br>`+                        let _ = args;` | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| Dprime | `n01_array_elements` | `-                        pending.extend(`<br>`-                            elements.iter().rev().map(|element| {`<br>`-                                Node::Expr(element, element_context, ExprMode::Normal)`<br>`-                            }),`<br>`-                        );`<br>`+                        let _ = (elements, element_context);` | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| Dprime | `n02_unary_neg_not` | `-                    Expr::Unary { value, .. }`<br>`-                    | Expr::Neg { value, .. }`<br>`-                    | Expr::Not { value, .. } => pending.push(Node::Expr(value, None, mode)),`<br>`+                    Expr::Unary { .. } | Expr::Neg { .. } | Expr::Not { .. } => {}` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n03_expr_if_condition` | `-                        pending.push(Node::Expr(condition, None, mode));`<br>`+                        let _ = condition;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n04_expr_if_then` | `-                        pending.push(Node::Block(then_block, child_context));`<br>`+                        let _ = then_block;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n05_expr_if_else_block` | `-                                    pending.push(Node::Block(block, child_context))`<br>`+                                    let _ = block;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n06_expr_if_else_if` | `-                                    pending.push(Node::Expr(expr, child_context, mode))`<br>`+                                    let _ = expr;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n07_expr_match_scrutinee` | `-                        pending.push(Node::Expr(&selection.scrutinee, None, mode));`<br>`+                        let _ = &selection.scrutinee;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n08_expr_match_guard` | `-                                pending.push(Node::Expr(guard, None, mode));`<br>`+                                let _ = guard;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n09_expr_match_body` | `-                            pending.push(Node::Block(&arm.body, child_context));`<br>`+                            let _ = &arm.body;` | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| Dprime | `n10_index_target` | `-                        pending.push(Node::Expr(target, child_context, ExprMode::IndexedTarget));`<br>`+                        let _ = target;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n11_binary_children` | `-                        pending.push(Node::Expr(left, None, mode));`<br>`-                        pending.push(Node::Expr(right, None, mode));`<br>`+                        let _ = (left, right);` | `f0005_l07b::deferred_syntax_guard_covers_binary_operands` |
| Dprime | `n12_closure_body` | `-                        pending.push(Node::Block(&closure.body, closure.result.as_ref()));`<br>`+                        let _ = closure;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n13_neg_only` | `-                    Expr::Unary { value, .. }`<br>`-                    | Expr::Neg { value, .. }`<br>`-                    | Expr::Not { value, .. } => pending.push(Node::Expr(value, None, mode)),`<br>`+                    Expr::Unary { value, .. } | Expr::Not { value, .. } => {`<br>`+                        pending.push(Node::Expr(value, None, mode));`<br>`+                    }`<br>`+                    Expr::Neg { .. } => {},` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n14_push_tainted_result` | `-                if internal_state(value_type) == Some(Type::Tainted) {`<br>`+                if false {` | `check::types::quota_tests::tainted_array_intrinsic_argument_keeps_the_outer_push_tainted` |

Conteo: C 7/7; supervivientes r3 7/7; D r4 14/14; D-prima r4 14/14. Restauración final: `pending_f5.rs` `edaf17db9340bda3480709914af0dd012364ea6581fa259eb1fbd01fa6e7e281`; `types.rs` `6f045346d2793170436fedb34019e21a3a14e9a47ea9bdfa5c008e600f1ff299`.


### Evidencia de implementación y diferencial r5 (2026-12-06)

La revisión interna del plan r5.8 anotó PASS después de corregir el mecanismo, la contabilidad de mutantes y el corpus; no fue una validación independiente del corte. La fixture diferida contiene 84 JSON exactos de `main` @ `5ceb95a` (check/run y debug/release), SHA-256 `520CA4AAD490C2702A39AE33671E6ED3737BFB32A367D8102DB7CF40E2908202`; la fixture bruta F1 tiene SHA-256 `B2E34C81AA2CA032CA34C10D96561C33285B2B4FA814C96A642F6A98CCFB9BAF`. El sweep candidato/main de 25.425 fuentes tuvo 0 internal_error nuevo, 0 pérdida neta/base, 0 no explicado, 0 divergencia check/run o debug/release y 12.178/12.178 diferidos idénticos. Una ejecución adicional comparó ambas formas del predicado sobre exactamente ese corpus: 25.425 fuentes, 25.355 IDs únicos por fuentes duplicadas, 0 diferencias entre las cuatro salidas (check/run debug/release); corpus SHA-256 `f6461d84d1bc91229704547df540435856c4da7990a1c66efd7edcafc4d778a2`. La barrera `F5-L07B-SWEEP-BASE-INTERNAL` se reclasifica como `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO`, idéntica en main y no bloqueante. La puerta completa en clon limpio y los veredictos D/D-prima r5 siguen pendientes.


## F5-L07b r5 — evidencia final de implementación (2026-12-06)

La corrección r1 implementa los tres hallazgos de D/D' r4 dentro del alcance aprobado por `docs/correcciones/F5-L07b-r1.md`. La barrera se decide una vez por función antes de cualquier trabajo L07b: las funciones con sintaxis diferida siguen el procesamiento genérico de `main` para todas las intrínsecas y operandos; se eliminó la ruta contextual diferida. `Push`, `Pop`, `Len` y `JoinArrays` propagan `Tainted` sin diagnósticos derivados en uso anidado. El recorrido de expresiones y sentencias es único y exhaustivo, y la matriz deriva sus etiquetas de los inventarios AST con fallos ante etiquetas duplicadas o ausentes.

F1 usa 380 expectativas normativas JSON completas, independientes del candidato, en `tests/fixtures/f5_l07b_f1_expected.tsv` (SHA-256 `f78b3e822aacfb1e2194707c9741bd07a4f765feedcaa350c2bbec8df0be5b41`); la fixture cruda de `main` se conserva aparte. Se comparan check/run individualmente contra los JSON exactos en debug y release. La identidad diferida mantiene 84 salidas JSON exactas fijadas desde `main` @ `5ceb95a`, incluyendo 68 fuentes, por lo que cubre los ≥60 casos exigidos.

El barrido local extendió el generador upstream `scripts/f5_sweep` de `main` @ `5ceb95a` sin modificar la copia versionada. Procesó 25.425 programas: 0 `internal_error` nuevo, 0 pérdida neta/base, 0 transición no explicada, 0 divergencia check/run o debug/release; los 12.178/12.178 programas diferidos coinciden exactamente con `main`. El hash de fuentes que registra `meta.json`/`report.md` (SHA de `src.encode()+b"\n"` por fuente) es `3b914c8b85615799c9128da5ae806e77a42d0ccc0d9f6ece5fc576124bc03000`. El hash distinto de los 25.425 objetos JSONL de la extensión local es `f6461d84d1bc91229704547df540435856c4da7990a1c66efd7edcafc4d778a2`; no son hashes del mismo objeto.

La cifra 42/42 de este párrafo corresponde al registro interno `bc4e966`; no es una reproducción válida de los mutantes requeridos tras el FAIL independiente r5.

Las filas r3–r5 de las tablas siguientes son evidencia histórica de esas ejecuciones. Los parches de recorrido AST citados en las cohortes r3/r4 fueron retirados por D48 al reemplazar aquel recorrido; no describen mutantes aplicables al árbol actual. Se conservan como registro histórico con su veredicto de entonces y no se cuentan como mutaciones vigentes.

| Cohorte | Mutante | Diff aplicado | Test que lo mata |
|---|---|---|---|
| C | `omit_empty_array` | `src/check/pending_f5.rs`: `if elements.is_empty() {` → `if false {` | `nexo check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| C | `omit_none` | `src/check/pending_f5.rs`: `if name == "None" { return true; }` → `if name == "__never_none__" { return true; }` | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| C | `omit_ok` | `src/check/pending_f5.rs`: `matches!(target_name, Some("Ok" \| "Err"))` → `matches!(target_name, Some("Err"))` | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| C | `omit_err` | `src/check/pending_f5.rs`: `matches!(target_name, Some("Ok" \| "Err"))` → `matches!(target_name, Some("Ok"))` | `f0005_l07b::uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| C | `omit_nested_empty_array_index` | `src/check/pending_f5.rs`: `pending.push(expression(target, child_context, ExprMode::IndexedTarget));` → `let _ = target;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| C | `invert_guard` | `src/check/types.rs`: `if !checker.f5 \|\| checker.deferred_constructor_syntax {` → `if !checker.f5 \|\| !checker.deferred_constructor_syntax {` | `nexo check::types::quota_tests::tainted_array_intrinsic_argument_keeps_the_outer_push_tainted` |
| C | `program_wide_guard` | `src/check/types.rs`: `checker.deferred_constructor_syntax = super::pending_f5::has_deferred_constructor_syntax(function);` → `checker.deferred_constructor_syntax = ast.functions.iter().any( super::pending_f5::has_deferred_constructor_syntax, );` | `f0005_l07b::deferred_syntax_in_other_functions_does_not_guard_main` |
| r3 | `d2_exprmatch_arms` | `src/check/pending_f5.rs`: `pending.push(Node::Block(&arm.body, child_context));` → `let _ = &arm.body;` | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| r3 | `d3_while_body` | `src/check/pending_f5.rs`: `pending.push(Node::Block(body, None));` → `let _ = body;` | `f0005_l07b::deferred_syntax_guard_covers_while_bodies` |
| r3 | `d4_else_stmt` | `src/check/pending_f5.rs`: `pending.push(Node::Statement(otherwise, result_context));` → `let _ = otherwise;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| r3 | `d5_group` | `src/check/pending_f5.rs`: `Expr::Group(inner, _) => pending.push(expression(inner, context, mode)),` → `Expr::Group(..) => {},` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| r3 | `d6_binary_operand` | `src/check/pending_f5.rs`: `pending.push(expression(left, None, mode)); pending.push(expression(right, None, mode));` → `let _ = (left, right);` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| r3 | `d7_for_body` | `src/check/pending_f5.rs`: `pending.push(Node::Block(body, None));` → `let _ = body;` | `f0005_l07b::deferred_syntax_guard_covers_for_bodies` |
| r3 | `d1_closure_body` | `src/check/pending_f5.rs`: `pending.push(Node::Block(&closure.body, closure.result.as_ref()));` → `let _ = closure;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n1_assign_place` | `src/check/pending_f5.rs`: `pending.push(expression(place, None, ExprMode::Normal));` → `let _ = place;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n2_assign_value` | `src/check/pending_f5.rs`: `pending.push(expression(value, None, ExprMode::Normal));` → `let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n3_let_value` | `src/check/pending_f5.rs`: `} => pending.push(expression(value, annotation.as_ref(), ExprMode::Normal)),` → `} => { let _ = (value, annotation); },` | `f0005_l07b::a_push_with_an_empty_array_remains_at_l07` |
| D | `n4_return_value` | `src/check/pending_f5.rs`: `pending.push(expression(value, result_context, ExprMode::Normal));` → `let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n5_guard_control_value` | `src/check/pending_f5.rs`: `pending.push(expression(value, result_context, ExprMode::Normal));` → `let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n6_value_statement` | `src/check/pending_f5.rs`: `pending.push(expression(value, result_context, ExprMode::Normal));` → `let _ = value;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n7_if_statement_condition` | `src/check/pending_f5.rs`: `pending.push(expression(condition, None, ExprMode::Normal));` → `let _ = condition;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n8_if_statement_then` | `src/check/pending_f5.rs`: `pending.push(Node::Block(then_block, result_context));` → `let _ = then_block;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n9_while_condition` | `src/check/pending_f5.rs`: `pending.push(expression(condition, None, ExprMode::Normal));` → `let _ = condition;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n10_for_iterable` | `src/check/pending_f5.rs`: `pending.push(expression(iterable, None, ExprMode::Normal));` → `let _ = iterable;` | `nexo check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| D | `n11_statement_match_scrutinee` | `src/check/pending_f5.rs`: `pending.push(expression(&selection.scrutinee, None, ExprMode::Normal));` → `let _ = &selection.scrutinee;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n12_statement_match_guard` | `src/check/pending_f5.rs`: `pending.push(expression(guard, None, ExprMode::Normal));` → `let _ = guard;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n13_index_selector` | `src/check/pending_f5.rs`: `pending.push(expression(index, None, mode));` → `let _ = index;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| D | `n14_call_arguments` | `src/check/pending_f5.rs`: `pending.extend(args.iter().rev().map(\|argument\| { expression(&argument.value, constructor_context, call_mode) }));` → `let _ = args;` | `nexo check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| Dprime | `n01_array_elements` | `src/check/pending_f5.rs`: `pending.extend( elements.iter().rev().map(\|element\| { expression(element, element_context, ExprMode::Normal) }), );` → `let _ = (elements, element_context);` | `nexo check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| Dprime | `n02_unary_neg_not` | `src/check/pending_f5.rs`: `Expr::Unary { value, .. } \| Expr::Neg { value, .. } \| Expr::Not { value, .. } => pending.push(expression(value, None, mode)),` → `Expr::Unary { .. } \| Expr::Neg { .. } \| Expr::Not { .. } => {},` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n03_expr_if_condition` | `src/check/pending_f5.rs`: `pending.push(expression(condition, None, mode));` → `let _ = condition;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n04_expr_if_then` | `src/check/pending_f5.rs`: `pending.push(Node::Block(then_block, child_context));` → `let _ = then_block;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n05_expr_if_else_block` | `src/check/pending_f5.rs`: `pending.push(Node::Block(block, child_context))` → `let _ = block;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n06_expr_if_else_if` | `src/check/pending_f5.rs`: `pending.push(expression(expr, child_context, mode))` → `let _ = expr;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n07_expr_match_scrutinee` | `src/check/pending_f5.rs`: `pending.push(expression(&selection.scrutinee, None, mode));` → `let _ = &selection.scrutinee;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n08_expr_match_guard` | `src/check/pending_f5.rs`: `pending.push(expression(guard, None, mode));` → `let _ = guard;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n09_expr_match_body` | `src/check/pending_f5.rs`: `pending.push(Node::Block(&arm.body, child_context));` → `let _ = &arm.body;` | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| Dprime | `n10_index_target` | `src/check/pending_f5.rs`: `pending.push(expression(target, child_context, ExprMode::IndexedTarget));` → `let _ = target;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n11_binary_children` | `src/check/pending_f5.rs`: `pending.push(expression(left, None, mode)); pending.push(expression(right, None, mode));` → `let _ = (left, right);` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n12_closure_body` | `src/check/pending_f5.rs`: `pending.push(Node::Block(&closure.body, closure.result.as_ref()));` → `let _ = closure;` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n13_neg_only` | `src/check/pending_f5.rs`: `Expr::Unary { value, .. } \| Expr::Neg { value, .. } \| Expr::Not { value, .. } => pending.push(expression(value, None, mode)),` → `Expr::Unary { value, .. } \| Expr::Not { value, .. } => { pending.push(expression(value, None, mode)); } Expr::Neg { .. } => {},` | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| Dprime | `n14_push_tainted_result` | `src/check/types.rs`: `if internal_state(value_type) == Some(Type::Tainted) {` → `if false {` | `nexo check::types::quota_tests::tainted_array_intrinsic_argument_keeps_the_outer_push_tainted` |

`F5-L07B-DIAG-F2` queda corregido: ya no se afirma identidad global de los diagnósticos parciales; se documenta la barrera de función y se contrasta con salida exacta fijada de `main`. `F5-L07B-SWEEP-BASE-INTERNAL` se reclasifica como el defecto conocido `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO`, presente idéntico en `main`, no bloqueante para L07b. El plan r1 recibió PASS de D. La puerta completa en clon limpio y las revisiones independientes D/D' de la implementación r1 siguen pendientes; no se declara PASS ni aprobación de fase hasta completarlas.


### Puerta completa r1 (clon limpio, 2026-12-06)

Commit/arbol evaluado: `865c4085ca67b850f9f91754b44db7dd58258f57`. `sh scripts/validate.sh` paso en clon limpio con rustc 1.99.1, `CARGO_TARGET_DIR=D:/nexo-work/target-f5-l07b-r7`, JOBS=4 y `heavy-lock`: fmt/clippy/seleccion, debug 2288/2288, release 2290/2290, con los ignorados declarados por nextest. `f5-stack65`: `option_match126` y `result_match126`, cada una 5/5 a 65 KiB; script SHA-256 `79029b0446ee4b9de768ecc911e372518909d0238d879113c418c52cdc91c94a`, ejecutable SHA-256 `ea50d6822d595f59e9174f643ac98528e3fcc7d18f68e10e87e658821d1ebccf`. Verificacion RD explicita: filtro y 152/152 pares check/run en debug y release.

En ese momento la puerta y RD estaban verdes; quedaban la revision dirigida de D, la revision final independiente D', el commit/push de ese registro y verificar el HEAD remoto al cerrar. Las rondas posteriores actualizan ese estado.


### Evidencia final reproducible de r1 (2026-12-06)

La puerta completa en clon limpio del codigo de `865c4085ca67b850f9f91754b44db7dd58258f57` termino con EXIT=0; el cierre documental `c98ec15ea21a339c71d280ce2e15e1cc63630f1d` conserva el mismo arbol de codigo. Log de puerta, SHA-256 `475de159d6d83ebabebf5fd5a4969cf6d0e2807fdfce5b92df8eb12c8e85999c`; debug 2288/2288, release 2290/2290, `f5-stack65` Option/Result 5/5 cada sonda a 65 KiB. Log RD explícito debug/release, SHA-256 `18ebb8230a588bb1781bda32806863f1192171f0f7e88d41d7ebb18265b15141`; filtro self-test, cero diferencias y 152/152 pares normativos por perfil.

El barrido final se ejecuto de nuevo con los binarios candidatos reconstruidos desde el arbol final: debug SHA-256 `931e06bd3f8458bf5e01226b13e5ab0a03033e59568a76007343090985b8b3e5`, release `c5fc77223c853e846bb098b9564e1e358282aaae8bd8849db2d193422e44a00c`. En 25.425 fuentes (12.178 diferidas): cero diferencias estrictas de identidad diferida, cero `internal_error` nuevo, cero pérdidas netas/base, cero no explicados y cero divergencias check/run o debug/release. Log SHA-256 `49d6d8ed839798c084cb9d3040504d62db50b14fac6c6c7d2955731ab04deb89`; corpus JSONL SHA-256 `f6461d84d1bc91229704547df540435856c4da7990a1c66efd7edcafc4d778a2`.

La cifra 42/42 de este párrafo corresponde al registro interno `bc4e966`; no es un PASS independiente y queda sustituida por la tabla del addendum r5.

La verificacion de registro `scripts/gate.sh --verify` queda NO EVALUADA: el wrapper fija C: y `CARGO_BUILD_JOBS=6`, incompatible con la instruccion especifica de este corte (target/clon D:, maximo 4 jobs). No se ejecuto ni edito el wrapper; la puerta completa directa exigida si termino verde con la configuracion del corte.


### Confirmacion independiente D y D' (2026-12-06)

La afirmación de PASS de D/D' en `bc4e966` procede de revisiones internas de C y no es validación independiente; Sonnet dio FAIL ACOTADO en ronda 5 por regresión insuficiente.

## Addendum r5 - correccion de la fuerza de regresion (2026-12-06)

La validacion independiente de Sonnet dio FAIL ACOTADO en ronda 5 por fuerza insuficiente de regresion; D y D-prima informaron que el producto y sus diferenciales eran correctos. Los PASS atribuidos a D/D-prima por `bc4e966` eran revisiones internas de C y se eliminan como validacion independiente. Este addendum registra las pruebas nuevas sobre la produccion `865c408`; no se modifico `src/`, `resolve_pending_projections`, `branch_accept`, drenaje ni tests heredados de `main`.

### Regresiones anadidas

`deferred_guard_ast_position_matrix_is_exhaustive` obtiene las variantes de `Expr::ALL_VARIANTS` y `Statement::ALL_VARIANTS`; los match de mapeo enumeran explicitamente posiciones hijas. Una variante nueva sin brazo rompe compilacion; una posicion sin pareja o etiqueta duplicada hace fallar la tabla. Se auditaron scrutinee, guardia y cuerpo de match sentencia; condiciones y ramas de if sentencia/expresion; else-if; iterable/cuerpo de while y for; closures; bloques; target/selector de Index; argumentos, operandos, elementos de Array, retorno, control y valor. Cada pareja contiene `[]` en la posicion y su gemelo sin el literal en el cuerpo que contiene `Push(edit a,true)`.

`constructor_contexts_without_deferred_syntax_match_main_or_type_in_l07b` fija nueve JSON completos de `main` @ `a8a20f5` para check/run en debug/release ante contextos erroneos sin `[]`. Los gemelos prueban `Ok`/Result, `Err`/componente error, `Some`/Option, elemento de Array, resultado de funcion, closure, anotacion let, valor de bloque y destino Index. La fixture esta en `tests/fixtures/f5_l07b_context_main.tsv`.

### Mutaciones reproducidas

Solo un fallo de asercion cuenta como muerte; error de compilacion no cuenta. Las mutaciones r/c/d/t se ejecutaron en copia temporal; el archivo se restauro tras cada una y su SHA-256 fue verificado. `pending_f5.rs` quedo restaurado a `cd77ab52a1d9f63cd0aaef2dc835eb58491e5f8bdd469479ee539ac37f038007`. Resultado de C: r1-r28, c1-c12, d1-d5 y t1/t5 dieron 47 muertes por test de 51; t2,t3,t4,t6 sobrevivieron la prueba dirigida y quedan nominales. Los 51 mutantes D se reprodujeron; no hubo muertes por compilacion. D-prima: sus cuatro mutantes con contraejemplo se matan con la nueva prueba de contexto y sus nueve nominales siguen sin contraejemplo.

| ID | Diff semantico aislado | Test que mata / estado |
|---|---|---|
| r1 | omite descenso al cuerpo de closure | `deferred_guard_ast_position_matrix_is_exhaustive` |
| r2 | omite lugar de Assign | misma tabla |
| r3 | omite RHS de Assign | misma tabla |
| r4 | omite Neg/Not y conserva Unary | misma tabla |
| r5 | omite selector de Index | misma tabla |
| r6 | omite condicion de if expresion | misma tabla |
| r7 | omite condicion de if sentencia | misma tabla |
| r8 | omite then de if sentencia | misma tabla |
| r9 | omite else de if sentencia | misma tabla |
| r10 | omite else bloque de if expresion | misma tabla |
| r11 | omite else-if de if expresion | misma tabla |
| r12 | omite scrutinee de match sentencia | misma tabla |
| r13 | omite guardia de match sentencia | misma tabla |
| r14 | omite cuerpo de brazo de match sentencia | misma tabla; ahora incluye el repro del informe D |
| r15 | omite scrutinee de match expresion | misma tabla |
| r16 | omite guardia de match expresion | misma tabla |
| r17 | omite cuerpo de brazo de match expresion | misma tabla |
| r18 | omite condicion de while | misma tabla |
| r19 | omite cuerpo de while | misma tabla |
| r20 | omite iterable de for | misma tabla |
| r21 | omite cuerpo de for | misma tabla |
| r22 | omite operando izquierdo binario | misma tabla |
| r23 | omite operando derecho binario | misma tabla |
| r24 | detiene descenso en Group | misma tabla |
| r25 | omite argumentos de llamada | misma tabla |
| r26 | omite target de llamada | misma tabla |
| r27 | omite elementos de Array | misma tabla |
| r28 | omite valor de Let | misma tabla |
| c1 | marca Ok/Err como diferido bajo cualquier contexto | `constructor_contexts_without_deferred_syntax_match_main_or_type_in_l07b` |
| c2 | reemplaza guarda por `&& call_context.is_none()` | misma prueba: Ok bajo Option incorrecto y gemelo Result |
| c3 | Err propaga componente ok en lugar de err | misma prueba: Err anidado |
| c4 | Some no transmite componente Option | misma prueba: Some anidado |
| c5 | Array no transmite tipo de elemento | misma prueba: Array con Ok/Err |
| c6 | cambia propagacion de contexto del target Index | misma prueba: JSON exacto main de Index |
| c7 | quita None como disparador | `uncontextualized_union_constructors_keep_the_main_l07_boundary` |
| c8 | quita disparador de Array vacio | tabla AST |
| c9 | closure pierde contexto de resultado | prueba de contexto: closure |
| c10 | funcion pierde contexto de retorno | prueba de contexto: funcion |
| c11 | Let ignora anotacion | prueba de contexto: Let |
| c12 | bloque pierde contexto de resultado | prueba de contexto: bloque |
| d1 | invierte `if !f5 || deferred` a `if f5 && !deferred` | `array_intrinsics_propagate_tainted_root_types_without_cascades` |
| d2 | cambia asignacion por `|=` al acumular la guarda entre funciones | `deferred_syntax_in_other_functions_does_not_guard_main` |
| d3 | calcula la guarda solo cuando `function.name == "Main"` | `deferred_syntax_keeps_array_intrinsics_at_the_main_l07_boundary` |
| d4 | quita `|| checker.deferred_constructor_syntax` del bypass | `a_push_with_an_empty_array_remains_at_l07` |
| d5 | omite la guarda para Main y la aplica solo a funciones no Main | `deferred_syntax_keeps_array_intrinsics_at_the_main_l07_boundary` |
| t1 | quita el retorno Tainted cuando el tipo raiz recibido ya es Tainted | `array_intrinsic_taint_matrix_matches_fixed_f1_expectations` |
| t2 | quita el retorno Tainted del primer elemento de intrinseca | nominal; C no observo cambio en la prueba F1 y D no hallo distinguidor en 4.000 fuentes/9 sondas |
| t3 | quita retorno Tainted para el valor de Push | nominal; C no observo cambio en la prueba F1 y D no hallo distinguidor en 4.000 fuentes/9 sondas |
| t4 | quita retorno Tainted del segundo elemento de JoinArrays | nominal; C no observo cambio en la prueba F1 y D no hallo distinguidor en 4.000 fuentes/9 sondas |
| t5 | cambia el resultado de Pop a `Type::Tainted` incondicional | `push_constructor_type_mismatch_uses_the_array_element_context` |
| t6 | omite `unify_with_expected_origin_independent` en Push y retorna Unit | nominal; C no observo cambio en la prueba F1 y D no hallo contraejemplo |

Registro reproducido C: 47/51 mutantes muertos por fallo de test; cuatro nominales (t2/t3/t4/t6), sin afirmarlos equivalentes matematicamente por falta de contraejemplo. Restauracion SHA tras cada mutacion: `pending_f5.rs` `cd77ab52a1d9f63cd0aaef2dc835eb58491e5f8bdd469479ee539ac37f038007`; `types.rs` `0aa349759c43aa90cb49fcbfd0b741e984cd8dbc12e92a7ba8eb12ff593ab6d5`. De los 13 supervivientes registrados por D-prima, los cuatro con contraejemplo v29/v36/v37/v38 corresponden a Ok/Err, Index, Some y Array; las mutaciones equivalentes a c2/c6/c4/c5 dieron fallo de la prueba contextual nueva. Los cuatro cex se reproducen como: v29, `&& !matches!(call_context, Some(_))` -> `&& call_context.is_none()` (test de contexto, Ok/Err); v36, `IndexedTarget => None` -> `IndexedTarget => context` (test de contexto, Index); v37, quita el tipo Some del contexto Option (test de contexto); v38, quita el tipo de elemento de Array (test de contexto). Los nueve sin contraejemplo nominales son t03/t04/t13 (equivalentes segun la implicacion `failed` implica que existe algun valor None), t07/t09/t10/t12 (sin diferencias en 2.139 programas) y t11/t14 (sin binario ni programa distinguidor). No se cuentan como muertos.

### Estado y lagunas menores [C]

La validacion independiente Sonnet r5 es FAIL ACOTADO. Quedan pendientes sweep desde `origin/main` @ `9552ecb` con al menos 15.000 programas y ejes actualizados, puerta completa en clon limpio, medicion canonica de pila, RD y revision independiente posterior. No se ejecuta `scripts/gate.sh --verify`.

Lagunas menores [C], ADR silencioso, responsable F5/types, fecha historica 2026-12-19, sustituida por 2026-12-12: Push con valor que ya tiene errores internos emite un E0102 extra sobre el valor completo (87 programas de D); span del operando literal de JoinArrays varia entre `[2]` y `2`; `Push(edit a,Pop(edit a))` solo emite E0102 y no E1105. Valorar ocultar `ALL_VARIANTS` de la API de producto con `#[cfg(test)]` o `#[doc(hidden)]`.

## F5-L07b r5 — cierre de C tras el FAIL acotado

En el commit `0af858d1bfbd4446c05671257818f263dea96ed2`, la puerta completa terminó en un clon limpio y dio código 0: fmt, Clippy `-D warnings`, selección de tests, debug 2.289/2.289 y release 2.291/2.291 (alias incluido); `option_match126` y `result_match126` pasaron 5/5 a 65 KiB. RD explícito: 152/152 en debug y release. C0: 240 sitios (+4 revisados). Margen canónico `/MAP` ya medido sobre el mismo código de producción, sin cambios `src/` desde esa medición: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja 55.720 B, margen +10.840 B sobre 66.560 B (mínimo solicitado +7.400 B).

El primer intento completo se detuvo por una expectativa JSON del test con acentos mal decodificados; la repetición aislada reveló solo texto UTF-8 incorrecto en el test, no un defecto del producto. Se corrigió en `0af858d`; el test aislado y los 27 tests `f0005_l07b` pasan. No se tocó `src/`, `resolve_pending_projections`, `branch_accept`, drenaje ni tests heredados de main.

Sweep con `scripts/f5_sweep` exactamente de `origin/main@9552ecba9847211c21ffffb64a2480a953c8b38c`, transiciones `L07b-barrera`/`L07b-barrera-tainted`, perfil `default`, semilla 20261206, 16.000 programas y dos workers. Corpus SHA-256 `db67d3ec42f76265a3033157fc3f37e8e1dd6560e100f4b26b85e55a60d5b63b`; resultados SHA-256 `c046bfa66dc2278d91509398f0e05df3b8b47f0530e03c5862d5e36655a4a6c4`. Conteo: 0 `internal_error` nuevo, 0 pérdida NETA, 0 pérdida de diagnóstico de base, 0 no explicado, 0 transición esperada, 0 mejora y 0 divergencias; 16.000/16.000 `igual`. SHA-256 de binarios: base-debug `fe8d39eca865fb22b765105ec024a34f1ee8c732305e56868c10f3d43de3b5fb`; base-release `ba0defd340b9bab8712978f604737a1c980b16a20b9dd1d34fde8cfc70a86237`; candidato-debug `bb3f1cefb669a0cf523217afa537d198eb8a066252c95a25c6247fe20fe4d22d`; candidato-release `77306ba2aa75c966bbe2ef25894b53aeafbaed5da9fa5ac48927cc1246d1f15c`.

Mutación reproducida sobre `865c408` + regresiones nuevas: 51/64 ejecuciones muertas por fallo de test (ninguna por compilación); 13 supervivientes: tres equivalentes justificados D-prima (t03/t04/t13, por el invariante `failed => has None`, explicado en la tabla anterior) y diez nominales sin contraejemplo (t2/t3/t4/t6/t07/t09/t10/t12/t11/t14). Los cuatro contraejemplos D-prima se matan con las regresiones nuevas y son duplicados semánticos de c2/c6/c4/c5; no se cuentan dos veces como muertes distintas. No se afirma equivalencia para los diez nominales restantes. Las tablas anteriores enumeran cada diff semántico y su test. SHA de restauración comprobados: `pending_f5.rs` `cd77ab52a1d9f63cd0aaef2dc835eb58491e5f8bdd469479ee539ac37f038007`; `types.rs` `0aa349759c43aa90cb49fcbfd0b741e984cd8dbc12e92a7ba8eb12ff593ab6d5`.

Queda para D y D-prima la revalidación independiente de este árbol y de la fidelidad al plan. La revisión Sonnet r5 fue FAIL ACOTADO; ninguna validación interna de C se declara PASS independiente ni se integra a main.


## F5-L07b ciclo -18 → estado de C (2026-12-06)

Ciclo publicado: `57d7b3973521d55571ce1d20bcc1562688c8e8d0`, remoto `origin/f5-b3b-l07b` verificado igual por fetch; arbol limpio al cerrar esta anotacion. La correccion de operando constructor de union y la regeneracion no vacua de las 84 filas estan en los commits `99cb3ed` y `57d7b39`. `types.rs` final SHA-256: `194e178bed1bbe247fd2b5393c1ce8ac4fe86f9938c755758f70b7f19d3d4c90` (1.012.624 bytes).

Puerta completa en el clon histórico (la ruta no quedó registrada y el clon no se conserva): exit 0; debug 2.290/2.290, release 2.292/2.292; `option_match126` y `result_match126` 5/5 a 65 KiB. RD explicito: 152/152 parejas check/run en debug y 152/152 en release, cero diferencias. C0: 240 sitios (+4 revisados), autoprueba correcta. Reserva medida en rustc 1.99.1, perfil test con debuginfo, `/MAP` y prólogo exacto: `drive=22.384 B`, `resume_non_match=33.368 B`, pareja 55.752 B, margen +10.808 B sobre 66.560 B (supera el mínimo +7.400 B). Ejecutable SHA-256 `9a32c2933a2d9b1360e582d980c0ccfd47f7b6adb71e988bee9bd81f98486fa5`; mapa SHA-256 `228faa22f012e43e785a1c3192f4b9fddc46cedf0a9e199fc65f2d00a69ef702`.

La regresion de constructores Some en Push/JoinArrays/Len/Pop y la fixture diferida corregida pasaron las pruebas dirigidas. No se ejecutaron en este ciclo la matriz unica compartida contexto-posicion requerida, la campaña de mutantes solicitada (t09-t12/t14 y n11/n23-n26/n28-n30), ni el sweep >=25.000 con operandos Some/Ok/Err. Esos requisitos quedan NO EVALUADOS; no se declara PASS del corte. D/D-prima aun deben validar el arbol.


### Sweep local ciclo -18 (sin publicar el generador)

Paquete base tomado de `main@9552ecb`; el generador se amplió con Some/Ok/Err anidados y roles de Push, ambos operandos de JoinArrays, Len directo/raíz y raíz usada por Pop. Self-test: PASA. Seed 20261206, `--limit 25000` más 51 casos forzados para cubrir cada constructor/rol: 25.051 filas, 24.986 fuentes únicas. Corpus SHA-256 `b78bfb467714041eb662b32363bc910e6ebd3dd1bd11a7d027576eb8f42e18d2`. Se usó el perfil runtime predeterminado `f0-0005-b-v1`, dos workers y cuatro binarios `main@9552ecb` / candidato. Resultado: 25.051 iguales; 0 internal_error nuevo (y 0 internal_error de cualquier tipo), 0 pérdida NETA, 0 pérdida de diagnóstico base, 0 correcto→distinto sin explicar, 0 transiciones clasificadas, 0 mejoras, 0 divergencia debug/release, 0 divergencia check/run, 0 timeout y 0 non-JSON. 13.135 filas contienen al menos una de las grafías de constructor / `None` / arreglo vacío; todas las filas, incluidas esas, son iguales en las cuatro ejecuciones.

`meta.json` registra SHA de binarios: main-debug `dc602eb3bca12e00e7930e0a23809011a2946ec36c6e9abd89d804f719ff7a2b`, main-release `f6968e42780c356a10e744025464a4d7acd38b620a5d942a753d4f840f623256`, candidato-debug `a78f4c796a12585df003e08bcc1e6a813278856212db100b2d26d8c7e4bd55a4`, candidato-release `92d3b893738dca4c10ceb43f1d4d512675761f8d8b1392ebd2e2f851af8ed143`. `results.jsonl` SHA-256 `9ba1b826b2bd648a751664c6404128e5cc350684a28cf542af9b36ddeffd6699`; `report.json` SHA-256 `2378044d6aed751ff4c1d3050bb5fe4baf4323b3d7f5d285e4153f97d9bfc4c3`. Los artefactos se verifican por estos hashes.


## F5-L07b — D48, trabajo de C (2026-12-07)

Se leyó completo el FAIL de D r8. Base de trabajo: `b42957e` en `f5-b3b-l07b`; clon nuevo con `HEAD` verificado. Esta corrección ajusta el recorrido de la guarda para pelar grupos en objetivos de llamada y restaura el resultado `I64` de `Len` sobre un operando tainted; además evita E0103 derivado cuando el hecho de la llamada ya está tainted. No se tocaron `resolve_pending_projections`, `branch_accept`, drenaje ni pruebas de `main`.

La matriz D48 registra 38 pares reales de variante/posición hija; añade tres variantes explícitas de índice para probar destinos y selectores literales, lo que produce 41 etiquetas de prueba. La expansión de esas etiquetas por cinco disparadores da 205 fuentes. El TSV de posiciones contiene esas 205 fuentes más 19 regresiones fijas, 224 filas en total, con fuentes únicas y comparación de conjuntos en ambos sentidos. Los JSON se generan con los binarios `main@9552ecb`. El fixture diferido conserva 124 filas exactas, índice consecutivo, fuentes únicas y programa no vacío. Los gemelos sin disparador conservan el límite L08.

Prueba dirigida ejecutada con `cargo nextest run --locked --offline --profile default -E 'test(f0005_l07b) | test(deferred_guard)'`: 35/35 aprobadas en debug. El sweep local, basado en `scripts/f5_sweep` de `main@9552ecb`, usó semilla `20261206` y 15.012 programas. Resultado: 10.200 filas idénticas sin transición esperada; 19.248 eventos de transición esperada; 0 resultados no explicados, 0 errores internos nuevos, 0 pérdida neta, 0 pérdida de diagnósticos base, 0 divergencias debug/release y check/run, 0 timeouts y 0 programas aceptados por el candidato que main rechace. De las 7.918 fuentes que contienen un disparador sintáctico, check/run en debug/release coincide totalmente con main; los 12 casos D48 forzados también coinciden. SHA-256: corpus `8bdea9d983443bb0ff6a7a9bd07c3b921f4383e586c96a6feaafc462749038ba`, resultados `a270c38d50ef6d4780ee56ef4e21bf4379f8939acceb2469d06d7861d718f6b6`, informe `1a131cf3f25a77b353e64c3d0fd8f444c057af6fdd3554c540bdcab555072957`.

La campaña previa registró 49/49 mutantes muertos, pero D r8 encontró que no incluía los distinguidoras de los brazos finales de `match`, la barrera con llamadas múltiples ni la cardinalidad del fixture diferido. Ese resultado no valida esos requisitos. En esta ronda pasan 36/36 pruebas dirigidas del módulo L07b en debug; las nuevas regresiones cubren objetivos agrupados, `Len(Len(a))`, operandos tainted, brazos finales de `match` y offsets L08.

| ID | Diff aplicado | Test que la mata |
|---|---|---|
| guard_empty | disable empty array trigger | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| guard_none | disable None trigger | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| guard_some | disable Some trigger | `f0005_l07b::array_intrinsics_with_constructors_keep_main_diagnostics` |
| guard_ok | disable Ok trigger | `check::pending_f5::tests::deferred_guard_uses_syntax_without_context` |
| guard_err | disable Err trigger | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| position_00 | omit child pair Block/Statement | `check::pending_f5::tests::deferred_guard_defers_all_constructor_syntax_without_context` |
| position_01 | omit child pair Statement::Let/Value | `check::pending_f5::tests::deferred_guard_defers_all_constructor_syntax_without_context` |
| position_02 | omit child pair Statement::Assign/Place | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_03 | omit child pair Statement::Assign/Value | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_04 | omit child pair Statement::Return/Value | `check::pending_f5::tests::deferred_guard_defers_all_constructor_syntax_without_context` |
| position_05 | omit child pair Statement::GuardControl/Value | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_06 | omit child pair Statement::Value/Value | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| position_07 | omit child pair Statement::If/Condition | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_08 | omit child pair Statement::If/Then | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_09 | omit child pair Statement::If/Else | `f0005_l07b::deferred_syntax_guard_covers_if_else_bodies` |
| position_10 | omit child pair Statement::While/Condition | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_11 | omit child pair Statement::While/Body | `f0005_l07b::deferred_syntax_guard_covers_while_bodies` |
| position_12 | omit child pair Statement::For/Iterable | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| position_13 | omit child pair Statement::For/Body | `f0005_l07b::deferred_syntax_guard_covers_for_bodies` |
| position_14 | omit child pair Statement::Match/Scrutinee | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_15 | omit child pair Statement::Match/ArmGuard | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_16 | omit child pair Statement::Match/ArmBody | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_17 | omit child pair Statement::Block/Body | `f0005_l07b::deferred_syntax_guard_covers_if_else_bodies` |
| position_18 | omit child pair Statement::Expr/Value | `f0005_l07b::array_intrinsics_with_constructors_keep_main_diagnostics` |
| position_19 | omit child pair Expr::Array/Element | `check::pending_f5::tests::deferred_guard_detects_syntax_inside_for_iterable_before_l06` |
| position_20 | omit child pair Expr::Group/Inner | `f0005_l07b::deferred_syntax_guard_covers_group_expressions` |
| position_21 | omit child pair Expr::Call/Target | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| position_22 | omit child pair Expr::Call/Argument | `check::pending_f5::tests::deferred_guard_scans_long_function_bodies_without_cutoff` |
| position_23 | omit child pair Expr::Index/Target | `check::pending_f5::tests::deferred_guard_defers_all_constructor_syntax_without_context` |
| position_24 | omit child pair Expr::Index/Selector | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| position_25 | omit child pair Expr::Unary/Value | `check::pending_f5::tests::deferred_guard_defers_all_constructor_syntax_without_context` |
| position_26 | omit child pair Expr::Neg/Value | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| position_27 | omit child pair Expr::Not/Value | `check::pending_f5::tests::deferred_guard_uses_syntax_without_context` |
| position_28 | omit child pair Expr::Binary/Left | `check::pending_f5::tests::deferred_guard_uses_syntax_without_context` |
| position_29 | omit child pair Expr::Binary/Right | `f0005_l07b::deferred_syntax_guard_covers_binary_operands` |
| position_30 | omit child pair Expr::If/Condition | `check::pending_f5::tests::deferred_guard_uses_syntax_without_context` |
| position_31 | omit child pair Expr::If/Then | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| position_32 | omit child pair Expr::If/ElseBlock | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_33 | omit child pair Expr::If/ElseIf | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_34 | omit child pair Expr::Match/Scrutinee | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_35 | omit child pair Expr::Match/ArmGuard | `f0005_l07b::deferred_functions_keep_the_fixed_main_diagnostics` |
| position_36 | omit child pair Expr::Match/ArmBody | `f0005_l07b::deferred_syntax_guard_covers_expression_match_arms` |
| position_37 | omit child pair Expr::Closure/Body | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| guard_invert | invert accumulated guard result | `f0005_l07b::array_intrinsics_with_constructors_keep_main_diagnostics` |
| guard_program_scope | compute guard once for the whole program | `f0005_l07b::deferred_syntax_in_other_functions_does_not_guard_main` |
| tsv_delete | delete one position TSV row/source | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| tsv_duplicate | duplicate one position TSV row/source | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| tsv_alter | alter one position TSV row/source | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |
| tsv_syntax | syntax one position TSV row/source | `f0005_l07b::deferred_guard_ast_position_matrix_is_exhaustive` |

Los ocho mutantes históricos se cotejaron con las ediciones de `99cb3ed` y `57d7b39`; sus puntos de aplicación no existen en el archivo restaurado de `de169b7`, así que no se vuelven a aplicar sobre código parecido:

| Mutante | Diff histórico | Estado D48 y motivo |
|---|---|---|
| c05 | Cambia la selección de componente `Err` para usar el componente `ok` | Eliminado con la selección de forma de constructor; toda llamada `Err(..)` activa la barrera sintáctica. |
| c06 | Retira la expectativa de payload en la raíz de `Push` | Eliminado junto al modo de operandos de intrínsecas; `Push` sigue el comportamiento de `main` bajo disparador. |
| c13 | Deja de pelar `Expr::Group` al localizar el constructor del elemento | Eliminado con el análisis de forma; grupo con constructor activa la barrera. |
| c14 | Deja de pelar `Expr::Group` al localizar el dominio del operando | Eliminado con el análisis de forma; grupo con constructor activa la barrera. |
| t09e | Quita la asignación redundante `push_value_context = true` | El campo y la ruta de contexto desaparecieron; el informe D previo la consideró redundante (0 diferencias dirigidas). |
| t10a | Quita la exclusión de `Deferred/Tainted` al propagar expectativa | La propagación y su condición desaparecieron; la guarda difiere toda función con disparador. |
| t10c | Cambia `internal_state(element).is_none()` por cualquier `Array` | La comprobación desapareció junto a la propagación de contexto por posición. |
| t10d | Excluye `Deferred` pero permite `Tainted` | La condición desapareció junto a la propagación de contexto por posición. |

La identidad con main se exige a funciones con disparador, independientemente del contexto. Las funciones con `Some`/`Ok`/`Err`/`None`/`[]` no avanzan en L07b. Límite conocido: `return Ok(1)` y `return Err(1)` dentro de funciones con arrays continúan en L07/NX-E0006 como en main. Ejemplos:

```nexo
fn F()->Result<I64,I64>{var a=[1];Push(edit a,true);return Ok(1);}fn Main(){F();}
fn F()->Result<I64,I64>{var a=[1];Push(edit a,true);return Err(1);}fn Main(){F();}
fn F()->Result<I64,I64>{var a=[1];Push(edit a,true);if true{return Ok(1);}return Err(1);}fn Main(){F();}
```

## F5-L07b r8 — correcciones de D, evidencia de C (2026-12-07)

En `pending_f5.rs`, la guarda reconoce los objetivos de llamada tras pelar `Group` con `expression_primary`; se añadieron regresiones para `(Some)(1)`, `((Some))(1)`, `(Ok)(1)`, `((Err))(1)`, `(None)`, `([])` y `(Some)(1)[0]`, comparadas con el JSON fijo de main. En `types.rs`, un hecho de llamada tainted no produce E0103 derivado en las intrínsecas de arrays; `Len` conserva el resultado I64 aun cuando su operando procede de un array contaminado. Las regresiones ejercitan 168 variantes tainted de Push/Pop/JoinArrays/Len en formas inline, reutilizadas, grupo, índice, bloque, if, match y llamada. La prueba de `Len(Len(a))` con y sin `[]` fija la identidad esperada con main. No se tocaron `resolve_pending_projections`, `branch_accept`, drenaje ni otros tests de `main`.

La matriz de guarda tiene 38 pares AST reales y tres casos explícitos de índice, 41 etiquetas × cinco disparadores = 205 fuentes; se añaden 19 regresiones fijas (11 anteriores y ocho fuentes para posiciones de brazos de match), total 224 fuentes únicas cotejadas contra main. Para sentencia y expresión hay oráculos de brazo primero, intermedio, último y único. La fixture diferida exige 124 filas exactas en orden, índice consecutivo, fuentes únicas y programa no vacío. **Se retira el resultado de barrido anotado en esta sección:** `scripts/f5_sweep` usa `f0-0005-b-v1` cuando se omite `--profile`. El intento r8 con `f0-0002-b-v2` no ejercitó los ejes de Push/Len, porque ese perfil no ofrece esas intrínsecas; las fuentes del eje recibieron NX-E0101. Sus cifras 15.086/15.086 y 7.959/7.959 no son evidencia de barrido válido. La CLI no acepta el literal `default`; ese nombre pertenece a nextest. El barrido válido repetido con el perfil runtime predeterminado y sus cifras verificadas se registra en r9.

Las 12 mutaciones dirigidas mueren por fallo de test; no se contó fallo de compilación y todos los archivos se restauraron con SHA-256 original:

| Mutante | Diff aplicado | Test que lo mata |
|---|---|---|
| x18_stmt_match_skip_last_arm | omitir el último brazo de match sentencia | `match_arm_positions_keep_the_deferred_guard_for_statements_and_expressions` |
| x19_expr_match_skip_last_arm | omitir el último brazo de match expresión | `match_arm_positions_keep_the_deferred_guard_for_statements_and_expressions` |
| x54_barrier_last_not_first | reemplazar la comparación de offset menor por mayor | `l08_reports_the_earliest_intrinsic_in_source_order` |
| omit_grouped_call_target | no pelar Group en el objetivo de llamada | `parenthesized_constructor_call_targets_keep_the_main_guard` |
| len_tainted_returns_tainted | volver a devolver Tainted desde Len(Tainted) | `len_nested_after_tainted_array_keeps_the_main_domain_diagnostic` |
| taint_skip_call_fact | no propagar la marca tainted de la llamada | `tainted_join_operands_do_not_add_derived_domain_errors` |
| t01_deferred_delete_mid | borrar fila intermedia de la fixture diferida | `deferred_functions_keep_the_fixed_main_diagnostics` |
| t02_deferred_delete_first | borrar primera fila de la fixture diferida | `deferred_functions_keep_the_fixed_main_diagnostics` |
| t03_deferred_delete_last | borrar última fila de la fixture diferida | `deferred_functions_keep_the_fixed_main_diagnostics` |
| t04_deferred_duplicate | duplicar fila de la fixture diferida | `deferred_functions_keep_the_fixed_main_diagnostics` |
| t05_deferred_alter_source | alterar fuente en fila de fixture diferida | `deferred_functions_keep_the_fixed_main_diagnostics` |
| t06_deferred_reorder | reordenar dos filas de fixture diferida | `deferred_functions_keep_the_fixed_main_diagnostics` |

Registro histórico de puerta completa en clon limpio sobre el commit de código r8 `585e58b56fe5041cfde8e717001e50b27fc6ab8e`: fmt y clippy pasaron; debug 2.302/2.302, release 2.304/2.304; `f5-stack65.py` pasó `option_match126` y `result_match126` 5/5 cada uno a 65 KiB. RD normativo: 152/152 en debug y 152/152 en release, sin diferencias. Auditoría C0: 240 sitios (+4 revisados). Medición rustc 1.99.1, lib-test con debuginfo y `/MAP`+prólogo del artefacto final: `drive=22.352 B`, `resume_non_match=33.368 B`, suma 55.720 B y margen +10.840 B sobre 66.560 B. Ejecutable SHA-256 `e816ea56cdf6951f862c7655eca649cb6e6ca8d3c864f773443ea1b6b75f282f`; mapa `e53d31636bd53ca1edbbf92c349897902c08feac8c13257cde9da7363ee1d461`. Log de puerta SHA-256 `ff0f35882771ed53ee1742fa008d3b4663569e27f802c7354224e271fe3b68ff`; RD `80fd669c47125e65f44bb248cb1fa285c68ca685aaf7c903297534544ba5a323`; C0 `076f1547bf540d2f86b0d1fa609f68559665467c9a1a6621b9576155592ff55a`. Las mutaciones x18/x19 se repitieron con el test de posiciones completo y murieron por fallo de test; restauración `pending_f5.rs` SHA-256 `29b9c6f75ba379d3fae6f928499751d30a45db11936cf6bbf2193b9bd39eff73`. D-prima r8 aún no había publicado informe al completar estas mediciones. No se declara aprobación de fase.

Puerta completa `sh scripts/validate.sh` en clon limpio `C:/nexo-work/val/f5-l07b-d48`, commit `43228e67b9854b1bf4aac4aa12416d02e4bfa5ca`: salida 0; fmt y Clippy `-D warnings` pasaron; debug 2.296/2.296 y release 2.298/2.298; `f5-stack65.py`: `option_match126` y `result_match126` 5/5 a 65 KiB. RD manual: 152/152 en debug y 152/152 en release, sin diferencias. La suite completa incluye `contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`. Auditoría C0: 240 sitios (+4 revisados); objetivo 15/29. Reserva canónica `/MAP` con rustc 1.99.1: `drive=22.352 B` + `resume_non_match=33.368 B` = 55.720 B; margen +10.840 B sobre 66.560 B. Ejecutable SHA-256 `15267fa1f52d2ed70053f118faa08c7ead80ede86be0137974c0244cbb7cf7f5`; mapa SHA-256 `5ed3bf438fb5debafcaceaaef87d48ec35335e69ce05ea3e89048ab59af18b4d`. En el estado registrado entonces, D y D-prima aún debían revisar; esta nota no declara aprobación de fase.

## F5-L07b r9 — correcciones de C y mediciones (2026-12-08)

Base nueva: `origin/f5-b3b-l07b` @ `c7ec7f08f7382583dd4c7eda89a61bcf4d7a6209`. El residuo de JoinArrays contaminado por `match` se corta en la inferencia de dominio si hay un diagnóstico hijo dentro del span del operando; esto cubre el tipo parcial que deja un brazo con error. La matriz `tainted_join_operands_do_not_add_derived_domain_errors` ahora tiene 14 operandos × 7 contextos × 2 posiciones = 196 casos: raíces por indexación, `Len(Len(a))`, `-(true)`, `1+true`, `a[true]`, `if`, `match` y E1303 anidado. `Len(Len(a))` conserva como máximo su E0103 raíz; los demás no añaden E0103.

La barrera L08 toma `target.span()` para el objetivo completo, sin pelar grupos. `grouped_intrinsic_barrier_reports_the_unpeeled_target_span` fija `(Push)` en la llamada agrupada. `scripts/i07c_span_audit.py` añade una entrada revisada para ese uso: el primario de la barrera debe abarcar el objetivo completo y conservar grupos.

Los oráculos de `Some()` y `Ok()` sin argumentos usan funciones auxiliares `F` y están fijados contra `main@9552ecb` en check/run debug/release. La CLI conserva únicamente NX-E0111/missing_argument. El test unitario `zero_argument_some_and_ok_still_trigger_the_function_wide_main_path` comprueba que ambas llamadas sin argumentos siguen activando la ruta de main. La fixture diferida tiene 126 filas numeradas consecutivamente. La matriz D48 conserva 224 filas: 205 de la tabla AST y 19 fuentes fijas.

El n10 de D (`deferred = elements.is_empty() && elements.len() < 2`) es equivalente: `elements.is_empty()` implica `elements.len() == 0`, luego `elements.len() < 2` siempre es verdadero; la conjunción es idéntica a `elements.is_empty()`. No se clasifica como defecto.

Barrido reproducido desde el generador de `main@9552ecb`: 15.000 programas, semilla `20261208`, perfil runtime predeterminado `f0-0005-b-v1` (se omitió `--profile`). Resultado: 10.187 iguales y 19.252 eventos de transición esperada; cero internal_error nuevos, pérdida NETA, pérdida de diagnóstico de base, resultados no explicados, divergencias debug/release o check/run, mejoras y aceptaciones nuevas cuando main rechaza. El escaneo de las 15.000 filas detectó 0 aceptaciones nuevas. El corpus tiene SHA-256 `6e43596ef45159582f1be169a871af3daca3467af8415ab9af66464c183fcedd`. `meta.json`: `F52848F08680D3567F9F0547403736EB776BAC62B03B9474A765333DD54DA725`; los cuatro ejecutables (base-debug/base-release/candidato-debug/candidato-release): `dc154c282b5ba7ebccd6728dcab4c87297cbbe8b0995d0031b6c4895550c0daa`, `eaa3227824fc39cb7773de4073e41ba62e8defa9de8602bbf654cfa36e5d0d81`, `1679f85c8c827cae8de9e58df2822c4fd12f3a043fa1650344037a79910c661f`, `49869fa0b2d7a4eab0df122cdeafcd3f10fac574c71c15ca96be8be3da2c930b`. `results.jsonl` SHA-256 `D2476CDCF01948D3E5752C4918A794EB5BB94CDBE19ABF7108D6780A20BDFA18`; `report.json` `7EE05FDFF5992AEA1F91C792936EEE1C30FF69AD10047DB04ED260F4B0784596`; `report.md` `EE62D6725B6494E8FFA0141E8696CA0C57617AD5C0A6C44B9DC0FD1BF4568E9E`.

Campaña de mutación limitada a los cambios y pruebas de r9. Las suites usan `cargo nextest run --locked --offline --profile default --retries 0 --fail-fast`; cada mutante se restauró y el SHA del archivo volvió al original:

| Mutante | Suite debug hasta el fallo | Test que falla | SHA restaurado |
|---|---:|---|---|
| n06, vuelve a `expression_primary_span(target)` | 1.463 tests: 1.462 sin fallo y 1 falla | `grouped_intrinsic_barrier_reports_the_unpeeled_target_span` | `lower.rs` `F87BAAD4D02038C3C52F786618A07F4FCE9F04E81019B37974FC7E1A072293B0` |
| n11, `deferred = !args.is_empty()` | 39 tests: 38 sin fallo y 1 falla | `zero_argument_some_and_ok_still_trigger_the_function_wide_main_path` | `pending_f5.rs` `66B2CFC2011799229582569DAB4B54F82A145C780FDF97C1E325054C3530A0BD` |
| taint, quitar `|| child_failed` | 1.666 tests: 1.665 sin fallo y 1 falla | `tainted_join_operands_do_not_add_derived_domain_errors` | `types.rs` `01A9663819E793A85494C7A9293A8D18590FA95470056AE6CB48FE3A990C3905` |

Los tres tests aislados reproducen la falla con la mutación y terminan sin fallo tras restaurar la fuente. SHA-256 de logs de suite n06/n11/taint: `1CAE55FAEF2BEC37769C72BAF90FFC8E91FA7EC7D7E19EFD9D8570F592D1FF69`, `BF7B480C0A8B5B100599105946165E8F075176013D939F782434A50DFC1B75E0` y `FCD80494387092CBC0D20495B0EBA4B53488343EC7FB76644E2D90AF04904C77`. Controles aislados con la fuente restaurada: n06 `804794ABE7157DED2574156D452269C39BF3B71A92B4AB3F3B26DCA81761B996`, n11 `904DFA93D879BA17C653F37A108BF6BA063C1EA192D6ACF883EE929BE19B883A`, taint `24830DEF8B968AFBC6C77A901DF70B73091D0E8522D25F812D0830844F81D9DC`.

Verificación dirigida final: 6 tests ejecutados, 6 sin fallo, incluyendo la matriz tainted, ambos casos de constructor sin argumentos, la barrera agrupada y la auditoría de span. `sh scripts/validate.sh` se ejecutó en clon limpio sobre `07a6a2f13329640603a0ff766a23fa10ea41fd16`: `fmt --check`, Clippy `-D warnings` y la selección de pruebas terminaron sin errores; debug ejecutó 2.305/2.305 (75 omitidas por perfil) y release 2.307/2.307 (76 omitidas por perfil). Las sondas `option_match126` y `result_match126` terminaron 5/5 cada una a 65 KiB; el test RD está incluido en ambas suites completas. Log SHA-256 `552EE9F9B7168E1A67DD9F96675068C5F486341460187E47845F3AFF04C03179`. Ejecutables debug/release SHA-256 `2162BAFA8EA92B5D46531249451478CD184D55FBD5EFF759D732231A05013C56` y `E891B8C988D7C91B396523124A2362163CE7EF7FB1A8D2821DCF2BB05DF2A39A`. Este registro informa mediciones de C y no declara aprobación independiente ni de fase.


## F5-L07b ciclo -24 (2026-12-07)

El merge normal `5537423c08bf71daf1ead29dae20cae3cd63adfa` tiene padres `2472e520223d89beb519bf1bc1b1f42564b95120` y `9552ecba9847211c21ffffb64a2480a953c8b38c`; `origin/f5-b3b-l07b` se verifico igual tras push/fetch.

### S1: taint causal del valor de match

El commit de la solucion S1 es `1989c8c27a9ef31f6db00d8be4a9e28ce0f21829`. D r9 reporto FAIL reproducible: el operando `match` conservaba dos raices NX-E0102/not_indexable y agregaba un NX-E0103 derivado. D-prima r9 no uso ese mismo contaminante; su PASS condicionado no cubre este fallo. En `match_advance`, `BranchAction::Done(value, failed, _)` ahora acumula el fallo del valor y, al terminar las ramas, marca tainted el `FactId` del resultado. `array_intrinsic_element` ya no busca errores en `self.errors` ni compara spans para inferir dependencia. Se conserva el testigo parcial de la union, D48 y la barrera L08.

El repro literal de D y el gemelo de llamada J se probaron en check/run con `--profile f0-0005-b-v1`: exit 1, exactamente dos NX-E0102/not_indexable con primarios en las dos expresiones `a[0]`, `domain:array`, `found_type=I64`, sin NX-E0103, NX-E0006 derivado, `driver_error` ni `internal_error`. El positivo homogeneo llega a la barrera L08. `cargo nextest run --profile default --test suite f0005_l07b` paso 39/39 pruebas debug.

El intento preliminar de la inversa S1 quedó invalidado por D: `mutation-j02-inverse.log` filtraba un solo test y omitía 1.015; no se cuenta como campaña completa ni como j02. La repetición completa sin filtro figura en la rectificación de evidencia del ciclo -24 al final de esta nota; su ejecución aislada en mutante/base sigue pendiente.

### j02: equivalencia por invariante

El superviviente j02 elimina `state.failed` del guard final de ArrayIntrinsic. En `enter_array_intrinsic`, `ArrayIntrinsicProgress.failed` inicia en false. En `resume_array_intrinsic`, la unica escritura a true es la rama `Err(error)` distinta de `AnalysisLimit`: inmediatamente despues de fijar `visit = state.call_fact`, esa misma rama marca `graph.fact_mut(visit).tainted = true`. El `call_fact` se conserva durante la continuacion; cada `merge_child(state.call_fact, visit, true)` acumula taint por OR y no hay reset antes del guard final. `AnalysisLimit` sale antes del guard. Por induccion en el numero de argumentos, todo estado alcanzable al guard satisface `state.failed => graph.fact(state.call_fact).tainted`; por eso `state.failed || tainted` y `tainted` son equivalentes. La lectura comprobo todas las escrituras a este campo; las escrituras `state.failed` de otras maquinas de estado no pertenecen a ArrayIntrinsic. El superviviente se adjudica como equivalente; no se fabrica un estado imposible para matarlo.

**Fe de erratas del sweep histórico r5:** la cifra 16.000/16.000, rotulada con `--profile default`, queda retirada como evidencia de ejecución. D r9 reprodujo que el runtime responde `unknown_profile` y `driver_error` vacío al recibir ese literal; por ello no se ejecutó el corpus ni son válidas su clasificación o igualdad. Se conserva el registro solo como antecedente histórico, sin reinterpretar el conteo.

### Documentacion y pendientes

Se corrigieron 45 apariciones del caracter ASCII U+003F que habia sustituido caracteres perdidos: cohorte D-prima, separador de diferencias, umbral y encabezado de ciclo -18. Se restauraron la flecha U+2192, el signo mayor o igual U+2265 y la raya em donde correspondian. No queda U+003F ni U+FFFD en esta nota. Las tablas de mutacion r3–r5 quedan marcadas como historicas y los parches de recorrido retirados por D48 no se cuentan como mutantes vigentes. Se sustituyeron pseudo-rutas por rutas verificables o por una descripcion explicita de artefacto historico no conservado. Pending.md registra las lagunas [C] de JoinArrays escalar, Len sin array y ejes del generador con duenio coordinador y fecha 2026-12-12.

Puerta completa de C en clon limpio D: sobre el commit exacto `87d02491f5cdd9694c118dd165ed38413bb9ead9`: exit 0. `sh scripts/validate.sh` pasó fmt, Clippy `-D warnings`, selección completa, debug 2.306/2.306 (75 omitidos configurados), release 2.308/2.308 (76 omitidos configurados) y `f5-stack65.py` 5/5 para `option_match126` y `result_match126` a 65 KiB. Log `D:/nexo-work/val-f5/f5-l07b-r24-out/validate-87d0249.log`, SHA-256 `75204D3018BB5C44EF793D1FB2051926CAA02FB730630C4C58E4235A665CF88E`; `scripts/validate.sh` SHA-256 `7a1c7a199e4bcb09356bc6d56df8bb80556a5403f59a57cf502343deded130df`, igual al blob de `origin/main`. Ejecutables debug/release SHA-256 `C421A38F99C4DBA9FCD9DD281E7A81D34796E2EB694837B5296435C6AE577D43` y `14D519A0EFA667EF09580CC6F79366EB790ADF85977FE91FE07A3BFDF6FA665D`. El clon de puerta quedó limpio tras `scripts/objetivo.py --actualizar`.

RD explícito en ambos ejecutables: 152/152 pares check/run en debug y 152/152 en release; cero diferencias de snapshot y filtro self-test PASS. Logs `rd-debug.log` y `rd-release.log`, ambos SHA-256 `B07662E23130D70BBBCEF8B721594C04F74D4FD2921DB6B6270C70156D17BB81`. `i07c_c0_span_audit.py` pasó 240 sitios (+4 revisados), log SHA-256 `076F1547BF540D2F86B0D1FA609F68559665467C9A1A6621B9576155592FF55A`. La auditoría de nombres/efectos/lowering pasó: 6/6 revisiones, raw spans 81/81 y lower_match 22/22; su log SHA-256 `40DD714DF9BB335A33659B71F0F1DA020571A7E582D481D7CE62F6CEA0FB321D`. La autoprueba adicional `scripts/i07c_span_audit.py --self-test` queda INCONCLUSA: su comprobación histórica busca una expresión en la línea fija 7078, pero allí ahora está `Err(error) => outcome = Err(error)`; no se modificó el script ni se cuenta como PASS. Objetivos: 15/29, log SHA-256 `B9A0F437BB6E93413062FD85D7B826E3DCAC750EC4B14572D006F6A9D159ECA2`.

Medición `/MAP` con rustc 1.99.1, perfil test por defecto con debuginfo: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja 55.720 B y margen +10.840 B sobre 66.560 B (supera el mínimo específico +7.400 B). Ejecutable SHA-256 `4426f9d3891ae64240659d9ccdc0b1f7c41d308944f20fcfb2d866fd757fe085`, mapa SHA-256 `735245c5dd62290091b95961ad7060c88e9f410ae89f292129c4890b6fa2d4c9`; log `frame-sizes.log`, SHA-256 `45991C5D772B60C32F555D0F13B8052981243243F6BD78EFBB292563C5F7E67D`.

Sweep diferencial desde `origin/main@9552ecba9847211c21ffffb64a2480a953c8b38c`, semilla 20261207, runtime `f0-0005-b-v1`: 25.006 fuentes únicas (25.000 del generador y seis ejes añadidos), 200.048 invocaciones (check/run x base/candidato x debug/release). El corpus SHA-256 es `5246e4ad9f09016db378e2a22d0c758f712515b4f75000d33029c6fe913f4dd8`. Clasificación: 17.079 iguales, 31.708 transiciones L07b esperadas, cero diferencias no explicadas, pérdidas netas o de diagnósticos, errores internos nuevos, divergencias check/run o debug/release, timeouts o salidas no JSON. 29 fuentes conservan el `internal_error` de selector lógico con elemento diferido que ya presenta main; corresponden al defecto conocido `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO` de `Pending.md`, fuera de este cambio. Los `simulator_fault` observados también son iguales en base y candidato. Los cuatro ejes extra de JoinArrays con `if`/`match` contaminados se etiquetaron con `container=int`, que activa la regla existente `L07b-barrera`; al principio faltaba ese atributo en los metadatos locales y el clasificador los marcó como no explicados. La clasificación final usa ejes corregidos y las mismas salidas JSON; no cambió ninguna fuente ni binario. Self-test del generador pasó. Salidas: `D:/nexo-work/val-f5/f5-l07b-r24-out/sweep-r24/`; resultados SHA-256 `EDFBDF4A018DEA7844AE890AD95DBD4ABB59ADC4664AF4E39432924AE1079CD7`, informe JSON `38E5DEB8EBA034034FD2919C42DC90E22A24F27A5D9FBFEC80881F9D09F8DB9F`, informe Markdown `9666368822B107E43C4B773E4D826DFE46051742CDB9D5CC12B42EADD42AD4F4`. Extensión de generador fuera del árbol versionado SHA-256 `E66C38ECE73B7668B30A0B12B7CD2DBF7FF850CC4FA37BC6DABC7D4854915AC9`; self-test log SHA-256 `F35044DC1DEC3CCC2CB18E13B622349410C19568E40EB14A61BB9B06FA64709B`.

La implementación y puerta completas citadas arriba pertenecen al commit `87d0249`; las correcciones posteriores invalidan esa puerta para el árbol actual. La iteración dirigida de `f0005_l07b` pasó 41/41 con perfil fast, solo como comprobación de edición. La puerta completa limpia nueva y las revisiones D/D-prima siguen pendientes; no hay PASS independiente, integración a `main` ni aprobación de fase. La autoprueba auxiliar indicada arriba queda registrada como INCONCLUSA.

### Rectificación de evidencia del ciclo -24

D descartó la expectativa de L08 de la propuesta r2: F0-0005 §8.2 requiere que la fuente no tenga error de una etapa anterior. El control con `value:[true]` frente a `[1]` conserva el error independiente de JoinArrays; `D:/nexo-work/val-f5/d-review-r24/r2-repro.json` contiene fuentes y JSON completos. La propuesta r3 tiene PASS de D. No se cambian `branch_accept` ni `finish_statement_at_site` por ese hallazgo. La modificación de guardia F5 y matriz S1 aprobadas en r1 siguen pendientes de revisión de implementación.

La campaña inversa S1 completa, sin filtros, terminó en el primer fallo reproducible de `f0005_l07b::match_failed_values_keep_exact_roots_through_join_contexts`: el mutante añade NX-E0103 y conserva las dos raíces. Comando `cargo nextest run --profile default --retries 0` bajo `scripts/heavy-lock.py`. Log `D:/nexo-work/val-f5/f5-l07b-r24-out/mutation-s1-inverse-full-r2.log`, SHA-256 `345E09C730121A04995BB1EAADA8C22F8D1F021655CD95826E2A7A7973B3689C`; base/restaurado `types.rs` SHA-256 `2CD771D756344B5AAED1E26DD121EDF99D5821F83B2781821B9A9E50C91BF5CD`; mutante SHA-256 `BB679EE5D62A7AA13845947F67D2157DBBEFB51C1FB3340F688F63BF5C2DB95F`. La restauración por igualdad de bytes se verificó. La prueba aislada confirma que el mutante falla la aserción exacta (exit 100; log SHA-256 `C1F5F3D3680E668E76463D44A791E2EA03DAC2BE8A87318AB65DCA8AD6ACA42F`) y la base pasa (exit 0; log SHA-256 `E7F2427CF6AA4D858EC70E688C957A88FEA5EAD13FF4F6EDE361F7FFCF93D688`). j02 se prueba aparte por el invariante de estado documentado arriba.

### Cierre de ejecución del ciclo -24 (C)

El candidato de código, pruebas y merge es `6749927eef9f8c41b7cecb3d6b6c2e92d625d34e`; el merge normal `5537423c08bf71daf1ead29dae20cae3cd63adfa` integra `origin/main@9552ecba9847211c21ffffb64a2480a953c8b38c`. `sh scripts/validate.sh` terminó con exit 0 en el clon limpio `D:/nexo-work/val/f5-l07b-r24-final`: fmt, Clippy `-D warnings` y selección completa pasaron; nextest debug 2.308/2.308 (75 omitidos configurados), release 2.310/2.310 (76 omitidos configurados); `f5-stack65.py`, `option_match126` y `result_match126`, 5/5 cada uno a 65 KiB. Registro repetido el 2026-12-08 07:10 UTC en el clon limpio `D:/nexo-work/val/f5-l07b-r24-final`: commit `6749927eef9f8c41b7cecb3d6b6c2e92d625d34e`, tree `5e6cad341b73818fde43f8b1d547cfe6aab15920`, padre `66befa4af38482c4fc63fe6ca16eb7b786dd315a`; estado limpio. Toolchain: rustc/cargo 1.99.1, cargo-nextest 0.9.152; `CARGO_TARGET_DIR=D:/nexo-work/target-f5-l07b-r24-final`, `CARGO_BUILD_JOBS=4`, `TEMP=TMP=D:/nexo-work/tmp`. Comando bajo cerrojo: `python -B scripts/heavy-lock.py run --session f5-l07b-r24-gate-log -- sh scripts/validate.sh`; exit 0. `scripts/validate.sh` SHA-256 `7a1c7a199e4bcb09356bc6d56df8bb80556a5403f59a57cf502343deded130df`, idéntico al blob `origin/main:scripts/validate.sh`. Selección: debug completo=2308 (originales=2307, alias=1), fast=2286, pesados=22, omitidos=75; release completo=2310 (originales=2309, alias=1), fast=2288, pesados=22, omitidos=76. Nextest default: debug 2308/2308, release 2310/2310; `f5-stack65.py` 5/5 para `option_match126` y `result_match126` a 65 KiB. Log binario íntegro `D:/nexo-work/val-f5/f5-l07b-r24-out/validate-6749927.log`, 554.115 bytes, SHA-256 `d8146a43b5f333783a5d9cfc818e51f52973309645d8b7208864ce6e06b0d293`. Ejecutables debug/release SHA-256 `7c3cfc89d2bb2280c532af30fa1617cfcbf18b7709d456b1e9485b36eaf8fee7` / `7ff6132c037c15ddde45de240b7ead48541667a132a813c2ed40a6206af780f7`. La captura preserva los bytes stdout/stderr sin transformación.

RD manual: 152/152 en debug y release, sin diferencias de snapshot; C0: 240 sitios (+4 revisados); nombres/efectos/lowering: 6/6, raw spans 81/81 y lower_match 22/22; objetivos 15/29. Medición `/MAP` de los marcos con rustc 1.99.1: `drive=22.352 B`, `resume_non_match=33.368 B`, pareja 55.720 B y margen +10.840 B sobre 66.560 B. Los hashes y logs auxiliares están en `D:/nexo-work/val-f5/f5-l07b-r24-out/`.

Sweep diferencial sobre `origin/main@9552ecba9847211c21ffffb64a2480a953c8b38c` frente a los binarios del commit candidato; runtime `f0-0005-b-v1`, semilla 20261207: 25.006 fuentes únicas y 200.048 invocaciones. Conteo final: 17.079 iguales, 31.708 transiciones esperadas; cero pérdidas netas, diagnósticos de base perdidos, transiciones no explicadas, errores internos nuevos, divergencias check/run o debug/release. Corpus SHA-256 `5246e4ad9f09016db378e2a22d0c758f712515b4f75000d33029c6fe913f4dd8`; `results.jsonl` SHA-256 `EDFBDF4A018DEA7844AE890AD95DBD4ABB59ADC4664AF4E39432924AE1079CD7`; `report.json` SHA-256 `38E5DEB8EBA034034FD2919C42DC90E22A24F27A5D9FBFEC80881F9D09F8DB9F`; `report.md` SHA-256 `6B9566285FFC460E405229BF927B4ABD66849639F036C2D36589B791720456A3`. Salida: `D:/nexo-work/val-f5/f5-l07b-r24-out/sweep-r24-6749927/`.

La mutación inversa S1 completa y la ejecución aislada mutante/base se reproducen arriba. j02 queda clasificado como equivalente por el invariante `state.failed => call_fact.tainted`, comprobadas todas las escrituras del campo. Las lagunas [C] `F5-L07B-JOIN-ESCALAR`, `F5-L07B-LEN-NO-ARRAY` y `F5-L07B-SWEEP-EJES` siguen a cargo del coordinador hasta 2026-12-12. El cambio está en la rama publicada; D aún debe validar la implementación y, tras su PASS, D-prima debe revisar desde contexto limpio y ejecutar su propia puerta. No se integra a `main` ni se declara aprobada una fase.

### Ciclo -25 — corrección del taint de match (en validación)

D r10 encontró que el taint al cerrar un `match` con un brazo erróneo suprime usos escalares posteriores ajenos a arrays. La marca nueva de visita `inside_array_intrinsic_operand` nace en un hecho hijo de la entrada de `Push`, `Pop`, `JoinArrays` o `Len`, se hereda solo a descendientes y limita a ese contexto la propagación de `value_failed`. El hecho hijo reutiliza el sitio de llamada de su visita padre y mantiene verde la auditoría C0 de `span_key`. La matriz añade los seis usos del informe r10, con oráculo exacto de `main` en `tests/fixtures/f5_l07b_match_scalar_main.tsv`; el generador escalar está en `scripts/f5_sweep/scalar_match_identity.py`.

Las pruebas de regresión para nombres `Note`, `SomeValue`, `OkValue`, `ErrValue` y `NoneValue` protegen la guarda de `pending_f5` contra la clasificación por prefijo de `y07`. El caso con `(Len(a))` dentro del objetivo de una llamada cubre el recorrido de objetivos de la barrera (`y25`). La entrada `target.span().clone()` de `LOWERING_BASELINE` se conserva porque revisa el cambio real de L08 que informa el span completo del objetivo agrupado; sin ella la auditoría no representaría el sitio cambiado. `scripts/i07c_span_audit.py` y `--self-test` tienen la deuda separada del ancla obsoleta `types.rs:7078`, reproducible en `main` @ `9552ecb`.

La adjudicación solicitada de mutantes r10: `y03` es nominal; se probaron cuatro formas y no apareció contraejemplo; `y04` es equivalente porque `value_failed` nunca se activa bajo la guarda del mutante; `y22` es nominal porque `Len(a)` ya es válido en main; `y23` es equivalente porque el empate `<=` conserva el primario elegido por la regla vigente; `y26` es no-op; `y27` es equivalente porque `Some(a,b)` siempre falla como `NX-E0111` antes de alcanzar el recorrido alterado. `y07` murió en `constructor_prefix_value_names_do_not_activate_deferred_function_syntax` y `y25` en `array_intrinsic_nested_in_a_call_target_still_hits_the_l08_barrier`; el mutante inverso del taint murió en `array_intrinsic_match_taint_does_not_escape_to_scalar_siblings`. La suite completa paró al primer fallo de cada mutante: y07 1.455/2.312, y25 1.447/2.312 y taint 1.446/2.312, además de 75 ignorados en cada pasada. El resumen automatizado de la tercera mutación esperaba por error el nombre de la regresión escalar en lugar de la regresión de fuga desde `Len`; la repetición dirigida produjo 0/1 con exit 100 en el test correcto. Logs y SHA de mutante/restauración están en `D:/nexo-work/val-f5/l07b-c25-mutations/`; los SHA restaurados son `pending_f5.rs` `66B2CFC2011799229582569DAB4B54F82A145C780FDF97C1E325054C3530A0BD`, `lower.rs` `F87BAAD4D02038C3C52F786618A07F4FCE9F04E81019B37974FC7E1A072293B0` y `types.rs` `F102A156106256420136B5D5B476F41060EEC3FD6A0939D28D3751966CF56051`.

El generador escalar propio ejecutó 12.000 fuentes y 48.000 invocaciones por perfil, con `main` frente al candidato en debug y release, semilla `20261209`, perfil runtime predeterminado `f0-0005-b-v1`, 0 diferencias en ambos pases y corpus SHA-256 `1d0f7c6604018aeca26691460129b0bfe44cb80646e0c83e13ad4015bcd21474`. Los dos JSONL tienen SHA-256 `FCFDEDC42546E6CF75EF16A45615695BDE2CEE326260505ED90799DF9240CB79`.

`f5_sweep` comparó 15.000 programas con semilla `20261209` y el perfil runtime predeterminado `f0-0005-b-v1`, corpus SHA-256 `a0f75ce5330c57f6184e39cbdb0de0acc8d39ad76a9ba1a42246e8f37a4636a6`: 10.294 iguales, 18.824 transiciones esperadas y cero pérdida neta, pérdida de diagnóstico base, `internal_error` nuevo, divergencia debug/release, divergencia check/run o diferencia no explicada. `results.jsonl` SHA-256 `146C93C31AD827AE84805D8FAB433B935911378BBE61760DE47739804D47AA95`; manifiesto `meta.json` SHA-256 `DD0433FFCD97021FF682A549FFBCC6C84B1F0E60BBA2373F5D9DE62484E35ACF`.

Puerta completa `sh scripts/validate.sh` en clon limpio `D:/nexo-work/f5-l07b-cycle25-clean2`, commit `cd2cefc59f8b7f2422e597b988cdb85d60520fb3`, tree `38c4ba106bcc7be5015432b0c80c7a3550c2423c`: exit 0; fmt, Clippy `-D warnings` y selección completa pasaron; nextest default debug 2.312/2.312 (75 omitidos configurados), release 2.314/2.314 (76 omitidos configurados); `option_match126` y `result_match126` 5/5 cada uno a 65 KiB. `CARGO_TARGET_DIR=C:/nexo-work/target-l07b-cycle25-clean`; se ejecutó bajo `scripts/heavy-lock.py`, sesión `l07b-c25-validate-clean-clone-cd2cefc`. La comparación completa fue sobre un clon limpio en D:, con compilación en C:. SHA-256 de binarios y resultados reproducibles quedan en `.scratch/luna-c0c1-estado.md` una vez concluidas las campañas finales.

Comparación final posterior a la revisión C0, commit `cd2cefc59f8b7f2422e597b988cdb85d60520fb3`, árbol `38c4ba106bcc7be5015432b0c80c7a3550c2423c`, perfil runtime `f0-0005-b-v1`, semilla nueva `20261210`. Los cuatro binarios fijados por SHA-256: main debug `EB062577CABCBBD59F0E05E45E78E1067192EDFB637F7FF1C7F083C5CE40BA04`, main release `B0133CB6E9EA601E3B8822868EDEFEC71885537D918D93FE1F9F8471C58E73F3`, candidato debug `222737A519EE9D64E2C6C36B0BB0A90DF3A06A8BA65EF3789C0CD945C504DDC`, candidato release `7D6F853737531E3B7C1EA1049733C4AECC34700F5090FA53896F7620FDCDA21A`.

El generador escalar `scripts/f5_sweep/scalar_match_identity.py` usó el mismo corpus de 12.000 programas sin arrays en debug y release: 48.000 invocaciones en cada perfil, cero diferencias de JSON frente al binario main del perfil correspondiente. Corpus SHA-256 `A7BC717C2BAD74402106FD7D628768CE73BB38BCA907FFD389935F132E69B3A7`; ambos JSONL SHA-256 `9691B1F111E3D943CF83F51C68A50A83C95CA725FE0FD4A708C6678BBF81C8DA`. Artefactos: `C:/nexo-work/evidence/l07b-c25/scalar-20261210.jsonl` y `scalar-release-20261210.jsonl`.

`f5_sweep` completo contra `origin/main@9552ecb`: 15.000 programas con el arnés actual, 10.250 iguales y 19.000 eventos de transición esperada. Cero pérdidas netas, diagnósticos de base perdidos, `internal_error` nuevos, divergencia debug/release, divergencia check/run, mejoras o diferencias correct->distinto sin explicar. Corpus SHA-256 `DB13497E404BBC18D347FDAB9AEC52C8F99AB1C89B0EDBD937BADF8EAA928C93`; `meta.json` SHA-256 `42CD47189C82B09F0D12A699AFF859EA75EE4C31C9A2F9B0B717A1F8D99F0002`; `results.jsonl` `FB9252E4A55F582F2A679C95D5BE32CDCE169D824C6601794B34019A17C97CB8`; `report.json` `06D1ACF2BC62B4F3408F566F3FA20BD8B83C36715D1311B2814647ECCE47BDE`; `report.md` `A77F942F952D10BCE4704A466A88B0F42343609158E7565D12C79E0B40B9E6A2`. Salida en `C:/nexo-work/evidence/l07b-c25/f5-sweep-20261210/`.

RD manual confirmó 152/152 pares check/run en debug y 152/152 en release; snapshot sin diferencias. Medidor objetivo: 15/29. El SHA de `scripts/validate.sh` es `7A1C7A199E4BCB09356BC6D56DF8BB80556A5403F59A57CF502343DEDED130DF`, igual al blob `origin/main:scripts/validate.sh`. El reporte D r10 leído entero tiene SHA-256 `2883AADD54701C49BAA8B472AC0C5B97B75EEE81F879F56C9736C18999340E02`. La puerta completa limpia y ambas campañas se ejecutaron bajo `heavy-lock.py`; no se atribuye veredicto PASS a D ni D-prima.

La publicación fast-forward queda pendiente de este commit documental y de una última verificación del remoto. No se atribuye veredicto PASS a D ni D-prima.

### Ciclo -29 — regresiones de control contaminado (en validación)

Base: `origin/f5-b3b-l07b@662c18e`. La regresión `failed_match_in_intrinsic_join_guard_matches_function_twin_exactly` cubre el contraejemplo de D' r12: un `match` fallido dentro del guardia de un brazo, dentro del operando de `JoinArrays`. En `check` y `run` exige exactamente dos NX-E0102/type_mismatch, coteja los primarios de `1+true` y `==true` con el gemelo-función `Q2`, y falla con el mutante que quita el reset de `MatchStage::Arm` (generador `w06`, equivalente a `n07` del informe). Test dirigido mutante: 0/1; log `D:/nexo-work/val-f5/luna-c29-w06-n07-directed.log`, SHA-256 `4EBAC8DA14005FF850B9224809F1A6DF9E5006E58E13E54F60C31702E88DF8FC`.

Se ejecutaron suites completas `default` con `--no-fail-fast` para los tres mutantes restantes del informe r12: `w01` (quitar reset al entrar en cierre; `n01`), `w02` (quitar reset de condición `if`; `n02`) y `w04` (quitar reset de `StatementSite`; `n05`). Cada uno falla solo `array_intrinsic_operand_taint_does_not_hide_errors_in_control_scopes`: debug 2.315/2.316 pasaron y release 2.317/2.318 pasaron; los restantes 75/76 están omitidos por perfil. SHA-256 de logs debug/release: `w01` `71BC063E2D949AD61DFFAC3E51B0FD141B65304ACAA8A5E6F8A1B8EEBC289682` / `E8CF4E6876075FBDF28990AC18094DF63A4316B7451C7F986CAB55EE1D959116`; `w02` `A02936B6857455CE713768045B636C72BE8E3603C092984C1C2C246C65E9468C` / `BFBA2E71FDCC4C9D6D431B398877F3C56363C0B2EDA7DC25477B5DCB196F46F1`; `w04` `BB2741E83D9EF690835A0A59C998A50DC32DAD9428D2B9CDAB44686CA8002A38` / `3F58E3AE9AC05ED7317545799D5A4F913300CD5540D3C8915A79BB2EA6B828FD`. Logs completos están en `D:/nexo-work/val-f5/`.

La fila LOST de `Pending.md` ahora incluye `-`, `not`, `+` e índice cuando el operando es un `if`/`match` que contiene una intrínseca fallida; D' midió 506 pérdidas en 18.000 comparaciones, todas con ese envoltorio. Se verificaron la tilde en `RECOVERY.md:399`, la restauración de las dos líneas de main en RECOVERY, y los glifos de `docs/correcciones/F5-L07b-r5.md:46`; en notas se repararon `Selección` e `íntegro`. El barrido literal grep de los cuatro documentos tocados no encontró sustituciones de glifos; las coincidencias restantes son usos válidos de `?` de Nexo, referencias `Result/?` y marcadores históricos.

Puerta completa limpia terminada en `D:/nexo-work/l07b-c29-gate-clean2`, SHA de código/tests `b50a706d079ffe8d775efdcd797b01f7653f4333`: exit 0; fmt, Clippy `-D warnings` y selección pasaron; debug 2.316/2.316 (75 omitidas), release 2.318/2.318 (76 omitidas); option_match126 y result_match126 5/5 cada una a 65 KiB. RD manual: 152/152 check/run en ambos perfiles, cero diferencias. `scripts/validate.sh` SHA-256 `7A1C7A199E4BCB09356BC6D56DF8BB80556A5403F59A57CF502343DEDED130DF`, igual al blob de `origin/main`; log `D:/nexo-work/val-f5/luna-c29-validate-b50a706.log` SHA-256 `F6EF38D90F74D647E6CED9FA925052A8B856AD0FA6DC203C2B5CA182E3C6D165`. Rustc/cargo 1.99.1, nextest 0.9.152; ejecutables debug/release SHA-256 `12A8FD1CD00C43414655BD32E75774748DF001DD3DA782598E57A68B14261D11` / `563235C7ED9B0211D2D4E7D0C3D137A03645A95F3E5D1A33B48F97623AEE4BDD`. El primer intento limpio se detuvo en fmt por el formato de un `assert!`; el ajuste quedó en el commit posterior `b50a706`. No se atribuye PASS a D/D' ni se declara aprobada una fase.