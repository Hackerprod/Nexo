# I07c C3 — G1+G2: libro y reserva por consumidor (propuesta A)

Estado: diseño y referencia ejecutable para revisión B; **sin PASS**. Base R1
`f78289d`; R2 `64eb124` es solo antecedente experimental y no se integra.
Autoridad: F0-0002 §§4.1.2.1–2, 4.1.2.4–5, 11.1 y 13.9; IfJoinRecord r7
P3–P4; diagnóstico G1 r38 y parada G2 r38. Si una traza exige cambiar una
columna normativa del ADR, se detiene la referencia y se vuelve al Flujo A.

## Continuación 82: bloqueo lógico de los criterios de cierre

**Resuelto por el coordinador en la continuación 83.** Esta sección conserva
el diagnóstico histórico de la puerta anterior; ya no bloquea. La puerta
actual cuenta pérdida `(oráculo ∩ R1) - candidato`, alta falsa
`(candidato - R1) - oráculo`, retirada indebida `(oráculo ∩ main) - candidato`
y mejora `(candidato - R1) ∩ oráculo` por `(código, span)` con multiplicidad.
`main` y R1 dieron idénticos sitios en las 852 fuentes al ejecutar el binario
de main `2baa7448…de3ae96`. El recuento y los 573 casos clasificados están en
`c3-g1g2-oracle-reclassification.json`; de las 689 altas históricas, 41 son
mejoras, 648 son falsas. Quedan 631 pérdidas y 648 altas falsas: el ensayo
replay continúa rechazado. La muestra congelada de 30 fuentes distintas,
D1–D3 y las 12 filas de ablación está en `c3-g1g2-derivation-inputs.json`.
Ese archivo **contiene datos para derivar**, no una derivación automática ni
un resultado de implementación. No se implementa hasta completar la
derivación manual de las 45 entradas y cotejarla íntegramente con el oráculo.

### Derivación manual parcial, casos 1–18 de la muestra

Los 18 casos son fuentes distintas; IDs, fuentes exactas, SHA y oráculo
completo constan en `c3-g1g2-derivation-inputs.json`. Se derivan con el mismo
esquema causal y con las variantes indicadas abajo, no tomando el diagnóstico
del candidato como premisa:

1. `q=[]` y `r=[]` introducen dos obligaciones propias y dos elementos
   indeterminados α y β. `ar`, `aar` y `r3` tienen uno, dos y tres niveles de
   Array completos de `I64`. `p` es Bool; ninguna de esas condiciones falla.
2. En el `if` externo, la primera continuación establece la referencia
   concreta `I64` (`1`/`2`) o `Bool` (`true`). El `else if` posterior se aplana
   para esa comparación (§4.1.2.4). El dueño de cada igualdad pospuesta es
   **esa ocurrencia del `if` externo**, con el ordinal de la lectura de `q` o
   `r`; la causa es la hoja leída, el destino es el constructor `Array<α>` o
   `Array<β>` de esa lectura, y el origen esperado es la primera continuación.
   No existe una igualdad admisible `q=ar`, `r=aar` o `q=r3`: son hojas
   posteriores comparadas con la referencia escalar, no entre sí.
3. La comparación escalar/Array se rechaza atómicamente. El primer Array
   pendiente no da `found_type` serializable; su conflicto se omite al cierre
   porque su propio `[]` emite E0103 (§4.1.2.2). La continuación Array
   concreta posterior no reabre la reserva única de E1303 de esa unión
   (§4.1.2.4), ni completa el elemento de la lectura pendiente. No puede
   usarse el resultado fallido de la unión como dato de `Print`, `==` o del
   array que la envuelve (§4.1.2.5).
4. En 1–16 las obligaciones de `q` y `r` permanecen y la salida son
   `NX-E0103@[67,69)` y `NX-E0103@[76,78)`, exactamente los dos sitios del
   oráculo. Los distintos escalares, Array concretos y consumidores
   posteriores no cambian esta conclusión. En 17, `r=q` une α y β sin fijar
   ninguno y conserva **ambas** obligaciones propias: los mismos dos sitios.
   En 18, `r=ar` **precede** al `if` y fija β=I64; `q` sigue indeterminado:
   solo `NX-E0103@[67,69)`. El candidato replay pierde una o dos de esas
   obligaciones e inventa E1303 sobre el primer Array pendiente; ningún
   sitio así añadido está en el oráculo de estos 18.

