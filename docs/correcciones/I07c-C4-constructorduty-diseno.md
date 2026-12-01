# I07c C4 — ConstructorDuty, diseño de referencia para B

**Histórico r39, reemplazado por `I07c-C4-r40-alcance-seguro.md`.** B r40
refutó la exención recursiva, la atribución causal de las 49 filas y el
invariante de retirada. Las reglas y titularidades de abajo no son
implementables; se conservan solo las fuentes y salidas congeladas.

Estado: propuesta de A, **sin PASS** y sin implementación C4. Base de
producto: C3 reducido `b682833`; G1/G2/G3/G4 quedan fuera. Autoridad:
F0-0002 §4.1.2.1–5, §13.9, §13.17 y §14.10; F0-0007 §§R1–R6 para
constructores Result; reparto D15/D16/D18 del contrato R9. El oráculo
independiente es `scripts/i07c_rd_oracle.py`.
SHA-256 del oráculo: `afc2459da8f539b5958223f6f972e46c4aeef8b6fd266803b7079fbbeb137967`.

## Dominio y regla de cierre

Cada ocurrencia fuente de `[]`, `[e]` u otro constructor Array posee un
`ConstructorDuty` propio: `OccurrenceId` del constructor, `EqualityId` de
las restricciones compatibles que determinan su elemento, componente de
elemento, origen, ordinal de creación y estado `Open/Resolved/Rejected`.
`Rejected` exige una causa del constructor mismo; rechazar una igualdad
consumidora externa no borra el deber. Si la igualdad rechazada es recursiva
por una asignación `destino=[...,destino,...]`, la instancia anterior del
destino queda exenta de E0103: la asignación proporciona a ese destino una
cabeza Array, aunque se rechace el ciclo de elementos. Los deberes de los
demás constructores de la clase permanecen abiertos. Esto no publica la
igualdad incompatible como testigo de una unión (§4.1.2.1–2, ejemplo
«Recursivo»); la exención se liga al destino y a la arista de asignación.
`ResultStatus` de una rama y `JoinRecord` de su consumidor aportan hechos
de resolución, pero no adquieren ni cancelan el deber de un constructor
ajeno. Una igualdad pendiente guarda la obligación; una igualdad rechazada
revierte solo sus escrituras, conservando los deberes anteriores y las
igualdades compatibles independientes. Esto implementa §4.1.2.1–3.

El deber se cierra **al final de la función**, después de todas las
restricciones compatibles del contexto local (§4.1.2.2, §13.17). Si la
**cabeza** del elemento está determinada por un constructor o un primitivo
publicado, se omite E0103, aunque dentro queden variables pendientes:
`var q=[]; var r=[q];` denuncia solo `q`. Un elemento desnudo de tipo
variable, incluida una lectura `q[0]`, no obtiene cabeza por aparecer
dentro de un literal. Si sigue indeterminada, se emite exactamente un
NX-E0103 por constructor con deber propio; no se emite por cada alias/lectura del
mismo constructor. Una unión sin continuación válida no fija un elemento;
una condición inválida no establece referencia exterior, aunque las
igualdades internas compatibles sigan vigentes (§4.1.2.4–5). Un conflicto
E1303 se reserva en el sitio de la primera continuación posterior
incompatible y se completa con hechos posteriores válidos; ni él consume
un deber E0103 distinto ni un E0103 absorbe un conflicto independiente.
Si el tipo serializable del conflicto no llega a existir, se omite ese
E1303 solo cuando el constructor irresuelto propio emite E0103
(§4.1.2.2, §13.9).

La frontera causal usa disponibilidad **por nodo**: una forma fijada por
una igualdad posterior no se distribuye retrospectivamente a una unión
anterior. Rechazar una forma no la publica, ni cambia la procedencia de
lecturas previas (§4.1.2.1–4). El estado `Resolved` exige un testigo de
elemento de una igualdad compatible publicada; `Rejected` exige una
incompatibilidad concreta con su propio diagnóstico. No se decide por
span, nombre, forma textual, número de fila ni presencia de otro error.

## Nueve filas, diez discriminadores por fila

Las 90 fuentes ASCII, perfiles y SHA están congelados en
`docs/validation/i07c-rediseno/c4-constructor-cases.json`. Sufijos 0–9:
base; dos controles que insertan un binding independiente; siete cambios
dirigidos, nombrados en la matriz. El cálculo de sitios conserva offsets
de bytes; las columnas abreviadas E0103/E0102/E1303 de abajo se expanden
al JSON completo en `c4-constructor-oracle.json` (código, subcausa,
primario, tipos y relaciones). Ningún caso quedó `unmodeled` ni
`no_fijado` por el oráculo (90/90). Las obligaciones siguientes son la
derivación causal que se contrastará con esa salida y con la ejecución de
C3; los controles `pad_*` deben desplazar el primario sin cambiar la
cardinalidad.

