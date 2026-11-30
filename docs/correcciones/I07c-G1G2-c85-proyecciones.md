# I07c G1+G2, continuación 85: dependencia de proyecciones (sin PASS)

Base R1 `f78289d`; oráculo normativo: `docs/adr/F0-0002-second-slice.md`
§§4.1.2.2, 4.1.2.4–5, 11.1 y 13.9. Los sitios siguientes se derivan de las
restricciones en orden de visita; las salidas completas para las fuentes
congeladas se contrastan con `scripts/i07c_rd_oracle.py`. Un resultado de
unión fallido no presta su tipo a su padre; la restricción compatible de una
hoja hermana sí puede completar un elemento pendiente.

## Repro reducido de 164 bytes

Fuente SHA-256 `8f757a0661d4485d691ae0b4cdd8d616b140491e6ca02d317cf47eeb02570bc3`,
congelada en `c3-g1g2-c84-reduced.json`. `q=[]` establece `Array<α>`;
`s=[]` establece `Array<β>`. Cada lectura `q[0]`/`s[0]` nombra el **elemento**
de su base, mientras `q`, `s` y `[q]` nombran constructores distintos. Las
igualdades de las dos uniones interiores no son intercambiables: la primera
compara `1` con `s`, la siguiente compara la proyección `s[0]` con `ar`;
la segunda expresión compara `q[0]` con el resultado de la unión `s`/`[q]`.
La asignación `q=ar` completa `α=I64` y no puede validar una igualdad
rechazada ni cambiar su sitio. En orden fuente, las incompatibilidades
independientes son E1303 `s` `[79,80)` (`I64`/`Array<I64>`), E1303 `ar`
`[98,100)` (`I64`/`Array<I64>`), E1303 `[q]` `[152,155)`
(`Array<I64>`/`Array<Array<Array<I64>>>`) y E0102 `ar` `[160,162)`
(`Array<Array<I64>>`/`Array<I64>`). Los orígenes esperados respectivos son
`[72,73)`, `[62,80)`, `[124,128)` y `[145,146)`. La lectura `s` en
`[145,146)` no adquiere una reserva E1303: depende del resultado ya fallido
de su unión consumidora. El ensayo c84 la denunció y consumió indebidamente
la reserva propia de `[q]`.

## Ocho fuentes adicionales, elegidas del universo 852

Los identificadores apuntan a las fuentes y SHA congelados en
`ifjoinrecord-r2-v2-adjudication.json` y `c3-r2-extra-members.json`. Los
cuatro últimos también pertenecen a los 17 contraejemplos de B. La columna
de salida enumera **todos** los sitios causales exigidos, en orden; los
tipos y relaciones completos constan en el oráculo y se comprueban como
registros, no se deducen de la salida del candidato.