| Caso | Referencia primera | Lectura pendiente / destino | Hoja posterior | Diferencia de contexto que se comprobó |
|---|---|---|---|---|
| 1 `c1-nueva2:3711` | `1:I64` | `r` / β | `ar` | resultado en `let` |
| 2 `c1:16357` | `1:I64` | `q` / α | `r3` | resultado en `let` |
| 3 `c1:5895` | `1:I64` | `q` / α | `ar` | resultado en `let` |
| 4 `c1:6327` | `2:I64` | `r` / β | `ar` | resultado en `let` |
| 5 `c1:2119` | `1:I64` | `r` / β | `aar` | resultado en `let` |
| 6 `c1:14525` | `1:I64` | `q` / α | `aar` | `if` como primer elemento de Array sin elemento externo concreto |
| 7 `c1:16918` | `true:Bool` | `r` / β | `r3` | `Print` aporta dominio no unitario |
| 8 `c1:2334` | `true:Bool` | `q` / α | `ar` | resultado en `let` |
| 9 `c1:8931` | `true:Bool` | `r` / β | `r3` | resultado en `let` |
| 10 `c1:9988` | `true:Bool` | `r` / β | `ar` | resultado en `let` |
| 11 `c1-nueva2:6390` | `true:Bool` | `q` / α | `aar` | `Print` aporta dominio no unitario |
| 12 `c1-nueva:1333` | `true:Bool` | `q` / α | `aar` | resultado en `let` |
| 13 `c1-nueva:394` | `2:I64` | `r` / β | `ar` | `==ar` necesita resultado válido del `if` |
| 14 `c1-nueva:5103` | `true:Bool` | `r` / β | `aar` | `Print` aporta dominio no unitario |
| 15 `c1-nueva:5869` | `1:I64` | `r` / β | `r3` | `==ar` necesita resultado válido del `if` |
| 16 `c1:11385` | `true:Bool` | `r` / β | `aar` | resultado en `let` |
| 17 `c1:697` | `1:I64` | `r` / β | `r3` | `r=q` posterior une β=α, sin concretar |
| 18 `c1-nueva:4590` | `1:I64` | `q` / α | `ar` | `r=ar` anterior fija β=I64, no α |

El dueño en cada fila es la ocurrencia del `if` externo de esa fuente; la
causa es la lectura de la tercera columna y el destino es su componente
indicado. El conflicto reservado no autoriza la igualdad con la cuarta
columna. Esta tabla explica por qué las dos obligaciones E0103 permanecen
salvo en 18, y por qué el E1303 que el ensayo añadió en la lectura pendiente
es falso aun cuando otro Array tenga tipo completo.

Esta prueba fija una regla de admisibilidad: una hoja posterior no puede
completar un constructor pendiente por mera coincidencia de forma si su
única ruta hacia él pasa por una igualdad **rechazada** con el testigo de su
consumidor. La clave es la identidad de la igualdad y del dueño, no el tipo
final del componente ni el span compartido. Una continuación hermana sí
puede completar ese constructor cuando existe una igualdad compatible propia
entre ambas hojas que se conserva aunque un hijo o condición falle; esa
segunda situación se comprueba en D1–D3 y en la muestra restante.

### Derivación manual parcial de D1–D3

* **D1.** `z=[]` establece `Array<α>`. Las condiciones `1` de los dos `if`
  interiores incumplen Bool en `[38,39)` y `[92,93)`; estos son dos C propios.
  La comparación de `z` con `false` reserva el conflicto de forma. El `if`
  que recibe como ramas el resultado interior y `[1]` permite usar el testigo
  parcial normal `z` solo para esa unión exterior (§4.1.2.5). Al comparar la
  hoja hermana `[1]`, registra en ese punto una igualdad compatible:
  dueño = unión exterior de esas ramas, causa = esa hoja válida, destino =
  elemento α del constructor de `z`, que queda `I64`; no se reejecuta la
  comparación fallida. Al cierre, el conflicto reservado con `false` ya es
  serializable y da `NX-E1303@[106,111)`. Los tres sitios coinciden con el
  oráculo; `[1]` no causa E1303 propia.
* **D2.** `x=[]` establece `Array<α>` y `k` Bool. Cada condición literal `1`
  falla en `[55,56)` y `[84,85)` pero no cancela las restricciones de sus
  continuaciones. La comparación anterior de `x` con `k` reserva la
  discrepancia de forma en la ocurrencia del primer `else if`. En el `if`
  posterior, `[1]` comparte unión con la lectura de `x`: su igualdad
  compatible se registra al visitar la hoja, con dueño = esa unión, causa =
  `[1]`, destino = α de `x`; se fija α=I64. La hoja escalar `1` incompatible
  con `Array<I64>` produce E1303 en `[112,113)` para su propio consumidor;
  la reserva anterior con `k` se completa como E1303 en `[69,70)`.
  Coinciden los cuatro sitios del oráculo y desaparece la E0103 de `x`.
