# I07c C3 — G1+G2: libro y reserva por consumidor (propuesta A)

Estado: diseño y referencia ejecutable para revisión B; **sin PASS**. Base R1
`f78289d`; R2 `64eb124` es solo antecedente experimental y no se integra.
Autoridad: F0-0002 §§4.1.2.1–2, 4.1.2.4–5, 11.1 y 13.9; IfJoinRecord r7
P3–P4; diagnóstico G1 r38 y parada G2 r38. Si una traza exige cambiar una
columna normativa del ADR, se detiene la referencia y se vuelve al Flujo A.

## Continuación 82: bloqueo lógico de los criterios de cierre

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