- **M2** (§4.1.2.1–5, §13.9): la condición `if 1` tiene C E0102;
  `q[0]` frente a `q` crea una igualdad recursiva rechazada y la primera
  continuación sana sigue siendo el testigo parcial de las uniones
  interiores/exteriores. `condition_bool` retira solo el C de condición;
  `q_concrete`/`q_bool` fijan el elemento antes de comparar sus usos;
  `no_projection` elimina ese ciclo; `shape_i64` cambia la comparación
  exterior; `outer_false` cambia la elección en ejecución, no las
  restricciones estáticas; `late_q` es una restricción posterior distinta.
  Sus E1303 no autorizan completar el deber de `q` con una igualdad
  rechazada. La variante que dependa de la cadena G1/G2 queda conocida.
- **RS1** (§4.1.2.3–5): el `1` de condición rechaza Bool; esa continuación
  contaminada no fija la referencia exterior. `condition_bool` sí permite
  sintetizarla y expone E1303 frente a `2`. Cambiar una rama o el literal
  externo nunca convierte la condición inválida en evidencia; `inner_int`
  conserva el C de condición y crea conflicto de unión propio. Ningún
  constructor Array existe en esta fila: es control de la interacción
  `ResultStatus`/ConstructorDuty, no una fuente de E0103.
- **W1/W1a** (§4.1.2.1–5, §13.9): A1 falla por condición `if 1`; A2
  rechaza el ciclo `q[0]`/`q` sin fijar el elemento; el testigo parcial
  viaja por X a la unión exterior. Las comparaciones de `[r,s]`, `aar`
  y los brazos posteriores conservan sus E1303 independientes. Las
  variantes `q_concrete`, `r_concrete`, `s_concrete`, `aar_bool` cambian
  solo el prefijo compatible del componente respectivo; `condition_bool`
  quita la contaminación; `outer_false` no altera el análisis estático.
  `W1` añade `q=aar` y su C E0102 propio; `W1a` lo omite. Ninguna
  asignación tardía justifica reescribir el origen de las E1303 previas.
- **SB** (§4.1.2.2–5, enmienda E1 de R6-final): `if ar` falla como
  condición; su igualdad interna `r`/`ar` es compatible y resuelve el
  deber de `r`, pero no fija la referencia exterior. `s=[]` conserva su
  E0103 y `ar` su E0102. `condition_bool` deja dos continuaciones sanas;
  `s_concrete` y `late_s` resuelven solo el deber de `s`; `r_concrete`
  no lo resuelve; cambiar el orden interno no crea otra referencia
  exterior. Los diez casos deben preservar esa separación de deberes.
- **W2** (§4.1.2.2–5, enmienda E2): el `[]` de `a0` conserva E0103
  porque el conflicto de elemento con `1` no da tipo único; la forma de
  `a1` llega después y no vuelve atrás. La primera incompatibilidad de
  unión en `a1` conserva E1303. `no_first_projection` y
  `no_second_projection` cambian qué igualdad alcanza el deber;
  `q_concrete`, `r_concrete` y `late_r` ejercitan resolución y conflicto
  separados. Cualquier lectura que exija G1/G2 queda conocida.
- **atomic_78/W0** (§4.1.2.1–2, §13.9): cada `[]` de `r` y `q` tiene
  deber propio. El contraste `if true then true else q` no publica
  parcialmente una forma rechazada. La lectura conjunta `[r,q]`/`Print`
  puede relacionar elementos; `no_pair`/`no_print` deja los dos E0103
  independientes. `q_concrete`, `r_concrete`, `q_i64`, `no_late_r`,
  `inner_false` y `late_r_concrete` distinguen resolución, conflicto y
  cierre, sin usar la cardinalidad de la raíz física del solver.
- **F06** (§4.1.2.2–5, §13.9): `r[1]` impone un predicado condicional
  de Array; la unión anidada conserva E1303 y `r=[3]` cierra el elemento
  mientras denuncia su conflicto independiente. `r_concrete` o
  `no_projection` cambian la evidencia disponible; `no_late_r` elimina
  la restricción posterior sin borrar el conflicto anterior;
  `index_zero`, `inner_true`, `ar_bool` y `late_bool` comprueban que
  el deber se decide por igualdad publicada, no por el valor del índice
  o la rama ejecutada. Cualquier E0103 prematura de C3 sigue abierta
  para C4.

En los nueve casos base, el cierre de deberes se deriva así; la matriz
siguiente aplica los diez cambios de cada fila y fija cada sitio primario.

