# C3: igualdad privada por consumidor, revisión de B r28

Estado: diseño corregido para construir y medir en `i07c-rediseno-c3-ref`;
no acredita PASS ni cambia todavía la propiedad R9. Sustituye la propuesta
`I07c-C3-expected-provisional-r1.md`. Base de código P2a `7efead9`.

## Autoridad y límite de la fila ambigua

F0-0002 §4.1.2.4, cláusula 4: la referencia del Array sin contexto externo
solo se distribuye a las continuaciones del `if` posterior si su raíz ya
está determinada **al entrar en ese nodo**, con las aristas compatibles de
hermanos anteriores. Si está variable, se relaciona con el resultado
sintetizado. La precisión «Disponibilidad por nodo» de la misma sección
prohíbe rehacer esa decisión por una asignación posterior. El `Partial` de
una unión interior sí presta su primera continuación válida a la unión
exterior cuando aquella es su primera continuación; la cláusula 4 lo dice
expresamente.

`failed_nested_if_no_retroactive_index` tiene `q[x][0]` como primera
continuación. `q=[]` acredita la raíz Array de `q`, pero no la raíz Array
del **elemento** `q[x]` (bytes `[57,61)`) que sirve de base al segundo
selector. El ADR permite mantener el predicado `domain:array` en ese
operando y no determina, con los hechos dados, una única
relación de tipo para el `if` exterior. B r28 tampoco derivó la salida
congelada. Por D9, las cuatro invocaciones (debug/release × check/run)
conservarán la salida `main`; no son filas propias de C3 hasta que un
ejemplo válido e inválido cierre esa laguna en el ADR. No se trasladan a C4
ni C5. Esta decisión requiere actualizar juntos el clasificador, R9 y sus
SHA antes de publicar la referencia.

## Mecanismo y orden

1. Cada consumidor Array y cada unión poseen un `ConsumerId`/`JoinRecord`.
   El primer testigo válido conserva su `OccurrenceId`, tipo de entrada,
   `ReadContext`/epoch, ordinal y origen de fuente. La raíz libre se
   determina por la hoja de ese tipo de entrada, no por la forma AST
   (`Index`, `if`) ni por el operando siguiente. Al procesar cada hermano
   se consultan además las aristas compatibles **ya comprometidas por los
   hermanos anteriores de ese mismo consumidor**. Si ellas determinaron
   la raíz, se distribuye el contexto al siguiente `if` (E3/E4).
2. Si la raíz del testigo sigue libre, la expectativa provisional pertenece
   solo a la igualdad del consumidor. El `if` operando resuelve primero sus
   propias continuaciones válidas, errores independientes y primera
   incompatibilidad. Luego se relaciona el resultado con la expectativa
   provisional. Ni `pending`, ni `expr_vars`, ni un deber `Constructor`
   nuevo representan esta expectativa. E1/E2 prueban que el mecanismo no
   puede depender de `Expr::Index`. E6 exige separación entre consumidores
   que leen la misma hoja.
3. Cada intento usa el journal de primera escritura de C1/C2. `Rejected`
   revierte las escrituras de ese intento, sin borrar igualdades compatibles
   de otros hijos. `Waiting` conserva el activador con el enum existente;
   C3 no introduce `Suspended`. ID de igualdad, cuota y orden de reserva
   son idénticos en planificación y comprobación final. El diagnóstico
   provisional toma siempre el `OriginRecord` del testigo fuente, nunca
   `concrete(hoja).origin` ni el RHS de una asignación posterior.
4. Una primera continuación contaminada no es testigo: la siguiente con
   evidencia válida establece el `JoinRecord` (M2). El error interno de la
   primera se conserva y no abre un deber de constructor ni una referencia
   falsa. Si una unión interna falla y es primera continuación de una
   unión exterior, su `Partial` aporta el primer testigo válido a esa unión
   exterior; E5 exige las dos NX-E1303 independientes.
5. Cuando una referencia compuesta se aplana hacia un `if` posterior, cada
   hoja conserva el `OriginRecord` de la primera referencia exterior. W1 y
   W1a exigen que la NX-E1303 `[199,200)` relacione `[85,149)`, no
   `[167,172)`. No dependen de una asignación posterior, de C4 ni de C5.
   Las igualdades compuestas rechazadas son atómicas y las compatibles de
   los hijos independientes sobreviven.

## Pasos y discriminadores obligatorios

P3a: referencia privada por consumidor y distribución decidida al entrar
en cada hermano. RC1, ST1, las cuatro invocaciones de
`deferred_operand_origin_before_assignment`, E1–E4, E6 y E7. P3b:
`ResultStatus` de primera continuación contaminada y préstamo de `Partial`
solo a la unión exterior cuyo primer hijo lo produjo; M2 y E5. P4:
procedencia aplanada y atomicidad compuesta; W1/W1a. P5: adaptación a
`match` según R6, sin alterar su unión de brazos. Cada paso cambia código
solo tras fijar su regresión; se publican commits separados y cifras de
`owned_rows_gate.py --commit C3` antes/después. La referencia propia será
24/24 dirigidas, 5/5 matriz, 9/9 congeladas si la reclasificación D9 de
las cuatro invocaciones deja intactos esos tres denominadores; en otro
caso se publica el denominador recalculado y la lista nominal de IDs.

Contraejemplos de B r28: E1 alias de `s[0]` da E1303 `[60,64)`;
E2 testigo `if` da E1303 `[77,81)`; E3 `[s[0],1,(if …)]` da E0102
`[54,58)` y origen `[26,30)`; E4 `[[s[0]],(if …)]` da E0102
`[57,61)` y origen `[26,32)`; E5 `Partial` anidado da dos E1303
`[66,70)`/`[77,81)` y origen `[46,70)`; E6 dos consumidores da solo la
E1303 del primero; E7 condición inválida da E0102 `[35,36)` y E1303
`[49,53)`. Sus fuentes completas están en `b-informe-28.md` de B y deben
entrar como datos versionados con esperados transcritos del ADR antes del
primer cambio de producto. El control válido de RC1 no emite diagnóstico.

Tras **cada subpaso**: repros de 130 y 198 bytes, 63 defectos y 20
`conserve_main` de S4b, E1–E7, owned C3 y censo D12 de 1.000 fuentes
únicas contra C2. Cualquier defecto nuevo detiene el paso para reducirlo
y corregir la causa antes del siguiente. Después: gate release de 20
corpus/151.188 filas con `--previous` C2, fuzz variado ≥60.000 únicos y
fuzz de B ≥15.000, D14, identidad no propia contra C2, `validate.sh`
debug/release, pila `/MAP` y verificador R9. Solo la ejecución completa
acredita el cierre.

## Trazabilidad de las ocho condiciones de B

1. Hoja de `ReadContext`, no patrón AST: mecanismo 1 y E1/E2/E4.
2. Aristas de hermanos anteriores: mecanismo 1 y E3.
3. Origen del testigo: mecanismo 3, RC1/ST1/W1/W1a.
4. Sin `pending`, `expr_vars` ni `Constructor` ajenos: mecanismo 2.
5. `Partial` presta a su unión exterior primera: mecanismo 4 y E5.
6. Sin `Suspended`, IDs/cuota iguales en ambas pasadas: mecanismo 3.
7. M2 y W1/W1a son pasos explícitos: mecanismos 4–5 y P3b/P4.
8. Fila `failed_nested…` conserva `main` por D9; guardas tras cada paso.
