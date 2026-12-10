# F5-L07b c36 — estado de Sol (2026-12-09)

Rama `f5-b3b-l07b`. Base `634a82bd104e6819ac7f2e957c540cd70f025d85`; solución inicial `8f7bb96037c2864bc0e74da194ec091f4cd272a7`, extracción obligatoria del ayudante de pila `ced2ad11a9af74143f5df3286c4aca156646f7e1` (ambos publicados por fast-forward). No es un PASS de D/D'.

## Cambio y pruebas

- `src/check/types.rs`: el consumidor binario hereda la contaminación del tipo sintetizado por su operando izquierdo cuando el resultado es `Tainted`, incluso si la intrínseca no exportó su hecho. La regla vive en `inherit_failed_binary_operand`, ayudante `#[inline(never)]` exigido para toda rama nueva de `resume_non_match`. Esto elimina el `NX-E0103` derivado de `JoinArrays(a,[1+true])+1` y `Pop(edit a[1+true])+1`.
- `tests/f0005_l07b.rs`: matriz exacta intrínseca/gemelo en `+ - * / % == <`, llamada a izquierda y derecha y variable intermedia; comparación de código, subcausa y span primario. Regresión exacta de `d06` con dos `NX-E0102/type_mismatch` en `48:107` y `83:87`, y su gemelo en `189:244` y `220:224`.
- Puerta `sh scripts/validate.sh` en clon limpio de `8f7bb96`, rustc 1.99.1, perfil nextest `default`: exit 0; debug **2322/2322**, release **2324/2324**; `option_match126` y `result_match126` **5/5** a 65 KiB. SHA-256 del log: `46F60A5646013BA0290ACBDF2285EE2AFF5BC93434E58ECD030230A89A73FF06`.
- Puerta completa repetida en clon limpio de `ced2ad1`: exit 0; debug **2322/2322**, release **2324/2324**, y sondas de pila **5/5** cada una a 65 KiB. SHA-256 del log final: `8C97ABDFD323C32AEE140FFEECBBAF33565C498CECD1FCBBF66E26BC3DE3E406`.
- Medición `/MAP` en `ced2ad1` (rustc 1.99.1, perfil test con debuginfo): `drive` **22.352 B**, `resume_non_match` **33.368 B**, pareja **55.720 B**, margen **10.840 B** frente a 66.560 B. SHA-256 del ejecutable de medición `b7ae2ce33ce1c270d0124d6bcc9fb2c57a2da57e4477c51e4877f5178bc51f56`; del mapa `2c2b907f0237604a422563e917cfb794656a3e7c75a32b9243943a4e0bbe4682`.
- `scripts/objetivo.py` con el binario final: **15/29** programas objetivo que ejecutan.
- `f5_sweep` de la solución inicial, semilla 20261509, **15.000** entradas, perfil `f0-0005-b-v1`, `--jobs 4` solicitado pero limitado a **2 workers** por `runner.py`, debug/release y `check`/`run`: 0 pérdida neta, 0 diagnóstico perdido de base, 0 correcto→distinto sin explicar, 0 divergencia `check`/`run`, 0 divergencia debug/release, 0 `internal_error` nuevo; 10.168 iguales y 19.328 transiciones esperadas según el clasificador (las clases pueden solaparse). SHA-256 de `report.json`: `0EB13D39D534A44B62801F3F66CDE6F31405AE465E1D1127BAE9B705DEAECD4D`.
- Barrido final de `ced2ad1`: mismas 15.000 entradas (14.982 fuentes únicas), misma base `main` y perfil con SHA-256 de binarios y corpus verificados. Se reutilizaron solo las respuestas de main ya medidas y se ejecutaron `check`/`run` debug/release del candidato final para cada fuente única; el informe lo generó el clasificador versionado. **0 diferencias** entre los resultados del candidato inicial y final en las 14.982 fuentes únicas; 0 pérdida neta, 0 divergencias y 0 `internal_error` nuevos. SHA-256 del informe final `A25842AD63AEFA3474CB6EAB74EB32A974771B1AF632EE3DF59DACBCB26ADAB5`.

## Mutación aislada

- Quitar la nueva regla de consumidor de la solución inicial restauró exactamente el blob anterior `085fb774` de `types.rs`; MUERTO por `failed_array_intrinsic_results_do_not_create_binary_diagnostics` en suites completas debug y release. En `ced2ad1`, eliminar únicamente la llamada a `inherit_failed_binary_operand` también murió por ese test en ambas suites completas; nextest paró en el primer fallo. El aviso `dead_code` del ayudante en el mutante es esperado y no es el criterio de muerte.
- `d06`: cambiar solo `merge_child(state.parent_fact, visit, false)` por `true` en el cierre de `resume_array_intrinsic`; MUERTO por `nested_failed_match_intrinsic_keeps_independent_value_error` en suites completas debug y release tanto de la solución inicial como de `ced2ad1` (nextest paró en el primer fallo).
- Archivo mutado restaurado por SHA-256: solución inicial `178F32ADB64886F95E120F586EE2D9944AF86EB3DFDC7C13D1B97D24FF142604`; árbol final `4BF5A9189365F0A443743827D8433BA564F6422F83E3CE7F5429380819C5BB90`. Cada uno coincide con su hash previo a la mutación; clon de validación sin diff.

## Pendientes

- Identidad con main del binario final en los 226 programas `.n` con disparador, tres perfiles, `check`/`run`, debug/release: **2712 comparaciones, 0 diferencias**.
- `u12` y la laguna `Push(edit p,Len(Pop(edit a[1+true])))` permanecen en `Pending.md` [C] para revisión 2026-12-19, dueño coordinador. `u06` quedó resuelto por la misma regla y se anotó allí.
- Validación independiente D y D' pendiente; aprobación de fase reservada al propietario.
