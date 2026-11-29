# C3: resultado sintético y expectativa privada por consumidor (A, revisión propuesta)

Estado: **propuesta para nueva validación de B**, sin PASS y sin referencia
C3. Sustituye r2 como diseño pendiente. P2a es el código ejecutable vigente;
el experimento y sus salidas están en
`docs/validation/i07c-rediseno/c3-p3b6-rejected.md`.

## Por qué r2 no basta

P3b4 movió la decisión de raíz al operando de Array: 21/24 dirigidas,
5/5 matriz, 6/9 congeladas, pero 17 defectos D12 y 32 diferencias D9 en
1.000 fuentes únicas. P3b6 trasladó esa decisión al marco de `if`:
21/24, 5/5, 6/9, pero 21 defectos D12, 29 D9 y `internal_error` en
`deferred_operand_origin_before_assignment`. Ambos dan 0 fallos E1–E7 y
en los mínimos S4 de 130/198 bytes; esas sondas no cubren la interacción.
En una fuente sin `if` (semilla 736), sustituir el origen normal del Array
por el del primer diferido cambió `expected_type` de `[94,101)` a
`[85,93)` en la NX-E0102 `[126,130)`. Ninguno es el `[116,119)` del
oráculo, pero la sustitución agregó un defecto. En B_M1, prestar una variable
con raíz Array ya determinada a la unión posterior añadió una NX-E0102
sobre la asignación final. En el mínimo de 130 B, en cambio, **omitir**
la igualdad compatible de `a[0]` tras la primera E1303 añadió NX-E0103
`[16,18)`. Un booleano «raíz libre» en el Array no expresa estas tres
distinciones de consumidor y de igualdad.

## Estado y transición propuestos

1. El `JoinRecord` del consumidor guarda una `ConsumerEquality` por ordinal
   de operando: `ConsumerId`, `OccurrenceId`, primer testigo válido,
   `ReadContext` capturado al entrar, `OriginFact` fuente, resultado de
   intento, primera incompatibilidad y dependencias publicadas. La clave
   estable es consumidor + ordinal; un alias o dos lecturas de la misma hoja
   no comparten registro. El registro no crea `pending`, `expr_vars` globales
   ni `ConstructorDuty` por la expectativa provisional.
2. El tipo esperado del operando tiene dos modos explícitos:
   `Determined(Type, OriginFact)` y
   `Provisional(ConsumerEquality, Type::Deferred, OriginFact)`.
   La raíz se calcula **en el `ReadContext` del testigo** al entrar en el
   nodo receptor, después de las aristas compatibles de hermanos anteriores
   de ese consumidor. Si es determinada, se distribuye a las hojas de un
   `if` o Array. Si es provisional, el nodo sintetiza su resultado y sus
   errores internos sin distribuir un concreto completado después; el
   consumidor relaciona ese resultado una sola vez con su testigo. Los
   grupos propagan el modo sin cambiar su propietario. Las lecturas simples
   y proyecciones mantienen su contexto y origen habituales; no se cambia
   globalmente `ArrayFrameState.item_origin`.
3. Cada `if` forma primero un `ResultStatus` de sus continuaciones:
   `Valid`, `Partial`, `Absent` (`Never` o primera continuación
   contaminada) y `Rejected`. `Absent` no aporta `expr_vars` ni testigo al
   `JoinRecord`; sus errores internos permanecen. La primera continuación
   válida fija la referencia de la unión. Un `Partial` interior presta su
   primera continuación válida **solo** a la unión exterior que lo tiene
   como primera continuación. Una continuación posterior a la referencia
   se aplana; la unión conserva solo su primer C incompatible y también
   publica las igualdades compatibles de hojas posteriores. Una hoja
   diferida válida se compara por su variable y su forma de entrada aunque
   no haya tipo nominal. Una raíz ya determinada se contrasta como forma
   completa; no se presta el ID desnudo de su variable.
