# F5-L06b C11 — en validación

- Inicio 2026-12-14: clon nuevo `D:/nexo-work/sol-l06b-c11` desde `origin/f5-b3b-l06b@ea19cf25357bb38bc8d13e18e497139287edabf5`; comparación `origin/main@61eb1395a2ffc85711f1977067732586c1558005`. Árbol limpio tras completar checkout.
- Reproducción dirigida: los tres programas de D/D' r5, con binarios `D:/nexo-work/target-d-l06br5-{main,gate}/debug/nexo.exe`, `check --profile f0-0005-b-v1 --format json`: main rc 1 NX-E0103; candidato rc 2 `driver_error/internal_error`. Aún no hay arreglo ni PASS de validadores.
- Etapa actual: estudiar `finish_let`, `moved_source_variable`, la planificación de formas y el lowering del índice. Pendientes: producto, regresiones, arnés, sensibilidad, barridos y puertas finales.

## Etapa 1 — causa y arreglo inicial (2026-12-14)
- `finish_let` podía dejar `move b` sin tipo al copiar solamente la forma Array conocida; el consumidor posterior infería el elemento de la raíz `a`, de modo que no quedaba error de tipos y el lowering fallaba con `binding value flow` o `for iterable type`. Trazas temporales retiradas del árbol de producto.
- El chequeador registra aristas de transferencia dirigidas, iterandos diferidos y movimientos cuyo flujo requiere tipo concreto. Si un flujo requerido sigue sin resolver, emite NX-E0103 antes del lowering. El alias de `for` no incorpora restricciones de un binding ya consumido. La aceptación unaria de un elemento diferido exige que los pasos intermedios requeridos estén resueltos.
- Tres repros de r5: `check --profile f0-0005-b-v1 --format json`, rc 1 NX-E0103 con subcausa null y primarios [52,56), [54,58) y [16,18), iguales a main; un `move` con `-a[0]` conserva NX-E0202/definitely_consumed.
- Matriz dirigida propia de 90 programas (`D:/nexo-work/tmp/l06bc11-grid.py`, resultados `l06bc11-grid.json`): cero errores internos nuevos y cero aceptación nueva sin `for`. Algunos errores internos preexistentes de main con binario/argumento/closure pasan a NX-E0103; se documentarán en el barrido final.
- `cargo nextest run --locked --offline --profile default --retries 0 -E 'test(f0005_l06b)'` bajo heavy-lock, JOBS=4: 27/27; incluye dos pruebas nuevas con diagnósticos exactos y gemelos positivos. `git diff --check` y `cargo fmt --all` sin fallos. Suite registrada por `tests/suite.rs` existente. Puerta completa y validadores independientes pendientes.
