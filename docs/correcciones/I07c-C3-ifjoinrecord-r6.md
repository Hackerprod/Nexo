# I07c C3 — IfJoinRecord r6, propuesta para B r33

Base de producto: R1 `128a544`, registro pasivo y salida C2 idéntica. Este
diseño sustituye r5 para R2 en adelante. Autoridad: F0-0002 §§4.1.2.2–6 y
addendum de D-REF/literal heterogéneo, R6-final D5/D6/D9/D17, B r31–r32 y
decisiones D19–D20 del coordinador. R1 está publicado; R2 no empieza antes
de la revisión B r33. No se afirma PASS.

## Contrato corregido O1, O2 y O7

`check_ifjoinrecord_r6_table.py` comprueba y genera las 103 filas de
`ifjoinrecord-r6-table.md` desde las fuentes y SHA congelados. Partición:
14 D6 declaradas, 4 D18 declaradas (66,75,80,81), 5 D9=main
(58,60,67,70,73), 80 main exactas. D9 aplica a la salida **completa** y a
la vista D5; no introduce una regla de testigo ajena al ADR. En 58 y 70 el
oráculo del `if` aislado exige además E1303@222 y E1303@225 si se adopta
esa regla; D19 no la adopta, por lo que se preserva main. En 60 y 73 el
ADR no fija `FailedJoin`; se preserva main. La fila 67 sigue D9/C5.

Esperados completos D18 transcritos de B r32 §1, en offsets de `match`:
66 `E0102@126,E1303@196,E1303@219`; 75
`E1303@171,E1303@183,E0102@224`; 80
`E1303@210,E0102@241,E0102@257`; 81
`E0103@102,E1303@195,E0102@218`. El E0102 de 80 procede del literal
heterogéneo `[q,r]` del brazo 2; el de 81, de `[s,q]` en ese brazo. La
comparación del empalme no suprime diagnósticos propios de los brazos.
Las 14 D6 conservan el JSON completo congelado de `r13-match-d6.json`.
En 62/69/71/72 el empalme E1303@232/@223/@231/@302 exige
`FailedJoin=0`; r5 copió `1` de C2. r6 anota ambos bits en la tabla.

Los casos aún no cubiertos por derivación independiente son `match` con
esperado externo, bloque o grupo como primera continuación, condición
fallida con `if` anidado, igualdades recursivas indirectas y frontera de
cuota. Ninguno se declara resuelto por una fila parecida. R2 necesita su
propio repro y diferencial; la cuota necesita dos funciones, dos pasadas
de planificación y límites L/L−1 (NX-E0003 con `observed=L`).

## Registro, dueño y agenda única O3

R1 tiene `owner=(ConsumerId,OccurrenceId)`, `entry_epoch`,
`external_expected`, `reference`, `witness`, `compatible_equalities`,
`diagnostic_reservation`, `shape_anchor`, `status` y `legacy`. En R2–R5,
la agenda de hojas aplanadas se construye una vez por dueño y ordinal AST.
El visitante evalúa cada hoja y devuelve `LeafEvidence`; **solo el bucle del
dueño** compara la hoja, asigna `EqualityId` y carga cuota una vez. El
visitante no compara silenciosamente ni crea otra reserva. Un `if` en la
primera continuación del dueño se sintetiza como hijo propio; después de
fijar referencia, cualquier `if` posterior se aplana hasta sus primeras
hojas inclusive. Si la primera continuación es bloque/grupo, el visitante
extrae el valor de salida y conserva el dueño exterior; queda como caso
obligatorio aún no demostrado, sin declarar una semántica por analogía.

```text
enter_if(owner, context):
    r.external = context.expected                // capturar ANTES de hojas
    r.anchor = owned_match_or_outer_anchor(context)
    r.entry = read_context_before_children()
    visit_condition_preserving_own_errors()
    for leaf in agenda_source_order(owner):
        e = visit_leaf_without_join(leaf)
        if e.no_independent_normal: continue
        if r.external is determined:
            ext = compare_against_external(e, r.external)  // TAMBIÉN 1.ª hoja
            if ext.incompatible:
                retain_own_E0102(e); mark_external_rejection(e); continue
            publish_compatible_external(ext)
        if r.anchor exists and leaf.is_first_of_else_if:
            compare_owned_anchor_once(e, r.anchor)
        if r.reference is None:
            r.reference = e                      // solo hoja externa admisible
            r.witness = e.origin_fact
        else:
            id = equality_id(owner, leaf.ordinal, r.entry_epoch)
            charge_once(id)
            result = atomic_join(r.reference, e, NodeJournal)
            if result.compatible: publish(id); r.compatible_equalities += id
            if result.incompatible: rollback_attempt_only(); reserve_first(r, e)
            if result.waiting: retain_trigger_and_dependencies(id)
    close_if_frame_without_emitting(r)

close_function():
    publish_all_compatible_equalities_to_fixed_point()
    resolve_existing_constructor_duties()
    for r in source_order:
        classify_status_from_evidence(r)
        if r.reservation is Reserved and conflict_is_real_and_serializable(r):
            emit_one_E1303_at_reserved_site(r); r.reservation = Consumed
        elif r.reservation is Reserved and own_E0103_consumes_it(r):
            r.reservation = Consumed
        project_match_view(r)
```

