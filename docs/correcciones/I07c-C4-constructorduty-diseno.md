# I07c C4 — ConstructorDuty, diseño de referencia para B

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

La comparación **íntegra de las 90 fuentes** con el binario C3 reducido
`de17a3d4…` está en `c4-c3-reference-probe.json`. Los 212 diagnósticos
del oráculo son C obligatorios; no hay D opcionales en este conjunto.
En código+primario, C3 coincide en 24/90 fuentes; con subcausa, tipos y
relaciones coincide íntegramente en **18/90**, y hay 58 sitios comunes
con campos distintos. Además acumula 51 sitios exigidos ausentes y 70
extras. Desglose `sitios exactos / ausentes /
extras` por fila: M2 2/1/10; RS1 4/0/6; W1 1/9/11; W1a 1/9/10;
SB 3/7/0; W2 1/10/9; atomic_78 5/0/5; W0 4/1/5; F06 3/14/14.
Entre los sitios ausentes hay 17 E0103, 26 E1303 y 8 E0102. Este censo
es **basal**, no una mejora de C4. Los E1303 y las proyecciones de
M2/W1/W1a/W2/F06 que exijan la cadena G1/G2 se declaran conocidos por
sitio; C4 solo puede reclamar los deltas cuya causa sea el cierre de un
deber propio de constructor. B debe validar esa clasificación antes de
que C implemente; no se finge que una E0103 retirada resuelve la salida
completa de una fila mixta.

## Puerta de aceptación propuesta para B

Comparar las 90 fuentes contra el oráculo íntegro, además de los positivos
de cada transformación y los controles de `main` donde el oráculo deje
alguna obligación opcional. Para cada fila, dos ciclos como máximo: si no
se obtiene (a) pérdida = (b) alta falsa = (c) retirada indebida = 0 con
una regla general, se declara conocida con fuente y salida esperada/real;
las mejoras se cuentan aparte. C4 no implementa G1/G2/G3/G4 y no debe
absorber sus repros; las dependencias se etiquetan conocidas. Tras PASS
del diseño por B, C podrá implementar el dominio y ejecutar 852, 20
corpus, filas propias R9, diferencial debug/release y `check`/`run`,
cuota, pila, fuzz y puerta completa. Esta propuesta no autoriza código
antes del veredicto de B.
