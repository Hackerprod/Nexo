# C3: bisección de la base P1a/P2a (continuación 66, sin PASS)

La fuente, perfil `f0-0002-b-v2`, SHA y salida proyectada de cada testigo
están en `c3-c66-baseline-bisect.json` (SHA-256
`82cdaf5e6e83405fee89cd9b8880fe8584a27f6459ed18efc2f346813972216a`, blob Git).
El runner `c3_baseline_bisect.py` ejecuta los cuatro binarios release, deriva
el oráculo D9 y clasifica con D12 sin filtrar por patrón de fuente.

| Testigo | Bytes | C2 | P1a | P2a | Primer introductor |
| --- | ---: | --- | --- | --- | --- |
| D-first, corpus 2 fila 1 reducida | 195 | C | D | D | `d89a3c9` P1a |
| D-constructor, corpus 2 fila 39 reducida | 222 | C | D | D | `d89a3c9` P1a |
| A-unmodeled, corpus 2 fila 26 reducida | 202 | U | A-unmodeled | A-unmodeled | `d89a3c9` P1a |
| W1-origin, corpus 2 fila 1296 reducida | 201 | C | C | C | W1 posterior, ya revertido |

`D-first` pierde dos E0103 obligatorios `[37,39)` y `[46,48)` y añade
E0102 `[118,119)` y dos E1303. `D-constructor` suprime tres diagnósticos
históricos, pero añade E1303 `[215,216)` después de la primera
incompatibilidad; D12 no lo acepta como mejora. En `A-unmodeled`, D9 deja
`no_fijado: T1 testigo de variable fijada en elemento de literal`: aunque
P1a coincide con la firma derivada, el contrato exige conservar la salida
completa de `main`, y P1a cambia el E1303 de `[186,190)` a `[196,198)`.
La firma de C2 coincide con `main` en los tres testigos.

La única fila propia ganada por P1a frente a C2 en el contrato v16 vigente
es `RS1_condition_contaminated`, tanto dirigida como congelada: el gate
propio C3 sobre C2 falla RS1 y W1/W1a en ambas baterías (6 fallos), y
sobre P1a solo W1/W1a (4 fallos). La corrección de RS1 mediante `Tainted`
en el resultado del `if` afecta la atribución de deberes de constructor y
continuaciones anidadas. Por D13, se retira P1a y se traslada RS1 a C4,
donde se decide ese deber con un único mecanismo. P2a agrupa campos de la
misma ruta y no repara ninguno de los tres defectos; se retira de C3 junto
con P1a. W1/W1a requieren el mismo testigo compuesto y ya fallaron D12
en dos intentos; se trasladan a C4 con el testigo W1-origin, sin cambiar
el esperado ADR. Los demás IDs C3 que ya pasaban sobre C2 permanecen
propios y se medirán con la puerta completa antes de fijar la referencia.

El inventario exhaustivo `c3-c66-full-delta.json` (SHA-256
`12fcd7e4065f3e90e49b78798df22f4d941055472f95a1daa7ad63ae15905f58`, blob Git)
compara la salida completa de C2 y P2a en 20 corpus, 151.188 filas y
145.049 pares fuente/perfil únicos. Hay **509 diferencias**, una por fila,
todas en `b-projections-t5-2026112402`: C→B 279, C→D 196,
U→A-unmodeled 26 y OK→A 8. Por tanto, la base P2a tiene **230**
bloqueantes D12 en ese corpus, no tres: los tres mínimos anteriores son
testigos de las clases D y A-unmodeled, no un censo de miembros. Cada
entrada del inventario incluye fuente ASCII, SHA-256, perfil e índice de
fila. `c3_delta_subset.py` vuelve a ejecutar esos 509 miembros tras cada
edición; el gate completo sigue siendo el árbitro del cierre. El sondeo
corto de 1.000 fuentes no observó ninguno de estos cambios.