* **D3.** `n=[1]` fija `Array<I64>`; `w=[]` crea `Array<α>`. En el primer
  inicializador, el `if` interior compara las hojas hermanas `n` y `w`:
  registra al visitar `w` la igualdad compatible, dueño = esa unión,
  causa = lectura de `w`, destino = α de `w`, y fija α=I64. Las condiciones
  literales `1` de `[40,41)`, `[58,59)` y `[101,102)` fallan por separado;
  ninguna revierte esa igualdad compatible entre ramas. En el último `if`,
  `w` ya completo se compara con `false` y da E1303 en `[143,148)`.
  Son los cuatro sitios del oráculo, sin E0103 de `w`.

**Pendiente antes del paso 2:** derivar individualmente 25–30 y las doce
filas de ablación, incluido dueño, causa, destino y contaminación de cada
igualdad, y confirmar que el conjunto final de sitios y registros coincide
con el oráculo. No hay 100 % manual todavía; `src/` sigue en R1.

### Derivación manual adicional, casos 19–24

* **19 (`…2479`) y 23 (renombrado `:alpha`).** Los usos `q[0]` tienen una
  base Array establecida y una relación condicional con su elemento; `r=[]`
  conserva su propia obligación. En el `if` que contiene `true`, las lecturas
  de `r` son continuaciones frente a un testigo escalar; la igualdad de forma
  se rechaza y no se publica una arista hacia β de `r`. La hoja `ar` es otra
  continuación del mismo consumidor, no un contexto para `r`. `s=[[true]]`
  fija solo `s`. Al cierre, dueño de la reserva omitida = `if` que consume la
  lectura `r`, causa = esa lectura, destino = β todavía indeterminado;
  `NX-E0103` del constructor `r` queda en `[61,63)` / `[71,73)`.
* **20 (`…2557`) y 24 (renombrado `:alpha`).** `q` y `ar` fallan donde se
  usan como condiciones Bool; esas cuatro comprobaciones tienen dueños y
  primarios propios, independientes de las ramas. El `if p then true else
  aar` reserva su comparación en la hoja `aar`: dueño = ese `if`, causa =
  `aar`, destino = raíz de su resultado, conflicto Bool/Array completo.
  El `if q` que lo contiene conserva el testigo parcial Bool para comparar
  la rama `[q]`: dueño = `if q`, causa = `[q]`, destino = raíz del resultado
  parcial, conflicto también completo. No se necesita el valor de la
  condición fallida para comparar esas ramas (§4.1.2.5). `r=[]` no recibe
  una igualdad compatible que concrete su elemento desde ese resultado
  inválido y emite E0103 en `[61,63)` / `[71,73)`. Los dos conflictos de
  rama son E1303 en `[113,116)` y `[123,126)` / `[131,136)` y `[143,148)`.
  El ensayo sin replay retiró indebidamente el segundo de cada par.
* **21 (`…2970`).** La primera unión de `1` y `r[0]` puede fijar el
  elemento de `r` porque la base `r=[]` ya tiene forma Array y el índice es
  válido: dueño = ese `if`, causa = lectura proyectada, destino = elemento
  de `r`, compatible con `I64`. No hay igualdad compatible que fije los
  elementos de `q=[]` ni `s=[]`: las apariciones de `[q]` no convierten en
  admisible una relación que exigiría el resultado contaminado de otra
  unión. Ambos constructores conservan E0103 en `[52,54)` y `[70,72)`;
  el replay retiró la segunda obligación.
* **22 (`…1954`).** `if ar` falla su condición Bool, pero la comparación
  de sus continuaciones `ar` y `1` es independiente de esa condición.
  Dueño = ese `if`, causa = hoja `1`, destino = raíz del resultado de la
  unión, referencia `Array<I64>` de la primera continuación. La igualdad
  incompatible se reserva y denuncia como E1303 en `[115,116)`. El segundo
  `if ar` conserva su E0102 en `[190,192)` y `s=[]` su E0103 en `[70,72)`;
  ninguna condición fallida retira el E1303 de la primera unión. La
  ablación sin replay sí lo retiró, aunque no aparecía alta falsa.

En 19–24, los sitios calculados mediante estas restricciones coinciden con
los del oráculo congelado (los demás E0102 independientes están enumerados
con sus primarios en el archivo de entradas). **Pendientes 25–30 y las
otras filas de ablación**; la derivación total sigue incompleta.

La derivación a mano de los 30 casos estratificados, D1–D3 y los 12 de la
ablación **no está terminada**. No se ha modificado producto ni se infiere PASS.
Antes de avanzar al código se detectó una incompatibilidad entre dos criterios
de la tarea: coincidir al 100 % con el oráculo de los 852 programas y obtener
`added_sites=0` en `check_g1g2_reference.py`. Este auditor define `added_sites`
como `after_sites - before_sites`, donde `before` es R1; no lo define como
`after_sites - oracle_sites`. Por tanto, si el oráculo exige un sitio ausente
de R1, cualquier salida exacta al oráculo incurre necesariamente en un alta.

