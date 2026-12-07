# Recuperación de Nexo

Estado local I08: la ruta real de `run` aplica `names::entry` después de lowering y retiene el `Resolved` creado en el checker; el helper `check_proposed(run_entry)` mantiene su orden de prueba. Reproducir `cargo test --locked --offline` en debug y release, `sh scripts/validate.sh` en un clon limpio, Clippy y las campañas tipadas de `tests/i08_campaign.rs`. `scripts/i08_mutaciones.py` enumera solo mutaciones de producción y restaura cada sustitución por SHA-256. `tests/i08.rs` fija negativos y positivos de Result, prioridad check/run, E0202 I07b, limpieza de cuota con fuente B expandida y el caso `adr_gap` de `?` sobre `Never`; `tests/i08_robustness.rs` contiene sondas de pila y fuzz. La enmienda de representación de §9.1/§20 necesita aprobación independiente de arquitectura. La evidencia medible se regenera con `scripts/i08_estado.py` a partir de `docs/validation/i08-evidence`; la revisión independiente, publicación y puertas F0 continúan pendientes.

Estado local I07c: `InferredTypes` suministra tipos al lowering; F0-0002 §4.1.2 conserva constructores determinados con componentes pendientes, conflictos por ocurrencia y testigos parciales de uniones. Cada constructor Array con elemento irresuelto emite NX-E0103 al cierre; un consumidor contaminado no añade diagnósticos derivados. `scripts/i07c_rd_conformidad.py` transcribe la tabla RD del ADR a una fixture con huella; el test de integración comprueba el nivel normativo e informa las diferencias de instantánea de `check`/`run`. Las cifras de pruebas, campañas, fuzz y mutaciones se regeneran en `docs/validation/F0-0002-I07c-estado.md`. I07c no está publicado ni aprueba fase.
La población cerrada de producción se genera contra `b506d7d` con `scripts/i07c_mutaciones.py` y se ejecuta en copias desechables con restauración SHA-256. La clasificación, los resultados y las cifras se regeneran en `docs/validation/F0-0002-I07c-estado.md` y los archivos allí citados. El ejecutor de campañas está en `scripts/i07c_campanas.py`; la deuda de cobertura del código sin cambios está en `Pending.md`.
El diagnóstico diferido y el concreto pasan por `record_error`, que reclama una sola vez cada sitio. Los gemelos comparables se miden como instrumento informativo con `scripts/i07c_gemelos.py`; las diferencias por resolución posterior se clasifican bajo §4.1.2.7 con pares RD. `unresolved_inner_array_suppresses_outer_constructor_consequence` conserva una sola causa para el constructor interior irresuelto.
El fuzz I07c terminó en debug y release sin pánicos, `InvalidIr`, `internal_error` ni diagnósticos duplicados en esos dominios. Los repros CLI de arrays y programas profundos conservaron check/run coherentes. El estado generado registra las campañas ignoradas.
La corrección posterior de tipos está en `src/check/types.rs`: conservar la forma completa del operando Array, probar cada sitio numérico independiente y fijar `<` en orden de fuente incluso en un selector de base diferida. Reproducir con las regresiones de programa en `src/ir/i07c_tests.rs`, los gemelos informativos del arnés de tipos y el corpus normativo. `scripts/i07c_span_audit.py` clasifica los accesos directos a spans. Las cifras y mutaciones se consultan en el estado generado.
El plan de formas preserva el origen concreto previo y su marca intrínseca cuando una asignación compatible aparece después, también dentro de bloques. `PendingDeferredJoin` conserva la obligación de dominio del operando izquierdo ante un constructor derecho irresuelto y aplica al cierre la prioridad de la igualdad cruzada. Los negativos aislados y controles válidos de `tests/i07c_causal_obligations.rs` cubren ese sitio, el resultado conocido de `Len`, la lectura de un binding tras asignación rechazada y el testigo parcial de una unión exterior (§§4.1.2.2–5, 13.15).
El test `unresolved_constructor_survives_failed_nested_union_condition` fija el NX-E0103 independiente de `[]` pese al fallo de otra condición anidada (§§4.1.2.2 y 4.1.2.5). `docs/validation/i07c-mutations/causal-adjudication.json` enumera las reglas citadas para las sustituciones causales examinadas.

La sintaxis oficial B conserva un solo recorrido AST para impresión y formato; la identidad de tokens se resuelve por span y límites estructurales. Los comentarios y terminadores insertados tienen regresiones LF, CR y CRLF. `edit` aislado se rechaza con NX-E0002/`inout_place`, y `AssertEq` mantiene préstamos durante la evaluación de sus argumentos. La obligación de emisión del primario D03 de F0-D15, sección 8.12, corresponde a I10b. I08 espera revisión independiente; I09-I11 y las puertas de F0 siguen pendientes.
La revisión debe registrar por separado el primario D03 observado `[42,54)` frente al `[51,54)` normativo de F0-D15 §8.12, asignado a I10b. F0-CODIGOS está sincronizado con F0-D15 §§3.6/6.5, incluidos `implementation_limit`, `pending_scope` y los 30 `feature_id`.
La frontera de propiedad evalúa argumentos de usuario e intrínsecas por el mismo recorrido. `AssertEq` conserva el préstamo de un lugar hasta terminar sus argumentos; los repros de escritura escalar, indexada y `edit` anidado dan NX-E1105. Las campañas de operandos secuenciales y lugares indexados terminaron sin `InvalidIr`, `internal_error` ni pánicos en sus dominios; la evidencia está en las notas del corte correspondiente. La igualdad de arrays seguida de escritura, transferencia y `edit` tiene regresiones positivas. La diferencia documental de intrínsecas queda descrita en las notas del corte. El rechazo de `edit` aislado ocurre después de parsear el cuerpo; un error posterior puede precederlo.

La identidad de token fuente se resuelve por spans y límites estructurales. Los comentarios junto a `value:`, `;`, cierres de array, tokens omitidos y dígitos fundidos con el signo reparsan, conservan comentarios y AST normalizado e idempotizan en los dominios medidos; los generadores cubren 100.000 fuentes con y 100.000 sin comentarios por perfil, más la matriz de tokens omitidos. La ejecución original y formateada coincide en 100.000 fuentes aceptadas con comentarios por perfil. La campaña de `else` cubre 892 posiciones y 30.000/200.000 fuentes comentadas en debug/release. La asignación a nombre de función devuelve NX-E0006/`function_value` en check, IR y CLI; su correspondencia normativa de place sigue como `adr_gap_function_name_is_not_an_assignable_place`.

1. Leer README.md, Pending.md y docs/F0_ACUERDOS.md desde el estado remoto actual.
2. Leer íntegra la base 0.2 y comprobar los hashes indicados en F0_ACUERDOS.md.
3. Inspeccionar git status y el último commit remoto; no sobrescribir cambios de otro
   colaborador ni asumir que un archivo del árbol llegó a GitHub.
4. Continuar únicamente el siguiente corte declarado. Toda fase sigue pendiente
   salvo evidencia y revisión explícitas; no confundir compilación con validación.
5. Implementador y revisor independiente deben estar separados. Guardar hallazgos y regresiones.
6. Respaldar cada paso completado en GitHub con commit descriptivo y verificar el
   nuevo HEAD. Nunca reescribir el historial para hacer desaparecer fallos.

Los documentos originales del usuario están en docs/baseline/. Las recomendaciones
posteriores y sus estados están en docs/F0_ACUERDOS.md. No reconstruir decisiones
basándose solo en resúmenes de chat.

Al primer respaldo documental no se publica ni se afirma validado el código parcial
que pueda existir en un workspace. Su publicación requiere alcance y pruebas propios.

## Reproducir el primer corte

Usar la cadena de `rust-toolchain.toml` con rustfmt/clippy. Ejecutar
`scripts/validate.sh` desde la raíz del repositorio; los tests no necesitan red
ni dependencias externas. Los artefactos de `target/` no se respaldan y no son
prueba de que el código actual haya pasado. Recompilar antes de repetir repros.
La validación separada y hashes están en `docs/validation/F0-0001-review.md`.
No ocultar los tres defectos originales encontrados durante la revisión.

## Recuperación del corte I01 (registro del corte publicado)

Leer primero README.md, Pending.md y docs/F0_ACUERDOS.md. Comprobar los hashes de la base contra el blob de Git mediante `git show HEAD:<ruta> | sha256sum`; inspeccionar `git status` y el último commit remoto antes de continuar. Continuar solo el siguiente corte pendiente. Mantener separados implementador y revisor independiente, respaldar cada paso con commit descriptivo y verificar HEAD remoto sin force push. Los tres defectos originales del primer corte (altura compuesta del AST, orden de límites negativos y truncamiento UTF-8) permanecen documentados y no deben ocultarse.

I01 está validada tras validación separada y publicada en `d4836cf`; I02a está validada tras validación separada y publicada en `f073275`; I02b está validada tras validación separada y publicada en `84d5f53`; I03 validada tras validación separada y publicada en `f808a0c`; I04a validada tras validación separada y publicada en `0739795`; I04b validada tras validación separada y publicada en `f5016d7`; I05 validada tras validación separada y publicada en `a203e51`; I06 validada tras validación separada y publicada en `0eaf876`; I07a validada tras validación separada y publicada en `9f96780`; I07b validada tras validación separada y publicada; I08–I11 pendientes. El addendum de códigos quedó fusionado en F0-CODIGOS.md y eliminado. Las reglas de emisión y las inserciones vacías en el mismo punto no se validan por el esquema; se comprobarán en los emisores.

## Recuperación de I02a (registro del corte publicado)

I02a está validada tras validación separada y publicada en `f073275`. El lexer nuevo está aislado en `src/frontend/lex.rs` y se exporta bajo `frontend::lex`; no se ha conectado a `compile`, `check` o `run`. Consultar `docs/validation/F0-0002-I02a-implementation-notes.md` para alcance, lagunas y suites. I02b está validada tras validación separada y publicada en `84d5f53`; el frontend de esa etapa sigue aislado de la CLI hasta el paso de integración asignado por el ADR.

## Recuperación de I02b (registro del corte publicado)

I02b está validada tras validación separada y publicada en `84d5f53`. `frontend::parse` y `frontend::print` siguen aislados de `check`/`run`; el estado técnico, las lagunas del ADR, las pruebas y los límites conocidos están en `docs/validation/F0-0002-I02b-implementation-notes.md`. Antes de continuar, comprobar `git status`, comparar con el remoto según el flujo de agentes y ejecutar `cargo test --locked --offline`, `sh scripts/validate.sh` y el comparador archivado en ese commit. La aprobación de fase F0 sigue reservada al propietario.

La terminación se decide al descender por cada sentencia y los diagnósticos FIRST usan el estado de la producción comprometida. El inicio de cada sentencia se guarda durante el descenso; los operadores excluidos conservan su prefijo exacto tras LF, CRLF, CR y comentarios. El parser usa un hilo ancho reutilizable incluso para anidamientos bajos, con diagnóstico si falla su creación. La suite de regresión incluye prefijos repetidos, `?`, sombreado, ramas de retorno, fronteras de presupuestos, lista de operaciones vacía, inserción tras trivia y pilas pequeñas mediante subprocesos. Revisar los límites nominales de posiciones FIRST y terminadores antes de cerrar I02b.

## Recuperación de I03 (registro del corte publicado)

I03 está validada tras validación separada y publicada. Revisar `src/check/names.rs`, `src/check/types.rs` y `src/check/tests.rs` junto con `docs/validation/F0-0002-I03-implementation-notes.md`. El API `la API de comprobación semántica` es aislado y devuelve una lista ordenada de diagnósticos semánticos; `compile`, `nexo check` y `nexo run` siguen usando la ruta anterior. Repetir los tests locked/offline, `sh scripts/validate.sh` y el comparador archivado en ese commit. La salida del comparador debe terminar en cero diferencias (medición del commit citado). Registrar cualquier fallo con una regresión antes de ampliar el alcance; no atribuir a I03 ejecución de llamadas, préstamos, efectos, control por caminos ni Result completo.

Al retomar I03, repetir primero la prioridad entre nombres y argumentos, los spans de anotación acabada en `>`, el salto que terminó `return`, la cardinalidad de errores independientes, las ramas que retornan, el tipo diferido de `?`, la sonda de pilas pequeñas y la restauración de ámbitos y contexto de tipos. La prueba de escalado usa 16 familias por defecto y 24 con `NEXO_FULL_SCALE`, de 256 KiB a 1 MiB. La duración actual está en las notas de I03; la prueba de escalado preexistente del parser domina la suite.

## Recuperación de I04a (registro del corte publicado)

