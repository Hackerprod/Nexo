# I07c C3, continuación 86 — informe para B

**Sin PASS.** D23 mantiene G1/G2 fuera de C3. Producto publicado: R1
`f78289d` más la vista D5 (`4122a35`, correcciones instrumentales
`716a983` y `f11ee03`). H1, la retirada de E0103 heredada de C2, no se
evalúa ni se acredita en esta continuación. G3 y G4 se retiraron tras la primera puerta
dirigida adversa de cada clase; los dos intentos G3 y el intento G4 están
descritos en `I07c-C3-D5G3G4-diseno.md`.

**Rectificación tras B r38:** D5 es un no-op observable frente a R1 en
aproximadamente 100.000 fuentes, las 852 filas y 103 firmas: cero mejoras,
pérdidas, altas falsas o retiradas indebidas. La instrumentación de B vio
vista == flags en 44.609/44.609 usos. `branch_accept` aplica esa vista a
toda rama cuyo valor sea un `if`, no solo a brazos de `match`. C3 reducido
es andamiaje estructural para C6 (registro pasivo R1 + vista coherente),
sin mejora de salidas acreditada. G3/G4 siguen distintos del oráculo.

## Discriminadores, alcance y límite

| Clase | Qué prueba | Resultado | Qué no cubre |
|---|---|---|---|
| D5 | Una regresión nueva con cuatro fuentes de brazo `match`; 103 firmas congeladas; 852 sitios contra oráculo | 4/4 fuentes, 103/103; (a)/(b)/(c)=0, (d)=0 | no materializa G1/G2 ni decide las 20 salidas G3 |
| G3 | D21:59, primera referencia del `if` interior y sitio E1303 | dos variantes fallan: obtenido `[213,214)` Bool/Array<I64>; esperado `[202,207)` Array<I64>/Bool | no se corrieron 852 ni barridos tras el fallo |
| G4 | Diez variantes del ancla de forma; primera prueba adversa G4-8 | nueve coinciden con el oráculo; G4-8 añade E1303 `[89,91)` sin causa y conserva `[97,98)` frente al único E0103 `[38,40)` esperado | el ensayo no demuestra emisiones de reservas G1/G2; se retiró antes de 852 |

Muestra reproducible para B: `docs/validation/i07c-rediseno/c3-d5g3g4-sample-for-b.json`,
40 fuentes distintas (D5 10, G3 20, G4 10), fuente y SHA por caso,
perfil y salida `check` real del binario limpio de `main` `31d91db`
(SHA-256 `28f25c2e5762722afec07bf63f1497a1bfa8dc6d5d5b10a7e93dfeffa7f27cbd`).
Las 30 filas de `match` fueron además cotejadas con `r8-match-main.json`.
La muestra **no** es una salida del candidato ni valida `run`, debug o
release cruzados.

## Tabla D21 de filas afectadas

| Contrato | Filas | Estado en esta rama |
|---|---|---|
| R2 G1/G2, fuera por D23 | 5, 37 | defecto conocido; R1 conservado |
| R3 D5 | ninguna de las 103 puede cambiar | 103/103 conservadas en el discriminador release |
| R4 G3 | 7, 57, 58, 59, 60, 62, 65, 66, 68, 69, 70, 71, 72, 73, 75, 78, 79, 80, 81, 102 | no implementadas; 59 es el primer bloqueo |
| R5 G4 | ninguna de las 103; M1 y CE-g externos se conservan | no implementada; G4-8 impide la regla general |
| D9 y conservación | 67; otras 80 | se conserva `main`; entre ellas 76 es control de tres E1303 |

La propiedad propia C3 de 24/74, 5/45 y 9/13, con las filas
reasignadas por D15/D16 a C4/C6, **no se ha acreditado**. El binario
de D5 no cambia las 103 firmas y no implementa los deltas G3: no sería
correcto declarar el corte completo por la conservación. D12 completo,
owned rows, 100.000 fuentes y generadores acotados de la continuación 79
quedan **NO EVALUADOS** para el cierre C3 por la parada dirigida de G3/G4.

