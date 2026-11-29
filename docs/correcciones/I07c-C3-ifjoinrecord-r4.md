# C3 r4 — `IfJoinRecord` de la cadena de `if` (propuesta A, sin PASS)

Base: `i07c-rediseno-c3-ref` `6fd77ee`, producto C2. Sustituye la secuencia
P1–P5 histórica de `c3-reference-steps-v16.md` solo para el diseño de la
unión `if`. Autoridad: F0-0002 §4.1.2.1–7, §13.9; R6-final §7, D5/D6/D17;
`r13-match-d6.json`, `r8-match-main.json` y los dos contraejemplos de
`c3-c69-intermediate-contradiction.json`. No autoriza modificar producto
antes del veredicto de B. Una diferencia de salida completa contra una fila
protegida detiene la implementación; no hay excepción por heurística.

## Registro y propiedad

Una cadena `if/else if` tiene una identidad `(ConsumerId, OccurrenceId)` del
`if` raíz y un ordinal estable por continuación. Un `if` anidado que ocupa una
continuación tiene **su propio** registro, aunque preste un testigo parcial al
registro exterior. El `else if` comparte el registro de la cadena exterior;
no abre una segunda igualdad contra el mismo primer brazo. El ID físico de
igualdad y la cuota de cada intento se asignan una vez por sitio y pasada,
incluso si el intento se rechaza. Se reconstruye la misma agenda lógica en
planificación y final, sin retroceder relojes de una visita.

```
IfJoinRecord {
  key: (ConsumerId, OccurrenceId), next_ordinal,
  entry: ReadContext, external_expected: Determined | Provisional | None,
  reference: Option<ContinuationEvidence>,
  witness: Option<OriginFact>,                 // primera continuación válida
  compatible_equalities: ordered EqualityId[], // publicadas, nunca del intento rechazado
  diagnostic_reservation: Unreserved | Reserved(JoinDuty) | Consumed(JoinDuty),
  shape_anchor: Option<ShapeEvidence>,          // origen y epoch de entrada
  status: Valid | Partial | Absent | Rejected,
  dependencies: FactId[], result: Option<Type>, match_view: DerivedView
}
JoinDuty { equality_id, causal_site, first_conflict, origin_fact,
           required_components, dependent_facts, kind: C | D | V }
ContinuationEvidence { type_or_variable, source_occurrence, origin_fact,
                       status, supplied_to_outer: bool }
```

`reference` y `witness` se fijan juntos en la **primera continuación válida**.
Una continuación posterior compatible publica su igualdad y puede completar
un componente de `reference`; no reemplaza `witness` con la última hoja
(G3). El origen de la igualdad compatible es el operando completo de su
continuación, conservado por componente en el journal C1/C2. En la fila 46,
la incompatibilidad `r[0]`/`aar` no elimina la igualdad compatible que fija
el elemento de `s` antes de `s=[[true]]`; de lo contrario desaparece la
E0102 independiente. Una igualdad incompatible revierte *solo* su intento,
no los hechos anteriores ni los posteriores compatibles independientes.

`diagnostic_reservation` pertenece a la **ocurrencia consumidora que
distribuye la referencia**, no al `FailedJoin` del hijo. `Reserved` conserva
el primer conflicto, su sitio causal, tipos pendientes, origen y dependencias.
Solo el cierre de esa misma unión, tras resolver componentes y aplicar las
prioridades de §4.1.2.4–6, puede pasarla a `Consumed` y emitir como máximo una
E1303 de esa obligación. Si el conflicto depende del resultado contaminado,
es D/V suprimible, o carece de tipos serializables y el constructor propio
emite E0103, se consume **sin emitir**. Una comparación posterior de la misma
restricción puede publicar una igualdad compatible, pero no reservar otra
E1303. Otro consumidor real (asignación, elemento Array u otra unión) tiene
otra identidad y conserva su C independiente. Esta regla impide la E1303
añadida en la fila 29 por P-G1+G2 sin borrar las dos obligaciones distintas
que ya producen E1303 `[112,117)` y `[135,136)`.

`shape_anchor` captura `(shape, OriginFact, ReadContext.epoch)` al entrar en
la unión. Una anotación/argumento/retorno/condición/selector concreto se
distribuye a cada hoja (C por hoja); un contexto provisional se sintetiza
primero, sin redistribución retroactiva. Un dominio no unitario no fija forma.
La forma de una rama contaminada no se convierte en ancla. Si la forma es
pendiente, la primera continuación válida puede fijar la referencia; una
completación posterior solo rellena componentes de la forma ya admitida (G4).
El `OriginFact` del ancla exterior acompaña las hojas aplanadas y no se
reemplaza por el de un `else if` interno.