I04a validada tras validación separada y publicada. Revisar `src/ir/model.rs`, `src/ir/lower.rs`, `src/ir/verify.rs`, `src/ir/tests.rs`, `src/interp/machine.rs`, `src/interp/observation.rs` y `docs/validation/F0-0002-I04a-implementation-notes.md`. El API aislado `ir::compile_scalar` usa el AST y el checker de esa etapas; solo entrega un artefacto verificado a `interp::run_scalar`. La sustitución de tabla admite un donante verificado. `compile`, `nexo check` y `nexo run` siguen en HEAD.

Para reproducir ese commit, ejecutar `cargo test --locked --offline`, `sh scripts/validate.sh` y el comparador archivado en ese commit; exigir la línea final cero diferencias (medición del commit citado) al comparador. Repetir R0103 con campos y span exactos, L04 por AST/resultado, el positivo escalar L07 en LF/CRLF/EOF, el oráculo decimal generado, las fronteras de observación y las pruebas de IR inválida. La medición de 15 familias se ejecuta de forma explícita. Conservar la laguna de offsets del corpus descrita en las notas y no atribuir a I04a arrays, recursos, llamadas Nexo, CFG, Result, efectos transitivos ni cuotas completas.

## Recuperación de I04b (registro del corte publicado)

I04b validada tras validación separada y publicada en `f5016d7`. Leer `docs/validation/F0-0002-I04b-implementation-notes.md` y revisar `src/ir/model.rs`, `src/ir/lower.rs`, `src/ir/verify.rs`, `src/ir/tests.rs` y `src/interp/machine.rs`. El API sigue siendo `ir::compile_scalar` y `interp::run_scalar`; estos nombres publicados incluyen ahora arrays de datos. `FunctionId` sigue siendo el nombre y el hash incluye raíces, índices, operadores y literales de array. El verificador impide ejecutar operaciones indexadas con tipos, raíces o permisos inválidos. Las lecturas anidadas comprueban cada límite antes de evaluar el índice siguiente; en contexto de lectura prestan el elemento. La destrucción explícita libera el binding. Las escrituras calculan índices y RHS antes de comprobar límites. Los NX-E0105 independientes se ordenan por span.

Para reproducir ese commit, ejecutar `cargo test --locked --offline`, `sh scripts/validate.sh` y el comparador archivado en ese commit, confirmar cero diferencias (medición del commit citado) y comparar con HEAD desde un artefacto independiente. Repetir el oráculo de 8.000 arrays, fuzz de 20.000, la sonda de pila 128/256/512 KiB y la medición explícita de quince familias. I05 quedó validada y publicada en `a203e51`; conservar sus límites nominales, los de I10 y la laguna `adr_gap_runtime_index_primary_tracks_whole_index_operation`. No atribuir a I04b recursos, llamadas Nexo, cuotas completas ni aprobación de F0.

## Recuperación de I05 (registro del corte publicado)

I05 validada tras validación separada y publicada en `a203e51`. Base publicada: I01 `d4836cf`, I02a `f073275`, I02b `84d5f53`, I03 `f808a0c`, I04a `0739795`, I04b `f5016d7`. Revisar las notas `docs/validation/F0-0002-I05-implementation-notes.md` y los cambios de `src/ir/model.rs`, `lower.rs`, `verify.rs`, `tests.rs`, `i05_tests.rs`, `src/interp/machine.rs` y `observation.rs`. El API aislado conserva los nombres publicados `ir::compile_scalar` y `interp::run_scalar`.

Para recuperar el estado validado de I05, partir de `a203e51` y repetir `cargo test --locked --offline`, `sh scripts/validate.sh` y el comparador archivado en ese commit; el último debe terminar en cero diferencias (medición del commit citado). La evidencia de llamadas, recursos, asociación y orden escrito de argumentos, transferencia, retorno temprano, errores independientes y limpieza consta en `docs/validation/F0-0002-I05-implementation-notes.md`. `nexo check` y `nexo run` conservan la ruta publicada. I05 no acredita préstamos exclusivos, CFG, `Result`, efectos transitivos, cuotas completas ni aprobación de fase.

La corrección de I05 fija entidades `binding:<offset>` y `parameter:<offset>`, limpieza de temporales antes de locales en orden inverso y propagación de nombres envenenados tras `let` fallido. El lexer se comparte por archivo y la localización de parámetros usa su offset. El lowering del código inalcanzable restaura estado y consumo sin clon completo; la búsqueda del token de declaración conserva el span de un nombre sombreado. Las mediciones explícitas cubren 27 familias, incluidas 1.000 funciones, 48.000 parámetros, retornos anidados y declaraciones densas. La lectura indexada de una raíz consumida o destruida devuelve NX-E0202 con el sitio causal. I06 convierte el conflicto entre préstamo y transferencia de argumentos en NX-E1105 y acumula dos errores de propiedad independientes de una misma llamada. I10b conserva el span R0001 de unidad implícita `[9,len)` en vez de `}` y el tick ausente de `{}`. I05 fue validada y publicada en `a203e51`.

## Recuperación de I06 (registro del corte publicado)

I06 validada tras validación separada y publicada en `0eaf876`. Base publicada: I01 `d4836cf`, I02a `f073275`, I02b `84d5f53`, I03 `f808a0c`, I04a `0739795`, I04b `f5016d7`, I05 `a203e51`; ADR de sintaxis `eca42dc`. Consultar `docs/validation/F0-0002-I06-implementation-notes.md` y revisar `src/ir/model.rs`, `lower.rs`, `verify.rs`, `i06_tests.rs` y `src/interp/machine.rs`. Los APIs aislados siguen siendo `ir::compile_scalar` e `interp::run_scalar`.

Para reproducir ese commit, repetir las fixtures S06/S08/S30, P05–P07 con `data` y spans exactos (P07 `[73,77)` según §14.2), PP02, las lecturas posteriores a un préstamo exclusivo, los negativos de IR fabricada y el préstamo indexado sin celdas adicionales. Repetir también el modelo diferencial, las sondas de pila, la medición de doce familias y el comparador archivado en ese commit con cero diferencias (medición del commit citado). El listado previo de I07a enumeraba 532 pruebas de biblioteca; el listado vigente consta más abajo. La validación separada debe usar oráculos propios. `nexo check`/`run` permanecen en la ruta entonces vigente; I07a está validada tras validación separada y publicada en `9f96780`; I07b está validada tras validación separada y publicada; I08–I11 y las puertas de F0 siguen pendientes. No declarar aprobada la fase por la evidencia registrada.


## Recuperación de I07a (registro del corte publicado)

El análisis sin IR ya se activa tras divergencia y en colas inalcanzables. Los repros de asignación e índice posteriores compilan; los de valor de rama ausente, propiedad y precedencia estructural devuelven los NX-E esperados. La escala con divergencia está medida en diez familias con controles vivos. El trabajo sigue incompleto hasta cubrir exhaustivamente las combinaciones de posición, rama, anotación y propiedad.

I07a validada tras validación separada y publicada en `9f96780`. Base publicada `0eaf876`; las notas están en `docs/validation/F0-0002-I07a-implementation-notes.md`. Revisar `src/check/types.rs`, `src/ir/model.rs`, `lower.rs`, `verify.rs`, `tests.rs`, `i07a_tests.rs`, `src/interp/machine.rs` y los contadores de escala. Repetir las filas S11, P08, B01–B06, B08–B09, F14, F25–F26 y los positivos L02/L05/L06 con oráculos independientes, más bucles anidados, limpieza, cuotas, IR malformada, fuzz y sondas de pila. La batería `ir::` terminó con 331 pruebas activas y 11 mediciones ignoradas; el listado de biblioteca enumera 580 pruebas en debug y 582 en release. Una medición explícita de diez familias, cada una con fuente divergente y control vivo, mantuvo pasos, bytes y asignaciones por debajo de razón 4,6 de 256 KiB a 1 MiB. Una copia cuadrática inyectada en el análisis muerto falló la medición reducida y el archivo se restauró con SHA-256 idéntico. Quedan pendientes la matriz combinatoria exhaustiva y la cardinalidad de reglas no muestreadas; el fuzz dirigido y la campaña de mutaciones del trabajo de I07a constan en las notas. I07b debe resolver P09 y la propiedad que requiere punto fijo sobre retroaristas. La ruta entonces vigente `nexo check`/`run` y las puertas de F0 siguen pendientes.

El trabajo de I07a conserva regresiones para los nueve repros bloqueantes. Para reproducir el coste de retroaristas, ejecutar `cargo test --locked --offline --lib ir::i07a_tests::loop_backedges_scale_in_steps_allocation_and_time -- --ignored --nocapture`; tres familias entre 256 KiB y 1 MiB dieron razón máxima 4,335 en pasos y tráfico. El regresor activo detectó la reintroducción del barrido cuadrático y el mutador restauró el SHA-256. `sh scripts/validate.sh` terminó en 0 y el comparador archivado en ese commit devolvió cero diferencias (medición del commit citado). Los listados contienen 580 pruebas de biblioteca en debug y 582 en release; 11 están ignoradas por perfil. El fuzz con oráculo propio de 100.000 fuentes, 42 mutaciones nuevas y las supervivientes nominales se ejecutaron sin supervivientes. La evidencia registrada queda INCOMPLETA hasta fijar los negativos aislados con campos exactos de las combinaciones restantes. I07a validada tras validación separada y publicada en `9f96780`.


Para reproducir el estado del corte, ejecutar `cargo test --locked --offline --lib ir::`, `sh scripts/validate.sh` y el comparador archivado en ese commit.

El resultado de expresión distingue `Flow::Value { temp: Option<TempId>, ty }` de `Flow::Diverged { ty: Option<Ty> }`. Literales, nombres, índices, operadores, llamadas, arrays, `if` y bloques de valor usan ese resultado en el recorrido vivo y analizado. `emit` devuelve un temporal opcional. Quedan nueve apariciones de `usize::MAX`: siete son destinos CFG aun sin enlazar, una es el retorno ficticio de `finish_block` durante el análisis y una pertenece a un assert de test. Ninguna decide la divergencia de expresiones. Los usos de `== Ty::Never` comprueban el tipo interno inferior de bindings sin anotación cuyo valor inicial diverge; no son centinelas de flujo. El tipo de los operadores procede de su operador y operandos presentes, con independencia del lado divergente. Un `()` derecho de suma o resta numérica da NX-E0102/type_mismatch con tipo esperado entero y tipo encontrado unidad. El comportamiento de `Never` como fondo del retículo implica que, en igualdad y arrays no impone el tipo entero; el primer operando concreto fija el tipo y el diagnóstico recae sobre el que lo contradice. La prioridad de NX-E1302/missing_branch_value se aplica a la función en el mismo recorrido vivo y analizado.

La regla vigilada de §13.9 conserva cada sitio independiente con izquierdo divergente: el error numérico del operando derecho se emite en el checker y se ordena por span junto con los demás errores de la función. La comprobación estructural de `value:` conserva prioridad cuando falta un valor de rama. El oráculo comparó 300.000 pares de 67 plantillas, incluidas llamadas, arrays, binarios y hasta cuatro errores por función, con código, subcausa, etapa, operación, `data` y spans mapeados: cero diferencias en esa muestra, cero `Never` en `data` y ningún fallo interno. La muestra no acredita cobertura exhaustiva. La medición previa de 76 familias registró razones máximas de 4,14 en bytes y asignaciones; el nuevo recorrido de errores requiere una medición independiente de escala.

`cargo test --locked --offline --lib -- --list` enumera 607 pruebas en debug y 609 en release, con 12 ignoradas por perfil; las activas son 595 y 597. La batería `ir::` contiene 349 activas y 12 ignoradas; `check::` contiene 98 activas. Las veinte mutaciones nuevas de las reglas de operandos y `Never` fueron detectadas en debug y release con restauración SHA-256. I07a validada tras validación separada y publicada en `9f96780`. Siguen abiertas la matriz combinatoria exhaustiva, la validación separada y las puertas de fase del propietario. `sh scripts/validate.sh` terminó en 0 y el comparador archivado en ese commit devolvió cero diferencias (medición del commit citado).

El antiguo límite de alias diferido y `OutsideScalarSlice("lowering depth")` constan en las notas de I07a. I07a validada tras validación separada y publicada en `9f96780`.

## Recuperación de I07b (registro del corte publicado)

I07b validada tras validación separada y publicada. Revisar `src/ir/lower.rs`, `ownership_flow.rs`, `ownership_flow/sparse.rs` e `i07b_tests.rs` junto con `docs/validation/F0-0002-I07b-implementation-notes.md`. La condición completa del `while` entrega el mismo estado unido a cuerpo y salida falsa. El trie conserva los efectos diferidos incluso en hojas e hijos derechos. Una cola por índice deja converger las retroaristas antes de procesar la cadena posterior.

