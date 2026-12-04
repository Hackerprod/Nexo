# I07c P0 — informe del intento de reapertura

**Veredicto C: DESCARTADO en la puerta previa de Tanda 1; la viabilidad técnica del diseño queda NO EVALUADA.** No hay código de producto, referencia ejecutable ni PASS. Base `origin/main` `978e138`; rama de trabajo `i07c-p0-ref`. El diseño propuesto está en `I07c-P0-diseno.md`. El motivo de parada es reproducible: el árbitro obligatorio `scripts/i07c_rd_oracle.py` (blob `d6fa0fa`) devuelve `sintaxis fuera del subconjunto: esperaba ']' vi 'and'` para C1–C5, con `unmodeled:["parser"]`. Su parser tampoco modela escritura indexada ni intrínsecos de L07b. Modificar el árbitro o sustituirlo por un positivo parecido violaría el requisito de 100 % de coincidencia *antes* de implementar; por eso no se abrió Tanda 2 ni Tanda 3. Los casos modelables de la derivación coinciden 10/10 en código y primario. La evidencia literal, con fuentes y salidas, está en `I07c-P0-oracle-preflight.json`.

| Conjunto y criterio fijado | Medición | Estado |
|---|---:|---|
| 5 canarios de proyección → NX-E0102 | 0/5 arbitrables por el oráculo; 5/5 `unmodeled` | NO EVALUADO |
| L07b D4, D5, Pop/Push, R1 | 0 fuentes ejecutadas; fuera del subconjunto del árbitro | NO EVALUADO |
| 852 fuentes: pérdida / alta falsa / retirada indebida = 0 | 5 fuentes de control derivadas: 5/5 oráculo; sin candidato para el gate de 852 | NO EVALUADO |
| 20 corpus, 151.188 filas | sin candidato ejecutable | NO EVALUADO |
| 209 pruebas de zona y `validate.sh` debug/release | sin cambio en `src/` ni tests; puerta de producto no ejecutada | NO EVALUADO |
| TYPES 65 KiB 5/5 y margen ≥ +1.000 B | sin nuevo binario | NO EVALUADO |
| D1–D3, 17 de B y 12 residuales de 852 | 0 cambios medibles; la referencia no se creó | NO EVALUADO |
| D14 lecturas N=8.000 ≤ 1,10 × main | sin nuevo binario | NO EVALUADO |
| `scripts/f5_sweep`, base main | sin binario candidato; clasificador diferencial no ejecutado | NO EVALUADO |

Los cinco controles simples de proyección S1–S5 coinciden 5/5 con el oráculo; las cinco fuentes congeladas de las 852 coinciden 5/5. Eso valida solo las derivaciones modeladas. Para reabrir P0 hace falta una **decisión previa** sobre cómo arbitrar literalmente `and`/`or`/`not`, escritura indexada y los flujos L07b, conservando un oráculo independiente, versionado y revisado por B. El diseño y sus invariantes pueden someterse a B ahora; cualquier referencia en `src/` debe esperar esa decisión y la coincidencia completa de Tanda 1. F4 permanece fuera del alcance por ser un defecto de `Binary` sin proyección.
