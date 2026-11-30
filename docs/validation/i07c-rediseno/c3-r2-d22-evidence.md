# C3 R2 — evidencia D22 para B (en validación)

Producto R2 aislado en `i07c-rediseno-c3-r2-candidate`; `c3-ref` conserva R1.
B r34 aceptó G1 con condiciones de completitud, cuota y D14; falta r35
y no hay veredicto final de D ni D'. El parche R2 publicado es G1+G2 juntos sobre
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
`origin/main` es `31d91dbebd31c35b3cd09095c2d8e65b96c80548`;
su release recompilado tiene SHA
`2baa744852e1081db3a665b3ff2023ca967bf9814bfbc2b08c959d290de3ae96`.
Se construyó con el mismo `CARGO_TARGET_DIR` y `--target
x86_64-pc-windows-msvc`, que usa el subdirectorio de ese target y evitó
reemplazar el `nexo.exe` abierto por otro proceso de la máquina.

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
Un barrido nuevo del binario R2 recompilado en D: (`c3-r2-full-diff-d22.json`)
recorrió el mismo universo completo y produjo 1.022 grupos/1.025 filas;
`check_ifjoinrecord_r2_rebuild.py` halló **0 miembros extra y 0 ausentes**
por ID y SHA de fuente (`c3-r2-rebuild-members.json`). El exit 1 del barrido
se debe a las diferencias que este proceso adjudica, no a un timeout.
SHA-256 canónico del informe completo reconstruido:
`c78b814e2dcc2362e92adef343de68cb763e14dff1aee53a1e9d358c63830e4b`.

| Clase causal | Oráculo completo | Reparación completa | Parcial | Sin oráculo | A | Conformidad sobre respaldados | Mínimo |
|---|---:|---:|---:|---:|---:|---|---|
| `G1_SHARED_CONSTRUCTOR_RESERVATION` | 681 | 540 | 141 | 341 | 0 | 681/681, 0 empeoramientos, 0 positivos nuevos | 128 bytes, `c1-nueva2:3711` |

Fuente mínima (128 bytes):
`fn Main(){let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];let a0=(if p then 1 else (if p then r else ar));}`.

Las 141 parciales cuentan porque cada candidato elimina exclusivamente
E1303 sobrante, no agrega ningún diagnóstico, preserva todos los requeridos
y reduce estrictamente la distancia al oráculo completo. Los diagnósticos
restantes pertenecen a pasos posteriores. Las 341 sin oráculo completo
siguen **pendientes de aceptación manual de B por muestra**; no se infiere
corrección de su mera monotonía. Ninguna diferencia queda sin clase ni como
defecto fuera de clase. El clasificador ejecutó `main` desde el commit
exacto sobre los 1.022 grupos; A=0 en los 681 casos modelables cambiados.
En estos 1.022 grupos la salida normalizada de main coincidió con R1;
la muestra conserva ambas salidas completas por separado.
No aparece clase G2 de salida: `compatible_equalities` solo se registra y
se verifica como invariante en R2; las diferencias observables corresponden
al mecanismo G1 de reserva E1303 compartida.

El clasificador, instrumentador, miembros y muestra están versionados. SHA-256
canónico (LF) de los archivos finales: clasificador `913155b5ad76ca2cef066ec3f1673f9053e519245969e576e91f04c93fd0b9d5`,
instrumentador `fb3be69527b86865cbb98dfb28af0a547d136e2546fa3b79298a1284eed83f12`,
miembros `15b809945b49a6412abde277ced73efd9b5ee2899a509b547cc74fd00519b54b`,
muestra `3165c2b82d3b55b152c11c613c737ddce9145a97c6a7a129589a3f4ed2406baf`.
La lista de miembros contiene clase, perfil, SHA y bytes de fuente, traza,
salida normalizada antes/después y relación con el oráculo de cada grupo.
Una segunda ejecución del clasificador produjo el mismo SHA de miembros.
Para reproducir, se genera una copia instrumentada con
`i07c_r2_trace_instrument.py <types.rs> <copia.rs>`; se compila esa copia
en worktree descartable, se restaura el archivo de producto y se invoca
`classify_ifjoinrecord_r2.py` con `--adjudication`, `--diff`,
`--baseline-exe`, `--main-exe`, `--candidate-exe`, `--trace-exe`, `--case`,
`--members` y `--sample`. La clasificación rechaza una traza desconocida
o un span retirado que no tenga una reserva causal suprimida.

