# C3a M2, observación de la continuación 64 (en validación)

Base: `i07c-rediseno-c3-ref` 35c9b22, código P2a 7efead9, `types.rs` blob
`8f8fd32b7bb751d288adbe5cfce4528c272dfd46`. El JSON ajeno
`c2-r25-trace-3.json` no se modificó. No hay PASS ni referencia C3.

La puerta basal v16 `owned_rows_gate.py --commit C3` con el binario P2a release
`d51d3818e8bada002bd60f29e661ab693950921fe5dc2f95f0f9a3d436e476c9`
da 22 dirigidas, cinco de matriz, ocho congeladas y seis fallos de fila,
correspondientes a tres IDs: M2, W1 y W1a (cada uno duplicado en la batería
congelada). Los primarios de W1/W1a ya coinciden; el E1303 `[199,200)`
relaciona `[167,172)` y debe relacionar `[85,149)`. El gate de 36 casos
perfil/fuente de C3 da cero fallos en release; el caso D9 se coteja en salida
completa con `main`. No se ha medido debug para ese gate.

En M2, P2a emite E0103 `[41,43)`, E0102 `[81,82)`, E0103 `[131,132)`
y E1303 `[155,158)`. El ADR pide E0102 `[81,82)` y E1303
`[131,132)`/`[155,158)`. Una traza local de `JoinRecord` mostró que
el `if` con condición `1` deja su primer resultado ausente, y que el
`if` posterior une `q[0]` y `q` con raíces diferidas. Esa igualdad
entra al camino de constructor recursivo y produce los E0103 prematuros.
Marcar `FailedJoin` en el `if` contaminado conservó exactamente los seis
fallos de fila; el experimento y la instrumentación se revirtieron antes
del commit. La corrección M2 debe evitar que la unión de continuaciones
ausentes publique ese ciclo y debe atribuir el desacuerdo al sitio de `q`.

La ejecución anterior no constituye el paso M2: faltan implementación,
regresión, E1–E7, mínimos 130/198 B, semillas S4b 63+20 y D12 1.000.
Por el orden D15, W1/W1a y las puertas de cierre esperan a M2. Los
programas reducidos restantes de P3b4/P3b6 también siguen pendientes.