| Fila base | Deberes de constructor y cierre | C obligatorio independiente |
|---|---|---|
| M2 | `q=[]` recibe testigo exterior de `aar`; el ciclo `q[0]`/`q` rechazado no lo cancela. Se omite E0103. | E0102 de condición y dos E1303 de continuaciones. |
| RS1 | No hay constructor Array ni E0103. | E0102 de condición; la variante Bool descubre E1303 exterior. |
| W1 | `q=[]`, `r=[]`, `s=[]` y `[r,s]` conservan sus testigos compatibles hasta el cierre; ningún elemento queda libre. | E0102 de condición y asignación tardía; tres E1303 independientes. |
| W1a | Los mismos deberes anteriores cierran sin `q=aar`; no se inventa E0103 por retirar esa igualdad rechazada. | E0102 de condición y tres E1303. |
| SB | `r=[]` se resuelve con la igualdad interior `r`/`ar`, aun con condición inválida. `s=[]` queda abierto y emite E0103. | E0102 de la condición `ar`. |
| W2 | Los deberes de `q=[]` y `r=[]` no autorizan completar retrospectivamente el `[]` interior de `a0`; este emite E0103. | E1303 de la unión posterior en `a1`. |
| atomic_78 | `r=[]` y `q=[]` son deberes distintos; `[r,q]` los relaciona y la asignación posterior completa el elemento. Se omiten ambos E0103. | E1303 de la forma incompatible; `no_pair` deja ambos deberes abiertos. |
| W0 | `r=[]` y `q=[]` se relacionan por `Print([r,q])` y cierran con la asignación posterior. Se omiten ambos E0103. | E1303 de la forma incompatible; `no_print` deja ambos abiertos. |
| F06 | `r=[]` se completa con `r=[3]` al final; se omite E0103. | E1303 de la unión y E0102 posterior, sin absorción mutua. |

## Matriz de oráculo y comparación

`-` significa aceptación sin diagnóstico. Cada firma se transcribe como
`código@inicio` del primario; el JSON de oráculo es la referencia completa.