`Valid` tiene resultado normal independiente y ningún deber de unión propio
fallido. `Partial` tiene una continuación válida independiente y una reserva
o un error propio; presta **solo esa continuación**, con su origen, a la unión
exterior que la recibe como primera continuación. `Absent` (`Never`, condición
contaminada sin resultado independiente o primera continuación contaminada)
no aporta tipo/testigo/`expr_vars` a una unión exterior; conserva errores
internos. `Rejected` conserva el primer C de su unión y las igualdades
compatibles publicadas, pero no presta el resultado inválido a una comparación
exterior. Los hijos independientes posteriores se visitan. Una asignación
posterior es otra restricción y puede diagnosticar sobre su RHS. El estado
no se decide por la mera existencia de `FailedJoin` ni por el orden en que
se materializan diagnósticos.

## Algoritmo propuesto (pseudocódigo, menos de 120 líneas)

Las cuatro funciones sustituyen las decisiones de `if_*`; `visit_branch` y
`attempt_equality` son las rutas únicas existentes de visita y journal, no
un segundo solucionador. `status_of` usa dependencias causales, no el número
de diagnósticos ya emitidos.

```text
if_advance(progress, returned):
  r = progress.if_join_record
  while true:
    if stage == Condition:
      condition = accept_condition(returned)
      merge_child_fact(condition); keep_independent_error(condition)
      r.dependencies += condition.fact
      stage = FirstBranch
    if stage == FirstValue or stage == SecondValue:
      branch_accept_with_record(returned, r, current_branch)
      stage = corresponding Branch
    if stage == FirstBranch:
      action = visit_branch(then_block)
      if action is child: return action
      first = classify_continuation(action, condition, r.entry)
      if_after_first(r, first)
      if otherwise is Block: stage = SecondBranch
      else if otherwise is If:
        stage = ElseIf; return Value(otherwise, if_else_context(r, otherwise))
      else: return if_finish_join(r, None)
    if stage == SecondBranch:
      action = visit_branch(else_block)
      if action is child: return action
      second = classify_continuation(action, condition, r.entry)
      return if_finish_join(r, second)
    if stage == ElseIf:
      second = classify_nested_result(returned, nested_record)
      return if_finish_join(r, second)

if_after_first(r, first):
  r.status = status_of(first)
  if first is Absent or Rejected: return
  if r.reference is None:
    r.reference = first.evidence
    r.witness = first.origin_fact
  if r.external_expected is Determined:
    attempt_each_independent_leaf(first, r.external_expected, journal)
  else if r.entry has an outer shape_anchor:
    attempt_once(first, r.shape_anchor, journal)
  r.shape_anchor = stable_entry_shape_or(r.reference)
  // A Partial first presta solo su evidencia válida; no el resultado fallido.

if_finish_join(r, second):
  if second exists:
    visit_and_keep_independent_errors(second)
    if second is Valid or Partial with independent evidence:
      if r.reference is None: set reference,witness from second
      else if r.external_expected is Determined:
        attempt_each_independent_leaf(second, r.external_expected, journal)
      else:
        outcome = attempt_equality(r.reference, second.evidence,
                                   r.entry, r.shape_anchor, journal)
        if compatible: publish equality; r.compatible_equalities += id
        if incompatible: rollback attempt; reserve_first_causal_conflict(r, outcome)
        if waiting: retain duty and its original trigger
  settle_compatible_components_without_replacing_witness(r)
  decide_status_from_dependencies_and_normal_evidence(r)
  if r.diagnostic_reservation is Reserved:
    duty = apply_priority_and_classification(r.diagnostic_reservation)
    if duty is C and serializable and independent: emit once at duty.causal_site
    r.diagnostic_reservation = Consumed(duty)
  project_match_view_if_arm_value(r)
  return (r.result, r.status, r.match_view)

if_else_context(r, other):
  context = r.entry.child_for_else_if(other)
  context.expected = r.external_expected only if Determined at entry
  context.anchor = r.shape_anchor only if its evidence is independent
  context.anchor_origin = r.witness       // nunca la última hoja
  context.join_owner = r.key              // comparte reserva de la cadena
  return context
```

`reserve_first_causal_conflict` no diagnostica por sí mismo. Si el intento
es una igualdad posterior dentro de la misma cadena, la reserva existente
gana; un conflicto C de otro consumidor conserva su propia reserva. La
prioridad de C frente a D/V y el máximo de un diagnóstico por ocurrencia
se aplican antes del orden final de §13.9. Una condición inválida no borra
restricciones de ramas que proceden de un contexto externo independiente.