La cuota de propiedad se reinicia por función. NX-E0003 conserva solo errores de bloques estables y bucles convergidos; descarta observaciones intermedias y evita dos diagnósticos del mismo uso. Las funciones posteriores siguen analizándose. Repetir `cargo test --locked --offline --lib ir::`, `sh scripts/validate.sh` y el comparador archivado en ese commit, con cero diferencias (medición del commit citado), y comprobar una copia con finales LF. La comparación sin evaluación de valores, las cascadas y la cadena causal directa son límites nominales documentados. I07a está publicada en `9f96780`; el corpus independiente de terminaciones está en `45886fd` y CI en `f6f94b9`/`97257cd`. I08–I11 y las puertas de fase siguen pendientes.

El listado de biblioteca contiene 673 pruebas en debug y 675 en release, con 19 ignoradas por perfil; `ir::` ejecuta 408 activas en debug y 408 en release. `sh scripts/validate.sh` terminó en 0 en el árbol principal y en la copia con finales LF; el comparador archivado en ese commit devolvió cero diferencias (medición del commit citado).

## Recuperación de la sintaxis B: registro del corte publicado en `a56740e`

El árbol principal contiene el frontend B y sus pruebas. La suite de ese corte contenía 767 unitarias en debug (736 activas, 31 ignoradas), 769 en release (738 activas, 31 ignoradas) y 80 integraciones por perfil. La enumeración de huecos aceptó 442.156 de 446.220 inserciones en release. La exclusión mutua de campañas protege los contadores globales.

La CLI, el corpus y sus pruebas ya usan B; los módulos del prototipo se retiraron. La sustitución está publicada en `a56740e`. Permanecen pendientes los dos revisores sin discrepancias y la aprobación del propietario.

El recorrido AST del impresor emite los tokens y el formato los asocia al CST por índices resueltos desde spans y límites estructurales. La reubicación usa la clase del comentario y los vecinos del token omitido en el orden de emisión, incluidos paréntesis y terminadores insertados; no consulta saltos entre tokens fuente. El `;` queda antes del comentario. F0-D15 §5.2 exige anclas monótonas por orden de fuente, calculadas con el máximo acumulado de la posición de emisión; un comentario de fin de línea que comparte ancla con otro pasa a línea propia. La validación separada y la aprobación de fase permanecen pendientes.
# Estado de recuperación registrado el 2026-10-23

La sintaxis oficial B de F0-D15 está implementada en el único frontend, la CLI y el corpus, y publicada en `a56740e`. Reproducir el árbol actual con `sh scripts/validate.sh`, las regresiones B de `tests/cli.rs` y `tests/corpus.rs`, y las campañas ignoradas en debug y release. Las secciones de cortes publicados conservan evidencia de sus commits: los comandos y rutas de comparación antiguos citados en ellas corresponden al estado de cada corte. F0 sigue pendiente de dos revisores sin discrepancias y aprobación del propietario.

La extensión oficial de fuente es `.n`. Verificar los 15 archivos de `corpus/`, la prueba de ausencia de extensiones residuales en `tests/corpus.rs` y la equivalencia de `check`/`run` con una ruta sin extensión en `tests/cli.rs`. La validación separada y la aprobación de fase siguen pendientes.

## Recuperación del corte local I07c

El checker planifica formas y tipos pendientes a punto fijo sin emisiones ni cargos y comprueba el cuerpo una vez. Cada expresión con dominio pendiente conserva su resultado nominal y una guarda; el cierre confirma el dominio antes de emitir el conflicto del consumidor. Una guarda refutada retira solo la consecuencia dependiente. Las asignaciones anidadas contribuyen al mismo plan, los constructores irresueltos conservan NX-E0103 por sitio y una condición inválida no elimina obligaciones independientes del cuerpo. Una operación con dos operandos fallidos entrega un resultado contaminado al consumidor exterior. Las notas I07c explican los límites normativos. Los gemelos con prefijo incompatible se adjudican en `docs/validation/i07c-typed-exceptions.json` según el ADR §4.1.2.7. `scripts/i07c_estado.py` deriva las cifras de los resultados versionados; el estado generado concentra la población, el diferencial y las campañas.

Para reproducir la evidencia del corte, ejecutar las suites debug y release, las campañas `#[ignore]` en cuatro y un hilo, `scripts/i07c_campanas.py`, el corpus de gemelos y el diferencial normativo con copias desechables y restauración por SHA-256. Comprobar `docs/validation/F0-0002-I07c-estado.md` y `Pending.md` para cifras y límites. La revisión independiente y la aprobación de fase no están sustituidas por estas mediciones locales.
I09 (estado local): corregidos los spans de la cadena causal, el efecto de la destrucción de temporales prestados en el llamador y el conteo de copias de arrays. Las regresiones fijan la regla de salida y temporales (§§4.3, 6.4 puntos 3 y 5, 8.1–8.2 y 13.15), el código posterior a divergencia incondicional (§6.2), la cadena canónica y la población tipada. La verificación y la clasificación de mutaciones constan en `docs/validation/F0-0002-I09-estado.md`; la revisión independiente y la aprobación de fase por el propietario siguen pendientes.

## Recuperación de I10a

La base es `6cddc5a`; el corte I10a está en el árbol de trabajo sin commit. Consultar `docs/validation/F0-0002-I10a-implementation-notes.md`, `docs/validation/F0-0002-I10a-state.json`, `docs/validation/F0-0002-I10a-mutations.json`, `docs/validation/F0-0002-I10a-mutation-results.jsonl` y `docs/validation/F0-0002-I10a-typed-campaign-results.json`. La población de mutaciones se ejecutó en una copia y sus sustituciones se restauraron. `sh scripts/validate.sh` se ejecutó en una copia limpia sin archivos temporales; la copia y su target se eliminaron.

Deuda nominal: proyecciones diferidas de `src/check/types.rs`, con test actual `tests/i07c_mutant_projection_scale.rs::resolved_projection_does_not_repartition_unrelated_pending_constraints`; diferencias señaladas por la campaña tipada I07c, aún sin adjudicación. La revisión independiente y aprobación de fase del propietario permanecen pendientes.

Registro local I10a: población de 91 reescrituras únicas y 91 resultados; 82 detectadas, siete supervivientes y dos no compilables. Biblioteca debug 1054 aprobadas/52 ignoradas y release 1056/53; RD 152/152, fmt, clippy -D warnings y validate.sh en clon limpio concluyeron con código 0. La campaña de razón de tiempo (release, ignorada) usa umbral 12: el control lineal queda por debajo y las reposiciones cuadráticas de los escaneos por salida lo superan; una reposición marginal del escaneo de bloques por salida queda en el borde y se registra como riesgo residual de rendimiento, cuyas unidades sí se cuentan en los contadores de trabajo.

## Recuperación del corte local I10b

Val43 detectó B1–B4 en I10b. La implementación local corrigió sus causas y registró G6 con test; los artefactos de campañas, estado y mutaciones se regeneran mediante sus scripts versionados. Debug/release, RD 152/152, clippy, fmt y `sh scripts/validate.sh` en clon limpio se ejecutaron; el target del clon se limpió y la copia se eliminó. La población real de 90 mutaciones reporta 85 detectadas y cinco supervivientes equivalentes, con restauración SHA-256 por caso; los 15 no equivalentes murieron. La revisión independiente y aprobación de fase del propietario siguen pendientes.

Estado local I11a (2026-11-07): campañas y validación final descritas en `docs/validation/F0-0002-I11a-implementation-notes.md` completadas localmente. La matriz de pruebas, campañas y métricas se regenera con `scripts/i11a_estado.py`; `scripts/i11a_campanas.py` ejecuta las campañas runtime deterministas. La validación limpia usa un solo clon/target y elimina su target al terminar. No modificar la ADR ni fixtures de la zona diferida.

Actualización I11a (2026-11-07): campañas registradas con semillas 117212 debug (100.000 casos) y 117211 release (300.000), reproducidas byte a byte. Suites debug/release (1090/53 y 1092/54), RD 152/152, formato, Clippy y `sh scripts/validate.sh` en clon limpio concluyeron; el clon fue retirado. Mutaciones reales: 40 detectadas, seis equivalentes justificadas, cero supervivientes no equivalentes y SHA-256 restaurado en todos los casos. Estado, campañas y mutaciones se regeneraron byte a byte. Continúan pendientes la revisión independiente, I11b y la aprobación de fase del propietario.

Actualización I11a (2026-11-07): la cobertura de los doce mutantes supervivientes quedó añadida y los cambios de `env_dup_keys` y los dos sitios de verificación se reproducen como mutaciones ejecutables. La población actual contiene 55 mutaciones detectadas, cuatro equivalencias restantes y cero supervivientes no equivalentes; SHA-256 restaurado en todos los registros. Campañas uniforme/mixta con semillas 117212/117213 debug y 117211/117214 release. La validación final de `sh scripts/validate.sh` se ejecutó en una copia limpia sin archivos temporales: 1457/63 debug, 1459/64 release y RD 152/152 sin diferencias. Continúan pendientes la revisión independiente, I11b y la aprobación de fase del propietario.

## Recuperación I11a — oráculo y cobertura actual (2026-11-08)

Reproducir `tests/mock_oracle.rs` y las campañas con `python scripts/i11a_campanas.py`. Semillas nuevas: 202611080801/debug/100000 y 202611080802/release/300000; 64 categorías parser, cobertura mínima 1562/4687 por categoría, lotes runtime de 100/300 y frontera de trabajo R0001 a `observed=1000001`. `python scripts/i11a_mutaciones.py` ejecuta la población completa en copia desechable, debug, una mutación por vez; registra 142 detectadas y seis equivalencias justificadas con SHA restaurados. `python scripts/i11a_estado.py` regenera el estado desde los JSON y fixture RD. La validación en clon limpio, sin artefactos previos, registró debug 1459/64, release 1461/65, fmt, Clippy `-D warnings`, RD 152/152 y cero diferencias de snapshot; clon y target retirados. No hubo cambio de producción ni commit. Revisión independiente, I11b y aprobación del propietario siguen pendientes.
## Recuperación de la corrección I11a val55 (2026-11-08)

D1 implementa la precedencia sintaxis-antes-de-esquema indicada por A2 §12.4 y F0-0004 §6.1. La campaña vigente usa 202611080803/debug/100000 y 202611080804/release/300000, cubre 128 categorías con mínimos 781/2343 y registra casos de apertura, lecturas indexadas, colas, extremos y errores. La población final: 167 mutaciones, 151 detectadas, 15 equivalencias, una deuda D2, cero supervivientes no equivalentes y SHA restaurado. Los SHA-256 reproducidos de campañas y mutaciones son `23ad575022f49230a6a2d2c064008c3acf9f4e48d6554cb464dab7d4714477a8` y `d79198a891f15361643d1f755efe2ab3908dc461f4dc8cc1953068037898f211`.

Verificación en clon limpio sin temporales ni `target`: debug 1469/65, release 1471/66, RD 152/152, cero diferencias, fmt y Clippy `-D warnings`; clon y target retirados. El probe D2 conserva los JSON exactos de R0001 y R0002 sin hacer normativa su precedencia. Tras actualizar `HANDOFF.md`, `Pending.md`, `RECOVERY.md` o las notas, regenerar el estado con `python -B scripts/i11a_estado.py`, que incorpora sus hashes SHA-256. Revisión independiente, aprobación del propietario, I11b y puertas F0 siguen pendientes.

## Recuperación val56 I11a (2026-11-09)

`python scripts/i11a_campanas.py` reproduce debug 202611090901/100000 y release 202611090902/300000, cada perfil con 128 categorías, 302 casos de esquema, la frontera cells-64 y 494139 mutaciones de documento. `python scripts/i11a_mutaciones.py` reaplica 193 mutaciones ejecutables más 15 equivalencias; el artefacto contiene 192 muertas, una deuda D2, cero supervivientes no equivalentes y SHA restaurado en los 208 registros. La verificación limpia final (`sh scripts/validate.sh`) salió 0: debug 1481/66, release 1483/67, fmt y Clippy `-D warnings`; RD 152/152 en ambos perfiles, cero diferencias; el clon se creó sin artefactos temporales ni `target` y fue retirado. Tras cambiar HANDOFF/Pending/RECOVERY/notas, regenerar `docs/validation/F0-0002-I11a-estado.json` con `python -B scripts/i11a_estado.py`. Revisión independiente de cierre, I11b, puertas F0 y aprobación del propietario siguen pendientes.

Regeneración actual del estado: `docs/validation/F0-0002-I11a-estado.json`; sus hashes de documentos corresponden a estos archivos.

## Recuperación I11a val57 — estado local vigente (2026-11-09)