Se comprobó cada una de las 852 fuentes mediante `scripts/i07c_rd_oracle.py`
contra el oráculo guardado: **0 discrepancias de sitios**. En 106 filas (83
fuentes distintas), el oráculo exige 191 ocurrencias de sitio ausentes de R1.
La lista reproducible de filas, SHA de fuente y sitios forzosos está en
`I07c-G1G2-criterio-imposible.json`. Incluso una implementación perfecta
respecto al oráculo sumaría al menos 191 altas bajo la definición actual del
auditor. Esta cota no depende de la estrategia de replay ni del orden de
drenaje. La exigencia simultánea `oracle exacto` y `added_sites=0` es
insatisfacible en el conjunto actual de 852.

### Derivación manual de un testigo (fila `c1-nueva2:522`)

Fuente exacta, SHA-256
`64d8f659058f13565f361228f85592dd53c63f7c9686af84ec74f45db877837e`:

```nexo
fn Main(){let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];let a0=(if p then 2 else (if p then q else r[0]));r=[true];}
```

1. `q=[]` crea `Array<α>` con obligación propia en `[67,69)`;
   `r=[]` crea `Array<β>` en `[76,78)`. Ninguna condición `p` falla.
2. La unión exterior no recibe contexto concreto. Su primera continuación
   `2` `[97,98)` fija el testigo `I64` (§4.1.2.4). En la continuación
   posterior, `q` aporta un constructor `Array<α>` todavía incompleto y
   `r[0]` aporta el elemento `β` de la base Array ya establecida. La igualdad
   de `r[0]` con el testigo exterior `I64` debe registrarse al posponerse:
   dueño = ocurrencia de la unión exterior, causa = resultado normal de
   `r[0]`, destino = componente `β`, origen esperado = `2` `[97,98)`.
   No depende de resolver `α` de `q`. La igualdad conflictiva que involucra
   a `q` conserva su propia causa; no puede impedir que la continuación
   hermana fije `β` (§4.1.2.2, .4–5).
3. La asignación posterior `r=[true]` compara `Array<β=I64>` con
   `Array<Bool>`. Su hoja `true` `[132,136)` es el primer conflicto
   serializable de esa causa, `NX-E0102/type_mismatch`, esperado `I64`,
   encontrado `Bool`, origen esperado `[97,98)` y origen encontrado
   `[132,136)` (§4.1.2.2, §13.15). La tentativa se rechaza atómicamente;
   no sustituye `β` (§4.1.2.1–2).
4. `α` de `q=[]` permanece irresuelto y produce `NX-E0103` en `[67,69)`.
   El conflicto pendiente sobre la hoja `q`, que necesitaría serializar un
   tipo incompleto, se omite por esa obligación (§4.1.2.2, .5).

Salida final del oráculo: `NX-E0103@[67,69)` y
`NX-E0102/type_mismatch@[132,136)` (`I64`/`Bool`). R1 emite
`NX-E0103@[67,69)` y `NX-E1303@[122,126)`; carece del
`NX-E0102@[132,136)`. Así, coincidir con el oráculo exige al menos un
`added_site` frente a R1 en esta sola fuente. Una regla local que silencie
ese diagnóstico para pasar la auditoría violaría la fijación y el sitio
causal de §§4.1.2.2 y 13.15.

**Decisión pendiente del coordinador:** fijar un criterio coherente: (a)
auditar altas prohibidas como `after_sites - (before_sites ∪ oracle_sites)`
para permitir reparaciones exigidas, conservando cero retiradas requeridas,
o (b) mantener `after-before=0` y retirar del conjunto de 852 los casos
en que el oráculo exige altas frente a R1, con una puerta normativa separada
para esos casos. Hasta esa decisión, la derivación completa y el paso de
implementación quedan detenidos para no construir contra una puerta
imposible. Ninguna de estas opciones se adopta aquí.

## Identidad y datos

Una unión `if` tiene `owner=(ConsumerId,OccurrenceId)` y una sola agenda por
propietario. `Continuation` guarda `owner`, ocurrencia de hoja, ordinal de
recorrido del AST (contexto, hijos escritos, resultado), camino de anidamiento,
span del valor, `Type`/variable, `OriginFact`/causa, `target_component`,
`EqualityId` lógico `(owner,ordinal,entry_epoch)` y estado `Valid`, `Failed`
o `Contaminated`. `Failed` distingue condición, contexto, ancla y error
propio; la condición fallida no convierte una hoja independiente en inválida
para **su** unión. `Contaminated` marca un resultado que depende de una
operación, constructor o hijo ya fallido. `target_component` se captura al
entrar y se resuelve a raíz actual al aplicar, sin cambiar la procedencia de
entrada. Las hojas de un `else if` posterior a la primera referencia se
aplanan, incluida su primera hoja; un `if` de la primera continuación entrega
su testigo parcial tras su unión interna (§4.1.2.4–5, r7 P4).

