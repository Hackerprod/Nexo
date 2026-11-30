# C3 R2 — evidencia D22 para B (en validación)

Producto R2 aislado en `i07c-rediseno-c3-r2-candidate`; `c3-ref` conserva R1.
No hay PASS de B, D ni D'. El parche R2 publicado es G1+G2 juntos sobre
R1 `128a544`; la prueba causal no añade instrumentación al producto.
SHA-256 del blob Git `src/check/types.rs`: R1
`d1c529086ce31e53e2e33c0ab87d7623859e5e4987448c6430584ef93e044eaf`,
R2 `ae28d37e67d7878675b09f814d3a5483e0c0d21b72fdd34ca2f48208504c9023`.
Binarios release recompilados con `CARGO_TARGET_DIR=D:/nexo-work/target-sol`,
`CARGO_BUILD_JOBS=4` y cerrojo: R1
`b4d85c9b291cd010617de45bc5c5ab9d58ca62a4ab7b4ca292726702b81b0075`,
R2 `382ac1ba5db297d5d17d2d544ff788f2693f8fa266fc5fccd2f31cd864de9fac`,
R2 con traza de solo lectura
`edb52c020cebfd877c4a4fb41683f885ef3a5099928cc0a19e2690f4dd716cd7`.

## Clasificación congelada

El barrido previo completo `ifjoinrecord-r2-v2-corpus-diff.json` recorrió
151.188 filas y 145.049 pares fuente-perfil: 1.022 grupos y 1.025 filas
cambiadas. `classify_ifjoinrecord_r2.py` comprueba la partición exacta de
esos 1.022 grupos, ejecuta el candidato con instrumentación de solo lectura
y exige igualdad entre los spans E1303 retirados y los sitios de reserva
suprimidos en la traza. Comprueba que no se añada diagnóstico ni cambie el
outcome. Los grupos con oráculo completo se comparan por multiconjunto de
diagnósticos y distancia estricta al oráculo, sin retirar ningún diagnóstico
exigido. El clasificador no usa patrones ni IDs de fuente para asignar clase.

| Clase causal | Oráculo completo | Reparación completa | Parcial | Sin oráculo | Conformidad sobre respaldados | Mínimo |
|---|---:|---:|---:|---:|---|---|
| `G1_SHARED_CONSTRUCTOR_RESERVATION` | 681 | 540 | 141 | 341 | 681/681, 0 empeoramientos, 0 positivos nuevos | 128 bytes, `c1-nueva2:3711` |

Las 141 parciales cuentan porque cada candidato elimina exclusivamente
E1303 sobrante, no agrega ningún diagnóstico, preserva todos los requeridos
y reduce estrictamente la distancia al oráculo completo. Los diagnósticos
restantes pertenecen a pasos posteriores. Las 341 sin oráculo completo
siguen **pendientes de aceptación manual de B por muestra**; no se infiere
corrección de su mera monotonía. Ninguna diferencia queda sin clase ni como
defecto fuera de clase. A=0 en los 681 casos modelables cambiados.

El clasificador, instrumentador, miembros y muestra están versionados. SHA-256
canónico (LF) de los archivos finales: clasificador `9fc0d8216d532a621e588a279fddea9de83527a9760eee4e5446b4d0233fe201`,
instrumentador `fb3be69527b86865cbb98dfb28af0a547d136e2546fa3b79298a1284eed83f12`,
miembros `79518ea596fbdb0829ec67c36754b549aeff3ec805b7ce219d8ba9461b2a8cde`,
muestra `01a205ddf5c8a6baae4b145a651642f55b70a95a0a15645590557b336d9915fe`.
La lista de miembros contiene clase, perfil, SHA y bytes de fuente, traza,
salida normalizada antes/después y relación con el oráculo de cada grupo.
Una segunda ejecución del clasificador produjo el mismo SHA de miembros.
Para reproducir, se genera una copia instrumentada con
`i07c_r2_trace_instrument.py <types.rs> <copia.rs>`; se compila esa copia
en worktree descartable, se restaura el archivo de producto y se invoca
`classify_ifjoinrecord_r2.py` con `--adjudication`, `--diff`,
`--baseline-exe`, `--candidate-exe`, `--trace-exe`, `--case`,
`--members` y `--sample`. La clasificación rechaza una traza desconocida
o un span retirado que no tenga una reserva causal suprimida.

## Muestra para B

`c3-r2-sample-for-b.json` contiene 40 fuentes de la única clase sin oráculo:
fuente, perfil, salida JSON de R1/C2 (igual a main en este universo), salida
JSON de R2, clase, traza y semilla **22112026**. Se incluyen forzosamente
los siete grupos con dos reservas suprimidas, todos los pares de tipos
E1303 con frecuencia ≤4, la fuente más larga y el mínimo de cada perfil y
familia de laguna del oráculo; 28 son raros por esos criterios. El resto
se extrae con `random.Random(22112026).sample` de miembros ordenados por
SHA de fuente y perfil, hasta 40 por clase. El código versionado es el
procedimiento reproducible. B debe derivar el ADR a mano en las 40 fuentes:
una contrapartida rechaza la clase entera según D22. No se declara aceptación.

## Puertas ya medidas

`ifjoinrecord_commit_gate.py --stage R2` sobre R1 reconstruido y R2:
103 filas, cambios solo `match:5`/`match:37`, dos contraejemplos y 14
controles, cero fallos (`c3-r2-directed-d22.json`). Se sustituyó
temporalmente solo el SHA de ejecutable del manifiesto P1 para el binario
R1 recompilado; la tabla esperada y las comparaciones no cambiaron y el
manifiesto versionado se restauró. D14 simple y D14 intercalado están en
`c3-r2-d14*.json`: tres rondas alternadas para las diez fuentes,
salidas idénticas y razón mediana máxima 1,0784 (`qr_800`), dentro de +10 %.
La pasada simple mostró variación de máquina y no fundamenta el límite.

La primera `validate.sh` en worktree limpio de `fd1226c` falló por tres
sitios nuevos `span_key` no revisados en el auditor C0; dos tests lo
reprodujeron y nextest se detuvo con 438 tests sin ejecutar. En `bfaee34`
se revisaron como claves de reserva diagnóstica sin tocar la clasificación
C0 congelada; el autocontrol del auditor pasó. La puerta completa de ese
commit en worktree limpio terminó con exit 0: debug 2.232/2.232,
release 2.234/2.234, stack65 Option y Result 5/5. Log bruto SHA-256
`6b188d894a329365705584668a4be19ae4352bb721df8fb220e0f1fab9f3cc11`,
archivo comprimido `c3-r2-validate.log.gz`.

`measure_ifjoinrecord_r2_quota.py` genera una fuente de dos funciones con
el `if` R2 y encuentra la frontera reducida de TYPES en 32 pasos:
12 llamadas `AssertEq(1,1)` quedan en L−1; la decimotercera emite
NX-E0003 con `limit=32`, `observed=33` en R1 y R2. La traza en L−1 contiene
la reserva G1 suprimida. `c3-r2-quota.json` congela fuentes, salidas y SHA.

Con rustc 1.99.1 MSVC, test con debuginfo y `/MAP`, el par de marcos es
`drive` 28.848 B + `resume_non_match` 33.032 B = **61.880 B**,
frente a R1 61.816 B (**+64 B**, dentro de ~0,9 KB); margen
**4.680 B** sobre 66.560 B. `c3-r2-frame.txt` contiene tamaños y SHA
de ejecutable/mapa.