Para D5 aislado, la puerta completa `sh scripts/validate.sh` en clon limpio
de `f11ee03` terminó con exit 0 (fmt, clippy `-D warnings`, 2233/2233
debug, 2235/2235 release y las sondas de pila Option/Result 5/5 a 65 KiB).
La comprobación RD manual dio 152/152 `check`/`run`, sin diferencia. El
`/MAP` del mismo árbol midió 28.784 B de `drive` y 33.032 B de
`resume_non_match`: pareja 61.816 B, margen 4.744 B ante 66.560 B;
conserva el tamaño de R1 y supera el margen exigido de 1.000 B.

**Repetición c87 de la pila:** bajo `heavy-lock` exclusivo, sin otra
compilación del carril, se recompilaron R1 y C3 en el mismo perfil con
binarios distintos (SHA-256 `3cca980a…` y `be7c592b…`). En 105 pares
intercalados de `result_match126` a 65 KiB, R1 falló 9/105 = 8,57 %
(Wilson 95 %: 4,57–15,49 %), C3 15/105 = 14,29 % (8,85–22,24 %).
Carga media de CPU registrada por `GetSystemTimes`: 34,7 % durante 12,1 s.
La prueba exacta unilateral de Fisher da p≈0,139; no acredita que C3 sea
significativamente peor. El JSON por intento y el arnés están en
`docs/validation/i07c-rediseno/c3-stack-rate-c87.json` y
`c3_stack_rate.py`. La serie preliminar que reutilizó por error el mismo
binario quedó invalidada y no cuenta como evidencia. La sonda de 65 KiB
sigue no determinista y la puerta final continúa pendiente.

Para estabilizar la puerta sin elevar la pila, C3 extrajo la entrada de
`if` de `Checker::drive` a `enter_if` con `#[inline(never)]`, siguiendo
`f921810` sin traer su lógica G1/G2. La medición nueva, con binarios R1/C3
distintos y 105 pares, dio R1 6/105 (5,71 %, Wilson 95 %: 2,64–11,91 %)
y C3 0/105 (0 %, 0–3,53 %), CPU media 35,4 %. Archivo
`c3-stack-rate-extracted-c87.json`. La cuota TYPES 15/16/17 y diez H1
reproducidos desde `d563086` dan C2 == C3; en los diez H1, la diferencia
de `main` consiste exclusivamente en E0103 retiradas y C3 conserva esa
retirada. `c3-c87-quota.json` y `c3-c87-h1.json` fijan hashes y salidas.
La segunda cuota de cinco fuentes (`c3-c87-quota-five.json`) midió
fronteras 13/12/9/8/30, L−1/L/L+1: C2 == C3 en las quince ejecuciones,
E0003 solo en L+1 (limit 32, observed 33) y el resto de diagnósticos es
subconjunto exacto de la ejecución sin cuota. La puerta completa y los
20 corpus quedan por ejecutar sobre este árbol.

La primera puerta completa sobre `b682833` falló en dos tests del mismo
auditor C0: la extracción trasladó una llamada `span_key` de
`resume_non_match` a `enter_if`, sin actualizar la lista de reubicaciones
revisadas. `scripts/i07c_c0_span_audit.py` ahora exige exactamente ese
traslado de FactId y conserva las otras 239 entradas del inventario
congelado en orden; su autocontrol rechaza una llamada plantada y una
expresión cambiada en el ayudante. La puerta se repetirá sobre el commit
que incluye la corrección; la primera ejecución **no** cuenta como verde.

D14 sobre 8.000 lecturas, tres pares intercalados bajo el cerrojo:
mediana C2-PERF `9f1539f` 100,206 s; D5 `f11ee03` 105,026 s, +4,81 %
(límite +10 %). Los seis procesos dieron salida, exit y stderr idénticos;
serie y hashes en `c3-d23-d14-d5-vs-c2.json`. La primera medición con el
C2-min equivocado `4116b2` se descartó y no forma parte de la razón.
Cuota TYPES 32: las fuentes normativas de 15/16/17 declaraciones dieron
salidas idénticas byte a byte en C2-PERF y D5; 15/16 aceptadas, 17 con
NX-E0003 en L+1. Evidencia en `c3-d23-quota-d5-vs-c2.json`. Esta frontera
de andamiaje no prueba el consumo de cuota de una rama D5 concreta.

G1/G2 y las obligaciones G3/G4 que dependen de ellos quedan como defectos
conocidos en `docs/I07c-PENDIENTE.md` y `Pending.md`, con revisión en la
próxima campaña vigente. Los 232 casos históricos son frontera de
investigación, no solución.
