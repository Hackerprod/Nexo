# C3 r5 — `IfJoinRecord` tras B r31 y decisión D18 (diseño en validación)

Base: `i07c-rediseno-c3-ref` `cad7547`, producto C2. Sustituye **r4**, no el
ADR. Autoridades: F0-0002 §§4.1.2.1–7, 4.7, 13.9 y 13.15–17; addendum
F0-0002-lagunas «Ancla con componente pendiente», D-REF y literal
heterogéneo; R6-final D5/D6/D9/D17; decisión D18 del coordinador. B r31
rechazó r4. Este documento no afirma PASS ni autoriza código antes de B r32.

## D18: alcance recalculado y evidencia

La tabla íntegra de 103 filas es
`docs/validation/i07c-rediseno/ifjoinrecord-r5-table.md`, regenerada por
`check_ifjoinrecord_r5_table.py` a partir de `r8-match-main.json`,
`r13-match-d6.json`, el oráculo independiente para el `if` aislado y la
medición D5. Partición: **14 D6 declaradas** (5, 7, 37, 57, 59, 62, 65,
68, 69, 71, 72, 78, 79, 102), **8 D18 declaradas** (58, 60, 66, 70, 73,
75, 80, 81), **80 main exactas** y **67 ambigua→main** por D9/C5. Son 22
declaradas, 81 conservadas. La tabla da el esperado ADR del `if` de cada
fila nueva en offsets de la fuente `match`; para las 14 D6 da además el
esperado completo ya congelado. El oráculo no analiza `match`: la salida
completa de las ocho nuevas requiere derivación del empalme y revisión B,
sin fingir un JSON completo independiente.

La derivación ciega de B r31 coincide con 14/15 D6. La fila 67 no decide
cuántos `[]` con obligación propia reciben E0103; se conserva main y se
asigna a C5. Las 13 transiciones que r4 dejó «no demostradas» se siguen de
dos reglas ya normativas: una comparación compatible posterior publica la
igualdad y completa sus componentes **aun tras el primer conflicto de la
unión**, y al cierre de función se comprueba si cada constructor Array que
ya existe conserva elemento sin solución finita. El segundo punto **sí es
el deber semántico de constructor de §4.1.2.2**: C2 ya dispone de
`pending_constructors`/`unresolved_constructor_diagnostic` en el cierre de
`types`. No se introduce en C3 un `ConstructorDuty` nuevo de C4. Si una
transición exige representar o crear un deber adicional al existente en C2,
vuelve a A/B y pasa a C4; no se disfraza como G2.

## Propiedad y transición única

La identidad de la unión nace al **primer `if` raíz**. Si su primera
continuación válida es un `if` anidado, ese hijo se sintetiza con registro
propio antes de fijar la referencia exterior; su primera continuación
válida presta solo testigo parcial a la exterior. Una vez fijada la
referencia, **todas** las continuaciones posteriores se aplanan, incluidas
las primeras continuaciones de cada `if` encontrado dentro de la parte
aplanada. Estas no abren otra reserva ni otra referencia. Así CE-a/CE-b y
RD91 producen una E1303; RD100 y CE-c conservan dos uniones reales cuando
la primera continuación anidada se sintetiza antes del aplanado.

```
IfJoinRecord {
  owner: (ConsumerId, OccurrenceId), entry: ReadContext,
  next_ordinal, reference: Option<ContinuationEvidence>,
  first_witness: Option<OriginFact>, anchor: Option<Anchor { owner, fact, shape, epoch }>,
  reservation: Unreserved | Reserved(JoinDuty) | Consumed(JoinDuty),
  accepted: ordered EqualityId[], dependencies: FactId[],
  normal_evidence: Option<Type>, result_status: Valid | Partial | Absent | Rejected,
  arm_view: MatchView,
  // R1 únicamente; instantánea exacta de la ruta C2, retirada por etapas:
  legacy: { anchor_error, anchor_pending, first_partial, first_anchored,
            finish_third_result, first_or_second_type }
}
```

`anchor.owner` es el registro de `match` que posee `progress.joined` o el
`IfJoinRecord` que estableció la referencia, no una copia de `(Type,Span)`
sin identidad. La vista de forma conserva `OriginFact`, ruta de componente
y epoch. `OwnedCheckContext.anchor` sigue siendo la copia exigida por D5,
pero el consumidor de esa copia busca su dueño en el registro y publica la
igualdad sobre ese dueño. El `if` de brazo 2 (CE-g) no crea una segunda
ancla al entrar en su primera hoja; compara contra el `progress.joined` del
brazo 1 y conserva ese origen. R1 transporta también la ruta legacy hasta
demostrar igualdad exacta con C2.

