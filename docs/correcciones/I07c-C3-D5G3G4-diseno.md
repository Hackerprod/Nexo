# I07c C3: D5, G3 y G4 sin G1/G2

Estado: diseño de A para la decisión D23; sin PASS. Base R1 `f78289d`.
Autoridad: F0-0002 §4.1.2.1–6, §13.9 y §14.10; R6-final §7
(frontera D5), §11.1 y D6; decisión D21; B r30, r33; oráculo
`scripts/i07c_rd_oracle.py`. Las salidas de `main` sirven de control de
conservación, nunca de fuente de esperados nuevos.

## Reglas y frontera causal

1. **D5, vista de rama.** `branch_accept` consume una sola vista de la
   ocurrencia `if` al terminar su comprobación, antes de aceptar cualquier
   rama cuyo valor sea ese `if` (incluidas ramas de otro `if`).
   `Deferred` significa que el tipo devuelto aún contiene una variable;
   `PartialNormal` permite prestar una continuación sana; `FailedJoin`
   indica el fracaso propio de esa unión y `tainted` refleja hijos
   necesarios fallidos. Una reserva E1303 ya decidida no es una igualdad
   `Waiting`. Se conservan la unión y el orden de brazos de `match`.
   R6-final §7, precisión D5 de v9; F0-0002 §4.1.2.5 y §13.9.
   La proyección se fija antes de `branch_accept`; no se reconstruye del
   diagnóstico al cierre. Mientras G3 no pueda distinguir `Waiting` de
   `Refuted`, conserva la vista R1, como exige r7 P3. Ningún predicado
   depende de un número de fila, span, nombre o código diagnóstico.

**Alcance reducido de C3:** D5 es un *no-op observable* respecto de R1 en
la evidencia disponible: 50.000 fuentes independientes de B, 43.628 de
seis corpus, las 852 filas y las 103 firmas no muestran diferencias; la
vista instrumentada coincidió con los flags en 44.609/44.609 usos. No se
atribuye mejora de diagnóstico a D5. C3 conserva el registro pasivo de R1
y una vista coherente con esos flags; su utilidad es estructural para C6.
G3 y G4 permanecen defectos conocidos y no son parte del producto C3.
2. **G3, referencia y testigo.** En una unión `if` sin contexto externo
   determinado, la primera continuación normal admitida fija la referencia
   con su origen. Una continuación incompatible no la sustituye. Si la unión
   queda parcial, entrega esa referencia al padre; la última hoja nunca se
   convierte por ese solo hecho en testigo. Una igualdad compatible posterior
   se conserva aunque la primera incompatibilidad ya esté reservada.
   F0-0002 §4.1.2.1–2, §4.1.2.4–5 y addendum de continuación; §13.9.
   **Dependencia:** comparar hojas posteriores a una reserva y completar
   componentes a través de proyecciones requiere G1/G2. Esos sitios se
   declaran conocidos y no se corrigen mediante un testigo inventado.
3. **G4, ancla de forma.** `Else::If` continúa la misma unión que recibió
   del padre. Un conflicto entre las formas de sus hojas no borra el ancla
   heredada ni cambia el origen `expected_type`; la igualdad incompatible
   se rechaza y las compatibles posteriores siguen vigentes. El ancla del
   brazo de `match` tiene dueño distinto del ancla de este `if`.
   F0-0002 §4.1.2.1–2, §4.1.2.4–6; R6-final D5.
   `if_else_context` de R1 borra esa ancla cuando el `if` interior tiene
   formas incompatibles y la referencia aún no está resuelta. La corrección
   de G4 elimina esa pérdida, sin crear una referencia nueva.

La independencia se decide por **obligación causal**, no por el diagnóstico
final. D5 solo proyecta registros ya publicados y conserva la ruta legacy
si falta evidencia. G4 puede conservar el ancla sin materializar una
reserva G1/G2. G3 solo puede cambiar el testigo donde una primera
continuación sana ya está identificada; los casos que precisan reactivar
igualdades pospuestas o decidir qué E0103 consume E1303 siguen abiertos.
El oráculo se aplica a cada fuente; un cambio adicional fuera de esta
frontera detiene la clase.

## Derivación manual: diez controles D5

Índices de `r8-match-main.json` y `ifjoinrecord-d21-per-commit.json`.
Cada fila debe conservar el JSON completo de `main` hasta que una regla
propia de D21 indique otro resultado. La razón de la vista se deriva de
§4.1.2.5 y de R6-final D5; el control no acredita una reparación G1/G2.