Las regresiones val57 están en `tests/run_cli_diagnostics_and_cells.rs`; ejecutar `cargo test --locked --offline --test run_cli_diagnostics_and_cells`. La suite normal de `tests/mock_oracle.rs` corre la campaña estructural reducida determinista (36.576 mutaciones más 28 fronteras) sin `#[ignore]`. `python -B scripts/i11a_campanas.py` reproduce 100.000 casos debug/202611091201 y 300.000 release/202611091202, además de 562.999 mutaciones documentales por perfil. `python -B scripts/i11a_mutaciones.py` reaplica secuencialmente la población completa en una copia desechable; estado medido: 219 registros, 203 muertos, 15 equivalentes, una deuda D2 y cero supervivientes no equivalentes, restauración SHA-256 en cada caso.

La matriz cells-64 comprueba 0/1/2/30 registros Ok/Err/mezclados, el Err exterior, eventos y las fronteras observadas 64/65; Ok vacío reserva 2 celdas. D3 conserva como laguna de A2 §11.6 ll. 1063–1064 la vida del argumento literal de `MockWriteI64`/`MockReply` durante la reserva del resultado. La política vinculante para duplicados y valores `--` de opciones se documenta con sus citas en `docs/validation/F0-0002-I11a-implementation-notes.md`. Las secciones I11a fechadas con métricas anteriores son históricas y quedan supersedidas por val57. Regenerar `docs/validation/F0-0002-I11a-estado.json` después de toda modificación a documentos hashados. Revisión independiente, aprobación del propietario, I11b y puertas F0 siguen pendientes.

Verificación local final: `sh scripts/validate.sh` en copia limpia sin artefactos temporales ni `target` iniciales terminó con código 0; debug 1490 aprobadas/66 ignoradas, release 1492/67, fmt, Clippy `-D warnings`, RD 152/152 en ambos perfiles y cero diferencias. La copia/target se retiraron. Revisión independiente y decisión de fase del propietario siguen pendientes.
## Recuperación I11a val58 — estado local

El árbol de trabajo corrige el cierre de recursos temporales cuando R0001 deniega el tick de entrada a `MockReadRecords`, `Inspect` o `Drop`, incluido `Drop(MockBlockingOpen(1))`. La única ruta de limpieza es `dispose_intrinsic_resources` → `dispose` → `emit_reserved_event`. Las regresiones de `tests/runtime_profiles_and_resource_limits.rs` comparan B, span, diagnóstico, eventos, bytes y reserva en texto/JSON.

Registro histórico de val58: campañas `python -B scripts/i11a_campanas.py` (debug 202611091301/100000, release 202611091302/300000; matriz de fronteras de perfil y testigo normal `ir_items`) y población de aquella ronda: 295 registros, 279 muertos, 15 equivalencias justificadas y D2 como deuda, sin supervivientes no equivalentes y SHA restaurado por registro. Para regenerar la población Release vigente, ejecutar `python -B scripts/i11a_mutaciones.py --quick-release`. D3 y las observaciones normativas de repetición de `explain`, `observed` de reserva de cierre y `profile_id` desconocido quedan en notas/JSON como deudas, no equivalencias.

Antes de regenerar el estado, actualizar estas notas junto con `Pending.md`, `HANDOFF.md` y las notas de implementación; `scripts/i11a_estado.py` incorpora sus hashes. Verificar en clon limpio sin directorios temporales ni `target` con `sh scripts/validate.sh`. La validación independiente val58, I11b, revisión/aprobación del propietario y puertas F0 permanecen pendientes; no hay commit.

La última verificación local en clon limpio terminó con exit 0: 1505/67 debug y 1507/68 release; RD 152/152 y cero diferencias, Clippy `-D warnings`, fmt. El testigo normal `ir_items` se ejecutó aparte en debug/release. Campañas y mutaciones se repitieron byte a byte con SHA-256 `0a8dbe7b…` y `8749eaa6…`; C: conservó 9,90 GiB libres durante el clon y 11,62 GiB al retirarlo. Regenerar ahora el estado para incorporar los hashes documentales finales.

## Recuperación tras revisión auxiliar val58 (2026-11-10)

El auxiliar reportó un posible fallo de orden en `Drop`. La fuente lo refuta: el ciclo de destrucción de argumentos precede a la reserva de la celda unidad (`src/interp/machine.rs:1397–1412`). La regresión `drop_destroys_resource_before_materializing_unit_at_the_cell_boundary` produce la salida JSON literal esperada en cells-64; `w58_drop_reserve_before_dispose` mata el mutant que adelanta esa reserva. No se cambió producción.

D15 §7.1 y F0-CODIGOS ahora identifican I10a/I10b como históricos y aclaran que sus perfiles reducidos están publicados/aceptados. En la medición auxiliar previa a sincronizar perfiles, val58 tenía 15 activas y una ignorada de `ir_items`; el recuento vigente quedó en 16 activas y una ignorada. Campañas SHA `0a8dbe7b…`; mutaciones 296 (280 muertas, 15 equivalentes, deuda D2), SHA `6a1e761093cbeea40eab5808816f1bd700b48cf1cf950a930ae343b293e71256`. La revisión auxiliar no es el validador Sonnet 5.5: repetir la revisión designada después de cerrar estos cambios. Estado/hashes y validación limpia se actualizan a continuación.

Validación limpia final: `sh scripts/validate.sh` salió 0, debug 1506/67 y release 1508/68; fmt/Clippy incluidos. El RD directo dio 152/152 pares check/run y cero diferencias de snapshot. Clon/target se eliminaron; mínimo libre 9,81 GiB. Después del RD en binario recién construido, `cargo clean` retiró el target local. Regenerar `F0-0002-I11a-estado.json` tras actualizar todos los documentos hashados.

La inspección auxiliar siguiente halló IDs históricos en la tabla «Runtime experimental de F0-0002» de F0-CODIGOS. El catálogo usa ahora `f0-0002-b-v2` y los ocho IDs reducidos B; D15 deja explícito que la CLI admite las identidades de §6.1, no los literales A2. El nuevo test `profile_catalog_matches_official_b_cli_identifiers` compara los nueve nombres documentados y D15; el mutante `w58_catalog_profile_old_id` cambia uno a un ID antiguo y la regresión falla. La población ampliada debe quedar en 297 registros y se reaplica desde `scripts/i11a_mutaciones.py`.

Verificación final después de alinear catálogo/CLI: `sh scripts/validate.sh` en clon efímero salió 0; debug 1507/67 y release 1509/68, fmt/Clippy; RD directo 152/152 y cero diferencias snapshot. Campañas SHA `0a8dbe7b7312e5fd87ab0d72bc9d917cc0b498b3b26486588c4672a9f6a35849`; mutaciones 297 (281 muertas, 15 equivalentes, D2), SHA `7645fa4fcb75439f8444d4cb1ddbd08629b4846987ddfabb8ec38e86e11aefd4`. Clon y target retirados, `cargo clean` aplicado al target de RD. Regenerar estado después de estos cambios documentales.

## Recuperación tras val59 (2026-11-10)

El corte corrigió `observed` de la adquisición `MockOpen` para contar el evento de apertura más el cierre reservado antes de abrir (A2 §11.5 ll. 967–970; §12.4 ll. 1594–1596) y hace único `--format` en `explain` según A2 §13.10 l. 2210. Las seis regresiones están en `tests/explain_and_print_output.rs`; la suite val58 tiene 16 activas y una ignorada, no los recuentos históricos previos de 14/15.

Registro histórico de val59: campañas con `python -B scripts/i11a_campanas.py` y población de aquella ronda, SHA-256 `0a8dbe7b7312e5fd87ab0d72bc9d917cc0b498b3b26486588c4672a9f6a35849` y `b3f17316dc3d71359ff025d637d67ac139adb8890afe38d1b453fd5ee70aab92`; 341 registros, 324 muertos, 16 equivalencias, D2 como deuda y cero supervivientes no equivalentes, todos restaurados. La población Release vigente se reproduce con `python -B scripts/i11a_mutaciones.py --quick-release`.

Validación en clon limpio sin archivos temporales ni artefactos de compilación iniciales: debug 1513/67 y release 1515/68; `sh scripts/validate.sh` incluye fmt y Clippy `-D warnings`. RD: 152/152 pares en ambos perfiles, cero diferencias de snapshot. El estado se regenera tras cualquier edición de HANDOFF/Pending/RECOVERY/notas; los hashes internos deben coincidir con los ficheros actuales. Pendientes: cobertura sistemática fuera del replay medido, D2/D3 y `unknown_profile` JSON, revisión independiente posterior a val59, I11b, puertas F0 y aprobación del propietario.

## Recuperación tras val60 — avance local (2026-11-11)

Las pruebas de perfiles/diagnósticos están en `tests/analysis_profiles_and_quotas.rs`. Reproducir la población con `python -B scripts/i11a_mutaciones.py --quick-release`, las campañas con `python -B scripts/i11a_campanas.py` y el estado con `python -B scripts/i11a_estado.py`. Sin `--quick-release`, el script genera el artefacto del perfil debug y omite las comprobaciones adicionales de `from_id`, por lo que no reproduce el JSON versionado. La población Release incluye los mutantes no equivalentes y las equivalencias de `ReducedProfile::from_id`; además verifica cada literal/variante del despacho por separado.

## Recuperación posterior al cierre de verificación val60 (2026-11-11)

Población Release final: 351 registros; 331 muertos, 19 equivalencias justificadas, D2 como deuda, cero supervivientes no equivalentes y restauración SHA en todos. Las 18 mutaciones de las nueve filas del despacho se detectan. Campañas reproducidas dos veces con SHA-256 `6e95dfd9dcb5ead8ee2835c94d2604e008cf0699499b312637a67d4809a57e8d`; mutaciones reproducibles, SHA-256 `5c9c6a6a5006ca372e91a645f6878e8cff97073efbcf4462a8eb640191a429a8`. Auditoría documental tras JSON: 210/210 pares válidos. `validate.sh` en clon limpio sin metadatos Git ni artefactos de compilación iniciales: exit 0; debug 1516/67, Release 1518/68, Clippy/fmt, RD 152/152 por perfil y cero diferencias. Regenerar ahora el estado dos veces para incluir los hashes de esta versión de HANDOFF/Pending/RECOVERY/notas.

La auditoría extendida que incluye `F0-0002-I11a-estado.json` y `scripts/i11a_estado.py` verificó 232 pares sección/línea, todos válidos. Regenerar otra vez el estado tras este apunte.

## Recuperación posterior a val61 (2026-11-12)

La regresión CLI está en `tests/run_argv_dash_value_semantics.rs`; la población Release vigente se vuelve a generar con `python -B scripts/i11a_mutaciones.py --quick-release`. Sin el flag se genera el perfil debug y se omiten las comprobaciones adicionales de `from_id`, por lo que el artefacto no coincide con el JSON versionado. Población repetida byte a byte: 357 registros, 335 muertos, 21 equivalencias, D2 como deuda y cero supervivientes no equivalentes; SHA-256 `07fff7450c9cc2922c275351509b96768dcbebff4e85a3dc256dc6305c2283eb`. Las campañas se reprodujeron dos veces, SHA-256 `6e95dfd9dcb5ead8ee2835c94d2604e008cf0699499b312637a67d4809a57e8d`.

La validación local debug/release y el clon limpio sin metadatos Git, temporales ni target inicial terminaron sin fallos: 1523/67 y 1525/68; RD 152/152 en ambos perfiles y cero diferencias de snapshot; fmt y Clippy `-D warnings` incluidos. Clon y target eliminados. Regenerar dos veces el estado después de las notas finales; revisión independiente, I11b, puertas F0 y aprobación de fase siguen pendientes.

El estado se regeneró dos veces tras las notas finales, con bytes idénticos y los once hashes documentales concordantes.

Tras este último cambio documental, `scripts/i11a_estado.py` se ejecutó dos veces; salidas idénticas y los once hashes internos coinciden. No hay commit ni push; la revisión independiente y aprobación de fase siguen pendientes.

## Recuperación posterior a val62 (2026-11-12)

Las nueve regresiones nuevas están en `tests/cli_argument_and_unicode_edges.rs`; `tests/run_argv_matrix.rs` genera 1.904 casos de argv con oráculo D5/D15/A2 y `mock_oracle` comprueba cada escape Unicode y par sustituto en clave/valor. La población rápida Release se repitió con `nohup` y fue idéntica: 399 registros (370 muertos, 28 equivalencias, D2), cero supervivientes no equivalentes, todos los SHA restaurados; 18/18 `from_id`. SHA-256 `8bd129ebec20d79ca67683784589a3683ca37f1ce5d626a1c19275a2682b7f57`. Campañas repetidas: SHA-256 `becb61067d6dcad6776db87384a2eef49e96e239f3789ccaa54703e5516e11e9`.

