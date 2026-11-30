# I07c C3 — IfJoinRecord r7, propuesta P3–P5 para B r34

Estado: propuesta de A, sin PASS. R1 es `128a544`; R2 no está publicado.
Esta revisión sustituye las definiciones operativas de r6 §§«Registro»–«Vista
D5», mantiene los esperados de D21/P1 y no autoriza implementar R3/R4 antes
de la revisión de B. Autoridad: F0-0002 §§4.1.2.2–6 y 13.9, D-REF, R6-final
D5/D6/D9/D17, decisión D21 y contraejemplos de B r33.

## P3: instante único de la vista D5

La vista que consume `branch_accept` se **fija antes** de esa llamada. Ningún
bit que haya intervenido en el empalme se recalcula al cierre de función.
La expresión «obligación pendiente tras el cierre» de r6 era contradictoria y
queda retirada. `close_function` solo resuelve reservas y diagnósticos; no
reproyecta D5. En R3, sin G3, la vista de una ocurrencia que dependa de un
resultado futuro usa el bit `legacy` medido por R1. En R4, G3 publica en el
journal de esa ocurrencia los resultados de las hojas y del empalme **antes**
de `branch_accept`. Entonces se puede usar la siguiente regla, sin inspección
de índice, fuente ni span:

```text
own_join_blocks_branch(r) = existe EqualityId del dueño r cuyo estado
    sea Waiting y cuya dependencia pueda cambiar el testigo del brazo
    que branch_accept está por aceptar.
F(r) = 1 si own_join_blocks_branch(r); 0 si todas las igualdades propias
    están Satisfied o Refuted con reserva materializable; legacy si el
    journal no permite decidirlo en ese instante.
```

Un conflicto `Refuted` con E1303 reservado es un resultado decidido, no una
obligación `Waiting`. La obligación de constructor es distinta de la de
empalme y puede seguir viva con `F=0`. Para 62, 69, 71 y 72, G3 debe dejar
en la traza del journal las comparaciones de hojas y el conflicto de empalme
como `Refuted`/reservado antes de `branch_accept`; la obligación de
constructor no cuenta como Join. Esa es la derivación estructural propuesta
de F=0. Si la traza muestra un Join `Waiting` capaz de cambiar el testigo,
la predicción F=0 queda refutada: R4 vuelve a A/B; no se añade una excepción
para esas cuatro filas. El auditor de R3 conserva sus bits legacy y su salida
completa; el auditor de R4 exige F=0 y los cuatro JSON de P1.

| Fila | Comparación propia decidida antes del empalme | Hecho que no es Join propio pendiente |
|---:|---|---|
| 62 | la hoja D-REF se coteja con la referencia y reserva E1303@201 | E0103@111 es constructor; E1303@232 pertenece al empalme `match` |
| 69 | la primera hoja del `else if` conserva su comparación, E1303@185 | E1303@223 es del empalme `match` posterior |
| 71 | la hoja `[r]` no reemplaza la reserva E1303@198 | E0103@93/@111 son constructores; E1303@231 es de `match` |
| 72 | las hojas incompatibles reservan E1303@226/@261 con tipos determinados | E0102@282/@312/@320 son errores propios; E1303@302 es de `match` |

La separación por `owner` de esas comparaciones es una obligación de la
traza de R4. La tabla no autoriza inferir F=0 de los números de fila.

La selección `legacy` es permanente únicamente cuando dos resultados
admisibles del journal antes de `branch_accept` proyectan salidas distintas
y el ADR no resuelve cuál se admite (D9, en particular 67). Se registra el
par de estados y su efecto sobre el JSON, no una lista de filas. D21 decide
58/60/70/73 como deltas D18; ninguna de ellas recibe ruta legacy para
conservar un diagnóstico de main contrario al oráculo.

## P4: identidades y predicados comprobables

