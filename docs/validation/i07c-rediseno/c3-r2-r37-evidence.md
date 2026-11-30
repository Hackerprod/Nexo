# C3 R2 r37 — reserva tras condición fallida (EN VALIDACIÓN)

Rama exclusiva `i07c-rediseno-c3-r2-candidate`, producto `cb61c0e`.
`i07c-rediseno-c3-ref` sigue en R1. Este documento aporta evidencia para B
r37 y no declara PASS.

## Regla y repros

F0-0002 §4.1.2.4 exige que las continuaciones de un `if` con condición
inválida conserven sus restricciones y su unión propia; §4.1.2.5 dice que el
resultado de ese `if` no aporta testigo a la unión exterior. Un E0103 de la
ruta heredada solo consume la reserva E1303 cuando certifica que su constructor
permanece pendiente después de cerrar la unión propia y el resto de la
función. La lista emitida de diagnósticos no constituye esa certificación.

El registro R2 conserva el span del `if`, si falló su condición y la causa
pendiente de su ancla. Al cerrar la función, una reserva dentro de un registro
final con condición fallida **sin causa pendiente propia** no se consume por
un E0103 de la ruta heredada: el modelo heredado puede haber distribuido la
referencia exterior y no representa la completación por la unión propia. Si
la causa propia sigue pendiente, se aplica la comprobación final del
constructor, las igualdades y el `read_plan` de r36. Esta distinción conserva
el consumo que exige `unresolved_constructor_consumes_nested_if_reservation`;
la versión `a284fa6` falló ese test en la primera puerta completa. El cambio
`cb61c0e` pasó los 19 tests dirigidos de restricciones diferidas. No usa
patrones de fuente.

| Programa | Estado del registro al cerrar | Dueño del sitio reservado |
|---|---|---|
| M1/M2, condición no Bool en continuación posterior | condición fallida, sin causa de ancla pendiente | E0103 heredada sobre `q`/`s` no certifica propiedad; se conserva E1303 de la unión propia |
| `unresolved_constructor_consumes_nested_if_reservation` | condición fallida, causa de ancla pendiente; constructor sin hoja concreta ni lectura completada | E0103 propia consume la reserva del sitio `[118,119)` |
| mínimo propio de 162 B | causa registrada inicialmente, pero `q=r` completa la lectura final | E0103 anterior no consume `[141,145)` |

Los mínimos de B de 127 B, M1 de 160 B y M2 de 159 B tienen regresiones
dirigidas en `tests/i07c_deferred_constraints.rs`; M1 y M2 retienen sus sitios
`[151,155)` y `[145,146)`. La primera pasada adversaria encontró una fuente
de 221 B (`generated-76511`), reducida a 162 B: `fn Main(){let ar=[1];var
q=[];var r=[];var s=[];let b=[q,ar];let a0=(if ar then 1 else (if ar then
(if ar then [r] else (if true then s else true)) else r));q=r;}`. Main y el
oráculo exigen E1303 `[141,145)`; el candidato `622dfc8` la retiraba. El
commit `a284fa6` la conserva y `cb61c0e` mantiene esa regresión. El test dirigido fija el conjunto de
`(código, span)` de ese repro.

## Barrido adversario independiente

`sweep_ifjoinrecord_r37.py` usa la semilla **30112037**, genera 100.000
fuentes únicas (14 fijas y 99.986 nuevas; 102.869 intentos) y deriva el
oráculo mediante `scripts/i07c_rd_oracle.py`. Cada fuente se ejecutó con
binarios reales de main, R1 y R2 (`check`, `--profile f0-0002-b-v2`);
los tres contadores se calculan por multiconjunto de `(código, span primario)`.
El informe completo y los recuentos de ejes están en
`c3-r2-r37-adversarial-100k.json` y `c3-r2-r37-axis.json`.

| Medida | Resultado |
|---|---:|
| Fuentes únicas comprobadas | 100.000 |
| E1303 retirada donde oráculo y main coinciden | 0 |
| Diagnósticos exigidos perdidos respecto de main/R1 | 0 |
| Falsos positivos nuevos | 0 |
| R2 cambia frente a R1 y queda estrictamente más cerca del oráculo | 173/173 |
| Otros programas | iguales o no más lejos |

