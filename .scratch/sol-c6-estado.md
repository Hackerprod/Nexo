# F5-L06b — estado de Sol c6 (2026-12-10)

Rama `f5-b3b-l06b`; clon nuevo `D:/nexo-work/sol-l06b-c6` desde `a091164966a69c21c7178205501a15132ad19539`; base de comparación `origin/main@61eb1395a2ffc85711f1977067732586c1558005`.

## En curso

- D r2 informó dos `internal_error` nuevos (captura de alias diferido por closure y llamada a closure como iterando), además de supervivientes n13/n14 con programa distinguidor. D' r2 apareció durante este ciclo y señaló un tercer `internal_error`: iterando diferido seguido de `-`/`not` que lo concreta como escalar.
- `types.rs` conserva `Known.variable` en la captura, registra el `for` Array por el tipo comprobado en `prepare_for_type`, conserva el tipo del iterando en `inferred.expressions` y comprueba al cierre que un iterando diferido no se concrete como escalar. `lower.rs` devuelve la barrera L08 tras los diagnósticos de lowering y efectos, antes de verificar IR que la capacidad pendiente no ejecutará. Regresiones exactas en `f0005_l06b.rs`; ejes nuevos en `f5_sweep/gen.py`.
- `cargo fmt`, `git diff --check` y `python -B -m scripts.f5_sweep.selftest` terminaron con exit 0. La prueba dirigida `f0005_l06b` terminó 17/17 en debug, incluyendo B1, B2, D' F2, n13/n14 y los dos repros [C-1]. No equivale a puerta completa.
- Los 320 casos del ciclo 2 son históricos: D y D' r1 adjudicaron las cuatro firmas con gemelos. `HANDOFF.md` y `RECOVERY.md` conservan el texto histórico y lo contextualizan. `git diff origin/main -- RECOVERY.md HANDOFF.md Pending.md` no elimina líneas de contenido.

Faltan: mutación, suites completas, barrido de al menos 15.000 fuentes, identidad 226×3×2, puerta completa en clon limpio, `/MAP`, commit y push fast forward. Ningún veredicto de D o D' se afirma.