| Caso | Cambio dirigido | Oráculo: código@inicio |
|---|---|---|
| M2-0 | base | E0102@81, E1303@131, E1303@155 |
| M2-1 | pad_i64 | E0102@91, E1303@141, E1303@165 |
| M2-2 | pad_bool | E0102@94, E1303@144, E1303@168 |
| M2-3 | condition_bool | E1303@131, E1303@140, E1303@155 |
| M2-4 | q_concrete | E0102@82, E1303@132, E1303@141, E1303@156 |
| M2-5 | q_bool | E0102@85, E1303@135, E1303@144, E1303@159 |
| M2-6 | no_projection | E0102@81, E1303@152 |
| M2-7 | shape_i64 | E0102@81, E1303@131 |
| M2-8 | outer_false | E0102@82, E1303@132, E1303@156 |
| M2-9 | late_q | E0102@81, E1303@131, E1303@155, E0102@163 |
| RS1-0 | base | E0102@34 |
| RS1-1 | pad_i64 | E0102@44 |
| RS1-2 | pad_bool | E0102@47 |
| RS1-3 | condition_bool | E1303@66 |
| RS1-4 | condition_other_int | E0102@34 |
| RS1-5 | outer_false | E0102@35 |
| RS1-6 | outer_bool | E0102@34 |
| RS1-7 | inner_int | E0102@34, E1303@48 |
| RS1-8 | both_inner_int | E0102@34 |
| RS1-9 | outer_int | E0102@34 |
| W1-0 | base | E0102@99, E1303@147, E1303@199, E1303@209, E0102@216 |
| W1-1 | pad_i64 | E0102@109, E1303@157, E1303@209, E1303@219, E0102@226 |
| W1-2 | pad_bool | E0102@112, E1303@160, E1303@212, E1303@222, E0102@229 |
| W1-3 | condition_bool | E1303@147, E1303@167, E0102@216 |
| W1-4 | q_concrete | E0102@100, E1303@148, E1303@168, E1303@210, E0102@217 |
| W1-5 | r_concrete | E0102@100, E1303@148, E0102@171, E1303@210 |
| W1-6 | s_concrete | E0102@100, E1303@116, E1303@148, E1303@200, E0102@217 |
| W1-7 | aar_bool | E0102@102, E1303@150, E1303@202, E1303@212, E0102@219 |
| W1-8 | no_late_q | E0102@99, E1303@147, E1303@199, E1303@209 |
| W1-9 | outer_false | E0102@100, E1303@148, E1303@200, E1303@210, E0102@217 |
| W1a-0 | base | E0102@99, E1303@147, E1303@199, E1303@209 |
| W1a-1 | pad_i64 | E0102@109, E1303@157, E1303@209, E1303@219 |
| W1a-2 | pad_bool | E0102@112, E1303@160, E1303@212, E1303@222 |
| W1a-3 | condition_bool | E1303@147, E1303@167 |
| W1a-4 | q_concrete | E0102@100, E1303@148, E1303@168, E1303@210 |
| W1a-5 | r_concrete | E0102@100, E1303@148, E0102@171, E1303@210 |
| W1a-6 | s_concrete | E0102@100, E1303@116, E1303@148, E1303@200 |
| W1a-7 | aar_bool | E0102@102, E1303@150, E1303@202, E1303@212 |
| W1a-8 | late_q | E0102@99, E1303@147, E1303@199, E1303@209, E0102@216 |
| W1a-9 | outer_false | E0102@100, E1303@148, E1303@200, E1303@210 |
| SB-0 | base | E0103@47, E0102@72 |
| SB-1 | pad_i64 | E0103@57, E0102@82 |
| SB-2 | pad_bool | E0103@60, E0102@85 |
| SB-3 | condition_bool | — |
| SB-4 | r_concrete | E0103@48, E0102@73 |
| SB-5 | s_concrete | E0102@73 |
| SB-6 | ar_bool | E0103@50, E0102@75 |
| SB-7 | outer_false | E0103@48, E0102@73 |
| SB-8 | late_s | E0102@72 |
| SB-9 | swap_inner | E0103@47, E0102@72 |
| W2-0 | base | E0103@77, E1303@140 |
| W2-1 | pad_i64 | E0103@87, E1303@150 |
| W2-2 | pad_bool | E0103@90, E1303@153 |
| W2-3 | q_concrete | E0103@51, E0103@61, E0103@78, E1303@141 |
| W2-4 | r_concrete | E0103@78, E1303@141 |
| W2-5 | no_first_projection | E0102@82, E1303@137 |
| W2-6 | no_second_projection | E0103@77, E1303@137 |
| W2-7 | outer_false | E0103@78, E1303@141 |
| W2-8 | aar_bool | E0103@80, E1303@143 |
| W2-9 | late_r | E0103@77, E1303@140, E0102@171 |
| atomic_78-0 | base | E1303@52 |
| atomic_78-1 | pad_i64 | E1303@62 |
| atomic_78-2 | pad_bool | E1303@65 |
| atomic_78-3 | q_concrete | E1303@53, E0102@65 |
| atomic_78-4 | r_concrete | E1303@53, E0102@65 |
| atomic_78-5 | q_i64 | E1303@52 |
| atomic_78-6 | no_late_r | E1303@52 |
| atomic_78-7 | no_pair | E0103@16, E1303@52, E0103@68 |
| atomic_78-8 | inner_false | E1303@53 |
| atomic_78-9 | late_r_concrete | E1303@52, E0102@75 |
| W0-0 | base | E1303@69 |
| W0-1 | pad_i64 | E1303@79 |
| W0-2 | pad_bool | E1303@82 |
| W0-3 | q_concrete | E1303@70, E0102@89 |
| W0-4 | r_concrete | E1303@70, E0102@89 |
| W0-5 | q_i64 | E1303@69 |
| W0-6 | no_print | E0103@27, E1303@69, E0103@84 |
| W0-7 | no_late_r | E1303@69 |
| W0-8 | inner_false | E1303@70 |
| W0-9 | late_r_concrete | E1303@69, E0102@98 |
| F06-0 | base | E1303@76, E0102@91 |
| F06-1 | pad_i64 | E1303@86, E0102@101 |
| F06-2 | pad_bool | E1303@89, E0102@104 |
| F06-3 | r_concrete | E1303@77 |
| F06-4 | ar_bool | E1303@79, E0102@94 |
| F06-5 | no_projection | — |
| F06-6 | index_zero | E1303@76, E0102@91 |
| F06-7 | inner_true | E1303@75, E0102@90 |
| F06-8 | no_late_r | E1303@76 |
| F06-9 | late_bool | E1303@76, E0102@91 |

La comparación **íntegra de las 90 fuentes** con un binario C3 reducido
`de17a3d4…` está en `c4-c3-reference-probe.json`. B r39 comprobó que ese
SHA de binario no era el de su compilación; por ello el censo es una foto
histórica, y la puerta de C4 volverá a medir la identidad del binario.
Los 212 diagnósticos
del oráculo son C obligatorios; no hay D opcionales en este conjunto.
En código+primario, C3 coincide en 24/90 fuentes; con subcausa, tipos y
relaciones coincide íntegramente en **18/90**, y hay 58 sitios comunes
con campos distintos. Además acumula 51 sitios exigidos ausentes y 70
extras. Desglose `sitios exactos / ausentes /
extras` por fila: M2 2/1/10; RS1 4/0/6; W1 1/9/11; W1a 1/9/10;
SB 3/7/0; W2 1/10/9; atomic_78 5/0/5; W0 4/1/5; F06 3/14/14.
Entre los sitios ausentes hay 17 E0103, 26 E1303 y 8 E0102. Este censo
es **basal**, no una mejora de C4. El inventario de las 49 fuentes con
diferencia ajena a E0103 está más abajo. Una diferencia por proyección
solo queda conocida si la cadena base–selector–elemento explica el sitio;
los ocho casos sin proyección tienen mecanismos o bloqueo propios. B debe
validar la clasificación antes de que C implemente; retirar E0103 no
equivale a resolver toda una fila mixta.