## Interfaz D5 y invariantes de implementación

`project_match_view(OccurrenceId, epoch)` materializa **antes de**
`branch_accept` de `match`: tipo retornado, `expression_types`, `expr_vars`,
`type_nodes` publicados, `Deferred`, `Divergent`, `PendingDomain`,
`PartialNormal`, `FailedJoin`, y `fact.tainted`. La proyección sigue
literalmente la tabla y fórmulas D5 de R6-final §7: `J` es deber propio
rechazado/reservado, `Q` dominio pendiente, `T` condición/hijo fallido;
`FailedJoin=J || (expected && pending_join_after>before)`;
`PartialNormal=(J && !expected && normal) || (T && normal)`;
`PendingDomain=Q`; `Deferred=returned Deferred || !normal`;
`Divergent=!normal && !deferred_branch_variable`;
`fact.tainted=T || (J && own_E1303_materialized)`.
`expression_types` conserva el retorno incluso tras conflicto contextual.
Una reserva sin emisión no se hace pasar por `own_E1303_materialized`. Las
marcas se acumulan por OR durante el epoch; un sufijo provisional se
reconstruye en el epoch siguiente. No se modifica `match_advance`, su unión
de brazos ni `branch_accept` de `match`. Los cuatro casos 58/66/75/76 son
controles obligatorios de esta interfaz, no excepciones por ID.

- `EqualityId`, `FactId`, `OccurrenceId`, ordinal y cuota avanzan de forma
  monótona. Un rechazo no recupera IDs ni cargo. Planificación y pasada final
  reconstruyen los mismos sitios/cargos; límite exacto y límite−1 son pruebas.
- `NodeJournal` C1/C2 registra la primera escritura de `(node,campo)` durante
  `attempt`; el rechazo restaura aristas, formas y hechos de ese intento por
  SHA/estado previo. No restaura igualdades de hermanos ya publicadas, reserva
  del consumidor ni progreso de `Frame`. La reserva solo se crea *después*
  del rollback del intento rechazado.
- El índice C2 `component_has_concrete` consulta solo aristas publicadas:
  ante una raíz concreta en el índice, `debug_assert` coteja la exploración
  lenta en pruebas. Ninguna consulta a nodos tocados solo por un journal
  rechazado puede decidir `shape_anchor` o `status`.
- Ramas nuevas en `drive`/`resume_non_match` entran por ayudante
  `#[inline(never)]`; al cerrar se miden ambos marcos y las sondas 65 KiB.

## Verificación de escritorio, sin compilar producto

Notación: `K` = errores internos conservados; `R` = primera referencia;
`P` = `Partial`; `Ø` = `Absent`; `J` = reserva propia; `M` = vista D5 al
brazo. Las columnas muestran códigos y primarios de la **salida completa**;
los tipos, subcausas y relaciones exactos están en los JSON citados y son
parte de la comparación, no quedan aprobados por esta abreviatura. La
derivación aislada procede de `standalone_if_adr`, traducida a la fuente de
`match` por `standalone_if_adr_spans_mapped_to_match`; los extras de brazo y
completación proceden de `additional_match_join_or_later_completion`.