`DiagnosticReservation` guarda `owner`, `EqualityId`, causa/obligación,
`OriginFact`, sitio, tipos y estado `Reserved`, `Consumed`, `Withdrawn` o
`Reported`. La clave no es el span ni el bit `FailedJoin`: dos uniones pueden
tener el mismo sitio y una unión puede recorrer varias hojas del mismo
binding (§4.1.2.1, §4.1.2.4). Una igualdad rechazada se conserva en el libro
sin publicar sus cambios; el `NodeJournal` revierte **solo ese intento**.
Una igualdad compatible posterior conserva su propia identidad y se publica
aunque haya una reserva previa (§4.1.2.2).

## Drenaje único al cierre de función

1. Congelar agendas por dueño y orden lógico, resolver las dependencias de
   hojas; aplicar al componente todas las igualdades compatibles, cada
   `EqualityId` una vez, en orden de §4.1.2.1. Una incompatibilidad se revierte
   atómicamente, queda `Refuted` y reserva el primer sitio propio; se sigue
   con las hojas independientes. `Waiting` no se denuncia. Los usos posteriores
   compatibles completan tipos y procedencia sin reescribir el orden de
   entrada (§4.1.2.2).
2. Antes de drenar `PendingDeferredJoin`, adjudicar **cada** reserva y
   conflicto diferido a su `owner` de creación. Resolver a punto fijo
   constructor, resultado y dependencias. Una E0103/E0113 consume la reserva
   solo si es el deber **de la misma causa** todavía irresuelto al cierre;
   una E0103 histórica o de hermana no basta. Un resultado fallido retira
   (`Withdrawn`) únicamente conflictos que dependen de él; no retira la
   restricción propia de otra hoja ni otra unión (§4.1.2.2, §4.1.2.5).
3. Materializar, en orden normativo, solo el primer conflicto `Refuted`
   serializable de cada unión **sin** contexto externo concreto: ambos tipos
   determinados y evidencia normal independiente. Pasar a `Reported`; nunca
   emitir de nuevo `Consumed`, `Withdrawn` o `Reported`. Con contexto externo
   determinado, cada hoja que incumple **ese** contexto conserva su E0102
   propia; no se convierte en E1303 de la unión. Una consecuencia de una
   E0102/E1303 propia ya denunciada o una hoja contaminada/hermana no adquiere
   reserva nueva del padre (§4.1.2.4–5, §13.9).
4. Cerrar los constructores propios que permanezcan irresueltos (E0103/E0113)
   y después propiedad/E0103 restante, con supresión de resultados derivados
   ya fallidos. La adjudicación precede a la emisión aunque el código vigente
   drene primero los `PendingDeferredJoin`; invertir esos dos pasos es
   precisamente la causa de los ocho E1303 falsos de D1–D3 (§4.1.2.2,
   §4.1.2.5, §13.9). Ningún orden de visita de hermanas cambia el conjunto
   final porque la clave es el dueño y el ordinal AST, no el orden del `HashMap`.

`branch_accept` consume una vista D5 fijada antes de la llamada: G1/G2 no la
recalculan al cierre. Un Join propio `Waiting` que pueda cambiar el testigo
mantiene F=1; uno `Refuted` con reserva decidida no es `Waiting`. Si el
journal no decide la vista antes de `branch_accept`, se registra la
ambigüedad y se usa `legacy` solo según r7 P3, sin elegir por ID o span.

| Transición | Cambia con G1+G2 | Permanece |
|---|---|---|
| G3 referencia/testigo | libro conserva primera hoja admisible y las posteriores; `Partial` presta testigo cuando corresponde | externo determinado se distribuye al entrar; hoja con error propio no presta testigo (§4.1.2.4–5) |
| G4 ancla | comparación propia lleva dueño de brazo/hoja y `EqualityId`; el hijo no hereda la reserva del padre | ancla de `match` se fija antes del brazo y se compara una vez (r7 P4) |
| D5 `FailedJoin`/`PartialNormal` | conflicto propio `Refuted` queda decidido antes de `branch_accept` cuando el journal lo permite | vista anterior a `branch_accept`, `legacy` solo por ambigüedad documentada; ningún recálculo al cierre (r7 P3) |

## Invariantes, coste y restauración

