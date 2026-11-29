# C3 D6: el `if` aislado ya discrepa del ADR (continuación 67, sin PASS)

El auditor `c3_d6_audit.py` ejecutó las 103 fuentes de `r8-match-main.json`
con `main` release SHA-256 `585880cdec018073f72a93b32945b64c2daee6d759e789d0d04c8890aa6ea680`
y C2 release SHA-256 `883328a6d7b9e87f8af453c71b30642b06f6f425af95e3c0b12432c9354d399f`.
Comprobó la fuente y el JSON completo congelado de `main` para las 15 D6:
C2=ADR 0/15, conservación 88/88 idéntica a `main`, exteriores 7/7
idénticos. Resultado reproducible en `c3-c67-d6-base.json`.

El auditor `c3_d6_isolated.py` ejecutó los 15 `standalone_if_source` de
`r13-match-d6.json` y comparó código, subcausa, primario, tipos y relaciones
con `standalone_if_adr` de la misma fila. `main` y C2 dan JSON completo
idéntico en **15/15**; ambos discrepan del esperado ADR en **15/15**.
`c3-c67-d6-isolated.json` conserva cada salida y esperado. La segunda
compilación de C2 procede del mismo blob Git `src/check/types.rs`
`39b2af8fc3ed9902e2c5accc578067324724fac3` y su binario tiene SHA-256
`e92dc2807f92f843bcdbcbff4aed973b6677c9cad6fc529a7cf11fa0223247fa`.

| Síntoma del `if` aislado | Índices D6 | Ruta que debe investigarse |
| --- | --- | --- |
| Diagnóstico adicional (9) | 5, 7, 37, 59, 67, 69, 72, 78, 102 | `if_after_first`/`if_finish_join`: ancla, fallo previo y unión diferida; finalización de pendientes. |
| Diagnóstico ausente (3) | 57, 65, 79 | `if_finish_join`: conservación de la continuación válida y publicación de obligaciones diferidas. |
| Código o primario distinto (3) | 62, 68, 71 | `branch_accept` y `if_finish_join`: testigo de rama, procedencia y sitio del primer conflicto. |

La tabla clasifica **síntomas reproducibles**, no adjudica aún una causa
única a cada fila. La salida completa de `match` añade para algunas filas
una unión posterior de brazos o una asignación (`additional_cause` y
`additional_match_join_or_later_completion` en el oráculo D6). Por ello no
se puede atribuir toda la diferencia de `match` a la unión de brazos ni
declarar que el algoritmo general vigente de `if` ya satisface esas 15 filas.

Experimento local descartado: suprimir el ancla del contexto enviado al
`if` desde `match_advance::BranchAction::Value`, dejando intacta la unión
final de brazos. Resultado: D6 **0/15**, conservación **86/88** (cambian
índices 30 y 35), exteriores **7/7**. Se restauró el código exactamente al
blob de C2 y se revalidó 0/15, 88/88, 7/7. No se confirmó ese cambio ni
se ejecutó la puerta global para él: la puerta D5 dirigida ya falló.

**Decisión de diseño pendiente.** R6-D6 exige primero corregir el algoritmo
general de unión de `if` conforme al ADR, tanto aislado como en un brazo,
y luego preservar la unión D5 de brazos y las 88 salidas. Un mero desvío
de contexto a la ruta general actual no cumple el contrato. El cambio
necesita una propuesta causal por las tres clases anteriores, con
regresiones aisladas y una medición D12 que demuestre que no altera las
otras filas. D9 no se invoca: las 15 expectativas están fijadas. Hasta
esa revisión no existe referencia C3 ni PASS.