| Fila | Traza de transición prevista | main/C2 | ADR o conservación requerida | ¿Derivada por r4? |
|---:|---|---|---|---|
| 5 | K dos E0103; Ø interior; J exterior se consume sin emitir; M contaminado | 0103@64,73;1303@149 | 0103@64,73 | Sí, si Ø no presta tipo |
| 7 | K E0103@73; R válida, J@143; M parcial | 0103@64,73;1303@143 | 0103@73;1303@143 | **No demostrado**: falta decidir por qué el constructor @64 deja de denunciar |
| 37 | K E0103@53; Ø interior; J exterior consumida sin emitir | 0103@53;1303@129 | 0103@53 | Sí, si Ø no presta tipo |
| 57 | R parcial; J@219; igualdad del otro brazo independiente @260; asignación @267 | 1303@219 | 1303@219,260;0102@267 | **No demostrado**: completación del brazo no trazada |
| 59 | K E0103@102; R primera válida; J@202 y J de otra unión @231 | 0103@93,102,111;1303@222,254 | 0103@102;1303@202,231 | **No demostrado**: dos constructores @93/@111 requieren adjudicación causal |
| 62 | K E0103@111; R parcial; J@201; unión de brazos @232 | 0103@93,111 | 0103@111;1303@201,232 | **No demostrado**: cierre de constructor @93 |
| 65 | R y dos restricciones distintas: J@238 y J@251 | 1303@238,273 | 1303@238,251 | **No demostrado**: selección del sitio @251 |
| 67 | K E0103@93; Ø para comparaciones dependientes | 1303@208,220,243 | 0103@93 | **No demostrado**: origen de constructor pendiente |
| 68 | R; J@183; segunda J@222; se suprimen consecuencias @262/@284 | 1303@183;0102@262;1303@284 | 1303@183,222 | **No demostrado**: dependencia de @262 |
| 69 | R; J@185 y unión de brazos independiente @223 | 0103@102,185 | 1303@185,223 | **No demostrado**: resolución de constructor @102 |
| 71 | K E0103@93,111; J@198; brazo @231 | 0103@93,102,111 | 0103@93,111;1303@198,231 | **No demostrado**: constructor @102 |
| 72 | R; reservas de uniones distintas @226,@261,@302; C de asignaciones @282,@312,@320 | 1303@226,233,261,279;0102@312,320 | 1303@226,261;0102@282;1303@302;0102@312,320 | **No demostrado**: prioridades @233/@279 |
| 78 | tres J interiores @191,@210,@251; J del otro brazo @312 | 1303@191,210,251,270 | 1303@191,210,251,312 | **No demostrado**: traslado de sitio entre brazos |
| 79 | K E0103@111; J@208 y J@217 | 0103@111;1303@208,239 | 0103@111;1303@208,217 | **No demostrado**: selección de @217 |
| 102 | J@173; obligación independiente de asignación @216 | 1303@173 | 1303@173;0102@216 | **No demostrado**: completación posterior |

Los números sin prefijo significan `NX-E`. Esta tabla es una **prueba de
especificación incompleta**: en trece filas no basta el estado descrito para
deducir código/primario/tipos/relaciones sin acudir al esperado. B debe
tratar esas filas como puntos de rediseño, no como PASS ni como permiso para
codificar. Las dos derivaciones condicionales tampoco prueban el JSON
completo. No se implementa la unidad G1+G2+D5 hasta cerrar esa derivación.

La misma transición `if` aplicada a la fuente **aislada** de cada fila debe
producir la columna ADR siguiente; se compara con la ejecución congelada
`main=C2` de `c3-c67-d6-isolated.json`. Los offsets son de la fuente aislada.
Una E1303 exterior de `match` o una asignación posterior no se traslada a
esta fuente.

| D6 | Aislada main/C2 | Aislada ADR exigida por el registro | Traza r4 |
|---:|---|---|---|
| 5 | 0103@38,0103@47,1303@93 | 0103@38,0103@47 | K,K,Ø; J consumida sin emisión (condicional) |
| 7 | 0103@38,0103@47,1303@87 | 0103@47,1303@87 | K,R,J; constructor @38 sin derivar |
| 37 | 0103@27,1303@73 | 0103@27 | K,Ø; J consumida sin emisión (condicional) |
| 57 | 1303@163 | 1303@163,0102@190 | J y asignación; completación no derivada |
| 59 | 0103@67,0103@76,0103@85,1303@166 | 0103@76,1303@146,1303@175 | K,J,J; cierre de constructores no derivado |
| 62 | 0103@67,0103@85 | 0103@85,1303@145 | K,J; cierre de constructor no derivado |
| 65 | 1303@182 | 1303@182,1303@195 | J,J; segundo sitio no derivado |
| 67 | 1303@152,1303@164 | 0103@67 | Ø; constructor no derivado |
| 68 | 1303@127,0102@206 | 1303@127,1303@166 | J,J; dependencia no derivada |
| 69 | 0103@76,0103@129 | 1303@129 | R,J; constructor no derivado |
| 71 | 0103@67,0103@76,0103@85 | 0103@67,0103@85,1303@142 | K,K,J; constructor central no derivado |
| 72 | 1303@170,1303@177,1303@205,1303@223,0102@233,0102@241 | 1303@170,1303@205,0102@226,0102@233,0102@241 | reservas y C distintos; prioridad no derivada |
| 78 | 0103@76,1303@135,1303@154,1303@195,1303@214 | 1303@135,1303@154,1303@195 | tres J; constructor/último conflicto no derivados |
| 79 | 0103@85,1303@152 | 0103@85,1303@152,1303@161 | K,J,J; sitio final no derivado |
| 102 | 0103@76,1303@117 | 1303@117 | J; constructor @76 no derivado |

Una traza que dice «no derivado» **no calcula** la salida ADR: la muestra
como obligación pendiente para B. La tabla hace explícita la distancia
entre especificación y esperado en cada fuente aislada; tampoco acredita
tipos, relaciones, orden de eventos o el cierre de su constructor.

