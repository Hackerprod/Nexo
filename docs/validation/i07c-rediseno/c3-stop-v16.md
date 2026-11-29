# C3: parada de la referencia ejecutable tras P2a/P3a (sin PASS)

Base: `3ec6f89` (`origin/i07c-rediseno-c2-perf`); rama de referencia `i07c-rediseno-c3-ref`. La división de cinco pasos está en `c3-reference-steps-v16.md`. El último código conservado es P2a `7efead97`, ejecutable release SHA-256 `d51d3818e8bada002bd60f29e661ab693950921fe5dc2f95f0f9a3d436e476c9`. El experimento P3a se compiló (SHA-256 `1e11faec51dcf8bd7fbda07a94c350da2ef7ea1212a7f22328394443fc770fd9`) pero se **retiró** antes de commit; el árbol y el ejecutable de trabajo volvieron a P2a. Su diff exacto y reaplicable contra P2a está en `c3-p3a-rejected.patch`, SHA-256 `3456ed20784b02d744a44678357bb82032a266ccca2ea8252ae1e6c25ad8e13b`; `git apply --check` sobre P2a terminó sin error.

| Medición | C2 → P1a | P1a → P2a | P2a → P3a descartada |
|---|---:|---:|---:|
| IDs propios dirigidos conformes | 18/24 → 19/24 | 19/24 → 19/24 | 19/24 → 21/24 |
| Matriz propia | 5/5 → 5/5 | 5/5 → 5/5 | 5/5 → 5/5 |
| Congelados propios conformes | 4/9 → 5/9 | 5/9 → 5/9 | 5/9 → 6/9 |
| Fallos de discriminador en 38 pares | 8 → 8 | 8 → 8 | 8 → 36 |
| D12 corto (1.000 fuentes únicas, 200 condiciones inválidas) | 0 cambios | 0 cambios | 63 defectos completos, 20 `conserve_main`, 40 mejoras, 877 idénticas |

P1a conserva RS1 y supera su regresión debug, fmt y build release. P2a agrupó testigo/ancla en `JoinRecord` por consumidor, compiló y produjo exactamente las mismas nueve fallas de filas propias, ocho de discriminador y 1.000 salidas D12 que P1a; no completó P2. P3a consultó la hoja proyectada del `ReadContext` de entrada solo para el literal cuyo siguiente operando era `if`, sin publicar `expr_vars`/`Deferred`. RC1 y ST1 coincidieron en **todos** los campos del oráculo ADR, pero el cambio reintrodujo el patrón de 36 fallas de discriminador y defectos D12 atribuido en `c2-commit-bisect-v1.md` a `2841cc6`. El censo P3a SHA-256 `0c0dcf9936e254d77cad241738e668f91523f3e9d1000f4da706f9a1a6e73fae`; el runner está versionado en `c3_short_census.py`. Los cuatro casos `A-unmodeled` históricos quedaron en cuatro, pero los fallos extra de iteración pasaron de 4 a 18.

## Dos reproducciones reducidas y atribución

**Defecto completo, 130 B**, SHA-256 `c059f61a29d5d11d62d69b4823f585e8d4371977dfcab5d9376145d99e26d2a2`:

```nexo
fn Main(){var a=[];var b=[];var c=[];let a0=[c[0],b[1]];let a1=[b[1],(if false then b[1] else (if true then c else a[0]))];c=[1];}
```

El oráculo completo exige solo NX-E1303 `[108,109)` con `I64`/`Array<I64>` y relación `[84,88)`. `main` y P2a dan NX-E0102 `[108,109)` con relación `[64,68)`. P3a acerca ese C al oráculo, pero **añade** NX-E0103 `[16,18)` sobre `a=[]`, falso positivo que no existe en ninguno. La bisección entre el binario P2a y el único diff P3a atribuye el cambio a la vista provisional; la reducción eliminó toda sentencia prescindible y simplificó ambos arrays y el `if`.

**D12 sin oráculo completo, 198 B**, SHA-256 `68a4c3af3c8a0c5e9491162579b746b2e18c907ebb912b83a42e44e563359bc6`:

```nexo
fn Main(){let x=1;var left=[];var right=[];var tail=[];let a0=[(if false then right[1] else (if true then tail else left[0])),true];let a1=[left[x],(if false then [left] else right),tail];tail=[1];}
```

`main` y P2a dan E0102 `[126,130)`, `[164,168)` y `[175,180)`; las dos últimas relaciones `expected_type` son `[140,147)`. P3a conserva código, subcausa, primarios y tipos, pero cambia ambas relaciones a `[106,110)`. La tercera C es opcional en el oráculo; por D12, sin oráculo completo, la salida debe permanecer idéntica a `main`. La reducción conservó esa diferencia y la igualdad P2a=`main`.

## Decisión y propuesta para B

Se aplica la parada pedida tras dos pasos sin avance **aceptable**: P2a solo reorganizó representación; P3a gana tres copias de filas propias pero pierde D12 y discriminadores, por lo que no se integra. No se altera `r9-commit-gates.json`, no se reclama referencia C3 y no se declara PASS. La causa mínima observable es que prestar una proyección por epoch sin asociar al mismo `JoinRecord` la igualdad interna comprometida, su primera incompatibilidad y la procedencia transaccional permite omitir una completación de constructor y sustituir relaciones de un consumidor distinto.

**Reasignación propuesta dentro de C3:** unir P2 y P3 en un bloque P23, con RC1, ST1 y las ocho invocaciones trasladadas del P2/P3 separado a la entrega de P23; su prerequisito es un `JoinRecord` con `EqualityId` de cada continuación, primer testigo válido y primera incompatibilidad, y `OriginRecord` por componente publicado solo al comprometer la igualdad. Medir primero ambos repros y M1–M5, después las filas propias. Si B concluye que el E0103 requiere `ConstructorDuty` de C4 y no se resuelve con esas obligaciones C3, debe proponer explícitamente la reasignación entre commits con ejemplo válido/inválido y enmienda R9; esta observación por sí sola no prueba tal dependencia. B debe revisar la propuesta antes de nueva implementación.

Permanecen sin ejecutar para una referencia C3 final: censo D12 de 5.000 y fuzz ≥60.000/≥15.000, puerta release de 20 corpus/151.188 filas, validate.sh, D14, pila `/MAP`, verify R9 y cierre v16. El JSON acompañante `c3-stop-v16.json` fija programas, firmas y hashes. Este informe registra la parada, no sustituye las puertas.