## Puerta de aceptación propuesta para B

Comparar las 90 fuentes y las 20 filas del contrato contra el oráculo íntegro, además de los positivos
de cada transformación y los controles de `main` donde el oráculo deje
alguna obligación opcional. Para cada fila, dos ciclos como máximo: si no
se obtiene (a) pérdida = (b) alta falsa = (c) retirada indebida = 0 con
una regla general, se declara conocida con fuente y salida esperada/real;
las mejoras se cuentan aparte. C4 no implementa G1/G2/G3/G4 y no debe
absorber sus repros; solo se etiquetan conocidas las dependencias
verificadas por sitio. Tras PASS
del diseño por B, C podrá implementar el dominio y ejecutar 852, 20
corpus, filas propias R9, diferencial debug/release y `check`/`run`,
cuota, pila, fuzz y puerta completa. Esta propuesta no autoriza código
antes del veredicto de B.

## Contrato R9 completo: veinte filas propias

`D:` designa `owner_directed`, `M:` designa `owner_matrix`; `M:M2` no es
`D:M2_partial_witness_chain`, y `M:w1` no es `D:W1_atomic_compound`.
La derivación siguiente parte del ADR, no de C3. En 19/20 filas, el
esperado congelado coincide con el oráculo en código y primario.
`D:T5_constructor_equivalent` es **unmodeled** para ese oráculo: se conserva
como obligación normativa, sin adjudicarle un PASS del árbitro.
`c4-r39-audit.json` guarda fuente, SHA, esperado, oráculo, C3 y main por
fila. El auditor dio main=C3 en 20/20; los binarios disponibles tienen
SHA `fa3ff906…` y `4ca72518…`, distintos del binario `de17a3d4…` del
censo histórico. Las firmas siguientes son código@byte inicial.

