# I07c G1 r38 — parada por interacción con G2 (sin PASS)

El diseño previo está en `I07c-G1-r38-libro-continuaciones.md` (commits `0bcb48b` y `e09905e`). La implementación G1 aislada se detiene por la condición expresa del coordinador: aplicar el libro al grafo cambia la propiedad y cardinalidad de reservas G2. No se modifica R1 ni se conserva código de producto del ensayo.

## Reproducción y causa

`c3-r2-r38-counterparts.json` fija D1–D3. El ensayo `c3-r2-r38-rejected-replay.patch` registró hojas válidas de cada `if`, incluso las de hijos fallidos, y reprodujo sus igualdades faltantes antes del drenaje final. Compiló con `cargo check` y `cargo build --release` bajo `heavy-lock`; el binario de ensayo fue SHA-256 `f3ae08e89a9d937c94261f835b8a11585d2067ef66d5036eadd0e7545afb666d`. `c3-r2-r38-rejected-replay.json` conserva fuente SHA-256, oráculo independiente y salida CLI real por caso.

El ensayo recuperó los tres sitios E1303 exigidos, pero añadió **ocho E1303 que el oráculo prohíbe**: D1 `[99,100)`, `[118,121)`, `[128,129)`; D2 `[62,63)`, `[119,122)`; D3 `[65,66)`, `[72,73)`, `[136,137)`. Por ejemplo, D1 debe tener solo E0102 `[38,39)`, E0102 `[92,93)` y E1303 `[106,111)`; la reproducción añade tres E1303. Esto es un defecto reproducible de núcleo, no un hueco de cobertura ni una variación de campos I.

La causa comprobada es que `Checker::function` drena los `PendingDeferredJoin` y materializa sus conflictos antes de `resolve_if_join_reservations` (`src/check/types.rs`, bloques del drenaje y cierre). Reproducir igualdades compatibles completa componentes, pero también vuelve serializables conflictos de continuaciones contaminadas o hermanas: el mecanismo vigente de G2 no conserva por consumidor cuál reserva es propia y cuál consecuencia ya denunciada. El ADR F0-0002 §4.1.2.4 exige **una sola** E1303 por unión sin contexto externo y §4.1.2.5 retira diagnósticos derivados de resultados fallidos; el diseño R4 de C3, apartado «`diagnostic_reservation`», exige que la reserva pertenezca a la ocurrencia consumidora, no al bit `FailedJoin` del hijo. Corregir los ocho sitios mediante filtros de span o de presencia de E0103 sería otra excepción G1 y violaría la regla estructural aceptada.

## Decisión y estado

Para continuar hace falta diseñar y validar juntos el libro y la adjudicación G2 en el drenaje, con `EqualityId`, consumidor y causa de cada conflicto, y volver a derivar las transiciones G3/G4/D5 pertinentes antes de tocar código. Esta es una interacción semántica con otra clase expresamente excluida del encargo de continuación 80: **PARADA**. La rama candidata conserva R2 `ec1788e` más los dos commits documentales de diseño; `src/check/types.rs` se restauró a su blob de HEAD y el binario release de `D:/nexo-work/target-sol` se recompiló desde ese árbol. D1–D3, barridos 300.000/100.000, censo 852, muestra 5, puerta completa, D14, cuota y /MAP quedan **NO EVALUADOS para una corrección aceptable**; el ensayo rechazado no fundamenta PASS.