La continuación se clasifica por **dependencias**, no por un flag aislado:
`Valid` aporta resultado normal y carece de fallo propio; `Partial` tiene
una hoja independiente válida pero la unión o un hijo falló, y su testigo
solo puede alimentar una unión `if` exterior que lo recibe como primera
continuación; `Absent` no tiene hoja normal independiente (`Never`,
condición sin resultado utilizable, constructor aún irresuelto); `Rejected`
denota que la **igualdad de la referencia de esta misma unión** fue
rechazada. `Rejected` conserva la referencia y la primera reserva para
continuar y cerrar diagnósticos, pero no presta un resultado completo a
otro consumidor. Un `Partial` no se convierte en `Rejected` por un fallo de
un hijo o por un `FailedJoin` heredado. CE-c debe conservar ambas E1303.

Pseudocódigo único, aplicado dentro y fuera de `match`:

```text
enter_if(node, context, owner_of_outer_anchor):
    r = record_for_root_or_flattened_owner(node, context)
    r.anchor = owned_anchor(context, owner_of_outer_anchor)
    r.entry = read_context_before_children(node, context)
    visit_condition_and_keep_independent_errors()
    for continuation in source_order(node):
        if r.reference is None and continuation is nested_if:
            evidence = synthesize_nested_with_own_record(continuation)
        else:
            evidence = visit_flattening_all_nested_continuations(continuation, r.owner)
        if evidence is Absent: continue
        if r.anchor exists and this is first leaf of an else_if:
            compare_with_owned_anchor(evidence, r.anchor)
        if r.reference is None:
            r.reference = first_valid_evidence(evidence)  // incluye variable pendiente
            r.first_witness = its_origin_fact
        else if r.entry.external_expected is determined:
            compare_each_independent_leaf(evidence, external_expected)
        else:
            compare_with_reference(evidence, r.reference) // también primera hoja else_if
    close_if(r)

compare_with_reference(evidence, reference):
    id = allocate_once(owner, ordinal, planning_epoch)
    charge_once_for_this_attempt(id)
    outcome = atomic_attempt(reference, evidence, NodeJournal)
    if compatible: publish(id, outcome); r.accepted += id
    if incompatible: rollback_only_this_attempt(); reserve_first_conflict(r, id, outcome)
    if waiting: retain original trigger and dependencies
    // Una reserva previa NO impide comparaciones compatibles posteriores.

close_if(r):
    complete_components_from_all_published_equalities(r)
    classify_C_D_V_and_constructor_dependencies_at_fixed_point(r)
    emit_at_most_one_E1303_for_each_real_union(r.reservation)
    derive_normal_or_partial_witness_without_last_leaf_replacement(r)
    project_match_view(r)
```

La primera hoja de `else if` se contrasta siempre con `reference`, incluso
si es `r[0]`/otra variable pendiente sin forma determinada. La comparación
contra `anchor` exterior del brazo es una restricción **distinta**; no
sustituye la comparación interna. CE-e y D6 62/69 exigen esto. Un literal
con E0102 interna conserva su error y no se compara como valor sano con la
referencia (CE-f, fila 72). La reserva conserva primer sitio, tipos aún
pendientes, origen y dependencias; una igualdad compatible posterior
completa esos tipos pero no mueve el diagnóstico. Si no son serializables
al cierre y el constructor propio emite E0103, la reserva se consume sin
E1303 (§4.1.2.2). La reserva no es global por binding: dos uniones reales
pueden emitir dos E1303 (`:29`, fila 65).

## D5 medida: contrato con `match`

`measure_ifjoinrecord_r5_bits.py` corrió el binario C2 debug instrumentado
en una copia de `cad7547`, sin editar producto de la rama. El parche
`ifjoinrecord-r5-instrumentation.patch` reproduce exactamente el punto de
traza en esa copia; compilación y medición se hicieron bajo heavy-lock. Su salida
`ifjoinrecord-r5-main-bits.json` contiene 103 JSON completos que coinciden
con `main`, eventos de planificación/final y la vista de los 96 valores
`if`; siete filas no tienen `if`. En las **88 filas del antiguo conjunto de
conservación**, las firmas FPDVQTEX son: `01000100` 28, `11000100` 23,
`11100000` 10, `11000000` 4, `01100100` 4, `11100100` 4,
`00000000` 3, `00000100` 3, `00100000` 1, `00000001` 1 y `—` 7.
El JSON da cada fila, no solo estos recuentos. Los cuatro controles son:

Para reproducir: extraer `git archive cad7547` en copia propia, aplicar el
parche de instrumentación allí, compilar `cargo build --bin nexo` con
`CARGO_TARGET_DIR=D:/nexo-work/target-sol`, `CARGO_BUILD_JOBS=4` y rustc
1.99.1 bajo `scripts/heavy-lock.py run`; ejecutar
`measure_ifjoinrecord_r5_bits.py <exe> --output <json>` también bajo el
cerrojo. El script exige identidad completa de los 103 resultados con
`r8-match-main.json` antes de guardar bits. El SHA del exe medido está en
el JSON; el parche se comprueba con `git apply --check` sobre `cad7547`.

