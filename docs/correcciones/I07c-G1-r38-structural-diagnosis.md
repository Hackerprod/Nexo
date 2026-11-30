# I07c G1: la reserva necesita la unión completa al cierre (sin PASS)

## Regla normativa

**Una NX-E0103 es dueña legítima del sitio reservado para NX-E1303 solo si la
obligación del constructor de esa misma causa continúa sin solución finita
después de aplicar, en orden fuente, todas las igualdades compatibles de las
continuaciones propias y de los usos posteriores de la función.** F0-0002
§4.1.2.2 exige acumular igualdades compatibles, comprobar el constructor al
cierre y omitir E1303 únicamente si ese componente emite E0103 causal;
§4.1.2.4 exige aplanar las continuaciones anidadas y §4.1.2.5 conserva sus
obligaciones internas aun con condición fallida. Una E0103 ya emitida no es
evidencia de que la obligación siga abierta.

## Reproducción de r37

`c3-r2-r38-counterparts.json` congela D1 (133 B), D2 (126 B) y D3 (152 B) y
los tres sitios E1303 que main y el oráculo exigen. El comprobador
`check_c3_r38_counterparts.py` usa el oráculo independiente y un binario real.
Con la semántica de `cf0bcd2`, los tres sitios faltan. El binario debug
instrumentado localmente reprodujo exactamente los mismos diagnósticos; la
instrumentación se retiró del árbol.

La inspección del registro final y de las igualdades en espera mostró el mismo
fallo estructural en las tres fuentes:

| Caso | Causa pendiente / reserva | Continuación compatible que falta en el grafo | Estado final observado |
|---|---|---|---|
| D1 | raíz Array 1 / `[106,111)` | `[1]` en la unión que contiene el `if` con condición fallida | el registro interior conserva `Deferred(2)` y `anchor_pending_cause=1`; el exterior solo conserva `Bool` como `reference` y no publica igualdad con `[1]` |
| D2 | raíz Array 1 / `[69,70)` | `[1]` en la segunda unidad, tras la continuación `1` incompatible | la unión exterior conserva `Deferred(2)` pero la interior devuelve `I64`; la hoja `[1]` ya no llega como igualdad compatible a esa raíz |
| D3 | raíz Array 1 / `[143,148)` | `n: Array<I64>` en la primera unidad | `if 1 then n else w` no publica la igualdad entre `Array<I64>` y `Deferred(2)` cuando el contexto exterior y la condición fallan |

En D1, el cierre aún tiene igualdades en espera `(I64, Deferred(2))` y
`(Bool, Deferred(2))`, pero ninguna con `Array<I64>`. En D3 la raíz 1 tiene
`array_child=Some(0)` y ningún tipo concreto. Por tanto el predicado actual
`own_e0103_consumes_it` ve una E0103 que el modelo previo generó, aunque
la igualdad compatible requerida por el ADR nunca se incorporó al registro.

## Consecuencia para el diseño

La reparación debe conservar **cada continuación válida** y su igualdad
causal en el registro de unión, incluso si falla la condición o una
continuación hermana. El cierre aplica esas igualdades compatibles en orden
fuente al componente compartido antes de decidir la propiedad de E0103 y la
reserva E1303. La referencia única `reference`, el bit
`anchor_pending_cause`, las igualdades efectivamente publicadas y el
`read_plan` actuales no bastan: ninguna de esas estructuras contiene la
igualdad con `[1]` de D1/D2 ni con `n` de D3. Un filtro adicional sobre
spans, nombres o presencia de otra hoja sería una cuarta excepción sin
completitud causal.

No se mutó el producto. Quedan pendientes la implementación del libro de
continuaciones, los barridos exhaustivo y de mutaciones, la auditoría de 852,
la muestra 5 y todas las puertas. G1 sigue FALLA; R1/H1 de `c3-ref` permanece
intacto. No se remite esta rama a B como candidata aprobable.
