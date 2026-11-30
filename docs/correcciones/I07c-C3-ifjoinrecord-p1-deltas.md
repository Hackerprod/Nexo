# I07c C3 — P1, contrato de deltas por commit (D21)

Base R1 `b86feeb` (producto `128a544`), salida byte a byte igual a C2 y a
`main` en el universo medido. Esta tabla es una **obligación de salida**, no
una predicción de que el código actual ya la cumpla. R2 no se publica si una
salida fuera de su columna difiere de R1/C2. La comparación usa el JSON
completo (código, subcausa, span, token, tipos, relaciones y orden), además
de exit, stdout y stderr; la notación abreviada de abajo permite leer el
delta sin sustituir el JSON congelado.

## Partición y secuencia

La decisión D21 declara **22** filas: 14 D6 (`5,7,37,57,59,62,65,68,69,71,72,78,79,102`)
y 8 D18 (`58,60,66,70,73,75,80,81`). La fila 67 conserva `main` por D9.
Las otras **80** conservan `main` exacto. Las 103 fuentes, SHA y salidas
anteriores están en `r8-match-main.json`; las 14 salidas D6 completas en
`r13-match-d6.json`. `ifjoinrecord-d21-per-commit.json` fija también la salida
completa propuesta de las 8 D18: el `if` aislado viene del oráculo y los
diagnósticos del empalme y del brazo 2 siguen B r32–r33. Sus tipos y
relaciones propuestos requieren el cotejo independiente de B r34. Ninguna
analogía `match`→`if` sirve como
oráculo de empalme: r5 solo acertó 6/14 D6.

| Commit | Filas 103 que pueden cambiar | Vista D5 | Casos externos que pueden cambiar |
|---|---|---|---|
| R2, G1+G2 atómicos | 5, 37 | bit `legacy` y salida de las otras 101 idénticos a R1 | `else-if-pending-1-r` generado en r7; `:29`, `:46`, B1/B2, CE-c/h/l conservan R1 |
| R3, vista D5 | ninguna salida completa | proyección una vez antes de `branch_accept`; en 62/69/71/72 la vista final exigirá F=0, pero solo G3 podrá demostrarlo por D-REF | ninguno |
| R4, G3 | 7,57,58,59,60,62,65,66,68,69,70,71,72,73,75,78,79,80,81,102 | F=0 estructural en 62/69/71/72; las otras vistas declaradas permanecen | M6: dos E1303 @180/@201 → una @180; los demás casos del barrido iguales a R1 salvo deltas declarados con fuente y oráculo |
| R5, G4 | ninguna salida completa de las 103 | ninguna diferencia adicional | M1 y CE-g = R1/main exactos; G4 compara la primera hoja del `if` de brazo 2 con el ancla del brazo 1 |