| Fila de control | Traza por identidad causal | main y oráculo/conservación | r4 |
|---|---|---|---|
| `b-projections-2026112401:46` | R de `[105,123)`; intento incompatible @141 se revierte y reserva su C; igualdad compatible posterior fija elemento I64; `s=[[true]]` es otro consumidor y conserva C E0102 | E1303 `[141,145)` Array<Array<I64>>/Array<I64>, relación `[105,123)`; E0102/type_mismatch `[167,171)` I64/Bool, origen `[151,154)` | Transición especificada; falta prueba de journal por componente |
| `b-projections-2026112401:29` | K E0103 `[70,72)`; R y dos consumidores distintos reservan E1303 @112 y @135; una comparación posterior del mismo consumidor @142 publica igualdad compatible, pero la reserva ya consumida impide segunda E1303 | E0103 `[70,72)`; E1303 `[112,117)` y `[135,136)`; ninguna @142 | Transición especificada; falta certificar identidad del consumidor @142 |
| D5 58 | R del `if` interior; `M` entrega normal/flags a `branch_accept`; la unión de brazos sigue en `match_advance` | E1303 `[171,176)`, E1303 `[222,225)` | **No demostrado**: bits exactos no congelados por fila |
| D5 66 | Igualdades de `q` previas publicadas; `M` conserva vista de componente y el brazo no se vuelve a comprobar | E0102 `[126,128)`; E1303 `[196,201)`, E1303 `[247,249)` | **No demostrado**: bits exactos no congelados por fila |
| D5 75 | `M` conserva primer testigo del brazo y sus errores; asignaciones posteriores son restricciones distintas | E1303 `[171,176)`, E1303 `[205,207)`; E0102 `[224,227)` | **No demostrado**: bits exactos no congelados por fila |
| D5 76 | `M` conserva la forma Array y la reserva propia sin crear una igualdad del brazo adicional | E1303 `[172,173)`, E1303 `[180,185)`, E1303 `[203,207)` | **No demostrado**: bits exactos no congelados por fila |

`python -B docs/validation/i07c-rediseno/check_ifjoinrecord_r4_table.py`
comprueba, sin compilar ni ejecutar producto, que la transcripción abreviada
de las quince filas aisladas y en `match`, y de los cuatro controles D5,
coincide con los JSON
congelados, y que `main==oráculo` en 29/46. Esto prueba la integridad de la
tabla, **no** las transiciones marcadas sin demostrar.

Las filas 5 y 37 están incluidas explícitamente en las quince. Para 29 y 46
el oráculo es completo y coincide con `main`; una alteración de cualquier
campo normativo es A/D17(a). En las cuatro D5 la obligación es JSON completo
idéntico a `main`, no solo la lista abreviada. Las marcas **No demostrado**
son incumplimientos de la verificación pedida; deben cerrarse en revisión de
diseño con trazas de `ReadContext`, reservas y vista D5 antes de implementar.

## Orden máximo de tres commits, sujeto a cierre de B

1. **C3-R1, refactor sin cambio observable.** Introducir `IfJoinRecord` y
   proyección D5 con la transición histórica de C2; ningún G activado.
   Puerta completa en clon limpio, identidad bit a bit con C2 en los 20
   corpus/perfiles y 151.188 filas, `check`/`run`, debug/release, 103 `match`
   y siete exteriores. Guardar hash de árbol, binario y log. Esta puerta
   acredita solo el refactor, no C3.
2. **C3-R2, unidad semántica.** Activar juntos G1+G2+G3+G4, reserva y estado
   hacia el brazo; un único algoritmo `if` dentro/fuera de `match` y la vista
   D5. Internamente se pueden activar G1→G2→G3→G4 uno a uno en el árbol de
   trabajo, pero **no publicar** un estado intermedio como solución. Puerta
   completa en clon limpio sobre el commit; 15 D6 aisladas y en `match` por
   ADR, 88 D5 y siete exteriores idénticos a `main`, 29/46 y D17, filas
   propias C3, diferenciales, fuzz, D14 y marcos/65 KiB. Fallo vuelve a
   diseño A/B si contradice el mecanismo validado.
3. **C3-R3 solo si R2 necesita separar pruebas/documentación sin cambiar el
   mecanismo.** Puerta completa y diferencial íntegro también para este
   commit. Ningún commit declara PASS de B/D por sí solo. Si R2 no converge,
   no se usa R3 como parche por patrón de fuente.

El plan de dos commits es el predeterminado. Las tablas incompletas de arriba
impiden iniciar R1/R2 hasta revisión y corrección de r4; B r31 debe derivar
de forma ciega del ADR las filas clave y aportar contraejemplos propios.
