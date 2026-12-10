# F5-L07b c36 — estado de Sol (2026-12-09)

Rama `f5-b3b-l07b`. Base `634a82bd104e6819ac7f2e957c540cd70f025d85`; producto publicado por fast-forward en `8f7bb96037c2864bc0e74da194ec091f4cd272a7` (árbol `eb1fd69fed794b1e38195ea268eb060b5dc8b917`). No es un PASS de D/D'.

## Cambio y pruebas

- `src/check/types.rs`: el consumidor binario hereda la contaminación del tipo sintetizado por su operando izquierdo cuando el resultado es `Tainted`, incluso si la intrínseca no exportó su hecho. Esto elimina el `NX-E0103` derivado de `JoinArrays(a,[1+true])+1` y `Pop(edit a[1+true])+1`.
- `tests/f0005_l07b.rs`: matriz exacta intrínseca/gemelo en `+ - * / % == <`, llamada a izquierda y derecha y variable intermedia; comparación de código, subcausa y span primario. Regresión exacta de `d06` con dos `NX-E0102/type_mismatch` en `48:107` y `83:87`, y su gemelo en `189:244` y `220:224`.
- Puerta `sh scripts/validate.sh` en clon limpio de `8f7bb96`, rustc 1.99.1, perfil nextest `default`: exit 0; debug **2322/2322**, release **2324/2324**; `option_match126` y `result_match126` **5/5** a 65 KiB. SHA-256 del log: `46F60A5646013BA0290ACBDF2285EE2AFF5BC93434E58ECD030230A89A73FF06`.
- `scripts/objetivo.py`: **15/29** programas objetivo que ejecutan.
- `f5_sweep`, semilla 20261509, **15.000** programas, perfil `f0-0005-b-v1`, cuatro workers, debug/release y `check`/`run`: 0 pérdida neta, 0 diagnóstico perdido de base, 0 correcto→distinto sin explicar, 0 divergencia `check`/`run`, 0 divergencia debug/release, 0 `internal_error` nuevo; 10.168 iguales y 19.328 transiciones esperadas según el clasificador (las clases pueden solaparse). SHA-256 de `report.json`: `0EB13D39D534A44B62801F3F66CDE6F31405AE465E1D1127BAE9B705DEAECD4D`.

## Mutación aislada

- Quitar la nueva regla de consumidor restaura exactamente el blob anterior `085fb774` de `types.rs`; MUERTO por `failed_array_intrinsic_results_do_not_create_binary_diagnostics` en suites completas debug y release (nextest paró en el primer fallo).
- `d06`: cambiar solo `merge_child(state.parent_fact, visit, false)` por `true` en el cierre de `resume_array_intrinsic`; MUERTO por `nested_failed_match_intrinsic_keeps_independent_value_error` en suites completas debug y release (nextest paró en el primer fallo).
- Archivo mutado restaurado; SHA-256 del archivo de trabajo `178F32ADB64886F95E120F586EE2D9944AF86EB3DFDC7C13D1B97D24FF142604`, igual al registrado antes de ambas mutaciones; clon limpio sin diff.

## Pendientes

- Identidad con main en los 226 programas `.n` con disparador, tres perfiles, `check`/`run`, debug/release: **2712 comparaciones, 0 diferencias**.
- `u12` y la laguna `Push(edit p,Len(Pop(edit a[1+true])))` permanecen en `Pending.md` [C] para revisión 2026-12-19, dueño coordinador. `u06` quedó resuelto por la misma regla y se anotó allí.
- Validación independiente D y D' pendiente; aprobación de fase reservada al propietario.