La validación completa en clon limpio, RD, auditorías finales y regeneración del estado tras documentos siguen pendientes. No reanudar cambios de producción salvo un fallo observado en esta pasada; no hay commit ni push.

## Cierre de verificación val62 (2026-11-12)

Validación final: `sh scripts/validate.sh` en clon limpio exit 0; fmt, Clippy `-D warnings`, debug 1.535/67 y release 1.537/68. RD pasó 152/152 check/run en ambos perfiles, sin diferencias de snapshot. Clon y target eliminados. Higiene sin hallazgos; auditoría de citas con 214 extremos y cero errores adicionales a los avisos repetidos del auditor para B-G1, verificados manualmente bajo el subapartado B de §11.8.

Reproducir campañas con `python -B scripts/i11a_campanas.py`; SHA-256 `becb61067d6dcad6776db87384a2eef49e96e239f3789ccaa54703e5516e11e9`. Reproducir población Release con `python -B scripts/i11a_mutaciones.py --quick-release` (se usó `nohup` y polling breve); SHA-256 `8bd129ebec20d79ca67683784589a3683ca37f1ce5d626a1c19275a2682b7f57`, 399 registros, cero supervivientes no equivalentes. Regenerar `F0-0002-I11a-estado.json` después de notas/Pending/HANDOFF/RECOVERY y verificar dos veces bytes idénticos y los once hashes internos. No commit ni push; revisión independiente, aprobación de fase, I11b, puertas F0 y D2/D3 siguen pendientes.

## I11b — recuperación y evidencia local (2026-11-12)

La matriz completa, los defectos de núcleo y el inventario de pruebas ignoradas están en `docs/validation/F0-0002-I11b-matriz.md`. Inventario: 68/68 con motivo documentado; las 14 pruebas ignoradas de integración pasaron. En Release, la pasada de pruebas ignoradas dejó siete fallos en métricas locales de escala y uno en razón temporal I10a; no son defectos observables de programas o CLI ni cifras normativas del ADR, y están enumerados como NB-I11b-01..08 en `Pending.md`. Se ajustaron únicamente fuentes de ensayos de escala que antes excedían las cuotas normales. B1 quedó corregido en I11b; B2 se corrigió después en F0-0007 para anotaciones, argumentos y retornos que completan el constructor `Ok` diferido.

Evidencia dirigida: por separado, `scripts/i07c_rd_conformidad.py --verify` dio RD 152/152 check/run en cada perfil, sin diferencias; fuzz parser/JSON/argv 20.000 casos por familia y diferencial mock 100.000 sin pánicos, errores internos, IR inválido o cuelgues; corpus 5 válidos y 10 inválidos, con check/run y debug/release concordantes. Progreso objetivo actual: 10/29. No modificar baseline ni cambiar los umbrales no normativos al reanudar. Revisión independiente y aprobación de fase siguen pendientes.

Validación de suites I11b en clon limpio: exit 0, fmt, Clippy `-D warnings`, debug 1.543/0/67 y release 1.545/0/68. Diferencial de corpus cruzado pasó en ambos sentidos. Por separado, `scripts/i07c_rd_conformidad.py --verify` dio RD 152/152 y cero diferencias de snapshot por perfil. Las 68 pruebas ignoradas tienen motivo; las 14 de integración pasan. Las mediciones de escala/tiempo sin cifra ADR permanecen en Pending como NB-I11b-01..08. Objetivo actualizado: 10/29; la siguiente operación es regenerar dos veces el estado hashado.

## Higiene de nombres de pruebas (2026-11-13)

Las referencias en scripts y artefactos usan los nombres actuales de los nueve targets. Para listar/compilar: `cargo test --locked --offline --release --test <target> -- --list`. La verificación limpia confirmó debug 1.543/67, release 1.545/68 y RD 152/152 por perfil. El humo de un mutante aislado terminó detectado; el generador de campañas no ofrece tamaño reducido, así que no se lanzó la campaña completa.

## F0-0007 — recuperación de la corrección de `Result` (2026-11-13)

La corrección está en `src/check/types.rs`: raíz con hijos `.ok`/`.err`, obligación propia por constructor, resolución al cierre, transacción de igualdad compuesta y origen de la restricción que completa el tipo. `AssertEq` ya usa la misma igualdad para ambos órdenes. Las regresiones están en `tests/f0007.rs`, `tests/i08.rs::deferred_result_alias_conflict_preserves_atomic_result_equality` y `tests/i07c_mutation_depth.rs::result_component_mismatch_reports_complete_written_types`. F0-0007 §4 fija V1–V12 y N1–N10; A/T01 debe dar NX-E0102 completo en el `r` de `s` y dejar compatible `t`. No se cambió la semántica de Array ni se activaron Option o las firmas F5.

Para repetir la evidencia: `cargo fmt --check`; `cargo clippy --locked --offline --all-targets -- -D warnings`; `cargo test --locked --offline` y `--release`; `python -B scripts/i07c_rd_conformidad.py --verify target/debug/nexo.exe` y el binario Release; `python -B scripts/objetivo.py --actualizar`. El fuzz existente usa `NEXO_PARSER_FUZZ_SEED=2026111307`, `NEXO_PARSER_FUZZ_CASES=20000` y `frontend::tests::token_sequence_mutations_never_panic_and_accepted_asts_reparse`; `tests/i08_robustness.rs::mutated_result_sources_do_not_panic_or_reach_invalid_ir` conserva la semilla 0x7e91294b56c3d08a y añade 0xf000700720261113, con 20.000 casos por semilla. RD permanece 152/152 por perfil sin cambios de instantánea y el objetivo en 10/29; ningún programa objetivo nuevo depende solo del contexto posterior de `Ok`/`Err`. `sh scripts/validate.sh` terminó con código 0 en copia limpia, con formato, Clippy y suites debug/release. La validación independiente y la aprobación de fase siguen pendientes.

`tests/f0007.rs` añade regresiones literales para los conflictos y cierres de Result anidado, el alias de payload pendiente, `?`, Never y el Array cuyo elemento Result conserva la obligación causal. El conflicto del alias sin tipo completo se cierra con dos NX-E0113 conforme a A2 §4.1.2.2; una NX-E0102 exigiría inventar los componentes opuestos. Un barrido de 450 fuentes estructurales de profundidad 1–4 y ocho ciclos comparó `check`/`run` y debug/release; las 450 fuentes también compararon aceptación contra HEAD. Hubo cero fallos internos o diferencias entre perfiles y comandos; los 152 cambios de aceptación corresponden a restricciones posteriores compatibles. El programa objetivo permanece 10/29.

NB-I11b-12 se corrigió en la unificación de tipos: la comprobación de ocurrencia recorre `Array` y `Result`, y la igualdad compuesta se revierte atómicamente cuando no tiene solución finita. `tests/f0007.rs` fija las dos rutas NX-E0113 literales y cubre ciclos por `Err`, aliases, varios nodos y Array intermedio. V06 figura PASA con evidencia local; revisión independiente y aprobación de fase pendientes.

El residuo B4 de `?` sobre un binding `Result` pendiente quedó corregido en la proyección de sus hijos del grafo compartido. `tests/f0007.rs::try_projects_pending_result_bindings_through_the_shared_type_graph` cubre `r?`, alias, contexto anterior y posterior, `Err(1)`, ramas, bucles y `TryAdd`; `try_rejects_a_concrete_error_component_different_from_the_function` fija NX-E0102 con primario y datos literales. La regresión de `Err(Ok([]))` fija un único NX-E0103 causal según la decisión aclarada en F0-0007. Repetir las verificaciones de formato, Clippy, suites, RD, objetivo y validación limpia indicadas arriba tras este cambio.

La última corrección de F0-0007 protege la unión de representantes `Result` con escalares en reasignaciones de `var`, antes de cualquier cambio del grafo. `concrete` no presenta un escalar como resolución de un nodo con hijos estructurales y `require_array`/`require_result` rechazan formas incompatibles. Las regresiones literales están en `tests/f0007.rs::{result_var_reassignment_preserves_each_constructor_obligation,incompatible_structural_var_reassignments_report_literal_type_mismatches}`; cubren el repro del validador, su variante numérica y Result/Array anidados, ramas, bucles y `?`. Los barridos 450 + 550 + 300 terminaron sin fallos internos ni divergencias y sin aceptación de HEAD convertida en rechazo. La revisión independiente y la aprobación de fase siguen pendientes.

Verificación dirigida local: 450 fuentes anidadas y 100 con `?` sobre bindings, cero divergencias `check`/`run` o debug/release, cero fallos internos y cero aceptaciones de HEAD ahora rechazadas; los 100 bindings aceptan y 252 fuentes rechazadas por HEAD aceptan ahora. Formato, Clippy, suites debug/release y RD 152/152 por perfil pasaron; `scripts/objetivo.py --actualizar` conserva 10/29. `sh scripts/validate.sh` pasó en una copia de HEAD con los cambios locales, sin archivos temporales ni `target` iniciales; la copia y su `target` se retiraron al terminar.


## F0-0003 — J01 y unión nominal compartida (2026-11-13)

El descriptor de `src/union.rs` alimenta los hijos diferidos del unificador, `BuildVariant`/`BranchVariant`, los dos recorridos del verificador y `Value::Union`. Result conserva los tags nominales Ok/0 y Err/1 y la codificación histórica del hash; Option tiene None/0 y Some/1, todavía detrás de J02. Para reproducir la conservación, ejecutar formato, Clippy con `-D warnings`, suites debug/release, `scripts/i07c_rd_conformidad.py --verify` en ambos binarios y `scripts/compare_head_union.py` según su encabezado. El último diferencial local cubrió 2624 fuentes, 10648 pares de invocaciones y cero diferencias. El corpus objetivo quedó en 10/29; J02 y J03 siguen pendientes.

Antes de continuar J02/J03, resolver NB-J02J03-01: los programas objetivo 12 y 13 usan `match move value`, cuya transferencia del scrutinee exige J04 según F0-0003 §§2.2 y 3.2. El ensayo incompleto de Option se restauró, sin tocar la edición previa de F0-0002; `cargo check --offline --locked`, formato y `tests/j01_profile.rs` pasan con la corrección conservada de `explain` por subcausa. La cifra medida sigue en 10/29. No se ejecutó mutación para este tramo inconcluso.

## F0-0003 — J02 a J04 (2026-11-13)

La continuación implementó los tres J sin modificar `docs/baseline/`. El descriptor nominal de `src/union.rs` une `Result` y `Option` en el mismo grafo transaccional; `src/check/match_coverage.rs` calcula la cobertura, `src/ir/lower_match.rs` adquiere permisos y construye los brazos, `src/ir/verify.rs` exige prueba de variante antes de proyectar, y `src/interp/machine.rs` conserva propiedad y escritura por alias. El catálogo y `tests/i01_diagnostic.rs` incluyen NX-E1304/NX-E1325. `tests/j02_option.rs`, `tests/j03_match.rs` y `tests/j04_match_ownership.rs` contienen los oráculos del ADR; `tests/j04_match_fuzz.rs` cubre estructuras anidadas y la campaña release.

Para reproducir: `cargo fmt --all --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked`, `cargo test --offline --locked --release`, `python -B scripts/j02_j04_diff.py`, `python -B scripts/compare_head_union.py` y `python -B scripts/objetivo.py --actualizar`. `python -B scripts/j02_j04_validate_clean.py` ejecuta `sh scripts/validate.sh` en copia limpia y elimina la copia; terminó con código 0. RD conserva 152/152, el corpus objetivo 12/29 y ambos diferenciales cero diferencias. La pasada de mutación está en `docs/validation/F0-0003-J02-J04-mutations.json`: cuatro muertos, uno superviviente con programa discriminante registrado en Pending y cinco restauraciones SHA-256. La revisión independiente y la aprobación de fase permanecen pendientes.

## F0-0003 — corrección de patrones y temporales (2026-11-13)

La resolución de constructores está en `src/check/names.rs`; el tipo nominal del scrutinee se concreta en `src/check/types.rs`; el parser registra bindings de cada brazo en `src/frontend/parse.rs`. El último brazo baja por dos aristas separadas en `src/ir/lower_match.rs`: la verdadera permite proyectar el payload con prueba de tag, la falsa limpia y termina en `Unreachable`. `src/ir/verify.rs` conserva ambas aristas y rechaza una proyección con tag alterado. `tests/j04_match_semantics.rs` contiene los cuatro repros y los ejemplos de `explain`.