Ejes cubiertos: condición Bool/no Bool/pendiente; profundidad 1–4;
continuación hoja/`if`/Array/variable pendiente; `var q/r/s=[]`;
`q=r;`, `r=q;`, `q=[1];` y combinaciones; `let ar/aar` y arrays previos;
cuatro posiciones de hoja. `c3-r2-r37-axis.json` registra cada cardinalidad.
La primera pasada completa, anterior a `a284fa6`, tuvo **1** retirada exigida
entre 100.000; ese único fallo originó el mínimo de 162 B. La segunda pasada
completa, en `a284fa6`, dio 0/0/0. La tercera pasada completa, en `cb61c0e`,
dio 0/0/0 y **173/173** cambios estrictamente más próximos al oráculo, sin
oráculos no modelados ni fuentes duplicadas. SHA-256 del binario R2 debug:
`8bd37f51800a5c558c96076b02fc4bba65ca115d80aa042998bb26d75edd2c45`.

Una pasada de `cb61c0e` concurrente con la puerta agotó 20 s en la fuente
`generated-35532` y se descartó entera. Esa fuente, aislada sin la puerta,
terminó en 0,017 s en main y 0,020 s en R2 con salida idéntica. La pasada
completa publicada se ejecutó después, sin la carga de la puerta, y no tuvo
timeouts. No se contó el intento interrumpido como éxito.

Los diez programas exactos de las baterías privadas de B r36 no están en el
repositorio: el informe indica que `b36w` fue borrado y solo deja las semillas
36365001/36366001, sin el generador. Los 14 fijos del barrido incluyen los
tres mínimos publicados por B, el mínimo propio de 162 B y diez controles
reconstruidos alrededor de M1/M2; **no se presentan como los diez originales
de B**. B r37 debe repetir sus fuentes originales independientemente.

## Contraste anterior y muestra para B

La auditoría de los 852 respaldados por oráculo se rehizo sobre `cb61c0e`:
0 sitios exigidos retirados, 0 registros exigidos retirados, 0 sitios o
registros añadidos; 765 reparaciones de sitio frente a R1. Conserva 87 menos
que el candidato anterior a r35; el criterio da prioridad a no retirar un
sitio sin prueba de propiedad. `c3-r2-sample4-for-b.json`, semilla 30112037,
contiene 40 G1 nuevos con cambio de main/R1 a R2 y diez casos de condición
fallida en continuación posterior. Incluye las salidas JSON reales de main,
R1 y R2; omite la columna del oráculo para la derivación independiente de B.

## Defecto preexistente separado

El programa de `match move o` de B r36, perfil `f0-0003-b-v1`, produce exit 2
con el mismo SHA-256 de stdout
`af03bd0616f98820b3a02c4055c17f792adfc7aee1b27b8af3f787bef1730338`
en main, C2, R1, r36, `a284fa6` y `cb61c0e`. Es un `driver_error/internal_error`
preexistente, no una regresión R2. Queda anotado en `Pending.md` para su
corrección de núcleo.

## Identidad, pila y puertas

El SHA-256 **del contenido del blob** de `src/check/types.rs` de `cb61c0e`
es `160d0132858548ddea0ba52ff383b861ab6a82267885b63ed236a3b954bf551e`
(951.096 bytes). Se reproduce sin recodificación de PowerShell con
`python -c "import subprocess,hashlib; b=subprocess.check_output(['git','show','cb61c0e:src/check/types.rs']); print(hashlib.sha256(b).hexdigest())"`.
El hash `4ff3971a…` de r36 procedía de canalizar `git show` por PowerShell,
que recodificó el flujo: no era el SHA-256 del blob. El blob de `f921810`
es `2874364b98b7e3d1b4f67a8e851bac2ab30448add15342ea1c7232b879cae2ad`.