| Fuente | Derivación causal de la proyección y la unión | Salida exigida |
|---|---|---|
| `b-projections-2026112401:14` | `s[0]` mantiene la arista al elemento de `s=[]`, pero ninguna igualdad válida determina los elementos de `q`, `r` o `s`; `s=r;r=s` relaciona pendientes sin elegir un tipo. La unión `true`/`q`/`ar` no autoriza concretar el elemento de la proyección por una rama incompatible. | E0103 `[52,54)`, `[61,63)`, `[70,72)`; ninguna E1303 serializable. |
| `b-projections-2026112401:624` | `r[0]` y `q[0]` son lecturas de elementos distintos. `[q,r]` relaciona constructores; la unión de `q[0]`/`true` y la de `s`/`[r]` conservan dueños separados. Solo el constructor `s=[]` queda irresuelto; una lectura de `q[0]` no lo completa por semejanza de forma. | E0103 `[70,72)`; ninguna E1303 adicional. |
| `b-projections-2026112401:809` | La unión `r[0]`/`r[0]` conserva una única arista de elemento. En la unión posterior, `[q,r]` es la primera referencia y `q` contradice su profundidad en `[148,149)`; `r=[[ar]]` completa la cadena válida de `r`, sin validar ese conflicto. Las asignaciones `s=q` y `r=s` comparan sus RHS contra tipos ya fijados. | E1303 `[148,149)` (`Array<Array<Array<Array<I64>>>>`/`Array<Array<Array<I64>>>`); E0102 `[185,186)` y `[198,199)`. |
| `b-projections-2026112401:1231` | `q[0]` conserva la arista al elemento de `q=[]`; `q=ar` fija ese elemento en `I64`. La unión `r`/`ar` y la lectura anterior no fijan el elemento de `r=[]`: la incompatibilidad de la unión envolvente no publica esa relación. | E0103 `[61,63)` para `r`; ninguna E1303 serializable. |
| `b-projections-2026112401:1967` | Las dos ocurrencias `q[0]` comparten la variable de elemento sin compartir reserva. Las comparaciones válidas fijan su hoja a `Bool`; `q` sigue siendo Array y la unión interior que compara su constructor con el testigo `Bool` tiene su propio primer conflicto. La unión posterior con `r` tiene otro dueño; `q=r` relaciona pendientes sin convertir los conflictos anteriores en testigos. | E0103 `[70,72)`; E1303 `[135,136)` y `[189,190)`, ambas `Bool`/`Array<Bool>`. |
| `b-projections-2026112401:1222` | `r[0]` en las dos ramas relaciona el mismo elemento de `r`. `s[0]` es otra cadena. `[q]` pertenece a la unión interior cuyo testigo procede del Array anidado, de modo que `true` `[184,188)` es su primer conflicto propio. `r=[true]`, `r=q` y `q=[[1<2]]` no sustituyen el prefijo compatible. | E1303 `[184,188)` (`Array<Array<Array<Bool>>>`/`Bool`); E0102 `[207,211)` y `[215,216)`. |
| `b-projections-t5-2026112402:265` | `r[0]` y `s[0]` conservan bases y selectores separados; las condiciones `q` y `1` fallan Bool pero no anulan la comparación independiente de sus ramas. `[q]` y `ar` son hojas de la unión más interna y su primer conflicto serializable queda en `ar` `[198,200)`. Las tres asignaciones finales se comprueban con las cadenas fijadas, sin copiar la reserva de la unión. | E0102 `[99,100)`, `[128,129)`; E1303 `[198,200)` (`Array<Array<Bool>>`/`Array<I64>`); E0102 `[206,207)`, `[210,211)`. |
| `b-projections-t5-2026112402:1801` | `s[0]` y `r[0]` retienen sendas aristas; `[q,1]` rechaza su `1` pero mantiene la igualdad compatible del primer elemento. La condición `ar` falla Bool; las ramas de su propia unión conservan comparación independiente. En la otra unión `[q,r]` aporta la referencia Array triple y `1` es el primer incompatible. `s=r` no traslada el primario. | E0102 `[109,110)` y `[134,136)`; E1303 `[183,184)` (`Array<Array<Array<I64>>>`/`I64`). |

## Regla del libro propuesta

Al posponer una igualdad se captura `(owner, EqualityId, causa FactId,
ordinal, destino, left/right, origen)` y, para **cada operando proyectado**,
una cadena inmutable de pasos `(base component, selector FactId, item
component, validez de base, validez de selector, epoch)`. Un campo conserva
análogamente el componente de su base y el campo seleccionado. El destino
es el componente nombrado **entonces**, nunca una raíz reconstruida a partir
del tipo final de la expresión. La cadena existe también cuando ambos
operandos son pendientes.

En el cierre, se resuelve cada cadena desde su base capturada y se aplica la
igualdad al `item component`/campo capturado solo cuando cada base satisface
su constructor y cada selector es válido. Se publica cada igualdad compatible
una vez en orden de §4.1.2.1; una igualdad incompatible se rechaza
atómicamente y conserva su propia reserva. Una causa que dependa del resultado
rechazado de una unión hija no puede reservar conflicto en el padre. Una
condición fallida no invalida las comparaciones independientes de las ramas
de esa misma unión. La E0103/E0113 consume la reserva únicamente si es la
obligación **de la misma causa** que sigue irresuelta al cierre. El límite de
un E1303 por unión sin contexto externo se adjudica por dueño y ordinal, no
por span, nombre, código diagnóstico o iteración del mapa (§§4.1.2.2,
4.1.2.4–5, 13.9).

Cada cadena y cada igualdad se cobran una sola vez; un cierre por cuota
conserva solo el prefijo convergido (§11.1). El parche c84 todavía captura
`Type` de la hoja en `finish_if_join_record` y pierde esta cadena; se usa
solamente como punto de partida experimental y no como implementación de
esta regla.