Cada conflicto serializado tiene exactamente un `owner` y un `EqualityId`;
cada `EqualityId` carga cuota y se publica o rechaza una sola vez. Una reserva
`Consumed` nunca vuelve a `Reported`; una `Reported` no se desplaza por una
igualdad posterior. Cada E1303 sin externo corresponde al primer conflicto
propio serializable y hay como máximo una por unión. Una E0103 consume solo
la reserva de su causa; una hoja hermana contaminada no modifica el veredicto
de una igualdad independiente. El cierre es invariante al orden físico de
drenaje de hermanas. Se comprueban en la referencia por dueño/causa, no por
una lista de spans (§§4.1.2.1–2, 4.1.2.4–5, 13.9).

El coste físico es O(H+E log E) por H hojas y E igualdades registradas más el
trabajo de unificación existente; índice por dueño/causa evita escanear todas
las reservas por cada conflicto. `type_solver_steps` cobra una vez cada
restricción y par lógico realmente procesado; no se reinicia en planificación,
función o replay (§11.1). D14 N=8.000 exige cociente R2/R1 ≤1,10, sin cambiar
resultado. Libro, reservas, estados y mapas de `EqualityId` viven en
`InferenceGraph`: `AtomicEnd` clona/restaura todo, `NodeJournal` restaura cada
tentativa rechazada, y el inicio de la función siguiente vacía el registro.
Una salida por cuota deja solo el prefijo convergido y NX-E0003 conforme a
§11.1; no materializa diagnósticos desde un estado provisional.

## Continuación 84: admisibilidad causal y seis fuentes restantes

La tabla siguiente cierra la muestra estratificada 25–30. Cada referencia de
sitio corresponde a la fuente ASCII y al diagnóstico completo, incluidos
tipos y relaciones, de `c3-g1g2-derivation-inputs.json`. La identidad del dueño
es siempre la **ocurrencia de unión indicada**, no el binding leído. Una
igualdad de una unión interior que fija un componente se publica aunque otra
unión exterior rechace su propio resultado (§4.1.2.1–2, §4.1.2.5).

| Caso | Igualdad admisible y destino | Reserva propia / resultado derivado |
|---|---|---|
| 25 `c1-nueva2:7981` | En `if p then q else ar`, la hoja `ar` comparte constructor con `q` y fija su elemento α=I64; el dueño es esa unión interior. `r=ar` fija independientemente β=I64. | En el primer brazo exterior, la unión cuya referencia procede de `q:Array<I64>` compara la hoja `1:I64` `[127,128)` y reserva E1303 Array/I64. El Array exterior y la lectura posterior de `q` no autorizan E1303 nuevas sobre `[134,135)` ni `[154,155)`. Resultado: solo E1303 `[127,128)`. |
| 26 `b:409` | La unión interior de `q` y `[ar]` relaciona `q:Array<α>` con `Array<Array<I64>>` y fija α=`Array<I64>`; `r=q` relaciona después los dos constructores pendientes y completa β. Cada igualdad pertenece a su unión o asignación fuente. | La unión exterior tiene primera referencia `2:I64` y compara `q:Array<I64>` en `[126,127)`: su único E1303 es I64/Array. `[ar]` y `[q]` son consecuencias de sus consumidores interiores; el conflicto exterior no se reemite en `[133,137)` ni `[165,168)`. |
| 27 `b-projections-2026112403.json:1866` | Las proyecciones `s[0]` y `q[0]` conservan la arista condicional de su **propio** Array; la asignación `q=ar` se comprueba en su RHS y no sustituye una fijación anterior. Cada comparación de hojas en los dos `if` tiene dueño distinto; `s` sigue con obligación propia solo donde ninguna igualdad compatible concreta su elemento. | El primer conjunto de uniones conserva E1303 en `s` `[102,103)` y `ar` `[121,123)`; el segundo, E1303 en `[q]` `[182,185)`; la asignación conserva E0102 en `ar` `[190,192)`. Solo `r=[]` conserva E0103 `[61,63)`. La E1303 del ensayo en `[175,176)` depende del resultado de una unión ya fallida y no tiene reserva propia. |
| 28 `c1-nueva2:6364` | Las lecturas de `r` y `q` de las uniones interiores mantienen igualdades compatibles entre α y β; `r=q; q=r` conserva esa relación pero no puede validar una comparación de forma rechazada. La continuación `r3` proporciona el tipo completo de la referencia en su consumidor. | La hoja `true` `[126,130)` contradice `Array<Array<Array<I64>>>`; la hoja `aar` `[183,186)` contradice esa misma forma en **otra** unión. Son dos reservas propias E1303. `[136,137)` y `[167,168)` dependen de resultados ya incompatibles y no generan reservas adicionales. |
| 29 `c1:2962` | La hoja hermana `r3` determina el constructor que comparte con `s` en la unión interior correspondiente; `[q,r]` conserva solo sus igualdades compatibles. El dueño de cada relación es su unión interior, aunque el `if` exterior termine rechazado. | En la unión de referencia `Array<Array<Array<I64>>>`, la hoja escalar `1` `[135,136)` es la primera incompatibilidad serializable: un E1303. Las hojas `[q,r]`/`s` posteriores `[142,147)`, `[166,167)` y `[184,185)` no tienen un resultado normal independiente de sus uniones fallidas para originar E1303 del padre. |
| 30 `b-projections-2026112401.json:809` | `r[0]` conserva su relación condicional con el elemento de `r`; las uniones de `[q,r]`, `q` y `s` tienen dueños distintos. La asignación `r=[[ar]]` concreta el tipo de `r` antes de comprobar `r=s`; las igualdades rechazadas no alteran ese tipo. | La comparación propia con `q` `[148,149)` reserva E1303 de Array de cuatro niveles frente a tres. Las asignaciones posteriores denuncian E0102 en `q` `[185,186)` y `s` `[198,199)` con sus tipos completos. `[167,168)` depende de la unión ya fallida; no reserva otro E1303. |