| Fila | Derivación del brazo y obligación |
|---:|---|
| 0 | `ar` frente a `1` falla en el `if`; el brazo retiene ese fallo y `match` conserva su comprobación exterior. |
| 20 | Un `match` hijo presta su resultado al brazo exterior; sus flags no se deducen del `if` nieto. |
| 46 | Como 20 sin los dos constructores `[]` ajenos: el dueño del `match` hijo permanece distinto. |
| 55 | El `if` anidado con `s` pendiente no permite inferir `FailedJoin` solo de un E0103 al cierre. |
| 56 | Dos usos de `r` y el `q` posterior requieren la misma vista tomada al aceptar el brazo, aunque luego se complete `r`. |
| 67 | D9 conserva `main`: hay testigo parcial con proyección `r[0]`; su indeterminación no se convierte en ancla concreta. |
| 76 | El fallo `ar`/`1` y el constructor `[q,r]` son causas distintas; se conservan los tres sitios de `main`. |
| 85 | Los alias `s=q` y `r=q` comparten componentes, pero cada lectura mantiene su ocurrencia; no se inventa un brazo válido. |
| 97 | `r[0]` conserva la condición de base Array y selector válido; no se fija un tipo desde el brazo de `match`. |
| 58 | D21 asigna el delta de la unión interior a G3; D5 mantiene el empalme exterior de `match` y sus propietarios. |

Los discriminadores D5 dirigidos son las 88 filas de conservación, las 15
D6 y los controles externos M1/CE-g de P1. Prueban salida de brazos, dueño
y orden, pero **no** prueban el libro G1/G2 ni proyecciones pospuestas.

## Derivación manual: diez familias G3

Los esperados completos de las filas D6 están en `r13-match-d6.json`; las
ocho D18 de D21 en `ifjoinrecord-d21-per-commit.json`. La tabla explica
la regla antes de usar esas instantáneas. `C` significa sitio causal
independiente; las obligaciones acopladas a G1/G2 se mantienen conocidas.

| Fila | Primera referencia y consecuencia ADR | Frontera |
|---:|---|---|
| 59 | `q` es primera continuación; el `false` no puede reemplazarla. El padre compara `[s,q]` con el testigo parcial, no con Bool. | G3+G4; completar `q/s` exige G1/G2. |
| 62 | `r[0]` es la primera continuación, con dependencia de su base; el `r` posterior no sustituye su origen. | G3, pero proyección pendiente: G1/G2 conocido. |
| 65 | El primer `if r else aar` presta su referencia; `[s,q]` incompatible no convierte `r[0]` en referencia nueva. | G2+G3 conocido. |
| 69 | `r[0]` aporta la referencia; el `r` interior incompatible no la reemplaza por el último `r[0]`. | G3 con proyección pendiente: G1/G2 conocido. |
| 71 | El primer `r` fija la forma Array; `[r]` falla contra esa referencia, y `[ar]` se comprueba con ella. | G3; la completación de `r` requiere G2. |
| 72 | El testigo de la unión se fija antes de `1` y de las dos asignaciones posteriores; cada asignación conserva su C. | G3, proyección/constructor y G2 conocidos. |
| 79 | El primer `r` es ancla; `ar` y `1` no eligen un nuevo origen; el `r[0]` exterior usa el testigo parcial. | G3+G4; se prueba G4 por separado. |
| 68 | `r3` aporta referencia de la primera continuación; la incompatibilidad de `ar` no borra la continuación compatible posterior. | G1/G2 conocidos. |
| 78 | El `2` inicial conserva su restricción; `q`, `true` y `ar` son tres conflictos causales distintos según sus dueños. | G1/G2 conocidos. |
| 102 | `aar` es referencia; `true` falla y `[r]` posterior conserva su igualdad compatible sin nuevo E0103. | G2 conocido. |

Esto verifica el límite de independencia: las diez salidas finales no
se pueden prometer mediante un cambio aislado de testigo. Un commit G3
solo puede aceptar un delta cuando su comparación ya está publicada y
el oráculo confirma la salida completa; tras dos intentos fallidos se
declara la clase conocida conforme a D23.

## Derivación manual: diez variantes G4

Las transformaciones de la tabla reconstruyen las diez fuentes a partir
de esta base ASCII, sin LF final:

```
fn Main(){let p=true;let ar=[1];var r=[];let a=(if p then (if p then r else (if p then ar else 1)) else r[0]);}
```

La referencia es el primer `r`, aún con elemento pendiente. El `ar`
posterior completa la forma Array, pero el `1` no la reemplaza: su C es
E1303. La continuación exterior `r[0]` se coteja con el resultado parcial
de la primera, y puede dar un segundo C propio. El oráculo independiente
`i07c_rd_oracle.py --batch` confirma los sitios, después de la derivación
por §4.1.2.2/.4/.5; la salida de R1 se midió con el binario R1 SHA-256
`8fbad0d7…`. Pares `código@inicio` abreviados; el JSON completo manda.

