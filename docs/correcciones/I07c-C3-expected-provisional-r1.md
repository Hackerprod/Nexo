# C3: expectativa provisional por igualdad y consumidor (propuesta A)

Estado: **propuesta para B**, sin PASS y sin cambio de propiedad R9. Base
ejecutable C2 `3ec6f89`, P1a/P2a en `7efead9`; código mínimo actual en
`i07c-rediseno-c3-ref` tiene el mismo blob de `src/check/types.rs` que P2a.
Evidencia completa en `docs/validation/i07c-rediseno/c3-p3a-bisect-v16.md`.

## Problema comprobado

El primer elemento de un Array puede ser una proyección `s[0]` cuya hoja
estaba libre en el `ReadContext` al entrar y se concretó después. En RC1
(`fn Main(){var s=[];let a=[s[0],(if true then 1 else true)];s=[1];}`),
P2a emite E0102 `[52,56)` con origen `[26,30)`; el ADR exige solo E1303
`[52,56)` con `I64`/`Bool` y origen `[45,46)`. ST1 tiene la misma frontera
con una unión anidada y exige E1303 `[68,71)` con
`Array<Array<I64>>`/`Array<I64>` y origen `[45,48)`.

S1–S3 capturan y consultan la hoja sin cambiar salida. S4a abre la ruta
`pending` del Array y arregla RC1/ST1, pero produce 59 defectos completos,
20 diferencias sin oráculo y 12 `internal_error` en discriminadores. S4b
sustituye el ID y reproduce los 63/20 de P3a. S5 deja de distribuir el tipo
del testigo provisional a cualquier hermano: arregla RC1/ST1, pero da
64 defectos y 32 diferencias. Esas dos rutas publican o eliminan evidencia
sin identificar la igualdad y el consumidor dueño. Ninguna entra en C3.

La traza de P2a registra cero `Completion` en RC1, M2 y W1a; ST1 tiene dos
solo en planificación, antes de la comprobación final. W1a falla sin
asignación posterior. La presencia de una asignación posterior en RC1/ST1
no basta para adjudicar las filas a C5. M2 presenta E0103 prematuros, pero
todavía no hay una traza que atribuya sus dos deberes al mismo constructor;
no se reasigna a C4 por semejanza.

## Mecanismo propuesto

1. El `JoinRecord` del consumidor Array conserva el primer testigo como
   `(OccurrenceId, TypeVarId, ReadContext.epoch, OriginRecord, EqualityId)`.
   La hoja proyectada es una **expectativa provisional privada** de esa
   igualdad. No entra en `ArrayFrameState.pending`, no crea `expr_vars`
   global y no registra otro `ConstructorDuty` al leerse.
2. Cada operando posterior recibe el contexto de entrada del mismo consumidor
   y el identificador de la igualdad que lo contrasta con el testigo. Una
   unión `if` resuelve primero sus ramas válidas y su primera incompatibilidad
   en su propio `JoinRecord`; un resultado `Partial` no presta nominal como
   testigo de otra unión. Solo después se contrasta el resultado válido con
   la expectativa provisional del Array. RC1 debe reservar E1303 de la unión
   antes de que un contraste Array pueda producir E0102.
3. El contraste compuesto usa el journal de primera escritura de C1/C2.
   `Rejected` no publica aristas ni cambia el constructor original;
   `Waiting` conserva el activador y la reserva sin publicar; `Suspended`
   publica una vez sus aristas compatibles. Cada reserva C/E1303 lleva el
   `EqualityId`, `ConsumerId`, primer sitio incompatible y `OriginRecord`.
   El cierre de un constructor solo considera deberes de su propio
   `OccurrenceId` y las igualdades que alcanzan ese deber.
4. Si una activación altera el prefijo antes de un consumidor ya evaluado,
   C3 no simula el replay global: deja ese consumidor en `Waiting` con IDs y
   dependencias; C5 lo reactiva por ordinal. Una fila se trasladará a C5
   únicamente cuando una traza de este mecanismo muestre esa dependencia.

El único lugar que decide si una expectativa es estable es el
`ReadContext` del testigo y el registro de igualdad de su consumidor.
`array_next`, `array_accept`, `if_finish_join` y `array_finish` leen ese
registro; no mantienen una segunda copia de autoridad ni filtran por texto
de fuente o por nombre de prueba.

## Ejemplos y pruebas de aceptación

- Inválido RC1 y ST1: las firmas completas de arriba, con `check`/`run`
  iguales en debug y release.
- Válido de control: `fn Main(){var s=[];let a=[s[0],(if true then 1 else 2)];s=[1];}`
  debe comprobar sin diagnóstico. La expectativa provisional no inventa C.
- Inválido de aislamiento, 130 B:
  `fn Main(){var a=[];var b=[];var c=[];let a0=[c[0],b[1]];let a1=[b[1],(if false then b[1] else (if true then c else a[0]))];c=[1];}`
  exige solo E1303 `[108,109)` con origen `[84,88)`; E0103 `[16,18)`
  es falso positivo de constructor ajeno.
- W1a sin asignación posterior y M2 conservan todos los códigos, primarios,
  tipos y orígenes del oráculo ADR; un E0103 extra o un origen de la última
  rama es FAIL. Los ocho discriminadores de `if` operando pasan en ambos
  perfiles y verbos sin alterar los 30 controles C2.
- Censo D12 de 1.000/5.000, 63 defectos P3a y 20 `conserve_main`, 20 corpus
  release/151.188 filas y fuzz variado constituyen una sola guarda: ningún
  falso positivo nuevo ni diferencia sin oráculo completo. Después se miden
  D14, pila, `validate.sh` y R9 según el contrato. Un fallo nuevo detiene
  esta propuesta antes de tocar propiedad.

Alternativas rechazadas con medidas: publicar la proyección en `pending`
(S4a/S4b), omitir la distribución por ser provisional (S5), o reasignar
RC1/ST1 a C5 por la mera existencia de la asignación final. B debe validar
este mecanismo y decidir si necesita dividirlo por dependencias antes de
que se implemente como referencia C3.