4. Cada comparación de la igualdad privada usa el journal de primera
   escritura de C1/C2. `Rejected` revierte solo ese intento; las aristas
   compatibles de hermanos independientes permanecen. `Waiting` conserva
   activador y origen con el enum existente; **no aparece `Suspended` en
   C3**. La reserva privada se identifica con `ConsumerId` + ordinal.
   `equality_clock` hoy es global a las visitas y nunca retrocede: limitarse
   a guardar el `EqualityId` de una planificación y reutilizarlo en la
   pasada final rompería su monotonía. P3a debe introducir una agenda
   **lógica** por función y pasada, ordenada por `OccurrenceId` y ordinal,
   que incluya las igualdades ordinarias y las privadas. Cada visita de
   planificación parte de la misma base lógica y descarta sus registros
   transitorios antes de la visita siguiente; la pasada final reconstruye
   la agenda con los mismos IDs y el mismo orden antes de publicar hechos.
   El reloj físico de una visita no se rebobina mientras existan hechos de
   esa visita. Las cuotas de planificación se registran en la agenda, sin
   descontarlas dos veces del presupuesto global; la pasada final aplica
   exactamente los mismos sitios y unidades de cargo. Se prueban dos
   funciones y dos iteraciones de planificación, además de límite exacto y
   límite−1, para detectar colisión, cambio de orden o de cuota. Si la
   agenda difiere, P3a falla y no se sustituye por una ruta `pending`.
5. El diagnóstico usa el `OriginFact` del testigo de esa igualdad, no
   `TypeNode.concrete.origin` ni el origen de una asignación posterior. El
   aplanado lleva el origen de la primera continuación exterior hasta las
   hojas de un `if` posterior. En W1/W1a, la E1303 `[199,200)` debe usar
   `[85,149)`, no `[167,172)`. La igualdad compuesta se acepta o rechaza
   atómicamente y no publica componentes parciales del intento rechazado.

## Filas, autoridad y orden de construcción

- P3a: agenda de IDs/cargos, modos `Determined`/`Provisional`, registro privado y origen por
  consumidor. RC1, ST1 y las cuatro invocaciones de
  `deferred_operand_origin_before_assignment`; E1–E4, E6–E7 y los 30
  controles C2. La variante de 130 B exige conservar `a[0]`; la de 198 B
  conserva `main`. Un cambio de origen en una fuente sin `if` es FAIL.
- P3b: `ResultStatus` y testigo ausente/`Partial` de primera continuación;
  M2 y E5. P4: origen aplanado y atomicidad compuesta; W1/W1a. P5:
  adaptación de `match` según R6. Ninguna de M2/W1/W1a/RC1/ST1 exige C4
  ni C5 según la derivación de B r28.
- `failed_nested_if_no_retroactive_index` sigue bajo D9: las cuatro
  invocaciones conservan `main` por la ambigüedad del segundo selector
  sobre `q[x]` `[57,61)`; no se convierten en oráculo por el código candidato.

Antes de codificar cada paso se fijan dos gemelos (válido e inválido) por
regla, con código, subcausa, primario, tipos y origen transcritos del ADR.
Después de **cada** cambio: `owned_rows_gate.py --commit C3` antes/después,
E1–E7, 130/198 B, las 63 semillas defectuosas y 20 D9 de S4b, los
discriminadores C2, y D12 de 1.000 únicas contra C2. Un defecto reproducible
detiene el paso y se reduce. Al final se requieren 24/24 dirigidas,
5/5 matriz, 9/9 congeladas, la reclasificación D9 de cuatro invocaciones,
20 corpus release/151.188 filas contra C2, fuzz variado ≥60.000 únicos y
de B ≥15.000, D14, identidad no propia, `validate.sh`, `/MAP` y R9 verde.
No se publican v16 ni la referencia C3 antes de esa evidencia completa.

## Ocho condiciones de B r28

1. Raíz del `ReadContext` del testigo, no `Index`/`is_value_if`: reglas 1–2.
2. Prefijo de hermanos ya comprometidos: regla 2, E3/E4.
3. `OriginFact` fuente: reglas 1 y 5, RC1/ST1/W1/W1a.
4. Sin `pending`, `expr_vars` ni `Constructor` ajenos: reglas 1–2.
5. `Partial` presta a la unión exterior primera: regla 3, E5.
6. Sin `Suspended`, ID y cuota iguales en ambas pasadas: regla 4.
7. M2 y W1/W1a en P3b/P4: orden y reglas 3/5.
8. `failed_nested…` conserva `main` por D9; guardas tras cada paso.
