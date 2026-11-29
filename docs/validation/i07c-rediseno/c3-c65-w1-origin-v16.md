# C3a W1/W1a: origen del primer `if` ausente (en validación)

Base P2a: `7efead9`, binario release SHA-256
`d51d3818e8bada002bd60f29e661ab693950921fe5dc2f95f0f9a3d436e476c9`.
La propiedad D13 tras trasladar M2 a C4 es 21/74, 5/45, 7/13.

La traza de W1a muestra que la primera continuación de la unión `[74,202)`,
el `if` `[85,149)`, no produce tipo tras su error interno. La segunda
continuación `[157,201)` usa `[r,s]` `[167,172)` como ancla y transmite ese
sitio a la unión de `q[0]` con `r` `[179,200)`. El E1303 `[199,200)` conserva
código, tipos y primario, pero relaciona `[167,172)` cuando el ADR exige
`[85,149)`. La misma diferencia aparece en W1 con asignación y sin ella.

El cambio captura el origen del primer `if` ausente para el consumidor `if`
del segundo brazo, por `ConsumerId` y ordinal cero durante planificación.
El segundo consumidor conserva su propio tipo; solo el origen de la relación
exterior se hereda. Una versión inicial propagaba también el origen de un
primer operando escalar fallido y alteraba RS2; se descartó. La captura
actual exige que ambas continuaciones sean `if` y que la primera no tenga
testigo tipado. `component_has_concrete` sigue presente.

Medición de este subpaso: W1 y W1a relacionan `[85,149)` en E1303
`[199,200)`; RS2 recupera la salida P2a; discriminadores C3 36/36,
D12 corto 1.000/1.000 fuentes únicas, 1.000 salidas idénticas a C2,
incluidas las semillas 63+20 de S4b. Los mínimos 130/198 B conservan
la salida P2a en ocho invocaciones; el gate de 130 B aún falla su esperado
ADR basal (E0102 en lugar de E1303). B r28: 32 invocaciones, 24 fallos
preexistentes en P2a; E1–E7 no se cierran aquí.

La puerta propia C3 sigue con cuatro fallos de fila, W1 y W1a duplicados
en dirigidas/congeladas. Aunque el origen `[199,200)` ya es correcto, el
E1303 `[209,212)` conserva tipo esperado `Array^3<I64>` y el ADR exige
`Array^4<I64>`. Un experimento que devolvía el `Deferred` del primer brazo
en la unión fallida suprimió ese E1303; se revirtió. Falta atomicidad
compuesta del tipo y cierre completo. Este commit es un subpaso en
validación, no una referencia C3 ni PASS.
