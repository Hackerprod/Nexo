# F5-L06b — estado de Sol c6 (2026-12-10)

Rama `f5-b3b-l06b`; clon nuevo `D:/nexo-work/sol-l06b-c6` desde `a091164966a69c21c7178205501a15132ad19539`; base de comparación `origin/main@61eb1395a2ffc85711f1977067732586c1558005`.

## En curso

- D r2 informó dos `internal_error` nuevos (captura de alias diferido por closure y llamada a closure como iterando), además de supervivientes n13/n14 con programa distinguidor. D' r2 apareció durante este ciclo y señaló un tercer `internal_error`: iterando diferido seguido de `-`/`not` que lo concreta como escalar.
- `types.rs` conserva `Known.variable` en la captura, registra el `for` Array por el tipo comprobado en `prepare_for_type`, conserva el tipo del iterando en `inferred.expressions` y comprueba al cierre que un iterando diferido no se concrete como escalar. `lower.rs` devuelve la barrera L08 tras los diagnósticos de lowering y efectos, antes de verificar IR que la capacidad pendiente no ejecutará. Regresiones exactas en `f0005_l06b.rs`; ejes nuevos en `f5_sweep/gen.py`.
- `cargo fmt`, `git diff --check` y `python -B -m scripts.f5_sweep.selftest` terminaron con exit 0. La prueba dirigida `f0005_l06b` terminó 19/19 en debug, incluyendo B1, B2, D' F2, n13/n14, captura con once cuerpos y alias después de una escritura previa.
- La primera suite completa debug del commit `c8b79fe` falló en `i07c_structural_invariants::c0_span_key_audit_is_line_independent_and_rejects_unreviewed_uses` tras 1.899 pruebas pasadas; 441 quedaron sin ejecutar. La causa fue el nuevo sitio `span_key(iterable.span())`, que alimenta `InferredTypes.expressions`; el inventario congelado no se alteró. Se añadió el sitio a los usos adicionales revisados en `scripts/i07c_c0_span_audit.py`: self-test exit 0 y auditoría 240 sitios +5 revisados. Falta repetir la suite completa; el fallo anterior no cuenta como puerta verde.
- La segunda suite completa debug del commit `515aa77` encontró `j06_j09_validation::copied_and_moved_fields_keep_source_mutability`: `copy` de `Option<I64>` cambió de E0105 a E0201 porque la captura tomaba la variable incluso cuando el tipo ya estaba resuelto. `closure_begin` ahora prefiere el tipo concreto y usa la variable solo para el tipo pendiente. El test J06 aislado y las 19 regresiones de L06b pasan. La segunda suite tampoco cuenta como puerta verde.
- Los 320 casos del ciclo 2 son históricos: D y D' r1 adjudicaron las cuatro firmas con gemelos. `HANDOFF.md` y `RECOVERY.md` conservan el texto histórico y lo contextualizan. `git diff origin/main -- RECOVERY.md HANDOFF.md Pending.md` no elimina líneas de contenido.

Faltan: mutación, suites completas, barrido de al menos 15.000 fuentes, identidad 226×3×2, puerta completa en clon limpio, `/MAP`, commit y push fast forward. Ningún veredicto de D o D' se afirma.