`owner=(ConsumerId,OccurrenceId)` identifica una unión `if` por consumidor
y ocurrencia AST. `ordinal` es la posición de la hoja en el aplanado de
fuente, contando hojas visitadas aunque una resulte inválida. `entry_epoch`
es la generación del componente de inferencia capturada al entrar en el
`if`; nunca se toma del reloj después de visitar una hoja. La clave lógica
de cada comparación es `equality_id(owner,ordinal,entry_epoch)`; el reloj
físico puede proporcionar un entero, pero debe haber un mapa biyectivo entre
clave lógica y entero. Una visita repetida consulta la misma entrada:
no vuelve a cargar cuota ni a publicar una segunda igualdad. R1 guardó solo
el último entero tras cada llamada; R2 puede guardar todos los enteros del
intervalo como evidencia temporal, pero G3 debe convertirlos en claves
lógicas al crear la agenda. `compatible_equalities` contiene las claves de
**todas** las comparaciones propias satisfechas, también las posteriores a
un rechazo; `:46` comprueba esta propiedad.

`determined(T)` significa que el tipo externo tiene constructor y todos sus
argumentos de tipo concretos, sin `Deferred`, `Tainted`, `Never` ni dominio
de unión sin resolver. Una forma parcial puede propagar restricciones,
pero no basta para rechazar una hoja por expectativa externa. La primera
hoja normal se coteja con un externo determinado antes de convertirse en
referencia (B1/B2). Una hoja con error propio no aporta un testigo sano.

`reserve_first(r,e)` opera sobre una igualdad propia `Refuted` que todavía
no tiene diagnóstico emitido. Si la reserva es `Unreserved`, guarda
`EqualityId`, `OriginFact`, sitio primario, tipos aún diferidos y orden de
visita; pasa a `Reserved`. Si ya existe reserva, conserva la primera y
registra conflictos posteriores con su propio dueño cuando corresponda.
`Waiting` no consume la reserva: queda en la agenda de reactivación. Una
igualdad posterior compatible se publica aun si la reserva previa existe.
La reserva vive hasta `close_function`, incluida la fila 52. Una reserva
consumida no se emite de nuevo.

`own_E0103_consumes_it(r)` es verdadero solo si el constructor no resuelto
que produjo un NX-E0103 propio pertenece al componente de la igualdad
reservada y su `OriginFact` es el mismo deber causal. Se compara identidad
de obligación/componente, no coincidencia de span. El NX-E0103 debe estar
materializado en la lista de salida al decidir; una mera posibilidad no
consume E1303. `:29` exige que la otra unión real conserve su E1303.

`conflict_is_real_and_serializable(r)` exige conjuntamente: la igualdad
reservada sigue `Refuted` al punto fijo, ambos operandos tienen evidencia
normal independiente y tipos finales determinados, el rechazo no procede
solo de la expectativa externa o de un error propio de la hoja, y
`own_E0103_consumes_it(r)` es falso. El `OriginFact` guardado reconstruye
el primario y las relaciones; si falta evidencia para esos campos se
conserva `Waiting`/se devuelve a A/B, no se inventa un diagnóstico. La
emisión usa `record_error` una sola vez, en orden normativo 13.9.

`is_first_of_else_if(leaf,r)` se calcula del camino AST: la hoja es la
primera continuación normal de un `Else::If` aplanado bajo el dueño `r`,
después de que este ya eligió la identidad de la referencia, aunque su tipo
siga pendiente. No depende de que sea la primera
hoja del `if` hijo ni del texto fuente. Esa hoja se compara con la
referencia y, si existe un ancla de un brazo anterior, con esa ancla una
vez. Además, `is_first_in_anchored_arm(leaf,match)` identifica por camino
AST la primera hoja normal del `if` que es valor de un brazo de `match`
posterior a un brazo con ancla. G4 compara esa hoja una vez con el ancla
del brazo anterior, aunque no sea `Else::If`. En la familia M1
(`Some=>ar, None=>(if p then 1 else true)`), la hoja `1` del brazo 2
se coteja con el ancla del brazo 1 antes de `true`; el
repro original de B conserva E1303@181 y la reconstrucción de P1,
E1303@125. El ancla tiene dueño `(match,arm,OccurrenceId)`;
un `if` hijo no la copia como ancla propia. Esto cierra P4 sin declarar un
delta D9 para M1.

