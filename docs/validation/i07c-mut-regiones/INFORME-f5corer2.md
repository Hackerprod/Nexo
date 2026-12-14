# f5corer2: informe final (EN VALIDACION, no PASS)

Poblacion derivada de f5core rebasada sobre lower.rs (blob f87baad4...) y lower_match.rs: 95 mutantes (population-f5corer2.json, SHA-256 en .sha256).

| Veredicto | N |
|---|---|
| MUERTO | 76 |
| NO COMPILA | 16 |
| INCONCLUSO (M00355, M00250: timeout; ver tambien results-f5corer2-inconclusos.jsonl y -memoria.jsonl) | 2 |
| NO APLICABLE (M00071) | 1 |
| SUPERVIVIENTE | 0 |

- M00071 (lower.rs:1685, drop_state): el literal rebasado ya no existe en lower.rs de origin/main (453c18a); `replace_nth` falla con "ancla ausente". No es un resultado de la suite; el rebase fn-changed-or-shifted no localizo la region reescrita. Las tandas anteriores devolvian "0 of 1" por esto.
- Pendiente: repetir aislados (1 worker) M00355 y M00250 y los INCONCLUSO de la primera pasada de f5core (M00294, M00291, M00236, M00192; M00018 ya documentado).
- SHA-256 de results-f5corer2.jsonl: 1512bc4872438edf380e0e25f5125ddff82a0dc3da5bd739173c6b2aaa04b1c4 (95 filas).
