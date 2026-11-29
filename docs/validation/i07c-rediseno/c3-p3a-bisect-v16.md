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

## Medición de los prefijos sobre P2a

Cada prefijo se compiló en release desde su commit, con `CARGO_TARGET_DIR`
propio en D:, cuatro workers y `heavy-lock.py`. `owned_rows_gate.py` ejecutó
24/5/9 filas, `c2_discriminator_gate.py` los 38 pares y
`c3_short_census.py` las mismas 1.000 fuentes únicas (200 condiciones `if`
inválidas). La columna «D12» enumera `same / improvement /
complete_defect / conserve_main` respecto de C2; un `complete_defect` o
`conserve_main` nuevo impide integrar el prefijo.

| Prefijo / commit | Owned conforme (dirigidas / matriz / congeladas) | Discriminadores fallidos | D12 (1.000) | Miembros defectuosos de P3a que reaparecen |
|---|---:|---:|---:|---:|
| P2a `7efead9` | 19/24 · 5/5 · 5/9 | 8/38 | 1000 / 0 / 0 / 0 | 0 |
| S1 `c4e1bea` | 19/24 · 5/5 · 5/9 | 8/38 | 1000 / 0 / 0 / 0 | 0 |
| S2 `cb0fab4` | 19/24 · 5/5 · 5/9 | 8/38 | 1000 / 0 / 0 / 0 | 0 |
| S3 `7f3a587` | 19/24 · 5/5 · 5/9 | 8/38 | 1000 / 0 / 0 / 0 | 0 |
| S4a `02ea6d9` | 21/24 · 5/5 · 6/9 | 44/38 aserciones | 874 / 47 / 59 / 20 | 45/63, y 14 nuevos |
| S4b `d89670a` | 21/24 · 5/5 · 6/9 | 36/38 aserciones | 877 / 40 / 63 / 20 | 63/63 |

Los fallos de discriminador son **aserciones**, no pares distintos: una
invocación puede fallar por diagnóstico y relación a la vez. S4a incluye 12
invocaciones con exit 2 / `driver_error.internal_error`; S4b no las conserva.
S4a y S4b igualan el oráculo completo de RC1 y ST1, incluidos tipos y
relaciones. Los otros tres IDs únicos que aún fallan son
`M2_partial_witness_chain`, `W1_atomic_compound` y
`W1a_without_later_assignment`. S4a introduce 59 defectos completos aunque
arregle RC1/ST1; S4b reproduce byte por byte las 123 filas cambiadas y las
listas de fallos del P3a rechazado. Por tanto, la primera operación insegura
es **abrir la ruta de pendiente** de `array_accept` (S4a); sustituir el ID
modifica las familias, pero no las origina.

Los reportes completos versionados `c3-p3a-s{1,2,3,4a,4b}-{short,owned,disc,audit}-v16.json`
contienen SHA-256 de cada ejecutable y del runner. Las dos firmas RC1/ST1
completas están en `c3-p3a-s4{a,b}-rc-st-full-v16.json`. El censo original
de P3a está en `c3-p3a-rejected-short-v16.json`: el reporte original Windows
con CRLF tenía SHA-256 `0c0dcf9936e254d77cad241738e668f91523f3e9d1000f4da706f9a1a6e73fae`;
el blob Git normalizado a LF tiene SHA-256
`94236e97e75b3c6dd8ff697f409f20f569ebed3afb4f62b4757aeb39b0ce87ab`.
El C3 mínimo vuelve en `03939b3` al blob de código
P2a `8f8fd32b7bb751d288adbe5cfce4528c272dfd46`: 0 defectos en D12
corto y ningún cambio de los miembros de las 63/20 familias. La igualdad
del blob demuestra que las mediciones P2a son aplicables al código mínimo;
las puertas finales y las reasignaciones permanecen sin evaluar.

## Hipótesis S5: expectativa solo de testigo estable al entrar

S4a reabre `pending` para el primer elemento proyectado y crea obligaciones
de constructor ajenas. S5 conserva S1/S2 como consulta privada, pero deja
`array_accept` intacto. Al construir el contexto de un operando posterior de
un mismo Array, no distribuye como `expected` el tipo de un primer testigo
proyectado que estaba libre en su `ReadContext` de entrada y solo se concretó
después. El operando posterior resuelve su propia unión y el Array compara el
resultado solamente si esa unión queda válida. La guarda se basa en el estado
capturado del testigo, no en la forma sintáctica del operando posterior. Debe
probar RC1/ST1 completos, M2/W1/W1a, 38 pares, las 63/20 semillas y 1.000
fuentes. Un defecto nuevo descarta S5; no se añade una excepción por fuente.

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

## Resultado S5 y decisión con la traza disponible

S5 queda descartado. RC1 y ST1 coinciden en todos los campos del oráculo,
pero las 1.000 fuentes dan 812 `same`, 92 `improvement`, **64
`complete_defect`** y **32 `conserve_main`**; 28 aserciones de discriminador
fallan. De los 63 defectos de P3a, 25 reaparecen y nacen 39 semillas
defectuosas distintas. `c3-s5-rejected.patch.gz` contiene el diff exacto y
reproduce el ensayo sobre el
blob P2a; `c3-s5-{short,owned,disc,audit,rc-st-full}-v16.json` conserva
salidas y SHA. El código volvió al blob P2a antes de publicar estos resultados.

`c3-p3a-dependency-v16.json` ejecuta cuatro binarios (main, P2a, S4a y S4b)
en ocho variantes. Con la asignación posterior, RC1 cambia de E0102 en P2a
a E1303 en S4a/S4b; ST1 cambia de tres E0102 a un E1303. Sin la asignación
o al moverla antes de la lectura, la firma es distinta. En W1a, sin ninguna
asignación posterior, P2a y S4a/S4b conservan el mismo error de tipo y origen
de E1303 `[199,200)` y `[209,212)`. M2 conserva sus E0103 prematuros en
todos los prefijos.

La traza instrumental reproducible está en `c3-p3a-trace-v16.json`, con el
parche exacto `c3-p3a-trace-instrument-v16.patch` aplicado temporalmente a
P2a; sus seis salidas JSON son idénticas a P2a sin instrumentar. RC1 registra
**0** `Completion`; ST1 registra **2**, ambas durante planificación y antes
de la última visita `planning=false`. M2 y W1a registran **0**. Esto **no
prueba** que RC1/ST1 requieran replay C5: RC1 ni siquiera activa
`Completion`, y ST1 llega a la comprobación final después de completar en
planificación. Tampoco asigna M2/W1a a C5. La causa de S4a está en abrir la
ruta de pendiente del Array sin una igualdad y un deber de constructor del
mismo propietario; S5 prueba que retirar toda distribución provisional no
resuelve el aislamiento.

Con esta evidencia, las cinco filas únicas aún fallidas y las ocho
invocaciones de discriminador siguen **sin reasignación**. La obligación C3
de `JoinRecord` con `EqualityId`, primer testigo e incompatibilidad y
procedencia por consumidor requiere un diseño que no publique a otro
constructor ni pierda su origen. B debe decidir si se diseña ese mecanismo
en C3 o si un repro adicional prueba dependencia estricta de C4/C5; una
reasignación por la mera presencia de una asignación posterior sería falsa.