## Muestra para B

`c3-r2-sample-for-b.json` contiene 40 fuentes de la única clase sin oráculo:
fuente, perfil, salidas JSON de main, R1 y R2, clase, traza y semilla
**22112026**. Se incluyen forzosamente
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
`verify_r9_contract.py` terminó con `R6 contract structure OK`.

`measure_ifjoinrecord_r2_quota.py` genera una fuente de dos funciones con
el `if` R2 y encuentra la frontera reducida de TYPES en 32 pasos:
11 llamadas `AssertEq(1,1)` quedan en L−1, 12 en L y la decimotercera
emite NX-E0003 con `limit=32`, `observed=33` en R1 y R2.
En L−1 y L, R1 emite E0103@[75,77), E0103@[84,86) y E1303@[130,132);
R2 emite solo los dos E0103, como exige §4.1.2.4/5 para el análisis
completo: el constructor pendiente denuncia el conflicto y no debe
duplicarse como E1303. En L+1, R1 emite **E1303@[130,132) antes de
NX-E0003@[314,315)** y R2 solo NX-E0003@[314,315). Este es un delta
real, no identidad de salida. El ADR §11.1 exige que los diagnósticos
conservados antes de E0003 sean un subconjunto exacto de la ejecución sin
cuota, también en subcausa y testigos. La E1303 de R1 no pertenece a esa
ejecución completa; R2 cumple esta condición en L+1.
La fuente literal, con `fn F(){}` y `fn Main(){...}`, y las salidas JSON
por función y límite están en `c3-r2-quota.json`: `F` no emite diagnóstico;
los spans citados pertenecen a `Main`.

Con rustc 1.99.1 MSVC, test con debuginfo y `/MAP`, el par de marcos es
`drive` 28.848 B + `resume_non_match` 33.032 B = **61.880 B**,
frente a R1 61.816 B (**+64 B**, dentro de ~0,9 KB); margen
**4.680 B** sobre 66.560 B. `c3-r2-frame.txt` contiene tamaños y SHA
de ejecutable/mapa.
`c3-r2-frame-by-commit.json` coteja los dos mapas y ejecutables de test
reconstruidos contra el SHA del blob Git de cada commit: el incremento R2
es 64 B, menor que 0,9 KiB, con margen final mayor que 1.000 B.