Una hoja puede ser `Rejected` por expectativa externa **o por ancla propia**.
Si todas las hojas normales han sido rechazadas por cualquiera de esas dos
causas, el resultado es `Rejected`; no presta testigo al padre. Si queda
una hoja admitida y un error propio/de hijo/de unión, es `Partial`. Si no
queda hoja normal independiente, es `Absent`. Solo una hoja admitida sin
error es `Valid`. CE-c debe seguir prestando el primer testigo parcial y
mantener dos E1303 de dos dueños distintos.

## P5: batería generada y límites

La batería `docs/validation/i07c-rediseno/ifjoinrecord-r7-battery.json`
congela siete fuentes, SHA y esperados. El generador
`build_ifjoinrecord_r7_battery.py` toma los controles congelados M1 (if en
brazo 2), 78 (en ambos) y M6 reconstruido (tres referencias dentro de
match), y genera el producto cartesiano de dos primeras hojas por dos
referencias pendientes en `else if` (cuatro programas). El oráculo de
`if` aislado es `i07c_rd_oracle.py`; el empalme `match` usa los esperados
de F0-0002 §4.1.2.4–6 y D5 transcritos en D6/P1, incluidos tipos,
relaciones y span. Ninguna salida del compilador candidato crea esperados.
El auditor debe cotejar la salida
completa debug/release y `check`/`run`, además de los bits D5, con el
generador y el JSON congelado. M1 y M6 son controles obligatorios: M1
conserva main; el M6 reconstruido de P1 cambia solo en G3.

El caso generado `else-if-pending-1-r` (SHA fuente `f79113e0…`) revela
un delta de R2 omitido en P1: R1 emite E0103@47 y E1303@93; el oráculo
independiente exige solo E0103@47 y el candidato local de R2 lo cumple.
Por tanto, P1 necesita revisión y nuevo cotejo del barrido antes de que
R2 pueda publicarse. Los otros tres `else if` generados conservan R1.

Las closures y los bucles están **fuera de la cobertura normativa de esta
revisión**. Para una closure, `close_function` significa el cierre de su
cuerpo, con dueño y agenda independientes; no se permite que una reserva
de la función exterior cruce esa frontera sin un ADR que decida captura y
orden de eventos. En bucles falta fijar si una igualdad de una iteración
puede completar la reserva de otra. Un candidato que cambie su salida en
el barrido de R2–R5 se detiene y vuelve a A/B con repro; no se declara
correcto por analogía. También permanecen no cubiertos: primera
continuación bloque/grupo, condición fallida con `if` anidado, igualdad
recursiva indirecta y frontera de cuota hasta sus respectivos repros.

Deuda instrumental de R1: `scripts/i07c_c0_span_audit.py` incorporó un
`span_key` revisado; la identidad de ocurrencia del auditor debe migrar a
`OccurrenceId` antes de usarlo como prueba de D5 en R3/R4. Un span puede
coincidir para dos ocurrencias distintas y no sustituye a `(ConsumerId,
OccurrenceId)`. Esta migración no cambia la salida del lenguaje.

## Puertas y retorno

R2 no se publica con deltas fuera de P1. R3 proyecta D5 sin cambiar los
103 JSON completos; R4 exige las 22 filas D21 y conserva main exacto en
las otras 81. G4 conserva M1. Cada commit pasa el gate del propio commit,
corpus y fuzz, cuota, D14, `validate.sh`, /MAP y R9 en el entorno acordado.
Un delta nuevo sin oráculo vuelve a A/B antes de modificar producto.