Para repetir la evidencia: usar `CARGO_TARGET_DIR` en D:, ejecutar `cargo fmt --all -- --check`, Clippy `-D warnings`, las suites offline/locked debug y release, `tests/j04_match_fuzz.rs` con `NEXO_MATCH_FUZZ_SEED=202611131730` y `--ignored`, `scripts/i07c_rd_conformidad.py --verify` en ambos binarios, `scripts/j02_j04_diff.py`, `scripts/compare_head_union.py` y `scripts/objetivo.py --actualizar`. Se midieron 40.000 fuentes de fuzz sin fallos internos, 152/152 RD por modo, 264 fuentes/1.056 invocaciones J sin diferencias, 1.594 fuentes/6.376 invocaciones contra HEAD sin diferencias y 12/29 programas objetivo. No se ejecutó otra campaña de mutación.

`sh scripts/validate.sh` terminó con código 0 en una copia limpia en D:, con formato, Clippy `-D warnings` y suites debug/release offline/locked.

## F0-0003 — scrutinee inline irresuelto (2026-11-13)

El residuo de `diagnostics:[null]` se corrigió en `src/check/types.rs`: un literal bajo un tipo diferido ya no genera una incompatibilidad con tipo esperado vacío. Los tres repros `Ok(1)`, `None` y `Err(true)` devuelven un solo NX-E0113 por fuente; `tests/j04_match_semantics.rs` comprueba los positivos tipados y la CLI JSON en `check` y `run`. El arnés `tests/j04_match_fuzz.rs` serializa cada diagnóstico rechazado; 20.000 fuentes release con semilla 202611132133 terminaron sin fallos internos. No hubo nueva mutación.

Para repetir: formato, Clippy `-D warnings`, suites debug/release offline/locked, RD 152/152 por binario, `python -B scripts/j02_j04_diff.py`, `python -B scripts/compare_head_union.py`, `python -B scripts/objetivo.py --actualizar` y `python -B scripts/j02_j04_validate_clean.py` desde D:. Los diferenciales dieron cero diferencias en 1.092 y 6.376 invocaciones respectivamente; la validación limpia terminó con código 0 y el objetivo sigue en 12/29. Revisión independiente y aprobación de fase pendientes.

## F0-0003 — guardas de `match` (2026-11-13)

`src/check/types.rs` tipa la guarda como Bool y no suma su patrón a la cobertura. `src/ir/lower_match.rs` expone bindings de lectura provisionales, bifurca la guarda y compromete `edit`/`move` solo en la ruta verdadera; reutiliza el plan de limpieza y el join de J04. `src/ir/effects.rs` usa los resúmenes y testigos de efectos existentes para `guard_effect`; ownership produce las otras subcausas de NX-E1305. El parser conserva `break`, `continue` y `yield` dentro de la guarda para dar `guard_control` en ownership. La barrera J05 se retiró del perfil B y permanece en A2.

Para repetir la evidencia: `cargo fmt --all -- --check`, Clippy `-D warnings`, suites debug/release offline/locked y `sh scripts/validate.sh` mediante `python -B scripts/j02_j04_validate_clean.py`, con `CARGO_TARGET_DIR` en D:. El barrido propio está en `tests/j05_match_fuzz.rs`; el diferencial J y el de conservación contra HEAD están en `scripts/j02_j04_diff.py` y `scripts/compare_head_union.py`. Ejecutar RD con `scripts/i07c_rd_conformidad.py --verify`, actualizar objetivo con `scripts/objetivo.py --actualizar` y verificar el estado hashado dos veces con `scripts/i11a_estado.py`. La mutación rápida de núcleo está en `scripts/j05_mutations.py`. Revisión independiente y aprobación de fase pendientes.

La evidencia local de J05 dio 18 pruebas dirigidas en ambos modos, con igualdad de diagnósticos `check`/`run`, 20.000 fuentes release con semilla 202611135208 sin error interno, 303 fuentes y 1.212 invocaciones en el diferencial J sin discrepancias, 1.596 fuentes y 6.384 invocaciones frente a HEAD sin diferencias, RD 152/152 en ambos binarios, y 12/29 programas objetivo. `sh scripts/validate.sh` completó en el segundo clon limpio de D:; el negativo Bool añadido después pasó de forma dirigida en debug/release. La pasada rápida única de seis mutaciones de núcleo detectó las seis y restauró cada archivo por SHA-256; los datos están en `docs/validation/F0-0003-J05-mutations.json`.

## F0-0003 — selección anidada y continuidad de diagnósticos (2026-11-13)

`src/ir/lower_match.rs` limpia los temporales vivos de selecciones envolventes en el borde imposible de una selección anidada. `src/check/names.rs`, `src/check/types.rs` y el lowering continúan por los brazos después de diagnosticar una guarda inválida; los cuerpos conservan errores independientes de ownership. Las regresiones están en `tests/j05_match_guards.rs`; el barrido de `tests/j05_match_fuzz.rs` incluye `match` en cuerpo y guarda. F0-0003 §3.3 fija cobertura derivada e inferencia de `None` desde la guarda. Repetir con `cargo fmt --all -- --check`, Clippy, tests debug/release, `scripts/i07c_rd_conformidad.py --verify` para ambos binarios, `scripts/j02_j04_diff.py`, `scripts/compare_head_union.py`, `scripts/objetivo.py --actualizar` y `scripts/j02_j04_validate_clean.py`. No se hace otra mutación de J05.

La comprobación completa en copia limpia de D: terminó con `validate.sh` exit 0. El fuzz release de 20.000 casos con semilla 202611137931 y el diferencial J de 1.268 invocaciones no hallaron fallos; el diferencial con HEAD de 6.628 invocaciones tampoco. RD conserva 152/152 en debug y release; el objetivo sigue en 12/29.

## F0-0003 — reanudación de closures (2026-11-13)

J06–J09 siguen pendientes. El parser ya produce `Expr::Closure` para la forma D15; names y types mantienen la barrera J06 y lower aún no emite entornos. No confundir la suite verde de esta preparación con cierre de J06. La puerta J14 decidida para lower está en F0-0003 §10, todavía sin implementación. La fuente objetivo 14 usa `[base]` sin modo, incompatible con D15 §3.4 y F0-0003 §4.1; Pending.md NB-J06-14-02 conserva el repro de NX-E0002 en [110,114) y el esperado NX-E0006/J14 después de J09. Antes de reanudar la semántica o registrar ejecución del objetivo, resolver esa contradicción documental; no agregar una sintaxis de compatibilidad por patrón. La cifra pública medida permanece en 12/29.

## F0-0003 — J06–J09 implementados (2026-11-13)

La fuente objetivo 14 ya usa `[copy base]`. `src/check/names.rs` y `src/check/types.rs` resuelven capturas y firmas; `src/ir/lower.rs` conserva los préstamos retenidos y baja BuildClosure/CallClosure; `src/ir/verify.rs` comprueba ambos recorridos; `src/interp/machine.rs` materializa el entorno y ejecuta el frame; `src/ir/effects.rs` incluye las cuatro operaciones y sus contratos. La única puerta pública pendiente es J14 en `lower/ir.lower`; `run_for_internal_harness` en `nexo::ir` baja, verifica y ejecuta omitiendo solo esa puerta. Los negativos de análisis siguen visibles en la CLI. Repetir con `cargo test --locked --offline --test j06_names --test j07_retention --test j08_receiver --test j09_effects --test j09_closure_fuzz --test j01_profile`, `python -B scripts/objetivo.py --actualizar`, `python -B scripts/j02_j04_diff.py`, `python -B scripts/compare_head_union.py` y `python -B scripts/j02_j04_validate_clean.py`.

La fuente objetivo 14 produce unit sin diagnósticos ni observaciones por el arnés, y NX-E0006/J14 en la CLI; la cifra pública permanece en 12/29. La regresión de `Closure@N` impide `diagnostics:[null]` al unir entornos de sitios diferentes. La pasada de mutación de núcleo en `scripts/j06_j09_mutations.py` detectó 5/5 y restauró por SHA-256; los datos están en `docs/validation/F0-0003-J06-J09-mutations.json`. J10–J14 y la revisión independiente siguen pendientes; ninguna fase se declara aprobada.

La comprobación final ejecutó 768 combinaciones estructurales y 20.000 fuentes fuzz release (semilla 202611140914), sin fallos internos ni diagnósticos inválidos. RD dio 152/152 en debug y release; los diferenciales J y contra HEAD registraron cero diferencias en 1.484 y 6.636 invocaciones respectivamente. `sh scripts/validate.sh` terminó con exit 0 en copia limpia de D: del árbol final, incluyendo formato, Clippy y suites completas debug/release offline/locked. El objetivo medido sigue en 12/29.

## F0-0003 — correcciones de capturas (2026-11-13)

`tests/j06_j09_validation.rs` recoge los defectos reproducibles y sus positivos: resultado inferido por `return`, captura `edit` sobre `let`, escalada desde `view`, llamada y consumo de campos, lectores simultáneos, dominio de igualdad/impresión, arrays de closure, copia de `Option<closure>`, receptor ordinario y patrón vacío de `match`. `tests/j09_closure_fuzz.rs` añade cruces de capturas anidadas, uniones y llamadas a campos; ejecutar con `cargo test --locked --offline --test j06_j09_validation --test j09_closure_fuzz` y repetir en release. La campaña release de 20.000 fuentes con semilla 202611132259 terminó sin errores internos ni diagnósticos inválidos. `scripts/compare_head_union.py` compara 1.664 fuentes sin closures y registra por separado las 12 migraciones de parse/syntax.parse a names/names.resolve que F0-0003 §4.2 exige para tres formas de receptor; fuera de ellas encontró cero diferencias en 6.656 invocaciones. RD conserva 152/152 en ambos binarios, el diferencial J conserva 0/1.484 discrepancias, y el objetivo público permanece 12/29 con el 14 ejecutable por arnés. La revisión independiente, J10–J14 y la aprobación del propietario siguen pendientes.

`python -B scripts/j02_j04_validate_clean.py` terminó con código 0 en copia limpia de D: del árbol actualizado, incluida la validación debug/release y Clippy estricto. Después de cualquier cambio en los documentos hashados, ejecutar dos veces `python -B scripts/i11a_estado.py` y comprobar que el archivo generado es idéntico.

## F0-0003 — cierres de inferencia y diagnóstico (2026-11-14)

`src/check/types.rs` liga cada `return` al resultado inferido de la closure y aplica el dominio de datos comparable de forma transitiva a Option y Result. `ClosureCaptureInfo` conserva la mutabilidad del binding de origen; `src/ir/lower.rs` la aplica a los campos `copy`/`move` para que toda escritura pase por NX-E0105. La lectura que choca con un préstamo `edit` se codifica como `requested_access=read`; la frontera común valida cada diagnóstico compilado y convierte cualquier fallo de esquema en error interno explícito. El punto de entrada de pruebas con cuota arbitraria conserva su comportamiento fuera de los perfiles publicados.

Regresiones: `tests/j06_j09_validation.rs` y el objetivo 14 en `tests/j01_profile.rs`. Fuzz release: 20.000 fuentes, semilla 202611141809; el oráculo comprueba igualdad `check`/`run`, ausencia de errores internos y serialización válida. RD: 152/152 en ambos modos. `scripts/j02_j04_diff.py`: 0/1.484 discrepancias. `scripts/compare_head_union.py`: 1.665 fuentes sin closures, 6.660 invocaciones, solo 12 cambios de etapa de receptor conocidos. `sh scripts/validate.sh` terminó con exit 0 en copia limpia de D:. `Pending.md` NB-J06J09-01 a 04 conserva los no bloqueantes de la batería independiente. El objetivo público permanece en 12/29 y el 14 ejecuta por arnés. No hubo nueva campaña de mutación ni aprobación de fase.

## F0-0003 — reproducción J10–J13 (2026-11-14)

La implementación está en `src/check/`, `src/ir/` y `src/interp/`; las regresiones de J10–J13 están en `tests/j10_generator.rs`, `tests/j11_generator.rs`, `tests/j12_generator.rs`, `tests/j13_iteration.rs` y `tests/j10_j13_fuzz.rs`. El arnés `run_for_internal_harness`/`compile_for_internal_harness` comprueba ejecución y diagnósticos de las reglas nuevas; `tests/j01_profile.rs` conserva NX-E0006/J14 en la CLI y los diagnósticos de análisis públicos. Los objetivos 11 y 15 ejecutan por arnés, junto con el 14; la CLI pública sigue en 12/29. J14 tiene pendiente la contabilidad de §7, y J15 la ejecución de EX04 por CLI.