| Fila | F P D V Q T E X | Tipo C2 al brazo | Testigo ADR del `if` |
|---:|---|---|---|
| 58 | 0 1 0 0 0 1 0 0 | Array³ (`r3`) | I64 |
| 66 | 0 1 0 0 0 1 0 0 | Array<I64> (`ar`) | Array³ |
| 75 | 0 1 0 0 0 1 0 0 | Bool (`true`) | Array<I64> |
| 76 | 0 1 0 0 0 1 0 0 | Array<I64> | Array<I64> |

La ecuación r4 `FailedJoin=J` es falsa en esas cuatro. La vista r5 se
deriva del **tercer resultado de cierre**: `FailedJoin = existe obligación
Join encolada/pendiente al salir de esta ocurrencia`, no «hubo E1303» ni
«algún hijo falló». `PartialNormal = hay normal independiente y hubo fallo
propio/de hijo`; `tainted` se deriva del hecho del hijo y de E1303 propia
materializada; `Deferred`/`Divergent`/`PendingDomain` conservan los
predicados de D5 sobre el retorno y obligaciones publicadas. La proyección
ocurre antes de `branch_accept`. Para 58/66/75/76 debe seguir F=0, P=1,
T=1 aun con los diagnósticos del `if` corregidos; el tipo entregado pasa
al **primer testigo válido ADR**, no a la última hoja. `match_advance` sigue
uniendo brazos solo si `!failed`; no se parchea ni duplica esa ruta.
Para las 80 filas de conservación se exige identidad JSON y de la vista
medida; cualquier colisión de esta ecuación con una de ellas detiene la
activación correspondiente y vuelve a A/B, sin excepción por índice.

La regla de brazo parcial requiere una decisión explícita: el testigo de
§4.1.2.5 está autorizado para otra unión `if`, mientras F0-0003 A2 no
define qué tipo presta un `if` fallido a `match`. D18 fija aquí como
interfaz de prototipo el primer testigo ADR cuando `PartialNormal=1` y
`FailedJoin=0`; su `OriginFact` pertenece a la ocurrencia `if` completa
para el empalme de brazos. Esto no se usa para inferir que el `if` fallido
tenga un valor ejecutable.

## Trazas de escritorio y puntos aún inconclusos

La tabla de 103 filas y los JSON de D6 son el oráculo de transcripción.
Estas trazas describen el mecanismo, sin ejecutar un candidato r5:

| Caso | Recorrido r5 y resultado exigido | Estado de la derivación |
|---|---|---|
| D6 5,37 | primer `[]` sin solución; reserva exterior consumida por constructor; solo E0103 propias | derivado por §4.1.2.2/5 |
| D6 7,59,62,69,71,79,102 | igualdad posterior compatible completa el elemento del `[]` anterior; primera hoja diferida de `else if` sí se compara; E0103 solo si queda pendiente al cierre | derivado; tipos/relaciones en JSON D6 |
| D6 57,68,72,78 | reservar primera incompatibilidad de cada unión; comparaciones posteriores compatibles completan; literal heterogéneo se excluye | derivado; tipos/relaciones en JSON D6 |
| D6 65 | interior y exterior tienen dueños distintos: E1303 `[238,243)` y `[251,255)` | derivado |
| D6 67 | dos constructores `[]` candidatos; ADR no decide su adjudicación para esta forma | D9=main, C5 |
| `:29` | dos uniones reales @112/@135; @142 compatible conserva igualdad y no abre reserva | derivado = main |
| `:46` | rechazo @141 no bloquea `aar` compatible; `s=[[true]]` conserva E0102 con origen `aar` | derivado = main |
| 58/66/75/76 | F=0 P=1 T=1; nuevo testigo de brazo I64/Array³/Array<I64>/Array<I64>; 76 conserva E1303 del empalme @203 | mecanismo trazado; JSON completo del empalme aún por validar |
| 60/70/73/80/81 | E1303/E0102 del `if` aislado en la tabla D18; 81 conserva E0103 propia | `if` derivado; empalme completo aún no demostrado, especialmente 80 |
| CE-a/CE-b | fijar referencia exterior antes de los `if` posteriores; aplanar también sus primeras hojas; una sola E1303 | derivado |
| CE-c/CE-d | primera unión interior tiene dueño; consumidores separados no comparten reserva | derivado |
| CE-e | `r[0]` establece referencia pendiente; `1` se contrasta con ella, `ar` completa; E1303 sobre `ar`, E0102 posterior | derivado |
| CE-f | E0102 interna del literal; una sola E1303 sobre `true` | derivado |
| CE-g/CE-h | ancla de `match` posee el hecho; brazo 2 consulta dueño; brazo 1 fallido conserva solo el testigo que permite D5 | D9=main completo, prueba obligatoria |