La retirada publicada en `2b1bf2742db34b6a2689251e62b462deb521fa8d`
deja `src/check/types.rs` con el blob exacto de C2 `39b2af8fc3ed9902e2c5accc578067324724fac3`.
La puerta propia v16-D16 da **18/5/4, cero fallos** y
`verify_r9_contract.py` confirma propiedad única. `sh scripts/validate.sh`
en worktree limpio de ese commit terminó con exit 0: fmt, clippy
`-D warnings`, nextest default debug 2.229/2.229 y release 2.231/2.231,
`option_match126` y `result_match126` 5/5 cada uno a 65 KiB. El log
`c3-c66-validate.log` tiene SHA-256
`3da9bcc7637d3a721ee6797ab7355444fab3e4cf8c9a455357245bd7a21a093d`.
RS1 sigue como test ignorado con motivo y dueño C4. Esta puerta mecánica
verde no constituye el gate cruzado C3: la base C2 aún falla las 15 D6
que C3 debe cumplir por ADR.
Los índices D6 reproducidos por `candidate_gate.match_gate` son
5, 7, 37, 57, 59, 62, 65, 67, 68, 69, 71, 72, 78, 79 y 102;
las 88 filas restantes conservan `main` en la base C2. La comparación
de siete exteriores también queda a cargo del gate cruzado completo.

La pasada secuencial completa se detuvo tras cinco corpus/33.060 filas:
no había ninguna clase dura, pero el runner tardó más de media hora y no
había empezado a informar `c2`. Solo se terminó el PID propio del
clasificador; `heavy-lock.py` salió y liberó el cerrojo sin huérfano.
`c3_candidate_gate_parallel.py` conserva la lógica del runner paralelo
aceptado para C1/C2; su diff solo admite C3 con previo C2 y usa las
puertas `match_gate`/`f2_ne_gate` intactas. La nueva pasada completa
comprobará que los cinco recuentos ya observados coinciden antes de
aceptar cualquier informe final. La pasada secuencial parcial no es
evidencia de éxito.

## Resultado del gate completo de la base D16

`c3-c66-cross-gate.json` (blob Git SHA-256
`d39f6b1942100eaa2fe658283c00a646d162f32d262bf17d55db60782284e3f5`)
tiene `complete=true`, 20 corpus y 151.188 filas. Binario C3 recompilado
en el worktree limpio: SHA-256 `883328a6d7b9e87f8af453c71b30642b06f6f425af95e3c0b12432c9354d399f`.
Los cinco primeros corpus reproducen exactamente sus recuentos de la
pasada secuencial. El mapa `class_by_row` entero es igual al previo C2:
OK 62.755, C 16.678, U 71.753, H 2; A/D/A-unmodeled/H-divergent 0.
No hay retroceso B→C. `match_gate` aporta las **15 fallas D6** enumeradas
arriba; `f2_ne_gate`, los 88 `match` conservados y los siete exteriores
no añaden fallos. El gate completo es **FAIL**, no una referencia C3.

La batería dirigida `c3-c66-named.json` (blob Git SHA-256
`aba3785c5911b52a33a66fe5e020031cdcffaaa0b9772ecf426faff3d6250dfe`)
reproduce M1 2/2, pero T5-array **0/5**. Las filas 1089, 1217, 1373,
1421 y 1559 conservan la fuente/perfil/SHA y el esperado normativo en
`r8-t5-array5.json`; el informe registra cada salida obtenida. En 1089
falta E0103 `[70,72)`; 1217 añade E0102 `[180,182)`; 1373 pierde
E0103 `[70,72)` y añade E0102 `[161,163)`; 1421 pierde E0103
`[70,72)`; 1559 pierde E0103 `[61,63)` y `[70,72)`. Son bloqueantes
reproducibles por deber de constructor, además de D6. Por ello siguen
sin ejecutar como cierre los fuzz grandes, D14, /MAP y las semillas
110677/116916; no se publica v16 definitiva ni se solicita PASS.

Tres regresiones ejecutables en `tests/i07c_deferred_constraints.rs`
fijan los testigos D-first, D-constructor y A-unmodeled del primer
introductor P1a sin congelar los diagnósticos históricos excedentes:
exigen las causas independientes, prohíben los nuevos falsos positivos
y preservan el primario de `main` mientras D9 marca T1 `no_fijado`.
La batería dirigida `cargo test --test suite i07c_deferred_constraints`
terminó 14 pasadas, 1 ignorada (RS1 transferida a C4), 0 fallos.
La puerta completa del árbol `98450fe` con esas tres regresiones terminó
con exit 0 en clon limpio: fmt, clippy `-D warnings`, 2.232/2.232 pruebas
debug, 2.234/2.234 release y sondas Option/Result 5/5 a 65 KiB.
El registro `c3-c66-regress-validate.log` tiene SHA-256
`457d2204a14762554728faffc6916f11c5b9779c2a1237fa3ae306818b518506`.
Esta puerta mecánica no cambia el FAIL de D6/T5 del contrato C3.