Estas seis derivaciones dan exactamente los sitios del oráculo de sus seis
fuentes. Los casos 25–30 son *solo alta falsa frente al oráculo del ensayo*:
no se infiere que R1 ya sea correcto; los sitios exigidos ausentes de R1 son
mejoras y se contabilizan aparte.

### Las doce filas de ablación: cuatro fuentes y sus alias

La ablación contiene cuatro fuentes distintas, cuatro alias con sufijo `.json`
de fuente idéntica y cuatro renombrados `:alpha`. Hay **doce sitios** perdidos
pero **nueve registros** completos perdidos: los tres E1303 de la familia
2567 no estaban en los registros requeridos de la auditoría, aunque sus sitios
sí son normativos. Cada fila conserva su fuente y SHA en el JSON congelado.

| Filas | Igualdad / dueño / causa / destino | Reserva exigida, y por qué no la retira un hermano |
|---|---|---|
| 1,5,6 (`2853`) | `r[0]` se compara con `true` en su unión interior y fija el elemento de `r` a Bool; la unión que compara el resultado de ese brazo con la lectura `r` conserva la causa `r`. La otra unión que compara la primera continuación con `q` posee **su propia** igualdad de hoja, causa `q`, destino raíz de esa unión; la condición `p` es válida. | E1303 en `r` `[169,170)` y E1303 en `q` `[199,200)` (renombrado `[199,202)` y `[235,238)`). La reserva de `q` tiene dueño distinto de la de `r`; la contaminación de `[q,r]` y de la envoltura Array no la consume. Sin libro se pierde la segunda. |
| 2,7,8 (`1954`) | En `if ar then ar else 1`, el dueño de la igualdad de resultado es ese `if`; `ar` fija la referencia `Array<I64>`, la causa de la incompatibilidad es `1`, destino raíz de esa unión. El fallo de la condición `ar` es una igualdad Bool separada. | E1303 en `1` `[115,116)` (renombrado `[135,136)`) sobrevive aunque el `if` exterior o el siguiente `if ar` fallen. E0102 en las dos condiciones `ar` y E0103 propio de `s=[]` sobreviven. Las comparaciones de `[142,146)`, `[163,168)` y `[226,230)` no aportan reservas causales adicionales. |
| 3,9,10 (`2557`) | En `if p then true else aar`, el dueño de la igualdad de resultado es esa unión: referencia Bool, causa `aar`, destino raíz. En el `if q` envolvente, el resultado parcial de la primera rama se compara con `[q]`: otra igualdad, otro dueño, causa `[q]`, destino raíz de la unión envolvente. Las condiciones `q` y `ar` tienen restricciones Bool independientes. | E1303 en `aar` `[113,116)` y en `[q]` `[123,126)` (renombrados `[131,136)` y `[143,148)`). Quitar replay retira indebidamente la segunda reserva. E0103 de `r=[]` y las cuatro E0102 de condiciones/asignaciones permanecen; el `1` posterior no recibe el resultado fallido como testigo. |
| 4,11,12 (`2567`) | En `if 1 then 1 else true`, la condición `1` falla Bool, pero sus ramas normales conservan una igualdad **propia**: referencia `1:I64`, causa `true`, destino raíz de esa unión. La condición fallida no invalida la comparación independiente de ramas. | E1303 en `true` `[156,160)` (renombrado `[180,184)`) sobrevive; la ablación la pierde. E0102 en la condición `1` y en la asignación `q=[[ar]]`, más E0103 propios de `q=[]` y `r=[]`, permanecen. La unión `s`/`aar` no crea otra reserva serializable en `[127,130)`. |