RD manual con binario debug de `cb61c0e`: autocontrol del filtro, cero
diferencias informativas y 152/152 pares normativos `check`/`run`.
`check_c3_r37_modes.py` reunió 802 pares únicos de los 852 casos con
oráculo, los mínimos fijos y la muestra4 (con deduplicación): 3.208
invocaciones debug/release × `check`/`run`, 0 diferencias de salida entre
perfiles de compilación y 0 divergencias diagnósticas `check`/`run`.
La tabla D21 regenerada y contrastada por `check_c3_r37_d21.py` dio 103/103
filas, solo los cambios declarados 5 y 37, sin diferencias fuera de ellas.
La cuota L−1/L/L+1 pasó en las cinco variantes, con umbrales 13, 12, 9, 8 y
30 en `c3-r2-r37-quota.json`.

La puerta completa `sh scripts/validate.sh` en checkout limpio de `cb61c0e`
terminó con 2.237/2.237 tests debug y 2.239/2.239 release, y las sondas
`option_match126`/`result_match126` pasaron 5/5 cada una a 65 KiB. Se lanzó
mediante `python -B scripts/heavy-lock.py run --session i07c-rediseno --`
con `CARGO_TARGET_DIR=D:/nexo-work/target-sol` y `CARGO_BUILD_JOBS=4`.
El log original tiene SHA-256
`cc940ce7dd2f3ed4eff728b19e888e957d0f2fe379e4941be513c8781f42e1cd`
(`c3-r2-r37-validate.log.gz` descomprime esos bytes). La primera puerta de
`a284fa6` falló en el test de constructor pendiente; no se usa como evidencia
verde. La puerta de cierre se repite sobre el commit documental final antes
de remitirlo a B; el producto y la suite son los mismos.

`/MAP` en perfil `test` con debuginfo, rustc 1.99.1 MSVC: con
`RUSTFLAGS=-C link-arg=/MAP` se ejecutó
`cargo test --lib --no-run --locked --offline` bajo `heavy-lock.py`, y después
`scripts/f5-frame-sizes.py` sobre el ejecutable y su mapa:
`drive` 25.792 B,
`resume_non_match` 33.032 B, pareja 58.824 B, margen 7.736 B frente a
66.560 B. `c3-r2-r37-frame.txt` guarda los SHA-256 del ejecutable y mapa y
la salida de `scripts/f5-frame-sizes.py`; se usó `dumpbin.exe` MSVC 14.44.
D14 N=8.000 en release alternó R1/R2 tres veces con firmas de salida
idénticas: medianas 88,920 s / 90,157 s, R2/R1 **1,0139** (<1,10). La
fuente congelada tiene SHA-256
`aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870`;
el informe `c3-r2-r37-d14.json` contiene las seis observaciones.

El censo completo cubrió 151.188 filas corpus, 18.000 B y 60.100 variados:
**214.061 pares únicos** `(perfil, fuente)` tras deduplicar los tres modos.
`c3-r2-r37-raw-census.json` compara byte a byte r36 y R2 en cada par, y
reejecuta main/R1 para cada delta: 14 deltas, todos G1 que regresan
exactamente a main, 0 cambios fuera de clase, 0 registros o sitios añadidos,
0 divergencias de outcome/exit. Su SHA-256 es
`a1eff5f0b8f233c1bef2cdf3de2a3f13211b8b215252a4b6bf4a81f6daabcfdb`.

El contador **bruto** de ese script (1.193 = 1.098 G1 + 95 H1) incluye 66
miembros de la tabla original de 1.207 que r36 ya había devuelto a main;
no es un censo main→R2. `classify_c3_r37_census.py` reejecuta main, R1,
r36 y R2 para los 1.207 miembros, y comprueba código+span, registro,
campos no diagnósticos y el conjunto exacto de 14 deltas. Reprodujo r36 =
**1.141** (1.046 G1 + 95 H1) y obtuvo R2 final = **1.127 pares únicos**
(1.032 G1 + 95 H1), 0 fallos. El detalle está en
`c3-r2-r37-classifier.json`. Ninguna de estas cifras declara PASS de B.