| Fila | Derivación manual y cláusula | Oráculo/esperado frente a C3 |
|---|---|---|
| D:SB_equivalent | La condición `ar` falla Bool, pero su igualdad interior fija la cabeza de `r`; `s=[]` queda libre. §4.1.2.2, .4–5. | E0102@72, E0103@47; C3 pierde E0103@47. |
| D:T5_constructor_equivalent | La continuación con cabeza `[r]` fija la de `q`; `r=[]` queda libre. El resultado fallido no aporta otra. §4.1.2.2, .5 y T5. | Contrato E0103@36=C3; oráculo **unmodeled**. |
| D:S_A_independent_constructor_equiv | `true+1` falla independientemente; no constriñe el `[]` de `q`. §4.1.2.2, §13.9. | E0103@16, E0102@25; C3 exacto. |
| D:atomic_78 | `[r,q]` relaciona dos deberes y `q=[[true]]` da cabeza; el conflicto del `if` sigue independiente. §4.1.2.1–2, .4. | E1303@52; C3 añade E0103@16. |
| D:completion_unresolved | `[q,1]` heterogéneo no presta a `q=[]` la cabeza I64 de su otro elemento. §4.1.2.2, .5. | E0103@16; C3 exacto. |
| D:W1_atomic_compound | `if 1` contamina esa continuación; `q[0]`/`q` rechaza un ciclo. Los testigos posteriores cierran deberes; `q=aar` falla aparte. §4.1.2.1–5. | E0102@99,@216; E1303@147,@199,@209; C3 sustituye @209 por E1303@167. |
| D:W1a_without_later_assignment | Igual que W1 sin `q=aar`; retirarla no reabre un deber. §4.1.2.1–5. | E0102@99; E1303@147,@199,@209; C3 sustituye @209 por E1303@167. |
| D:M2_partial_witness_chain | `if 1` contamina; `q[0]`/`q` no publica el ciclo. El testigo exterior fija la cabeza de `q`. §4.1.2.1–5. | E0102@81; E1303@131,@155; C3 añade E1303@140. |
| D:RS1_condition_contaminated | El `if 1` interior no tiene referencia comparable con el `2` exterior; no hay constructor Array. §4.1.2.3–5 y T5. | E0102@34; C3 añade E1303@63. |
| D:CD1_independent_constructor | `[q,1]` no completa `q`; `r=[true]` sí completa `r`. §4.1.2.1–2, .5. | E0103@16; C3 exacto. |
| D:CD2_independent_error_and_duties | La unión relaciona cabezas aún libres, y `true+1` falla independientemente. §4.1.2.1–2, §13.9. | E0103@16,@25; E0102@58; C3 exacto. |
| D:W2_no_retroactive_context | El `[]` del primer array carece de cabeza; la forma posterior no viaja atrás. §4.1.2.1–2, .4–5. | E0103@77, E1303@140; C3 sustituye E0103@77 por E0102@85. |
| M:W0 | `Print([r,q])` relaciona dos deberes y `q=[[Bool]]` cierra la cabeza. §4.1.2.1–2, .4. | E1303@69; C3 añade E0103@27. |
| M:F06 | `r[1]` exige Array; `r=[3]` fija cabeza pero falla ante el contexto. §4.1.2.1–2, .4. | E1303@76, E0102@91; C3 da E0103@27 y E1303@83. |
| M:M2 | `r[0]` y `r` crean relación recursiva; `aar` da testigo exterior y `r=aar` se compara con el estado compatible. §4.1.2.1–5. | E1303@77, E0102@92; C3 da E0103@30 y E1303@84. |
| M:O01 | El contexto de `r[x]`/`[[2]]` da cabeza a `r`; operaciones inválidas del primer array no crean testigo. §4.1.2.1–2, .4–5 y T5. | E0102@93,@139,@209, E1303@191; C3 pierde @209/@191, añade E0103@74/E1303@198. |
| M:O03 | La unión con `r`/`aar` da contexto a `r=[]`; las condiciones fallidas producen E0102 independientes. §4.1.2.1–5. | E0102@277,@358, E1303@212; C3 pierde @358/@212, añade E0103@74/E1303@203. |
| M:O07 | `Len(aar[0])` y la unión interior fijan contexto; `r=[3]` enfrenta la forma publicada. §4.1.2.1–2, .4. | E1303@149, E0102@159; C3 da E0103@74/E1303@140. |
| M:O08 | La condición fallida contamina la continuación del literal exterior; `r=aar` cierra el constructor anterior. §4.1.2.2–5 y T5. | E0102@93,@100,@107,@130; C3 añade E0103@74/E1303@144. |
| M:w1 | `Print([r,q])` relaciona constructores; la asignación final de `q` comprueba ese contexto. §4.1.2.1–2, .4. | E1303@70, E0102@108; C3 añade E0102@87/E0103@27. |

La puerta de implementación compara además subcausa, tipos y relaciones
contra la salida completa del oráculo. Las firmas abreviadas no sustituyen
esa comparación. T5 requiere extensión o decisión explícita del árbitro.

## Igualdad recursiva rechazada con clase compartida

`c4-r39-recursive.json` guarda cinco fuentes y salidas íntegras del
oráculo. En `var r=[];var s=[];r=[s,r];` y `r=[r,s]`, el destino `r`
recibe cabeza Array por la asignación y queda exento; el `[]` de `s`
emite E0103@25. Si el destino es `s` (`s=[r,s]`), emite solo `r`@16.
La regla no borra por clase: `r=[r]` conserva E0103 de `r`@16, y
`r=[s,s]` conserva E0103 de `s`@25. §4.1.2.1–2, ejemplo «Recursivo»:
el rechazo del ciclo no transmite testigo finito a terceros. La exención
exige otra instancia previa en la clase y se asocia al evento de
asignación y su `OccurrenceId` de destino, nunca a un patrón de texto.

## Inventario causal por sitio de las 49 fuentes mixtas

La tabla siguiente es el diferencial **no E0103** del censo de 90:
«falta» pertenece al oráculo y «extra» a C3. Cada sitio es código@byte
inicial, y los intervalos completos están en `c4-r39-audit.json`.
La presencia de proyección `base[índice]` se computa desde la fuente
congelada en `c4-constructor-cases.json`, no desde un nombre de familia.
En las 41 fuentes «sí», el sitio del conflicto o del E0102 depende de
la igualdad base–selector–elemento: la lectura impone la forma Array,
la unión compara su elemento y el consumidor reserva el diagnóstico.
Esas diferencias se mantienen **conocidas para G1/G2**, por sitio, sin
reclamarlas como mejora C4. El auditor guarda los SHA de las 49 fuentes.
En la tabla, `BASE_SELECTOR_ELEMENT_CHAIN` designa esa cadena;
`RS1_STATUS` y `M2_STATUS` designan contaminación de resultado, y
`W0_CONSTRUCTOR_COMPLETION` designa la reserva de conflicto al cierre.