Usar `CARGO_TARGET_DIR` en D: para `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked` y `cargo test --offline --locked --release`. Repetir el fuzz con `NEXO_GENERATOR_FUZZ_SEED=202611140947 cargo test --offline --locked --release --test j10_j13_fuzz seeded_generator_release_campaign -- --ignored`; verificar RD en ambos binarios con `scripts/i07c_rd_conformidad.py --verify`, los diferenciales con `scripts/j02_j04_diff.py` y `scripts/compare_head_union.py`, y el medidor con `scripts/objetivo.py --actualizar`. `scripts/j02_j04_validate_clean.py` ejecuta `sh scripts/validate.sh` en copia limpia de D: y terminó con código 0. La pasada única de mutación ya realizada está en `docs/validation/F0-0003-J10-J13-mutations.json`: cuatro muertas, cero supervivientes y SHA-256 restaurado en cada archivo. Los hashes de los blobs de `docs/baseline/` coinciden con `docs/F0_ACUERDOS.md` §8. Tras cambiar estos documentos hashados, regenerar dos veces `docs/validation/F0-0002-I11a-estado.json` y comprobar bytes idénticos. Revisión independiente y aprobación de fase pendientes.

Las correcciones posteriores tienen regresiones en `tests/j10_j13_regressions.rs`, `tests/j12_generator.rs`, `tests/j13_iteration.rs` y el barrido de 105 variantes de `tests/j10_j13_fuzz.rs`. El fuzz release se repitió con `NEXO_GENERATOR_FUZZ_SEED=202611142021` y 20.000 fuentes. Para RD, `--verify` necesita el ejecutable: invocar una vez con `<target>/debug/nexo.exe` y otra con `<target>/release/nexo.exe`. Los diferenciales verificaron 0/1.876 entre modos/comandos y 0/6.596 frente a HEAD. `sh scripts/validate.sh` en copia limpia de D: terminó con exit 0. Mantener la puerta J14 y la cifra pública 12/29; el arnés ejecuta 11, 14 y 15. No se lanzó otra campaña de mutación. Tras cualquier edición adicional de HANDOFF, Pending, RECOVERY o el ADR F0-0002, ejecutar dos veces `python -B scripts/i11a_estado.py` y comparar el hash del archivo generado.

## F0-0003 — J14

La puerta de emisión de `src/ir/lower.rs` y su API de evasión se eliminaron. Las regresiones J02–J13 llaman la API pública del perfil `f0-0003-b-v1`; `tests/j14_accounting.rs` transcribe el mínimo y T01–T14 de F0-0003 §7, las fuentes de frames-8, fronteras de celdas y reservas de cierre. `scripts/j14_public_fixtures.py` contrasta 46 parejas de §9 por CLI; el medidor de objetivos registra 15/29, incluidos 11, 14 y 15. `Pending.md` registra el desbordamiento de pila del anfitrión al bajar los workers a 256 KiB: tras dividir las ramas pesadas, frames-8 profundidad 7 ejecuta en debug sin optimización, pero profundidad 8 desborda; una llamada recursiva hasta la cuota normal también desborda en release. Con 16 MiB el árbol vuelve a estar verde. La evidencia de §13.2 requiere una pila explícita del intérprete o una reducción suficiente de la pila Rust para todas las profundidades admitidas. No declarar PASS del corte ni aprobación de fase con ese defecto abierto.

La frontera adicional `tests/j14_accounting.rs::cold_empty_slots_do_not_release_phantom_cells_on_drop` verifica que los slots fríos vacíos no liberan celdas al destruir un generador. La pasada final de `scripts/j14_mutations.py` detectó cinco cambios y restauró los archivos por SHA-256; `docs/validation/F0-0003-J14-mutations.json` conserva el registro. `sh scripts/validate.sh` terminó con exit 0 en copia limpia de D: tras esta corrección, con formato, Clippy estricto y suites debug/release offline/locked. Una ejecución anterior se interrumpió porque su copia precedía al ajuste de slots. El fuzz release de 20.000 fuentes se repitió tras el ajuste con semilla 202611142137; los oráculos J14 pasaron 8/8 en release.


## F0-0003 — continuación de pila J14, estado previo a §10.3 (2026-11-14)

El intérprete ya usaba `Vec<Box<FrameState>>` y worker de 256 KiB. Antes de la decisión de §10.3, la fila de Pila de `Pending.md` exigía reducir los frames Rust de parser, checker, lowering y formateador a 256 KiB para todos los programas admitidos hasta `syntax_nesting=128`; incluía el hilo del arnés de cuota. No se bajó el límite de sintaxis ni se usó `RUST_MIN_STACK`. Los repros independientes pasaron a J16 en la fila actual de Pending; la regresión de llamadas recursivas sigue en `tests/j14_accounting.rs`.

El árbol operativo deja anchos esos otros workers para evitar crashes. Sus suites debug/release y los 152 RD pasaron; la campaña release de 20.000 fuentes con semilla 202611145901 y seis mutaciones de pila explícita pasaron. La revisión independiente, la evidencia integral de 256 KiB y la aprobación de fase siguen pendientes. Tras editar HANDOFF, Pending o RECOVERY, regenerar dos veces `scripts/i11a_estado.py` y comprobar bytes idénticos.

La continuación de J14 aplica F0-0003 §10.3: la pila mínima medida de parser/checker/lowering es 8192 KiB debug y 1024 KiB release; formateador 1024/256; verificador y destrucción 256/256; arnés del solucionador 4096/512. Los workers usan una potencia de dos por encima. El recorrido de paréntesis de lowering se separó del frame grande. La regresión `tests/j14_frontend_stack.rs` fija esos mínimos en ambas compilaciones. La obligación integral de 256 KiB y todos los repros pasan a J16 en `Pending.md`; no se altera el límite de sintaxis. `sh scripts/validate.sh` terminó en 0 en copia limpia de D:, RD dio 152/152 en ambos perfiles y los diferenciales dieron 0; el estado I11a se regeneró dos veces tras las ediciones documentales.

J14 fue corregido tras la validación independiente (2026-11-15): plan `docs/correcciones/J14-r1.md` y propuestas `J14-b*`; implementación en la rama `i07c-robustez` hasta `e291f31`, integrada en main tras el PASS de D'. Para reanudar: `sh scripts/validate.sh` en clon limpio, `python -B scripts/objetivo.py --actualizar` (15/29) y continuar con J15 y J16 por el Flujo B de `AGENTS.md`. Residuales y no bloqueantes en `Pending.md` («J14 corregido»).

J15 cerrado (2026-11-15, `d698142`): solo pruebas y dos líneas de F0-0003. Siguiente J16. Pendiente I07c real: `docs/I07c-PENDIENTE.md`.

J16 Bloque 1 integrado (2026-11-17, hasta `0e6c683`); J16 sigue abierto. Siguiente: ciclo 0 de S1b/S1c, Bloque 2 y Bloque 3 de `docs/correcciones/J16-r1.md`. I07c pendiente real: `docs/I07c-PENDIENTE.md`.

J16 Bloque 2 integrado (2026-11-17, hasta `8ddd591`); J16 sigue abierto. Siguiente: Bloque 3 de `docs/correcciones/J16-r1.md` (batería integrada, mutación de núcleo, matriz de límites); S1b/S1c esperan al solver de I07c. I07c lo lleva la sesión `nexo-a4` (rama `i07c-estructural`).

