# C3 R2 r36 — contrapartida de G1 (en validación)

Rama exclusiva `i07c-rediseno-c3-r2-candidate`; `c3-ref` permanece en R1.
Este informe entrega evidencia a B r36, no emite PASS.

## Predicado de consumo

`IfJoinRecord` conserva la reserva hasta el cierre de la función. El
predicado `own_e0103_consumes_it` requiere un constructor pendiente en la
misma raíz y un E0103 propio. Consulta entonces el `read_plan` final de las
variables de esa raíz y de las lecturas dentro del sitio reservado. Ese plan
incorpora las igualdades posteriores compatibles: si completan el dueño o
una lectura que hace independiente el operando reservado, el E0103 previo
no consume la E1303. No hay prueba por texto ni por nombres de fuente.

En el mínimo de 127 bytes de B, `q=r;` completa la raíz compartida y R2
conserva E1303 `[118,119)`; sin la asignación, `r` sigue pendiente y R2
retira esa E1303. `b-projections-2026112403:1866` ilustra el segundo caso:
`q=ar;` completa la lectura de `q` en el sitio `[q]`, así que el E0103 de
otro constructor no consume su E1303. La regresión dirigida fija ambos
controles y 17 filas en `tests/fixtures/i07c/r2_g1_discriminators.tsv`:
cinco del corpus, diez de los modos extra y dos replays de esas familias.
El binario R2 anterior pierde 17/17 sitios exigidos; el corregido 0/17.
Los dos replays son exactamente los casos elegidos por B con su semilla
35352026: `b-projections-2026112403.json:1866` y
`b-projections-2026112401.json:1222:alpha`. Repiten fuentes de los diez
extra, pero constan por separado como las dos observaciones de la muestra
propia de B; hay 15 fuentes distintas y 17 observaciones dirigidas.

## Censo y oráculo

La suma anterior de 1.288 contaba entradas por modo. Hay 81 repeticiones
de `(perfil, SHA de fuente)`, de modo que el censo histórico correcto es
**1.207 pares únicos**: 1.112 G1 y 95 H1. `c3-r2-main-census.json` y su
generador distinguen entradas por modo de pares únicos.

`audit_ifjoinrecord_r2_r36.py` reproduce 681 G1 del corpus y 171 G1
extra con oráculo completo. Comparó tanto el registro entero como
`(código, span primario)`: el R2 anterior retiraba 15 entradas de sitio
exigidas (cinco corpus y diez extra); el candidato corregido retira **0**.
También hay **0 registros exigidos retirados**, **0 sitios añadidos** y
**0 registros añadidos**. En esas 852 entradas, R2 conserva 786
reparaciones de sitio frente a R1 (720 pares únicos) y pierde 66
retiradas antes atribuidas a G1: 15 eran retiradas indebidas de sitios
exigidos y 51 sí acercaban la salida al oráculo. La regla conservadora
conserva estas 51 porque un E0103 aparentemente dueño quedó resuelto o
el sitio reservado contiene una lectura ya completada; la evidencia
del estado final no permite usarlo como certificado de consumo.
El censo main→R2 corregido queda en **1.141 pares únicos**:
1.046 G1 y 95 H1, frente a los 1.207 del candidato anterior.
Las 95 retiradas H1 ya
estaban en C2: R1 y R2 son iguales en esa clase, por lo que no cuentan
como reparación de R2.

La muestra `c3-r2-sample3-for-b.json` usa semilla 30112026 y muestra
30 G1 sin oráculo completo y 10 H1 sin enseñar la columna del oráculo.
Incluye fuente, perfil y salidas JSON reales de main, R1 y R2.
Los 10 H1 se toman de la clase con oráculo completo, pero la muestra
entregada a B omite ese oráculo para su lectura independiente.

## Nota sobre el `debug_assert!`

El diff R1→R2 retira en `InferenceGraph::connect_published_components`
la aserción `!concrete || published_concrete_roots.contains(published_root(component))`.
Era redundante: en las líneas inmediatamente anteriores, cuando `concrete`
es verdadero se inserta esa misma raíz y no hay mutación intermedia. La
aserción posterior que comprueba la unión de raíces sigue presente. Se
declara aquí explícitamente la retirada; no modifica la semántica Nexo.

## Puertas pendientes de anotar

Primer `validate.sh` en clon limpio de `460bab2`: FAIL mecánico en dos
tests del auditor G3, porque el uso de `span_key` ya revisado para R2 se
movió de `resolve_if_join_reservations` a `own_e0103_consumes_it`.
La lista de tres usos R2 se corrigió en `ee17483`; el auditor y su
autoprueba pasan en el clon. Ese primer intento ejecutó 1.799/2.235
tests debug (1.797 pasados, dos fallos de auditor) y no evalúa release.
Se repetirá la puerta completa después de cerrar el resto de evidencia.

`measure_ifjoinrecord_r2_quota.py` reprodujo L−1/L/L+1 con el binario
corregido: 11/12/13 llamadas `AssertEq` alrededor del límite 32, y
NX-E0003 con `observed=33` solo en L+1. La salida exacta de cada
frontera y función está en `c3-r2-quota-r36.json`. En L+1, R1 conserva
una E1303 extra antes de NX-E0003; R2 no. El ADR
F0-0002 §11.1 exige que los diagnósticos conservados antes de NX-E0003
sean subconjunto exacto de la ejecución sin cuota, incluso en subcausa y
testigos; la E1303 espuria de R1 no puede acompañar a ese límite.