Los ocho «no» tienen destino distinto:

- **RS1 ×6**: `ResultStatus` del `if` interior se marca contaminado al
  rechazar la condición I64. La continuación exterior recibe estado
  inválido y ninguna referencia comparable; se anula únicamente la
  reserva E1303 del consumidor exterior asociada a esa continuación.
  No se necesita constructor. Una condición Bool sana deja vigente la
  comparación, como RS1-3 (E1303@66); `inner_int` conserva el E1303
  interno@48, como RS1-7. Es un mecanismo general de propagación de
  validez de continuación, situado en el cierre conjunto
  `ResultStatus`/`ConstructorDuty` de C4 (§4.1.2.3–5), no una excepción
  por el texto `if 1`.
- **M2-6**: no hay selector. El `if 1` interior tiene continuación
  contaminada; su falso E1303@137 se anula por el mismo mecanismo de
  estado de resultado. El E1303@152 sí tiene continuación válida y
  permanece. El deber `q=[]` se cierra aparte con cabeza del testigo
  exterior; E0103@41 de C3 es prematuro (§4.1.2.2–5).
- **W0-4**: `r=[1]` y `Print([r,q])` fijan la cabeza I64 del elemento
  de `q=[]`. Al cerrar ese deber, `q=[[1<2]]` se compara con el contexto
  publicado y debe producir E0102@89. La ausencia de E0102 en C3 es
  una reserva de conflicto ligada al constructor que se perdió al
  resolverlo, no una lectura de selector. C4 conserva la reserva hasta
  completar la cabeza o hasta demostrar que no hay tipo serializable;
  nunca la inventa solo porque retiró E0103 (§4.1.2.1–2, §13.9).

Si la referencia ejecutable no logra cualquiera de esos ocho sitios con
el mecanismo general en dos ciclos, se deja **conocido por su propio
ID y salida**, pero no se etiqueta G1/G2. B debe validar la titularidad
de RS1, pues su control carece de constructor. Esa separación impide
que una retirada de E0103 encubra la falta de E1303/E0102.

| ID | Proyección | Falta en C3 | Extra en C3 | Causa asignada |
|---|---|---|---|---|
| M2-0 | yes | - | E1303@140 | BASE_SELECTOR_ELEMENT_CHAIN |
| M2-1 | yes | - | E1303@150 | BASE_SELECTOR_ELEMENT_CHAIN |
| M2-2 | yes | - | E1303@153 | BASE_SELECTOR_ELEMENT_CHAIN |
| M2-4 | yes | E1303@132 | E1303@122 | BASE_SELECTOR_ELEMENT_CHAIN |
| M2-6 | no | - | E1303@137 | M2_STATUS |
| M2-7 | yes | - | E1303@140, E1303@152 | BASE_SELECTOR_ELEMENT_CHAIN |
| M2-8 | yes | - | E1303@141 | BASE_SELECTOR_ELEMENT_CHAIN |
| M2-9 | yes | - | E1303@140 | BASE_SELECTOR_ELEMENT_CHAIN |
| RS1-0 | no | - | E1303@63 | RS1_STATUS |
| RS1-1 | no | - | E1303@73 | RS1_STATUS |
| RS1-2 | no | - | E1303@76 | RS1_STATUS |
| RS1-4 | no | - | E1303@63 | RS1_STATUS |
| RS1-5 | no | - | E1303@64 | RS1_STATUS |
| RS1-9 | no | - | E1303@63 | RS1_STATUS |
| W1-0 | yes | E1303@209 | E1303@167 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-1 | yes | E1303@219 | E1303@177 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-2 | yes | E1303@222 | E1303@180 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-3 | yes | - | E1303@199 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-4 | yes | E1303@148, E1303@210 | E1303@138, E1303@190 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-5 | yes | E1303@210 | E0102@217, E1303@200 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-7 | yes | E1303@212 | E1303@170 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-8 | yes | E1303@209 | E1303@167 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1-9 | yes | E1303@210 | E1303@168 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-0 | yes | E1303@209 | E1303@167 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-1 | yes | E1303@219 | E1303@177 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-2 | yes | E1303@222 | E1303@180 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-3 | yes | - | E1303@199 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-4 | yes | E1303@148, E1303@210 | E1303@138, E1303@190 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-5 | yes | E1303@210 | E1303@200 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-7 | yes | E1303@212 | E1303@170 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-8 | yes | E1303@209 | E1303@167 | BASE_SELECTOR_ELEMENT_CHAIN |
| W1a-9 | yes | E1303@210 | E1303@168 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-0 | yes | - | E0102@85 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-1 | yes | - | E0102@95 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-2 | yes | - | E0102@98 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-3 | yes | - | E0102@86 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-4 | yes | - | E1303@162 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-6 | yes | - | E0102@85 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-7 | yes | - | E0102@86 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-8 | yes | - | E0102@88 | BASE_SELECTOR_ELEMENT_CHAIN |
| W2-9 | yes | - | E0102@85 | BASE_SELECTOR_ELEMENT_CHAIN |
| W0-4 | no | E0102@89 | - | W0_CONSTRUCTOR_COMPLETION |
| F06-0 | yes | E0102@91, E1303@76 | E1303@83 | BASE_SELECTOR_ELEMENT_CHAIN |
| F06-1 | yes | E0102@101, E1303@86 | E1303@93 | BASE_SELECTOR_ELEMENT_CHAIN |
| F06-2 | yes | E0102@104, E1303@89 | E1303@96 | BASE_SELECTOR_ELEMENT_CHAIN |
| F06-4 | yes | E0102@94, E1303@79 | E1303@86 | BASE_SELECTOR_ELEMENT_CHAIN |
| F06-6 | yes | E0102@91, E1303@76 | E1303@83 | BASE_SELECTOR_ELEMENT_CHAIN |
| F06-7 | yes | E0102@90, E1303@75 | E1303@82 | BASE_SELECTOR_ELEMENT_CHAIN |
| F06-9 | yes | E0102@91, E1303@76 | E1303@83 | BASE_SELECTOR_ELEMENT_CHAIN |

