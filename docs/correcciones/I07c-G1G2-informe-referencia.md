# I07c G1+G2 — informe A de referencia (sin PASS)

## Continuación 83: recuento frente al oráculo

La decisión del coordinador sustituye la puerta anterior `after - R1 = 0`.
El recuento reproducible está en
`docs/validation/i07c-rediseno/reclassify_g1g2_audits.py` y
`c3-g1g2-oracle-reclassification.json`. Cada sitio es el multiconjunto
`(code, primary span)`; se cotejan las 852 fuentes por IDs y SHA-256. La
retirada indebida respecto a `main` se puede verificar directamente en 171
filas que guardan `main` y `r1` idénticos; las otras 681 guardan `before=R1`,
por lo que su cifra de retirada respecto a `main` usa la equivalencia
`main=R1` establecida en el barrido R1/R2 de C3. Pérdida respecto a R1 y
alta falsa sí se obtienen directamente de las 852 sin esa equivalencia.

| Ensayo | Filas con delta anterior | Filas con defecto duro | (a) pérdidas, sitios/filas | (b) altas falsas, sitios/filas | (c) retiradas indebidas, sitios/filas | (d) mejoras, sitios/filas | (e) inconsistencias residuales, sitios/filas |
|---|---:|---:|---:|---:|---:|---:|---:|
| Replay rechazado | 573 | 562 | 631/544 | 648/550 | 631/544 | 41/25 | 38/33 |
| Sin replay | 12 | 12 | 12/12 | 0/0 | 12/12 | 0/0 | 0/0 |

Las 573 filas del replay no eran todas defectos: **11 contienen solo mejoras**;
532 contienen a la vez pérdida y alta falsa. Las 689 altas frente a R1 del
JSON histórico se descomponen en **648 falsas y 41 mejoras exigidas por el
oráculo**. El ensayo fue mejor de lo que indicaba la etiqueta global de 573,
pero sigue lejos de la puerta (a)=(b)=(c)=0. Las 191 oportunidades de mejora
detectadas en la 82 son `oracle - R1` en todo el universo; el ensayo rechazado
realizó 41 de ellas. Los 38 sitios residuales de la tabla son solo los de las
filas con delta histórico, no el total del universo. En D1 el replay conserva
un alta falsa `NX-E1303@[118,121)`; la ablación no recupera D1–D3.

El resto de este informe documenta los ensayos y la puerta histórica; sus
etiquetas «altas frente a R1» y «diferencia prohibida» se leen según la
clasificación corregida de arriba. **Sin PASS**.

Base `c3-ref` R1 `f78289d`; rama experimental
`i07c-rediseno-c3-g1g2-ref`. El diseño conjunto está en
`I07c-G1G2-diseno-conjunto.md`. El ensayo de código se conserva **solo** como
`c3-g1g2-rejected.patch.gz`; `src/check/types.rs` y los tests del árbol publicado
vuelven al blob R1. El parche descomprimido pasa `git apply --check`.

| Regla de diseño | Qué demuestra / estado |
|---|---|
| Libro por consumidor | D1–D3 necesitan publicar la igualdad compatible que completa el Array compartido aun con una condición o hermana fallida (§4.1.2.2, .4). La reproducción r38 G1 aislada recuperó los 3 sitios y añadió 8 E1303 falsos. |
| Reserva y denuncia propias | G2 debe decidir `owner`, causa y `EqualityId` **antes** de drenar `PendingDeferredJoin`; una E0103 histórica no consume una reserva propia y una hoja contaminada no presta diagnóstico al padre (§4.1.2.2, .4–5). El ensayo atribuyó dueños, pero no cerró la validez causal de todas las hojas. |
| Cierre atómico y D5 | La tentativa se revierte sin perder igualdades compatibles; la vista que consume `branch_accept` permanece fijada antes del cierre (r7 P3–P4). No se midieron cuota ni D14 del ensayo rechazado. |

**Discriminadores.** D1–D3 comprueban exactamente los tres E1303 exigidos y
los ocho prohibidos mediante `scripts/i07c_rd_oracle.py`. El mínimo 127 B,
M1/M2 de 160/159 B y el mínimo 162 B comprueban que una E0103 anterior no
retira una reserva cuyo constructor se completa; 17 filas de B fijan los
sitios protegidos. Los 12 controles reconstruidos de r37 comprueban
condición, profundidad, posición de hoja y asignación; no son los diez
originales privados de B. Los 852 casos con oráculo comprueban pérdidas de
sitios/registros exigidos y altas frente a R1. Los ≥2.000 G1 y el barrido
previo de 100.000 son controles de falsos positivos más amplios, pero sus
resultados históricos **no** se transfieren a un binario nuevo.

**Resultado adverso reproducible.** Una variante dirigida obtuvo D1–D3
exactos y 19/19 tests activos de `i07c_deferred_constraints` (1 ignorado),
pero la auditoría del ensayo final rechazado `0bd4cf1d…` dio 573/852 casos
con diferencia prohibida: 631 sitios exigidos retirados, 689 altas, 628
registros exigidos retirados y 689 altas de registro (contadores del JSON
versionado; las cifras anteriores 625/674/622/674 eran inexactas). D1 añadió otra vez
E1303 `[118,121)` al restringir el replay; D2/D3 quedaron exactos. La
ablación sin replay `7b232d5e…` dejó 12 sitios y 9 registros exigidos
retirados, cero altas, y no recuperó D1–D3. Las salidas completas están en
`c3-g1g2-rejected-audit.json` y `c3-g1g2-no-replay-audit.json`; el
comprobador independiente es `check_g1g2_reference.py`. **La referencia no
cumple (a)–(d); B no debe emitir PASS sobre ella.**

**No cubre.** Falta fijar en el libro el `target_component` y la
admisibilidad causal de cada igualdad saltada durante la visita: el replay
post hoc desde la primera hoja confunde restricciones de un hijo contaminado
con las de su consumidor y completa constructores que deben seguir
indeterminados. El ensayo no reproduce los 12 controles, ni reejecuta el
corpus ≥2.000 o los 100.000 previos; tampoco ejecuta 300.000/100.000 nuevos,
puerta completa, diferencial debug/release, cuota, D14 o `/MAP`. El próximo
paso de diseño es registrar la igualdad **en el punto exacto en que se
pospone**, con su dueño, causa y destino, y demostrar el drenaje de una
muestra de los 573 antes de otro ensayo de producto. Sin esa derivación, el
modelo conjunto sigue **INCONCLUSO**.

## Continuación 82: puerta contradictoria, sin ensayo de producto

La comprobación previa al código de los 852 casos halló 106 filas (83 fuentes)
para las cuales el oráculo exige 191 sitios ausentes de R1. El auditor
`check_g1g2_reference.py` cuenta esos sitios como `added_sites` porque resta
R1, aunque coincidan con el oráculo. Por tanto, `oráculo exacto` y
`added_sites=0` son simultáneamente imposibles en el conjunto actual. La
derivación manual de `c1-nueva2:522`, los recuentos y las 106 filas están en
`I07c-G1G2-diseno-conjunto.md` y `I07c-G1G2-criterio-imposible.json`.
Se detuvo el trabajo en el paso documental: no se completó la muestra manual
de 30 + D1–D3 + 12, no se modificó `src/`, y no se ejecutaron las puertas
de los pasos 3–4. Se requiere que el coordinador resuelva la definición de
altas prohibidas o el universo de la auditoría antes de proseguir. **Sin PASS.**
