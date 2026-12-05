# F5-F4 B1 — diagnóstico y referencia mínima

Base: `origin/f5-f4-omision-izquierdo` @ `33aad1c`. Worktree y rama de referencia:
`D:/nexo-work/sol-b1`, `f5-f4-b1-ref`. No se modifica el ADR F0-0002 ni la base.

## Causa comprobada

`fn Main(){let t=true;let x=((t and t)-(1<t+1)) or (not 1);}`: el binario de
`33aad1c` conserva los NX-E0102 en `[29,36)` y `[41,42)`, pero pierde el
independiente en `[55,56)`; el binario de `main` lo conserva. En
`src/check/types.rs:11475-11476`, `Frame::LogicalRight` combina `(Err, Err)`
con una sola rama que conserva el error izquierdo y descarta el derecho.

El parche de Luna, SHA-256
`DB8AD8ECF9497F9686A45B810527B628F15830C215D1EFC2EAAA282B33AF0DAC`,
aplicado solo a `types.rs`, reproduce el fallo de
`contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`:
`context_positive/check` añade NX-E0102 `[39,40)`, Bool frente a
`Array<Array<I64>>`. En el programa de esa prueba,
`true+([r] or r)`, los dos operandos lógicos llegan como `Err` de la
comparación contextual Bool. `check_against_context_one` crea el mismatch en
`src/check/types.rs:13596-13694` (unificación en 13673); el parche de Luna
registra el `Err` derecho en `LogicalRight`. Sin el parche, la rama de
11476 devuelve el izquierdo y descarta el de `r`. El guard de taint del
parche inspecciona el hecho del `or`, que no está marcado en ese punto;
el elemento diferido se resuelve en otro límite de hecho. La prueba fija
dos diagnósticos, no el tercero derivado del elemento diferido.

La diferencia con el control `((1<2)-(1<t+1)) or (not 1)` es el origen del
diagnóstico izquierdo. La comparación `(1<2)` conserva un resultado nominal
`Ok(Bool)` y su conflicto contextual se registra en su sitio; el binario
exterior llega a la ruta de taint que devuelve `Ok(I64)`
(`src/check/types.rs:14153-14165`). Con `(t and t)`, el resultado lógico
viaja como `ContextualWhole` bajo un hecho `Operator`; la comparación
contextual no se hace en el sitio lógico (`13373-13383`, `13475-13481`).
`BinaryLeft` produce después el `Err` de dominio I64
(`14167-14178`), `finish_independent_binary_left` lo devuelve intacto
(`16657-16687`), y `LogicalRight` desecha el error de `not 1`.

## Regla general ensayada

La regla ensayada registra un error ordinario producido al comprobar el
izquierdo de un binario independiente y devuelve `Type::Tainted` al
consumidor. Mantiene `AnalysisLimit` como `Err`. No inspecciona el operador,
el texto, el span ni el nombre del programa. El cambio se concentró en
`finish_independent_binary_left`; no tocó el drenaje ni las proyecciones.
No se publica como código: el cerrojo impidió compilar esta colocación y
una referencia no verificada dejaría el árbol en estado incierto.

Por contrastar con L1-L3 de
`docs/validation/F0-0005-F4-implementation-notes.md`: sus pérdidas de
`main` son diagnósticos dependientes del acceso ya inválido. La regla de
referencia no debe reintroducirlos ni perder los dos errores causales de
cada caso. El acceso de asignación indexada sí necesita conservar el tipo
concreto del lugar, y su continuación actual reconoce el error recuperado
en `src/check/types.rs:10663-10690`; convertirlo en taint podría romper esa
ruta. La puerta dirigida debe resolverlo antes de cualquier barrido.

## Ejecución y límite de esta pasada

- Parche de Luna: la prueba S4 falla por el tercer diagnóstico anterior.
- Primera colocación exploratoria de la regla en `BinaryIndependentLeftError`:
  puerta filtrada verde, 153/153, pero 20 de las 32 variantes dirigidas
  conservaron solo dos diagnósticos. El B1 directo aún perdió `[55,56)`.
  Esa continuación no es la ruta de B1 y el cambio se retiró.
- Regla trasladada a `finish_independent_binary_left`: sin resultado; la
  puerta filtrada no pudo comenzar porque `heavy.lock` permaneció ocupado
  por la sesión `i07c-mut-regiones-c` durante más de nueve minutos. Se
  reintentó cada ~30 s, sin retirar el cerrojo ni detener procesos ajenos.
  Se restauró `types.rs` al blob de `33aad1c` antes de publicar.

**Veredicto A: B — PARCIAL.** Causa B1 y colisión del parche de Luna
reproducidas; primera colocación de la regla descartada por 20/32 variantes
incorrectas; segunda colocación sin puerta por contención del cerrojo.
No hay referencia viable, prueba nueva, barrido de 10.000 fuentes, ni
comparación diferencial del resto de programas. L1-L3 quedan como
restricciones por contrastar. El camino siguiente es ensayar en una nueva
pasada la conversión del `Err` en `finish_independent_binary_left` y resolver
de forma general cómo conservar el tipo concreto para la continuación de
asignación indexada (`src/check/types.rs:10663-10690`), antes de barrer.
No se declara PASS de ninguna validación ni de fase.