La asignación a R2 de 5/37 entre las 103 es deliberadamente estricta: el experimento
c3-c69 G1+G2 cambió 58/66/75/**76** y agregó E1303 a `:29`. Esos
cambios no se aceptan en R2; 58/66/75 quedan asignadas a G3 y 76 nunca es
delta. Si el mecanismo de G1+G2 necesita otro delta, se vuelve a A/B antes
del commit, con la salida y la razón declaradas. R3 no simula el futuro
F=0 de 62/69: conserva los bits observables hasta que G3 publique la
evidencia causal. No hay doble ruta de `match_advance`.

**Revisión de A para B r34:** la batería generada de r7 añadió
`else-if-pending-1-r` (fuente SHA `f79113e0fd9f4001…`, perfil
`f0-0002-b-v2`). R1 emite E0103@47 y E1303@93; el oráculo ADR exige solo
E0103@47. El candidato local R2 reproduce el oráculo sin cambiar los otros
tres controles generados. Se declara este delta externo de R2. El barrido
completo de corpus sigue en adjudicación: cualquier otro delta permanece
**no declarado y bloquea R2** hasta que A documente su fuente, salida
antes/después y fundamento y B valide la revisión. La cláusula anterior
«si el mecanismo necesita otro delta, vuelve a A/B» sigue aplicándose.
El diferencial release completo del candidato v2 encontró 1.022 grupos
adicionales sobre 145.049 pares únicos: 540 reparaciones exactas por
oráculo, 141 parciales y 341 con oráculo incompleto. Fuente y salidas
antes/después están en `ifjoinrecord-r2-v2-adjudication.json`; el informe
`ifjoinrecord-r2-v2-blocker.md` fija el veredicto y los hashes. **Ninguno
de esos 1.022 queda aprobado por esta nota**; se requiere la próxima
iteración A/B de la tabla antes de un commit de producto R2.

## Deltas de las 103 filas (salida antes → salida exigida tras su commit)

`0102`, `0103` y `1303` abrevian los códigos `NX-E…`; `@` es el inicio
del primario en bytes. Las filas ausentes de esta tabla se comparan con
`r8-match-main.json` en **cada** commit, no solo al final. El esperado de
las cuatro D18 nuevas procede de la decisión D21 y B r33; 60 conserva
`E0102@239` y elimina el `E1303@204` espurio.

| Fila | Commit | R1/C2/main → esperado |
|---:|---|---|
| 5 | R2 | 0103@64, 0103@73, 1303@149 → 0103@64, 0103@73 |
| 37 | R2 | 0103@53, 1303@129 → 0103@53 |
| 7 | G3 | 0103@64, 0103@73, 1303@143 → 0103@73, 1303@143 |
| 57 | G3 | 1303@219 → 1303@219, 1303@260, 0102@267 |
| 58 | G3 | 1303@171, 1303@222 → 1303@171, 1303@194, 1303@222 |
| 59 | G3 | 0103@93, 0103@102, 0103@111, 1303@222, 1303@254 → 0103@102, 1303@202, 1303@231 |
| 60 | G3 | 1303@196, 1303@204, 0102@239 → 1303@196, 0102@239 |
| 62 | G3 | 0103@93, 0103@111 → 0103@111, 1303@201, 1303@232 |
| 65 | G3 | 1303@238, 1303@273 → 1303@238, 1303@251 |
| 66 | G3 | 0102@126, 1303@196, 1303@247 → 0102@126, 1303@196, 1303@219 |
| 68 | G3 | 1303@183, 0102@262, 1303@284 → 1303@183, 1303@222 |
| 69 | G3 | 0103@102, 0103@185 → 1303@185, 1303@223 |
| 70 | G3 | 1303@197, 1303@225 → 1303@197, 1303@206, 1303@225 |
| 71 | G3 | 0103@93, 0103@102, 0103@111 → 0103@93, 0103@111, 1303@198, 1303@231 |
| 72 | G3 | 1303@226, 1303@233, 1303@261, 1303@279, 0102@312, 0102@320 → 1303@226, 1303@261, 0102@282, 1303@302, 0102@312, 0102@320 |
| 73 | G3 | 1303@175, 1303@184 → 1303@175 |
| 75 | G3 | 1303@171, 1303@205, 0102@224 → 1303@171, 1303@183, 0102@224 |
| 78 | G3 | 1303@191, 1303@210, 1303@251, 1303@270 → 1303@191, 1303@210, 1303@251, 1303@312 |
| 79 | G3 | 0103@111, 1303@208, 1303@239 → 0103@111, 1303@208, 1303@217 |
| 80 | G3 | 0103@102 → 1303@210, 0102@241, 0102@257 |
| 81 | G3 | 0103@102, 1303@195 → 0103@102, 1303@195, 0102@218 |
| 102 | G3 | 1303@173 → 1303@173, 0102@216 |

## Casos fuera de la tabla

`b-projections-2026112401:29` (SHA fuente `5046a535…`): R1/C2/oráculo
E0103@70, E1303@112 y @135, sin E1303@142; igual en R2–R5.
`b-projections-2026112401:46` (SHA `cf381d5a…`): R1/C2/oráculo
E1303@141 `Array<Array<I64>>`/`Array<I64>` y E0102@167
`I64`/`Bool`; igual en R2–R5. La fuente, perfil y JSON completos de ambos
están en `c3-c69-intermediate-contradiction.json`. El rechazo de @141 no
puede borrar la igualdad compatible posterior.

Fila 52: R1 y cada commit posteriores mantienen E0103@102 y
E1303@171/@179; una reserva pendiente permanece hasta `close_function`.
Fila 76: R1 y cada commit mantienen E1303@172/@180/@203. Fila 67:
R1 y cada commit mantienen E1303@208/@220/@243 por D9.
M1 (`Some=>ar, None=>(if p then 1 else true)`): R1 y R5 deben emitir
E1303@181 sobre la primera hoja `1`, no @188. M6: el barrido de B r33
observó main E1303@180/@201 y oráculo E1303@180. El informe r33 no
conserva su fuente. `ifjoinrecord-p1-extras.json` congela una
**reconstrucción distinta** de esa familia: `M6-reconstructed` tiene main
E1303@171/@192 y oráculo aislado E1303@171; el segundo es delta de G3.
No se la atribuye a B. El mismo archivo contiene fuentes y SHA de
B1/B2, CE-c/h/l y M1 reconstruidos. Los cinco controles `if` concuerdan
con el oráculo completo y permanecen idénticos a R1 en R2–R5; M1 conserva
R1 por D9. El gate ejecuta estos siete programas más las 103 y :29/:46.
M4/M5/M8/M10 siguen siendo controles de conservación en el barrido; una
diferencia no declarada detiene el commit aunque mejore una métrica.

## Puerta por commit

Cada commit de producto se compara con su padre y con R1/C2 en las 103
fuentes, las filas 29/46, las familias nombradas, los 20 corpus release y
ambos fuzz. Solo se tolera la columna de ese commit, con salida completa
derivada. Un delta no declarado se reduce y se bisecta; no se publica el
commit. D14 se mide en 500/4.000/8.000 y qr_3200; R2 debe ser ≤ C2+10 %.
La cuota se prueba en L y L−1, con `observed=L` cuando corresponde.
Compilación, gate y `/MAP` van bajo `heavy-lock.py` con target D:, ≤4 jobs.
La pareja `drive`+`resume_non_match` parte de 61.816 B y margen 4.744 B;
cada commit consume como máximo ~0,9 KiB y el cierre deja ≥1.000 B. Toda
rama nueva de esos drivers va a ayudante `#[inline(never)]`, con `FactId`,
progreso y efectos de continuación explícitos. R2 requiere además
`validate.sh`, debug/release, `check`/`run`, 20 corpus release con
`--previous` R1/C2, 103 filas, dos fuzz D12/D17, R9 y /MAP verdes antes de
push. La puerta rápida no fundamenta ningún veredicto.

P1 usa reconstrucciones declaradas y verificadas de M6/CE-h/CE-l. La fuente
original de B r33 sigue pendiente de cotejo cruzado cuando se entregue;
B r34 puede ejecutarla como batería independiente. La derivación de tipos
y relaciones de las ocho D18 requiere esa revisión independiente. Este
documento habilita la implementación de R2 con el gate estricto y no afirma
PASS ni autoriza G3/G4 antes de r7 y B r34.
