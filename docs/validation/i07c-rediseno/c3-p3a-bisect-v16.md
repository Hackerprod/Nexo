# C3 P3a: bisección causal por operación (en construcción)

Base ejecutable P2a: `7efead97fecbe8c07e3c6c2ad6b222ffda7bfa1c`.
El parche rechazado está congelado en `c3-p3a-rejected.patch`. Se mide cada
prefijo sobre P2a, con el mismo binario `main`, el mismo binario C2 y los
mismos 1.000 programas de `c3_short_census.py`. Cada salida se compara además
con las 63 semillas que P3a clasificó como defecto completo, las 20 sin
oráculo completo y los 38 pares de discriminadores. Un prefijo con nuevo
defecto no entra en el C3 mínimo.

| Prefijo | Operación mecánica añadida | Predicción comprobable antes de compilar |
|---|---|---|
| S1 | Capturar el hijo Array de cada componente del `ReadContext` de entrada | Solo datos privados; 0 salidas cambiadas. |
| S2 | Resolver la hoja de una proyección desde esa captura, sin publicarla | Solo consulta privada; 0 salidas cambiadas. |
| S3 | Elegir esa hoja cuando el siguiente operando del literal es `if` | Solo transporte local; 0 salidas cambiadas. |
| S4a | Abrir la ruta de pendiente si existe la hoja de entrada, conservando todavía el ID histórico | Aísla el cambio de control; puede adelantar el retorno del literal. |
| S4b | Sustituir el ID histórico por la hoja de entrada en esa ruta | Reproduce P3a; RC1/ST1 pueden mejorar y D12 puede empeorar. |

S1–S4b aíslan el primer cambio observable. La distribución del esperado, la
retención provisional y el cierre ya existen en `array_accept`; si S4a o S4b
introducen defectos, se bisecan esas operaciones antes de atribuirlos a replay
o `ConstructorDuty`. Un resultado 0 en S1–S3
no prueba que sus datos sean suficientes: la primera prueba causal es S4.

Las reasignaciones entre C3/C4/C5 requieren por fila un programa, las firmas
completas de `main`, C2 y cada prefijo, la traza de la obligación que falta y
el mecanismo específico que la satisface. Hasta entonces R9 conserva la
propiedad actual y `verify_r9_contract.py` debe permanecer verde.

Esta tabla es el protocolo previo a la medición; no declara PASS ni referencia
C3 terminada.