| Caso | Cambio respecto de la base | Oráculo | R1 | Frontera |
|---|---|---|---|---|
| G4-0 | ninguno | 1303@95, 1303@104 | 1303@95 | ancla + testigo; candidato independiente a probar |
| G4-1 | `r=[true]` final | 1303@95, 1303@104, 0102@113 | 1303@87, 1303@104, 0102@113 | G2: origen de `r` cambia |
| G4-2 | `r=[1]` final | 1303@95, 1303@104 | 1303@87, 1303@104, 0102@113 | G2: rechazo posterior espurio |
| G4-3 | `r=[[1]]` final | 1303@95, 1303@104, 0102@113 | 1303@87, 1303@104 | G2: tipo de elemento |
| G4-4 | `p=false` | 1303@96, 1303@105 | 1303@96 | mismo ancla, desplazada un byte |
| G4-5 | hoja `1`→`2` | 1303@95, 1303@104 | 1303@95 | mismo conflicto de forma |
| G4-6 | `ar=[true]` | 1303@98, 1303@107 | 1303@98 | Array<Bool> sigue siendo ancla |
| G4-7 | `else r[0]`→`else 1` | 1303@95, 1303@104 | 0103@38, 1303@95, 1303@104 | G1/G2: constructor pendiente |
| G4-8 | primer `r`→`[r]` | 0103@38; conflictos pendientes omitidos | 1303@97 | G1/G2: constructor recursivo |
| G4-9 | hoja `1`→`true` | 1303@95, 1303@107 | 1303@95 | mismo conflicto con Bool |

Los casos G4-0/4/5/6/9 prueban la conservación del ancla sin asignación
posterior; 1/2/3/7/8 exponen dependencias G1/G2 y se conservan como
defectos conocidos. El discriminador **no cubre** closures, bucles,
proyecciones anidadas ni la emisión final de reservas pendientes.

## Orden de implementación y puertas

Un commit de D5, uno de G3 y uno de G4, cada uno con regresiones nuevas;
ningún test existente cambia. Primero correr el discriminador propio y
parar al primer fallo, reducirlo y decidir con el oráculo. Seguir con
852 (pérdida, alta falsa y retirada indebida = 0; mejoras aparte), D12,
owned rows, fuzz acotado, puerta completa, pila, D14 y cuota solo para un
candidato que haya pasado la puerta anterior. D5/G3/G4 no autorizan
adoptar G1/G2 ni los 232 casos como producto.

## Ensayos posteriores al diseño (sin PASS)

D5 quedó en `4122a35` (regresión de CLI y proyección por `OccurrenceId`);
`716a983` corrigió solo el tipo de la prueba para clippy. Su discriminador
de 103 filas conservó 103/103 firmas R1, y la auditoría de 852 dio
(a)=0, (b)=0, (c)=0, (d)=0 con el binario release del ensayo. La puerta
completa del commit final se registra por separado; estos dos chequeos no
la sustituyen.

G3 tuvo dos ciclos de producto locales y **ambos se retiraron**. El primero
prestaba `first_for_anchor` en los retornos parciales; el segundo buscaba
el `IfJoinRecord.witness` del hijo por ocurrencia y lo propagaba al padre.
En la primera fila discriminadora D21:59, ambos dejaron E1303 `[213,214)`
con `Bool`/`Array<I64>` y relación a `[202,207)`, mientras el oráculo y
la tabla D21 exigen E1303 `[202,207)` con `Array<I64>`/`Bool` y relación
a `[184,185)`. La E1303 exterior `[231,236)` y E0103 `[102,104)` no
resuelven el sitio interior equivocado. Es la cadena de igualdad del `if`
anidado, no la selección final de un `Type` al salir. Por la regla de
parada de D23 no se ejecutaron 852 ni barridos para G3; el árbol volvió
al blob D5.

G4 tuvo un ciclo local con la regla general «conservar siempre el ancla».
Los discriminadores G4-0/4/5/6/9 y 1/2/3/7 coincidieron con el oráculo
completo. G4-8 fue el primer fallo: R1 tenía solo E1303 `[97,98)`;
el ensayo añadió E1303 `[89,91)` y mantuvo `[97,98)`, mientras el
oráculo exige únicamente E0103 `[38,40)` por el constructor recursivo.
El ancla de `[r]` no puede materializarse sin decidir la obligación del
constructor y la reserva que consume la igualdad, que pertenecen a
G1/G2. No se acepta un filtro por forma de fuente para omitir esa fila.
La independencia de G4 completo queda refutada; el ensayo se retiró
antes de 852 y de cualquier barrido. Una segunda variante que eligiera
un subconjunto por AST sin conservar el dueño causal de la reserva
repetiría el mecanismo excluido por D23, por lo que no se hizo.