B1 `let a:I64=(if p then ar else 1)`: la primera hoja `ar` se coteja
contra I64 y genera E0102 antes de elegir referencia; `1` es compatible y
puede ser referencia. B2 anidado usa la misma expectativa externa en cada
hoja del dueño exterior; el hijo no sustituye esa comparación. D-REF exige
que una referencia pendiente como `r[0]` se conserve por identidad aunque
todavía no tenga forma; la primera hoja de `else if` también se compara
contra ella. Un literal con E0102 propia sigue con su diagnóstico y no
cuenta como valor sano para el empalme.

## Estados y vida diagnóstica O4–O5

El resultado de cada hoja se decide en este orden: (1) evaluar y registrar
errores propios, (2) determinar si hay valor normal independiente, (3)
aplicar expectativa externa, (4) comparación con ancla debidamente poseída,
(5) comparación intra-`if` y journal, (6) en cierre de función resolver
dependencias y deberes de constructor, (7) clasificar estado. El estado no
se usa para decidir qué comparaciones ejecutar; por eso no hay circularidad.

| Estado final | Predicado sobre hechos ya decididos | Testigo prestable |
|---|---|---|
| `Absent` | Ninguna hoja aporta valor normal independiente (`Never` o constructor sin solución) | no |
| `Rejected` | Hay hoja normal, pero todas las hojas normales fueron rechazadas por la **expectativa externa**; ninguna quedó admisible | no |
| `Partial` | Hay al menos una hoja admisible, pero existe error propio/de hijo o conflicto intra-`if` | primera admisible, solo para otra unión que la reciba como primera continuación |
| `Valid` | Hay hoja admisible y no queda error propio ni conflicto | primera admisible |

Una igualdad rechazada **dentro** del `if` no convierte por sí sola
`Partial` en `Rejected`. CE-c tiene referencia `1`, E1303 interior `true`,
testigo parcial para el exterior y otra E1303 exterior `[1]`. La reserva
`Unreserved→Reserved→Consumed` pertenece al dueño de cada unión real. Su
sitio y `OriginFact` se fijan en el primer conflicto, las igualdades
compatibles posteriores se publican y pueden completar tipos sin mover el
sitio. `close_if_frame` no emite: la reserva vive en el registro del grafo
hasta `close_function`, donde el brazo 2 de `match` y las asignaciones
posteriores ya pueden completar el componente. Fila 52: `aar` del brazo 2
completa `q`; debe quedar E0103 `r` más dos E1303, como main, no la E0103
`q` que saldría al cerrar prematuramente el `if`.

## Vista D5 O2 y O6: `legacy` permanente

`FailedJoin` de C2/main es un bit de **ruta de detección**
(`anchor_error`/`anchor_pending` y tercer resultado de `if_finish_join`),
no un hecho derivable del ADR. R1 lo captura en `legacy`; r6 lo conserva
permanentemente, junto con `PartialNormal`, `tainted` y los cinco
`OccurrenceFlag` que intervienen en esa ruta. La vista se proyecta una sola
vez antes de `branch_accept`; `match_advance` no se duplica.

Para una unión cuya salida completa depende de un bit o testigo que el
ADR no decide, se usa exactamente la ruta `legacy`. Esta dependencia se
determina en el mismo journal: se proyectan simbólicamente los estados
admisibles del testigo y de `FailedJoin` sobre los diagnósticos y el
empalme; si dan salidas distintas, la vista de la ocurrencia es legacy.
No se ejecuta un segundo solver ni se consulta ID, span o texto fuente.
El caso de constructor con dos adjudicaciones posibles (67) se resuelve
igual. Si todos los estados admisibles coinciden, el journal produce la
vista a partir de las obligaciones de esa unión **después del cierre de
función**: `FailedJoin=1` solo si sigue
pendiente una obligación Join propia que impide el empalme; una reserva
diagnóstica ya materializada no es tal obligación. Este predicado da F=0
en 62/69/71/72 y permite sus cuatro E1303 de empalme. Para 5/7/37 la
obligación de constructor/continuación que bloquea el brazo sigue viva,
por lo que la vista no se fuerza a F=0. La tabla registra el F esperado;
R3 debe demostrarlo con traza de obligación, no con excepción por índice.
`PartialNormal` depende de hoja independiente y error ya establecido;
`tainted` conserva error propio/de hijo; los cinco flags de ocurrencia
conservan la vista C2 donde su significado no fue declarado por el ADR.
La colisión de una fila main/D9 con la vista nueva bloquea el commit. La
fuente no se inspecciona para elegir ruta. Esta selección queda sujeta a
la revisión B, pues no hay
todavía candidato R2/R3 que pruebe las trazas de obligación.

