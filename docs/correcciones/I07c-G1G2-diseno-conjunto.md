# I07c C3 — G1+G2: libro y reserva por consumidor (propuesta A)

Estado: diseño y referencia ejecutable para revisión B; **sin PASS**. Base R1
`f78289d`; R2 `64eb124` es solo antecedente experimental y no se integra.
Autoridad: F0-0002 §§4.1.2.1–2, 4.1.2.4–5, 11.1 y 13.9; IfJoinRecord r7
P3–P4; diagnóstico G1 r38 y parada G2 r38. Si una traza exige cambiar una
columna normativa del ADR, se detiene la referencia y se vuelve al Flujo A.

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