En la muestra de 40 fuentes sin oráculo completo, B r34 encontró cuatro
con E1303 **sobrantes conservados** (#6, #20, #24, #38). R2 elimina
únicamente diagnósticos sobrantes frente a R1/main; esos cuatro residuos
no son una regresión de R2 y se mantienen visibles como deuda de la regla
«una E1303 por unión».

## Censo adicional exigido por B r34

El barrido main→R2 ahora cubre los tres modos completos. `corpus`:
151.188 filas, 145.049 pares únicos; sus 1.022 diferencias (1.025 filas)
coinciden **por ID y SHA de fuente** con R1→R2, sin extras de C2. Sus
20 corpus congelados incluyen explícitamente `perm` (4.044 filas, 28
cambios), `t` (10.584, 4) y `dirigido5` (6.000, 0); el desglose completo
está en `c3-r2-main-census.json`. `b`: 18.000 filas, 17.850 pares, 162
cambios G1. `varied`: 60.100 filas, 60.087 pares, 9 cambios G1 y 95
cambios H1. Total **1.288 entradas por modo y 1.291 entradas de fila**,
pero solo **1.207 pares únicos** por `(perfil, SHA de fuente)`; 81 entradas
de los modos extra repiten pares del corpus. Son 1.112 G1 y 95 H1 únicos
(1.193 G1 y 95 H1 por modo). Esta clasificación D22 de G1 quedó
invalidada por la contrapartida de sitio de B r35; la revisión r36 se
documenta aparte. Los tres diferenciales
brutos se guardan por modo, con SHA de ambos binarios y fuente por fila.

| Clase en los tres modos | Respaldadas por oráculo | Exactas | Parciales | Sin oráculo completo |
|---|---:|---:|---:|---:|
| G1 | 852 | 614 | 238 | 341 |
| H1 | 95 | 49 | 46 | 0 |

La clase `H1_C2_INHERITED_E0103_REMOVAL` es histórica, separada del G2
de diseño de R2 (`compatible_equalities`). En sus 95/95 miembros, main
emite entre una y tres E0103 sobrantes y C2 ya las retira: la traza por etapa comprueba
**main ≠ C2 = R1 = R2** en salida normalizada, con cero eventos nuevos de
reserva R2. Una segunda reconstrucción release de C2 reprodujo 95/95.
Todos los 95 tienen oráculo ADR aplicable y el candidato se acerca
estrictamente, sin diagnóstico añadido ni exigido retirado; 49 son
exactos y 46 conservan otros diagnósticos, incluidas obligaciones
opcionales del oráculo. El mínimo de 97 bytes (`varied:24385`) es:
`fn Main(){let x=1;var s=[];var t=[];var u=[];let a0=[[s[x]],u[1]];let a1=[s[x],u[0],s[x]];t=[1];}`.
Main emite E0103@[24,26), @[53,59), @[73,89), @[79,83); C2/R1/R2
y el ADR exigen solo las tres primeras. La clase no atribuye a R2 una
corrección que ya pertenece al producto C2.

Los 171 G1 adicionales tienen traza causal de reserva R2 suprimida
igual a cada sitio E1303 retirado; main=C2=R1 antes del cambio. Los 171
tienen oráculo aplicable, 74 exactos y 97 parciales, todos más cerca.
El mínimo de 134 bytes (`b-projections-2026112401.json:2334`) retira
E1303@[109,112) y conserva E0103@[70,72), la salida exigida por ADR.

`classify_ifjoinrecord_r2_extra.py` recompone los 266 desde los IDs y
SHA de `b`/`varied`, vuelve a ejecutar los cuatro binarios y la traza
R2, calcula el oráculo y rechaza adiciones, pérdida de diagnósticos
obligatorios, distancia no decreciente, procedencia H1 discordante o un
sitio G1 sin reserva suprimida. Los miembros enumerados están en
`c3-r2-extra-members.json`; el clasificador ordena los eventos de
reservas procedentes del mapa antes de congelarlos. Dos ejecuciones
consecutivas dieron el mismo SHA de miembros
`e31e618c2953693f20eee4ce94ff6d5339f91aa88726beb7dce6802e3349b574`.

La muestra adicional `c3-r2-sample2-for-b.json` usa semilla **29112026**
y contiene 20 G1 + 20 H1 de los 266 extras, solo estas clases, con
fuente, perfil, salida JSON real de main/C2/R1/R2, oráculo y traza.
Incluye extremos por longitud, número de diagnósticos, anidamiento de
`if`, reservas y ancho de span retirado, más extremos SHA por modo;
los restantes se sortean de la población ordenada por SHA/perfil con
`random.Random(29112026).sample`. 11 G1 y 8 H1 son forzosos por esos
criterios. SHA de la muestra:
`2b92191fa306997894688a6a180963bc68399351ac444d38a73370e46d5548d9`.
Queda pendiente la revisión independiente B r35; esta evidencia no
constituye su veredicto.

## D14, lecturas N=8.000

`c3-d14-reads8000.n` conserva los 302.936 bytes de la fuente usada en
la medición R1 (SHA-256
`aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870`).
`measure_ifjoinrecord_r2_d14_8000.py` ejecutó main, C2, R1 y R2
release reconstruidos en tres rondas intercaladas bajo `heavy-lock`;
las 12 ejecuciones dieron el mismo exit, stdout y stderr, sin timeout.
`c3-r2-d14-8000.json` guarda SHA de los cuatro binarios, orden y tiempos
individuales, firmas y medianas:

| main | C2 | R1 | R2 | R2/R1 |
|---:|---:|---:|---:|---:|
| 21,091 s | 81,519 s | 89,892 s | 92,099 s | **1,0246** |

R2 queda **2,46 %** sobre R1, dentro del límite de +10 % por commit.
R2/main sigue en 4,3667×; la deuda **D14-LECTURAS** de la decisión D20
permanece abierta y no se modifica su nota de seguimiento.