J16 Bloque 3 integrado (2026-11-17, hasta `f904b58`); J16 cerrado salvo S1b/S1c (aplazados al solver de I07c). Siguiente: F0-0005 (F5-L01–L12) y F0-0004 (K01–K10), cada uno con Flujo B; I07c lo lleva la sesión «Nexo i07c» (rama `i07c-estructural-r2`; integrar con fast-forward tras PASS de su D').

F0-0005 Bloque B1a integrado (2026-11-18, hasta `76b6f60`). Siguiente: B2a (L04a/L05a) y B3a (L06a/L07a) sin `types.rs` según `docs/correcciones/F5-r1.md` r6; B1b/B2b/B3b tras el Bloque II de I07c en main (`origin/i07c-estructural-r2`); luego B4 (L08), B5 (const) y B6. I07c lo lleva la sesión «Nexo i07c»; integrar con fast-forward tras PASS de su D'.

F0-0005 Bloque B2a integrado (2026-11-18, hasta `98ff91d`). Siguiente: B3a (L07a→L06a, en `i07c-robustez` desde `8cd60e1`, aún sin validar), tipado B1b/B2b/B3b tras el Bloque II de I07c en main, luego B4 (L08), B5 y B6 según `docs/correcciones/F5-r1.md` r6.

F0-0005 Bloque B3a integrado (2026-11-19, hasta `dad10f0`). Siguiente: tipado B1b/B2b/B3b tras el Bloque II de I07c en main (rama propia basada en `origin/i07c-estructural-r2`), luego B4 (L08), B5 (const) y B6 según `docs/correcciones/F5-r1.md` r6. Entorno: todo en `directorio temporal` (NVMe), `cargo-nextest` instalado y usado por `scripts/validate.sh`.


## I07c — recuperación de los Bloques I y II

Plan y registros de corrección: `docs/correcciones/I07c-plan.md` (r2 a r17; S3 es r13 a r17). Informes de C y de D: `docs/correcciones/I07c-C-*.md` e `I07c-D1-*.md`. Mecanismo de S3: `Checker::solve` es el único despachador de `bind`, `require_union`, `union_inner` y `unify`; los recorridos de tipos usan marcos locales y el criterio estructural es cero ciclos de llamadas por profundidad de tipo.

Para reproducir la puerta del corte: `sh scripts/validate.sh` en una copia limpia (o `scripts/gate.sh <commit>`), `python scripts/i07c_rd_conformidad.py --verify <nexo.exe>` (RD 152/152), `scripts/i07c_stack_probe/probe.py` (ocho filas `J16-S1C-*` a 204 KiB en debug y a 256 KiB en debug y release) y `tests/i07c_solver_depth.rs`. Los ficheros de prueba de I07c se registran en `tests/suite.rs`.

Para reproducir la mutación acotada: la población congelada y su hash están en `docs/validation/i07c-mutations-ccf/` (`population.json`, `FREEZE.md`); el enumerador es `scripts/i07c_mutaciones.py --base ccf6df1` con `I07C_MUT_DIR=docs/validation/i07c-mutations-ccf`. Resultados, clasificación y caza con generador: `RESULTADO.md`, `results.jsonl`, `clasificacion.json`, `caza/` y `andamiaje/` en ese directorio.

## I07c-S4 — recuperación

Plan y rondas: `docs/correcciones/I07c-S4-plan.md` (con la ampliación por B1b y la enmienda r4 de pila), `I07c-S4-r1.md` (corrección del defecto de D) e informes de B, C, D y D' (`I07c-plan-B-S4-*.md`, `I07c-C-S4-*.md`, `I07c-D1-S4*.md`, `I07c-Dprima-S4.md`). Mecanismo: el registro activo de hechos del `InferenceGraph` con pila de generaciones y reloj compartido que `AtomicEnd` no rebobina.

Para reproducir: `scripts/gate.sh <commit>`; diferencial contra `be8c47c` y `3100a29` con `docs/validation/i07c-s4/andamiaje/` (generadores, semillas y SHA-256 en su `README.md`); pila: `scripts/i07c_stack_probe/probe.py` a perfil idéntico (`docs/correcciones/I07c-medicion-pila-s3-b1b-s4.md` fija los perfiles y SHA-256). Mutación: población congelada y hash en `docs/validation/i07c-mutations-s4/` (`FREEZE.md`, `population.json`, `RESULTADO.md`); el enumerador es `scripts/i07c_mutaciones.py --base be8c47c` con `I07C_MUT_DIR=docs/validation/i07c-mutations-s4`; la caza de supervivientes, en `caza/`.

## F5-L05b — recuperación del implementador (2026-12-01)

Trabajo en `clon de la rama f5-b2b-l05b`, rama `f5-b2b-l05b` desde `86be04e`. Si se interrumpe antes del commit, conservar `parche WIP externo de la sesión F5-L05b, conservado con el informe de evidencia` y `wip-20261201-evidence.md`; el árbol contiene la implementación reconstruida y la nota de evidencia. La puerta completa del árbol actual pasó; revisar su log y la medición `/MAP` solo como evidencia de C, no como PASS de D/D'. Registrar el SHA final y la fecha en `.scratch/luna-c0c1-estado.md`; nunca integrar en `main` desde el carril C.
## F5-L07b — recuperación de C (2026-12-03)

Clon de trabajo: `clon de trabajo de la rama f5-b3b-l07b`; rama `f5-b3b-l07b`, base remota/local verificada `c675425`. Evidencia externa reconstruible: `corpus regenerable con scripts/f5_sweep/gen.py, registrando seed, límite y perfil`, `diferencial regenerable con los binarios de main y candidato, el generador versionado y su SHA de corpus`, y mapa `/MAP` `mapa regenerable con rustc 1.99.1, cargo test --lib --no-run y scripts/f5-frame-sizes.py`. La implementación está en validación; revisar diff y puerta completa antes de continuar. D31 y F2–F4 están documentados en Pending.md y en la nota L07b. No cherry-pick a main ni modificar el historial.
## F5-L07b - recuperacion de C (2026-12-03, continuacion)

Clon `clon de trabajo de la rama f5-b3b-l07b`, rama `f5-b3b-l07b`. Commits de implementacion: `7090e3f`, correccion de alcance S4 `580470e`, y permiso Clippy `7fa3926`; el codigo del ultimo commit paso `scripts/validate.sh`. La validacion encontro una regresion S4 bajo el cambio global de Some/Ok/Err; se restringio con `push_value_context` que solo nace en el segundo argumento de Push, y la regresion S4 dirigida pasa. Pruebas L07b 10/10.

Evidencia externa en `artefactos externos regenerables mediante los comandos y hashes registrados en las notas`: identidad default 20.000 (SHA del corpus `3b6dd05bb22fe4c590d686453a64432ba8c77accc85c27c57ca742cda6d79ac7`), busqueda M05 2.000, y medicion `/MAP` en `l07b-current.map`. RD se verifico en debug/release: 152/152 cada uno. El commit de evidencia/documentacion, si se crea, no cambia el codigo validado. Antes de publicar, hacer `git fetch`, confirmar avance FF, push solo a `origin/f5-b3b-l07b`, y verificar HEAD remoto. No cherry-pick a main; D/D' y aprobacion del corte siguen pendientes.

## F5-L07b — recuperacion r4 (2026-12-05)

Rama `f5-b3b-l07b`, base `8299c67`. El parche r4 queda en el clon de trabajo; los parches de mutacion inversa se guardaron antes de restaurar y los SHA restaurados constan en las notas de implementacion. Para reproducir las regresiones: `cargo nextest run --profile default --test suite f0005_l07b`; para el auditor B1b, filtrar `contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`. El corpus se regenera con `python -B -m scripts.f5_sweep.cli`, `scripts/f5_sweep/gen.py`, seed 44, limite 20.000, perfil `f0-0005-b-v1`, binarios debug/release de main y candidato, y transicion propuesta fuera del arbol versionado.

F2 ya no espera decision: se desactiva L07b para toda funcion con sintaxis diferida. Se corrigio el flujo y 68 JSON fijados desde `main` @ `5ceb95a` pasan en `check`/`run`. Siguen pendientes la tabla exhaustiva AST, mutaciones, sweep >=25.000, puerta completa y validacion D/D'.


## F5-L07b - cycle -13 continuation after D47 (2026-12-05)

Historical r4 status: the earlier F2 identity statement was false; D/D' found that its test compared check/run rather than main. Its 20,025-source sweep and gate describe an earlier tree and are not reused. The correction and current pending validation are recorded in the following r4 recovery entry.

In-validation commit `8a8b3de6c615ad377e27f076a2ab515caeb054fa` was pushed fast-forward to `origin/f5-b3b-l07b`. After fetch, local HEAD and remote HEAD match; no force push and no main integration. `scripts/f5_sweep/transitions.json` remains at the branch-base content; the L07b transition proposal is only in the notes/external sweep table. The shared base internal-error family is the remaining blocker to closing this cycle.


## F5-L07b r4 - correccion local de C (2026-12-05)

Clon `directorio temporal`, rama `f5-b3b-l07b` desde `b2f4d0b`. Se desactiva L07b por funcion si hay sintaxis diferida; el flujo vuelve al despacho generico de `main`. Se fijaron 68 salidas JSON de `main` @ `5ceb95a`; la regresion de identidad y la de F1 inline pasaron. La suite dirigida previa paso 22/22, antes de agregar la matriz AST y ampliar F1; se debe repetir. Siguen pendientes la puerta completa, mutaciones (7+7+14+14), sweep clasificado >=25.000, revision independiente, commit/push y verificacion remota. No tocar `resolve_pending_projections`, `branch_accept`, drenaje ni otro test de `main`.


## F5-L07b r4 - evidencia local actualizada (2026-12-05)

Matriz de guardas AST añadida; suite rápida pasó debug 2260/2260 y release 2262/2262. El barrido local de 25.133 fuentes desde el generador de main @ `5ceb95a` dio 0 errores internos nuevos, 0 pérdida neta/base, 0 transiciones sin explicar, y 0 diferencias exactas de JSON para las 11.922 fuentes diferidas en check/run debug/release. Campañas de mutación 7+7+14+14, puerta completa en clon limpio, D/D', commit/push y verificación remota aún pendientes. No se declara PASS.


## F5-L07b r4 - estado después de campañas (2026-12-05)

Campañas con SHA restaurado: C 7/7, supervivientes r3 7/7, D r4 14/14, D-prima r4 25/25. Puerta rápida final pasó (2261 debug, 2263 release). El barrido y comparación JSON exacta constan arriba. Falta la puerta completa en clon limpio, validación independiente D/D-prima y publicación ff a la rama.


## F5-L07b r4 - puerta completa y reserva de pila

El clon limpio del commit `e185fe3fe39574c0460405b61033d6df0df59dde` pasó `validate.sh`: fmt/clippy/selección, debug 2283/2283, release 2285/2285, `f5-stack65` cinco de cinco por cada sonda. RD explícito 152/152 en debug y release. `/MAP` con rustc 1.99.1 midió `drive=22352 B`, `resume_non_match=33368 B`, pareja 55720 B y margen +10840 B. Mutaciones completadas con SHA restaurado (7+7+14+25). Pendientes: publicar por FF en `f5-b3b-l07b`, comprobar HEAD remoto y revisión D/D-prima.


## F5-L07b r4 - publicación comprobada

Push fast-forward a `origin/f5-b3b-l07b` hasta `d33b651f47dda315865c829bd8a7550f1757e40b`; fetch confirmó mismo HEAD local/remoto y árbol limpio. La puerta completa en limpio y la evidencia del bloque están en las notas. Próximo paso: validación independiente D/D-prima sobre ese SHA; el propietario conserva la aprobación de fase.

## F5-L07b r5 — corrección actual

Rama `f5-b3b-l07b`, base remota al iniciar `b911cc07d9bb217f1493958ed7d71a687533b6ac`. Se está sustituyendo la evaluación diferida parcial por una barrera de función antes de cualquier visita L07b; el recorrido AST es exhaustivo y las pruebas fijan salida JSON de `main` y recorren cada variante. Las 23 pruebas `f0005_l07b` pasan en debug con perfil default. La salida de la primera `validate-fast.sh` se perdió por decodificación CP1252, sin resultado reutilizable; la repetición espera el cerrojo compartido, ahora en `i07c-mut-regiones-c` (PID 125380). No restaurar ni borrar datos del dueño del cerrojo.


F5-L07b r5: validacion independiente Sonnet FAIL ACOTADO en ronda 5 por fuerza de regresion insuficiente. D/D-prima reportaron correcto el producto; bloquearon la regresion del cuerpo de match sentencia y contextos sin [] de Ok/Err/Some/Array/funcion/closure/let/bloque/Index. r1-r28, c1-c12, d1-d5 y t1/t5 murieron por fallo de test: 47/51 mutantes D. t2/t3/t4/t6 sobreviven sin distinguidor; D-prima tiene cuatro cex ahora cubiertos y nueve nominales. Puerta completa limpia, sweep >=15.000 desde origin/main @9552ecb, RD, pila y revision independiente posterior pendientes. Los PASS de bc4e966 eran internos de C, no validacion independiente. Se retira 42/42. Lagunas menores [C], ADR silencioso, responsable F5/types, vence 2026-12-19: Push sobre valor con errores internos emite E0102 extra en el valor completo (87 casos de D); span de operando literal de JoinArrays `[2]` frente a `2`; `Push(edit a,Pop(edit a))` emite E0102 sin E1105. Valorar ocultar `ALL_VARIANTS` con `#[cfg(test)]` o `#[doc(hidden)]`.


El registro `bc4e966` era interno a C; no cuenta como PASS independiente. Sonnet r5 dio FAIL ACOTADO.


F5-L07b r5 gate (2026-12-06): clean clone commit `865c4085ca67b850f9f91754b44db7dd58258f57`; `validate.sh` PASS, debug 2288/2288, release 2290/2290; stack65 option/result 5/5 each; explicit RD 152/152 in debug/release. D implementation review and independent D-prime final review remain pending. No phase approval claimed.


## 2026-12-06 - F5-L07b r1 evidencia y siguiente paso

El asiento que citaba PASS de D/D-prima en `bc4e966` era una revison interna de C. La validacion independiente Sonnet r5 dio FAIL ACOTADO por fuerza de regresion; las pruebas nuevas estan en el arbol actual. No hubo integracion a main; puerta completa limpia, sweep actualizado y revision independiente posterior pendientes.


### F5-L07b r5 - correccion de regresiones (2026-12-06)


El registro `bc4e966` era interno a C; no cuenta como PASS independiente. Sonnet r5 dio FAIL ACOTADO.


### F5-L07b r5 — C entrega la corrección para revalidación independiente

C corrigió únicamente tests y documentación, sin tocar producción. Commit `0af858d1bfbd4446c05671257818f263dea96ed2`. Puerta limpia: debug 2.289/2.289, release 2.291/2.291, option/result 65 KiB 5/5; RD 152/152 ambos perfiles; C0 240 (+4 revisados); reserva canónica `drive=22.352 B` + `resume_non_match=33.368 B`, margen +10.840 B. Sweep desde `origin/main@9552ecb`, semilla 20261206, 16.000 fuentes, 0 diferencias clasificadas y 16.000 iguales. Mutación: 51/64 ejecuciones muertas por test; tres equivalentes D-prima justificados (t03/t04/t13, `failed => has None`) y diez nominales sin contraejemplo; SHA restaurados y tabla por mutante en las notas. El primer gate se detuvo por texto UTF-8 erróneo en el test, corregido y verificado aislado; el segundo gate completo pasó. Sonnet r5 sigue siendo FAIL ACOTADO hasta que D y D-prima validen independientemente este árbol. No integrar a main.


## F5-L07b — D48, estado de C (2026-12-07)

Puerta completa `sh scripts/validate.sh` en clon limpio `directorio temporal`, commit `43228e67b9854b1bf4aac4aa12416d02e4bfa5ca`: salida 0; fmt y Clippy `-D warnings` pasaron; debug 2.296/2.296 y release 2.298/2.298; `f5-stack65.py`: `option_match126` y `result_match126` 5/5 a 65 KiB. RD manual: 152/152 en debug y 152/152 en release, sin diferencias. La suite completa incluye `contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`, aprobada. Auditoría C0: 240 sitios (+4 revisados); objetivo 15/29. Reserva canónica `/MAP` con rustc 1.99.1: `drive=22.352 B` + `resume_non_match=33.368 B` = 55.720 B; margen +10.840 B sobre 66.560 B. Ejecutable SHA-256 `15267fa1f52d2ed70053f118faa08c7ead80ede86be0137974c0244cbb7cf7f5`; mapa SHA-256 `5ed3bf438fb5debafcaceaaef87d48ec35335e69ce05ea3e89048ab59af18b4d`. D y D-prima aún deben revisar; esto no aprueba una fase.

Límite de cobertura: toda función con `Some`/`Ok`/`Err`/`None`/`[]` sigue la ruta íntegra de main y no avanza en L07b. Por tanto, `return Ok(1)`/`return Err(1)` en funciones con arrays continúa en L07/NX-E0006, igual que main; se difiere a un corte posterior. La puerta completa limpia, RD 152/152, pila 5/5, margen canónico, objetivo 15/29 y revisiones independientes siguen pendientes. Este estado no declara PASS de D/D-prima ni aprobación de fase.

F5-L07b r8 actualizado por C, commit final `585e58b56fe5041cfde8e717001e50b27fc6ab8e`, rama `f5-b3b-l07b`. Puerta completa limpia: debug 2.302/2.302, release 2.304/2.304; pila option/result 5/5 a 65 KiB. RD 152/152 por perfil; C0 240 (+4); margen de pila +10.840 B. Sweep válido de `main@9552ecb`: 15.086 iguales, cero NETA/pérdida base/no explicado/internal_error/timeout/divergencia; 7.959 fuentes con disparador idénticas. Perfil runtime CLI `f0-0002-b-v2`; el intento con `default` fue descartado por `unknown_profile` (default pertenece a nextest). Matriz de brazos: 224 filas con oráculos para primer/intermedio/último/único en sentencias y expresiones. 12 mutantes únicos muertos por test; x18/x19 repetidos sobre la nueva matriz también murieron. D-prima r8 y validación independiente aún pendientes; no integrar a main.
