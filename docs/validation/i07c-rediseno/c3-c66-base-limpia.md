# C3: bisección de la base P1a/P2a (continuación 66, sin PASS)

La fuente, perfil `f0-0002-b-v2`, SHA y salida proyectada de cada testigo
están en `c3-c66-baseline-bisect.json` (SHA-256
`7322f57abca22527de1e084b7a84f5b12c6d4ce882a697f7822ff2f290a53b80`).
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
`afe04e4283038213c88c4279fb0c59069c2a7f72c82f01a74492615f9c453a7f`)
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