## Trazas de escritorio y límites explícitos

Cada fila cita el esperado de la tabla r6; `=` significa salida completa
main. Son predicciones del diseño, no ejecuciones de R2.

| Filas/caso | Ruta decisiva | Resultado exigido / límite |
|---|---|---|
| 5,37 | `[]` conserva deber de constructor; reserva consumida por E0103 | E0103 propias, sin E1303 espuria |
| 7,59 | continuación compatible completa componente previo | D6 congelada; 7 E1303@143, 59 @202/@231 |
| 57 | hojas aplanadas, testigo primero, empalme posterior | E1303@219/@260, E0102@267 |
| 62 | D-REF `r[0]`, `q` completa, reserva externa viva | E0103@111, E1303@201/@232; F=0 |
| 65 | hijo y padre son dos dueños | E1303@238/@251 |
| 68 | testigo y reserva separados por dueño | E1303@183/@222 |
| 69 | primera hoja de `else if` se compara pese a referencia pendiente | E1303@185/@223; F=0 |
| 71 | `[r]` no desplaza primera reserva; empalme posterior | E0103@93/@111, E1303@198/@231; F=0 |
| 72 | literal heterogéneo conserva E0102 propias | E1303@226/@261/@302, E0102@282/@312/@320; F=0 |
| 78 | interiores y exteriores conservan dueños distintos | E1303@191/@210/@251/@312 |
| 79 | constructor pendiente no se da por completo antes del cierre | E0103@111, E1303@208/@217 |
| 102 | segunda rama conserva E0102 propia | E1303@173, E0102@216 |
| 52 | reserva hasta `close_function`; `aar` completa `q` | =main: E0103@102, E1303@171/@179 |
| 58,60,67,70,73 | D9; ningún testigo D18 inventado | =main completo, incluidos bits medidos |
| 66 | testigo A³ y brazo 2 `r3` compatible | E0102@126, E1303@196/@219 |
| 75 | `ar` compatible con testigo A¹ | E1303@171/@183, E0102@224 |
| 80 | `[q,r]` emite E0102 propia antes de empalme | E1303@210, E0102@241/@257 |
| 81 | `[s,q]` emite E0102 propia | E0103@102, E1303@195, E0102@218 |
| `:29` | dos uniones reales, igualdad @142 compatible | conservar main; ninguna E1303 falsa @142 |
| `:46` | rechazo @141 no impide igualdad compatible posterior `aar` | conservar main y E0102 posterior |
| CE-a, CE-b | aplanar primeras hojas posteriores al fijar referencia | una sola E1303: `ar` / `1` |
| CE-c, CE-d | `Partial` interior presta testigo; dos `if` no comparten reserva | CE-c dos E1303; CE-d solo E0103 q |
| CE-e, CE-f | D-REF pendiente; literal heterogéneo con error propio | CE-e E1303 `ar` + E0102 `[2]`; CE-f E1303 `true` + E0102 interior |
| CE-g | ancla de brazo 1 tiene dueño; brazo 2 no la copia como dueño nuevo | D9=main; aún sin derivación independiente |
| B1, B2 | expectativa externa antes de referencia, también en anidado | E0102 de primera hoja incompatible; `1` compatible en B1 |
| A3/A5/A6/A9 | hojas aplanadas; testigo primero; constructor consume reserva A9 | A3/A5/A6 una E1303; A9 solo E0103 |
| A4/A12/A7/A8/A10 | condición/`Never`/dos consumidores/asignación/literal malo | =main; controles de falso positivo |

Las 15 D6 originales (el conjunto 12+3 revisado por B) se
revisan como conjunto: 14 declaradas y 67 D9. La tabla muestra además
cada una de las 103; cualquier fila no acertada por el candidato se
registra por índice, fuente, salida esperada y obtenida, y detiene el
commit. En r6 documental no hay candidato R2; por ello las filas 58,
60,67,70,73 y CE-g están explícitamente conservadas, y las cuotas y
formas no cubiertas siguen sin veredicto.

## Secuencia de commits y puertas

R1 publicado. R2 activa **G1+G2 juntos** (rollback de intento,
comparación compatible posterior, reserva persistente y deber de
constructor existente). Son inseparables por `:46` y `:29`; requiere gate
completo, identidad de casos no declarados y cuota L/L−1. R3 proyecta D5
con legacy permanente y verifica las 103 firmas/JSON antes de activar
aplanado; R4 activa G3 (referencia/testigo y comparación de cada hoja,
esperado externo), R5 G4 (ancla con dueño). Cada commit mide D14 lecturas
500/4.000/8.000 bajo D20, además de diferencial C2, owned, fuzz,
`validate.sh`, pila `/MAP` y R9. Un delta nuevo sin oráculo completo
vuelve a A/B o se conserva por D9; no se parchea por texto fuente.