La nueva batería `measure_ifjoinrecord_r2_quota_r36.py` recorrió cinco
fuentes a L−1/L/L+1: fronteras de 13, 12, 9, 8 y 30 llamadas `AssertEq`.
En las cinco, el diagnóstico conservado por R2 antes de E0003 es un
subconjunto **exacto de registros JSON** de la ejecución sin cuota. El
control concreto conserva su E1303; tres fuentes pendientes retiran
la E1303 espuria que R1 mantiene, y el caso anidado conserva su E1303
concreta. `c3-r2-quota-five-r36.json` incluye fuentes y salidas completas.

D14 N=8.000, 302.936 bytes, fuente SHA-256 `aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870`:
tres rondas intercaladas tras `f921810`, R1 90,126 / 90,222 / 88,120 s
y R2 86,317 / 91,072 / 80,475 s. Medianas 90,126 y 86,317 s;
cociente **0,9577**, dentro del límite 1,10. Exit 1 y SHA de stdout
idénticos en las seis ejecuciones. Binario R2 SHA-256
`201b5a777129b4033f1f7ca5535545c5b43593313c8ec62c99f1a794ecfca911`.

`/MAP` de `cargo test --lib --no-run --locked --offline`, perfil test con
debuginfo, rustc 1.99.1 MSVC y solo `RUSTFLAGS=-C link-arg=/MAP`:
el primer código corregido (`ee17483`) tenía `drive` 28.848 B,
`resume_non_match` 33.032 B, pareja 61.880 B y margen 4.680 B ante
66.560 B. Aunque cumplía la reserva, el binario sin `/MAP` desbordó
`result_match126` en la puerta del commit documental `1bbc2ab`
(intento 2/5), y 3/30 intentos aislados. R1 también desbordó 1/30;
el fenómeno era previo, pero el árbol candidato no podía pasar la puerta.

El commit `f921810` extrajo la entrada de la rama `Expr::If` de `drive`
al ayudante `enter_if` con `#[inline(never)]`, manteniendo `FactId`,
progreso y continuación en el `Vec` de marcos. La medición final da
`drive` **25.792 B**, `resume_non_match` **33.032 B**, pareja **58.824 B**,
margen **7.736 B**; 3.056 B menos que el candidato anterior y 2.992 B
menos que R1. Ejecutable `/MAP` SHA-256
`3f5cd21474b78e49af0e6b4b31d1d36b1b078b96d4fd4b71bde94b7c2a4e8b2b`,
mapa `a8a71d9d53bbefdb5f69574d53c3954284a7745234ca64142fb7d50a565d415c`,
blob `src/check/types.rs` de `f921810`
`4ff3971a3a03c4f610600e2b0f9f93d548a024df416b455eebd729cfb759e44d`.
El binario de test sin `/MAP` del nuevo código pasó 130/130 intentos
aislados de `result_match126` a 65 KiB.

La segunda puerta `sh scripts/validate.sh` en clon limpio de `ee17483`
terminó exit 0: fmt, clippy `-D warnings`, 2.235/2.235 pruebas debug,
2.237/2.237 release y sondas 65 KiB de Option y Result 5/5 cada una.
Log SHA-256 `0edf0bcaa81a32e9540c55b6631eb1d649613170c6cff4260dc2cfe6bdcedb92`.
RD manual con `--verify` sobre el binario debug, SHA-256
`02562d380daac1d23e326b1d83552a30619576bd0dbae309affa6aced0e46995`:
filtro autocontrolado, diferencias informativas 0 y 152/152 pares normativos
`check`/`run`.
El test de regresión de la versión final del fixture repite dos fuentes
que ya están entre las diez extra ensayadas por esa puerta; se publican
sus identificadores exactos en la revisión documental final. La puerta
de `1bbc2ab` pasó debug y release completos, pero falló la pila como se
indica arriba. La puerta de `1289a69` pasó clippy y selección, pero
falló en los dos tests de `i07c_structural_invariants` porque el
auditor G3 esperaba el sitio `span_key(inner.span())` aún en el driver.
`scripts/i07c_c0_span_audit.py` registra el traslado exacto al ayudante
`enter_if`, conserva la tabla C0 congelada y su autocontrol pasa.
Esa puerta ejecutó 1.797/2.235 debug (1.795 pasados, dos fallos de
auditor) y no evalúa release ni pila final. El mensaje de éxito del
auditor conservó el prefijo que exige otra prueba estructural; los ocho
tests dirigidos de esa familia pasaron en `d563086`.

La puerta completa de `d563086` en clon limpio terminó exit 0: fmt,
clippy `-D warnings`, 2.235/2.235 pruebas debug, 2.237/2.237 release,
`option_match126` 5/5 y `result_match126` 5/5 a 65 KiB. SHA-256 del
log `d9928a7c4a59d347ad65720d2b7683f57fb36649baa6ec64bd9a2ddf995b1d6b`;
binario de test de la sonda
`be9f1c44777b313516c85456e1881b0a887297767c8455664f314f12a8c0961b`.
RD manual final sobre el binario debug SHA-256
`a121372dd9785329afec5e8fc6f5aaf20c326c054a3918aa475837df0d92bcbf`:
autocontrol del filtro, 0 diferencias informativas y 152/152 pares
normativos `check`/`run`.
El ADR se mantiene como autoridad de las salidas de cuota.
