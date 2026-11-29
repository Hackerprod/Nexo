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

Punto de interacción que se debe trazar tras S4: `array_accept` añade la hoja
al conjunto `pending`; `array_finish` construye un Array provisional y registra
una obligación de constructor para su primer hijo. El E0103 extra del mínimo
de 130 B podría nacer en este cierre, mientras que la corrección de RC1/ST1
necesita la expectativa que llega al `if`. La hipótesis se comprueba
comparando S4a/S4b y trazando el propietario del E0103; la proximidad en el
código no autoriza todavía a reasignar filas a C4.

Esta tabla es el protocolo previo a la medición; no declara PASS ni referencia
C3 terminada.

El informe corto de P3a clasifica 63/63 defectos completos por nuevos falsos
positivos frente al oráculo (38 con uno, 25 con dos); 17 de esos 63 tenían
distancia cero en `main` y pasan a distancia 2 o 4. Este dato obliga a
identificar el propietario de cada nueva reserva antes de aceptar una mejora
local de distancia. Las 20 filas `conserve_main` carecen de oráculo completo.

Inspección de la ruta C2: `InferenceGraph::finish_equality` publica componentes,
rellena `Completion.solutions` de registros Waiting anteriores y retira los
terminales; no reejecuta el consumidor `array_accept` ni el `if` que leyó la
hoja. Una clasificación RC1/ST1 que dependa de volver a entrar en ese
consumidor deberá demostrar la activación por ordinal de C5. La alternativa
C3 es llevar una igualdad propia de `JoinRecord` hasta el mismo cierre sin
publicar un constructor ajeno; aún no está demostrada.

Enmienda R9 necesaria si cambia propietario: el verificador actual compara las
45 filas históricas `c3-secuencia-v15d-filas.json` con `gates['commits']`
actuales y fija [24,5,9] para el reporte v15d. Al reasignar filas, estas
aserciones deben distinguir la versión histórica v15d de la propiedad v16;
no se reescribe el manifiesto histórico ni se silencia una discrepancia.