**No hay prueba de que r5 acierte el JSON completo de 60, 70, 73 y 80**:
el oráculo independiente solo modela el `if` aislado y la vista D5 de
`main` cambiará al corregirlo. También se deben cotejar de nuevo 58, 66,
75 y 76. Esta es una obligación bloqueante del diseño antes de R1, no una
autorización a generar esperados desde el código candidato. B r32 debe
señalar cualquier fila concreta que contradiga la transición; no se le
presenta como una salida ya certificada.

Se probó documentalmente la hipótesis más simple para cerrar esa laguna:
reemplazar el `match` de dos brazos por un `if` exterior y trasladar sus
spans (`derive_ifjoinrecord_r5_match_analogue.py`). **Solo 6/14 D6 no
ambiguas** reproducen el esperado completo congelado: 57, 62, 65, 69, 71
y 72. Falla, entre otras, en 5/7/37 por añadir una E1303 del segundo brazo
que D5 suprime, y en 78 por elegir otro brazo y sitio. La analogía no es
un oráculo para las ocho D18; sus predicciones se imprimen solo como
contraejemplos de diseño. Por ello las ocho salidas completas siguen
INCONCLUSAS aunque sus `if` aislados estén derivados. Ninguna se etiqueta
«acierta» a partir de esa analogía.

## IDs, cuota y commits verificables

Cada sitio lógico `(owner, ordinal, epoch)` recibe `EqualityId` y un cargo
una vez al **entrar** en el intento, antes del journal; rollback no devuelve
ID ni cuota. Una continuación compatible posterior después de un rechazo
recibe otro ordinal. Planificación y final reconstruyen la misma agenda de
sitios y cargos; ningún replay decrementa el contador de una visita.
La cuota no se infiere del número de E1303. La prueba de frontera debe
ejecutar **dos funciones** (una con una igualdad compatible después del
fallo, otra con ancla `r[0]` y `else if`) en **dos iteraciones de
planificación**, con límites exactos `L` y `L−1` medidos por función. En
`L` se exige resultado normal previsto; en `L−1`, NX-E0003 con
`observed=L`, sin aceptar por truncamiento. Se comparan también los cargos
de C2 y la agenda r5. Esta prueba **no puede acreditarse para G2 sin el
producto G2 activo**: el binario instrumentado aquí es C2; R2 no se
publica ni se valida sin esa evidencia.

Secuencia; cada solución en commit propio y cada commit con puerta
`validate.sh` completa release/debug, D14 y diferencial contra C2:

1. **R1, registro puro:** añadir `IfJoinRecord`, dueño/ancla y los cinco
   campos `legacy`; despacho exacto C2, sin G. 20 corpus/151.188 filas,
   103 `match`, siete exteriores, `check`/`run`, debug/release, y hashes de
   salida bit a bit = C2. El campo `legacy.finish_third_result` reproduce
   el `FailedJoin` medido. Fallo detiene R1.
2. **R-G1:** reserva única por unión y rollback atómico. Gate completo y
   clasificación D17/D18 de **cada** delta frente a C2; si pierde :46 o
   cambia una de las 80, corregir dentro de G1 antes del commit.
3. **R-G2:** comparar y publicar igualdades compatibles posteriores aunque
   haya reserva, con cierre del deber de constructor existente. Gate
   completo, los dos límites de cuota y sus dos iteraciones.
4. **R-G3:** fijar primer testigo con `OriginFact`, aplanado y comparación
   D-REF de primera hoja; gate completo y CE-a/b/e, 62/69, 58/66/75/76.
5. **R-G4:** ancla de forma con dueño y componente/epoch de entrada; gate
   completo y CE-g, W1/W1a, D9.
6. **R-D5:** sustituir la vista `legacy` por proyección derivada, sin tocar
   `match_advance`; gate completo, 88 bits y JSON medidos, 22 declaradas,
   siete exteriores. Retirar los campos legacy solo cuando no tengan
   lector, sin estado duplicado. Medir marcos y 65 KiB.

En cada activación se registra el conjunto exacto de deltas contra C2:
solo una diferencia declarada ya derivada, una familia «mejora ADR» con
programas enumerados y cláusula, o un defecto que impide publicar el
commit. Una diferencia nueva sin oráculo completo conserva C2 por D9 o
vuelve a A/B; no se filtra por nombre, índice, fuente o span. La puerta
rápida sirve solo al bucle de edición. Cada gate completo usa heavy-lock,
JOBS≤4, el target de la sesión y el clon limpio. B r32 valida el diseño;
**R1 no empieza antes de su veredicto**.