## Invariante de seguridad y referencia ejecutable mínima

**I4 (obligatorio):** para toda fuente cuyo `main` rechaza, C4 puede
aceptarla solo si el oráculo la acepta. Si el oráculo no la modela, esa
aceptación no tiene respaldo y bloquea. La puerta cuenta por separado:
`main_rejected_candidate_accepted_oracle_rejected`,
`main_rejected_candidate_accepted_oracle_unmodeled` y
`main_rejected_candidate_accepted_oracle_accepted`. Los dos primeros
deben ser cero; el tercero es una mejora autorizada y se informa aparte.
El criterio duro de la continuación 83 se aplica a los diagnósticos
modelados por sitio: pérdida, alta falsa y retirada indebida, cada uno
igual a cero; las mejoras exigidas se cuentan aparte. La invariancia
ante `pad_*`, el cierre por ocurrencia y la conservación de las 24
fuentes exactas de C3 y cinco controles del contrato son controles
adicionales (§4.1.2.1–5, §13.9).

`c4_r39_audit.py` es la referencia ejecutable mínima **de evidencia**:
relee el contrato, deriva la tabla de sitios y confronta oráculo, main
y C3 sin cambiar producto. `c4_duty_reference.py` ejecuta el cierre de
deberes sobre hechos semánticos explícitos (ocurrencias, igualdades
compatibles, cabezas publicadas y asignaciones recursivas rechazadas):
9/9 proyecciones E0103 coinciden con el oráculo, incluidas las tres
variantes recursivas. No analiza fuente ni simula E1303/E0102; por eso
no constituye una implementación ni un PASS de C4.
`c4_safety_sweep.py` genera de forma
reproducible 30.000 fuentes con constructor, alias, condición,
proyección y asignación; añade las fuentes de B r39 de `b39-h` si están
disponibles, pregunta al oráculo por lotes y ejecuta ambos
binarios. La misma puerta se repetirá con el binario C4 tras validación
del diseño. El reporte incluye semilla, SHA del conjunto, SHA de
binarios, total modelado/no modelado y los tres contadores I4.
**La ejecución basal con C3 no demuestra I4 para un futuro C4.**
La ejecución basal bajo `heavy-lock` quedó en `c4-r39-safety.json`:
30.150 fuentes (30.000 generadas, 150 de B r39), semilla 391188,
SHA del conjunto `a53c7ea0…`; 27.332 modeladas y 2.818 no modeladas
por el oráculo. `main` rechazó 29.876; C3 aceptó **0** de ellas.
Por tanto los tres contadores I4 son 0/0/0 para la **base C3**, y no
hubo error duro del candidato. Los SHA de binario son `fa3ff906…`
(`main`) y `4ca72518…` (C3). El barrido incluye el contraejemplo
de aceptación indebida potencial de B r39; la propiedad se exigirá de
nuevo al primer binario C4. Ninguna fuente no modelada autoriza retirar
el último diagnóstico de un rechazo de `main`.
No hay código de producto C4 en esta revisión; no se puede afirmar
(a)=(b)=(c)=0 de una implementación aún inexistente. Para cada fila
de la referencia futura se permiten dos ciclos de regla general; el
tercero queda prohibido y los sitios residuales se declaran conocidos
con salida esperada/real. No se fusionan G1/G2 con C4.
