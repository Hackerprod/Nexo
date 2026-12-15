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

## Repeticiones aisladas (2026-12-14, 1 worker, heavy-lock, tope 20 min por mutante)
M00355, M00250 (f5corer2) y M00294, M00236 (f5core): INCONCLUSO por agotar el tope de 20 min del lock (filas en results-f5corer2-aislado.jsonl y results-f5core-aislado.jsonl). No es evidencia de no terminacion: el timeout de suite es 1500 s por perfil, mayor que el tope, asi que el tope no permitia veredicto. M00291 y M00192 ya tenian veredicto MUERTO en results-f5core.jsonl y no se repitieron.
Deuda: M00355, M00250, M00294, M00236, revision 2026-12-19 en un hueco sin otras sesiones pesadas o con excepcion de lock autorizada por el orquestador; sin ampliar el timeout sin consulta.

## Repeticion aislada sobre origin/main 7736e61 (2026-12-15, poblacion derivada f5corer3)
Tras F5-L06b el blob de lower.rs cambio (dfb57ea2...). Las anclas de M00355, M00250, M00294 y M00236 aparecen una sola vez e identicas en 7736e61 (linea desplazada ~92); poblacion population-f5corer3.json (SHA-256 3ba18a8d...), campo `rebased`. Un mutante por lock (excepcion 35 min), 4 jobs/threads, targets en D:.
Resultado: los cuatro INCONCLUSO por timeout de la suite en debug a 1500 s (results-f5corer3-aislado.jsonl: 1500,3 / 1501,4 / 1500,6 / 1500,5 s), ya sin que interviniera el tope de lock. Es la segunda repeticion aislada con el mismo resultado en cada uno, lo que apunta a no terminacion del mutante (patron `break`/`drop_assignment`/`drop_state` en lower.rs), pero no se declara MUERTO por no terminacion sin comprobar que la suite base termina en el mismo entorno, ni se amplia el timeout sin consulta.
Deuda con fecha: revision 2026-12-19; propuesta: comprobar suite base en el mismo entorno y localizar el test colgado con `scripts/hang-stack.py` en una ejecucion dirigida.