**Reglas de admisibilidad para el libro (ADR §4.1.2.1–2, .4–5; §13.9).**

1. Una hoja está contaminada para **un consumidor dado** si su tipo o su
   normalidad necesita el resultado de una igualdad rechazada, un constructor
   con obligación propia incumplida, una proyección con base/selector inválido
   o una operación ya fallida. Una condición `if` inválida no contamina por sí
   misma las comparaciones independientes de las ramas de **ese** `if`. La
   contaminación se calcula por dependencias del `FactId` de la hoja, no por
   span, nombre, tipo final ni por un bit de fallo global (§4.1.2.5).
2. Una igualdad compatible de hojas hermanas completa un constructor ajeno
   solo si ambas pertenecen a la misma unión consumidora, existe una ruta de
   relación entre sus componentes *independiente* de cualquier igualdad
   rechazada, y la hoja que aporta el tipo es normal para esa unión. La
   comparación se registra al posponerla, con `EqualityId`,
   `(ConsumerId,OccurrenceId)`, causa/`FactId`, ordinal de comprobación y
   `target_component` capturado antes de mutar el grafo. La resolución de raíz
   al cierre no cambia esa procedencia (§4.1.2.1–2). D1–D3 satisfacen la ruta;
   1–18 y las altas falsas de 25–30 muestran rutas prohibidas.
3. Una reserva E1303 pertenece a la **igualdad rechazable del consumidor** y
   a su causa, nunca al constructor global ni a su span. Una E0103/E0113
   consume esa reserva solo si es la obligación propia de la misma causa que
   sigue irresuelta al cierre. Una hermana que complete después el constructor
   hace serializable el conflicto anterior sin reabrirlo ni mover su primario;
   una hermana contaminada no crea otro conflicto. El límite de un E1303 por
   unión sin contexto externo se aplica por dueño después de ordenar las
   igualdades fuente, no por la primera entrada del `HashMap` (§4.1.2.2,
   §4.1.2.4–5 y §13.9).

El diseño anterior decía «replay» como posible modo de aplicar igualdades;
queda sustituido para la referencia: solo se aplican las igualdades capturadas
en el punto de posposición. No se reconstruye una igualdad a partir de las
hojas al cierre. El drenaje es por consumidor y solo lee el libro congelado.

### Fe de errores de la continuación 84: derivación aún inconclusa

La tabla 25–30 anterior reproduce los **sitios** del oráculo, pero su
afirmación de que cierra la derivación causal completa es prematura. En el
caso 27 (`b-projections-2026112403.json:1866`), una captura de hojas sin la
arista de proyección y el `FactId` causal dio E1303 en `s` `[175,176)` y
retiró el E1303 obligatorio de `[q]` `[182,185)`. Los campos de tipo
observados también divergen: el oráculo exige `Array<I64>` /
`Array<Array<Array<I64>>>` en `[182,185)` y el ensayo dejó la primera
incompatibilidad de esa unión en `[175,176)`. Fuente, SHA, oráculo completo y
salida real están en `c3-g1g2-c84-first-failure.json`. Por la regla del
encargo, esto es **un hallazgo de diseño**, no una variante admisible; la
derivación 45/45 al 100 % no está acreditada. Se retira cualquier lectura de
«cierre» o «exacto» de la sección 25–30 hasta rederivar ese caso y los demás
registros completos.

La regla general pendiente es capturar en la ocurrencia de lectura de
`s[0]`/`q[0]` la arista condicional hasta el elemento de la base Array,
su `FactId`, la validez de base y selector y el componente destino **de ese
momento**. Guardar solo el `Type` serializado de la hoja pierde esa arista;
reconsultar `expr_vars` o la concreción al terminar la unión puede escoger
otra raíz. El libro debe registrar también igualdades entre dos componentes
pendientes, y distinguir que la condición fallida permite comparar las ramas
de su propia unión pero invalida el resultado como testigo del padre. La
reserva se decide por `(ConsumerId, OccurrenceId, EqualityId, causa)` y
dependencias del `FactId`, sin filtros de span ni presencia histórica de
E0103 (§4.1.2.1–3, .4–5; §13.9). Esta regla requiere una derivación y
representación comprobadas antes de otra implementación; el ensayo C84 no
las proporciona.

La reducción posterior de 194 a 164 bytes, con oráculo, R1 y ensayo real,
conserva simultáneamente la pérdida causal y el alta falsa. Está congelada
en `c3-g1g2-c84-reduced.json` y descarta como causas `aar`, `r` y la
asignación del resultado. No cambia la obligación de derivar los registros
completos de la muestra ni autoriza retomar la implementación.
