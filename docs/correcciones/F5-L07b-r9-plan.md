# F5-L07b — corrección de contaminación y evidencia de cierre

Estado: PASS de B (2026-12-07), autorizado para implementación por C. La base de trabajo es el merge `5537423c08bf71daf1ead29dae20cae3cd63adfa`, con padres `2472e520223d89beb519bf1bc1b1f42564b95120` y `9552ecba9847211c21ffffb64a2480a953c8b38c`. La corrección de ubicación solicitada por B deja trabajo, clon, target, temporales, binarios RD y puerta en D:, y únicamente el cerrojo compartido en C:. Las evidencias de ejecución y los veredictos del ciclo se añaden tras medirlos; este estado no afirma PASS de implementación.

## 1. Contrato, fuentes y alcance

Autoridad: F0-0005 §§4.1, 8.2 y 9.2, F0-0002 §§4.1.1, 4.1.2.4–5 y 13.9/13.15, y la resolución de contaminación de `F5-L07b-r5.md`, revisión r5.7. D48 conserva la ruta completa de main para una función que contiene `Some`, `Ok`, `Err`, `None` o `[]`, con independencia de su contexto. Los límites L06/L08 permanecen activos. No se decide aquí una laguna del ADR ni se aprueba una fase.

Entradas de revisión: `docs/validation/F0-0005-L07b-implementation-notes.md`, `Pending.md`, `HANDOFF.md`, `RECOVERY.md`, `docs/correcciones/F5-L07b-r5.md`, y los informes independientes `d-informe-l07b-r9.md` y `dprima-informe-l07b-r9.md`, conservados en `C:/projects/Nexo/.scratch/val-f5/`. Los informes juzgaron `c7ec7f08f7382583dd4c7eda89a61bcf4d7a6209`, no el HEAD actual.

La historia posterior importa: `3c85456` añadió una corrección por contención de spans, cambió el primario agrupado L08 y amplió pruebas; `07a6a2f` formateó; `652ce31` y `2472e52` registraron evidencia. Se audita ese trabajo existente. No se presenta como una corrección todavía inexistente ni se vuelve a aplicar a ciegas el parche de r9.

| ID | Clase | Obligación de este plan |
|---|---|---|
| S1 | Núcleo | El operando `match` inválido de JoinArrays conserva sus diagnósticos raíz, sin NX-E0103 derivado; solución causal, sin inspeccionar la lista de errores ni contención de spans. |
| S2 | Núcleo | Regresiones exactas, positivas y gemelos; conservación de hermanos independientes, D48, Len, límites L06/L08 y contratos anteriores. Conservar el primario n06 ordenado expresamente por el propietario. |
| S3 | Núcleo/evidencia | Adjudicar j02 mediante prueba del invariante o programa y regresión dedicados; mutación inversa de la corrección y restauración verificada. |
| S4 | Andamiaje/documentación | Reparar texto, citas, SHA, clasificación histórica, lagunas y datos de barridos sin atribuir evidencia a otro árbol/perfil. |
| S5 | Andamiaje/integración | Merge de main conservando ambos contenidos; puerta completa sobre el árbol integrado, diferencial, RD, pila y medidor; entrega independiente D y D'. |

No es vía rápida: interactúan hechos de inferencia, continuaciones de match, contaminación, diagnósticos y pruebas de conservación. El objetivo público no debe aumentar: esta corrección repara rechazo/diagnósticos antes de L08; se vuelve a medir el numerador/denominador, cuya referencia histórica es 15/29.

### Archivos autorizados y límites

- `src/check/types.rs`: transporte del fallo de una continuación de match en sus estructuras/ayudantes existentes, retiro de `child_failed` por spans, y pruebas unitarias de la familia. No tocar `resolve_pending_projections`, `branch_accept`, drenaje, representación del solver ni sus reglas de unión.
- `tests/f0005_l07b.rs`: reparar la regresión de contaminación; añadir pruebas causales y controles. Conservar el oráculo agrupado n06 autorizado. No modificar tests heredados de main, excepto conservar la única transición D45 ya autorizada en `tests/f0005_b1b.rs`.
- `docs/validation/F0-0005-L07b-implementation-notes.md`, `Pending.md`, `HANDOFF.md`, `RECOVERY.md`: actualizaciones localizadas de evidencia y estado, conservando la historia útil.
- Este plan: ajustes A/B y constancia de su aprobación. Si hace falta otro archivo o un mecanismo distinto, C lo registra y vuelve a A/B antes de modificarlo.

No se prevén cambios en fixtures TSV, `parse.rs`, `pending_f5.rs`, `lower.rs`, `scripts/i07c_span_audit.py`, `tests/suite.rs`, oráculo, `scripts/f5_sweep` ni scripts de puerta. Los nuevos tests van en módulos ya registrados. Las altas heredadas de L07b y las correcciones Entity anteriores se conservan y se distinguen del diff nuevo. El merge puede traer otros archivos de main: se identifican como cambios de main, no como implementación de este plan. `docs/baseline/` y el cambio ajeno sin commit de F0-0002 en `C:/projects/Nexo` quedan fuera del trabajo.

## 2. Causa y mecanismo de S1

### Causa comprobable en el código leído

`resume_array_intrinsic` combina el hecho del argumento con `state.call_fact`. Un `Err` directo marca `state.failed=true` y taint en el hecho de llamada; un `Ok` solo guarda el tipo. Al finalizar, el guard `state.failed || fact(call_fact).tainted` evita usar tipos contaminados.

En un match, `branch_accept` registra el error del valor y pone `BranchProgress.value_failed=true`. `match_advance`, al recibir `BranchAction::Done(value, failed, _)`, evita unir el brazo fallido, pero descarta ese fallo al avanzar. `finish_selection` puede devolver `Never` o el tipo de una continuación restante. Ese `Ok` puede alcanzar ArrayIntrinsic sin señal causal de invalidez. Esta es la conexión que debe confirmarse mediante traza de hechos en los repros; no basta con observar que desaparece E0103.

HEAD intenta compensarlo en `array_intrinsic_element` buscando cualquier diagnóstico cuyo primario esté contenido en el span del operando. F0-0002 §4.1.2.5 prohíbe deducir dependencia de contención de spans o de la lista emitida. Además, un error independiente dentro del bloque puede coexistir con un valor de resultado válido. Ese escaneo debe retirarse, aunque el repro mínimo ya pase con él.

### Mecanismo propuesto

Conservar el fallo de **la continuación que aporta el valor** hasta la conclusión del match y transmitirlo por el `FactId` de ese resultado. Añadir al progreso de match el acumulador booleano necesario, inicializado en falso, y actualizarlo con el `failed` de `BranchAction::Done`; conservar también el taint causal que ya llega de los hechos hijos. Antes de entregar el resultado completo al consumidor, reflejar ese fallo en su hecho. El guard existente de ArrayIntrinsic lo recibe por `merge_child` y sintetiza Tainted. El tipo/testigo parcial que ya usa la unión no se sustituye por un nuevo tipo nominal, ni se reconstruye desde diagnósticos.

El alcance de esta publicación causal es el procesamiento F5 habilitado por la guarda existente de función L07b: `f5 && !deferred_constructor_syntax`. Se conserva literalmente el camino genérico de las funciones D48 y de perfiles anteriores. No se recorre otra vez el AST, no se busca un nombre textual, no se agregan casos para `a[0][0]`/Len/operadores concretos y no se filtra JSON después. Los ayudantes `resume_expression_match`/`match_advance` y el frame en el Vec siguen siendo la ruta única; no se aumenta la pila.

La agregación usa el fallo del valor de brazo, no «hubo algún error en este bloque». Los errores de sentencias independientes siguen su propio camino. No se marca el binding `a` válido ni el hecho del siguiente argumento por el error de otra ocurrencia; los argumentos siguientes siguen teniendo herencia vacía y se comprueban en orden escrito. `AnalysisLimit` conserva su salida inmediata. Los testigos parciales destinados a una unión exterior conservan su uso y sus primarios.

C primero verifica que los hechos observados y el ciclo de vida anterior corresponden a esta descripción. Si un fallo se pierde antes de `BranchAction::Done`, si la agregación altera la conservación D48 o requiere modificar `branch_accept`/solver, o si se necesita un segundo canal de estado paralelo, no improvisa: aporta la traza mínima y vuelve a A/B. Lo mismo rige si la modificación afecta otro consumidor fuera de la familia prevista de forma incompatible con el diferencial.

### Alternativas descartadas y riesgos que se comprueban

- Mantener/ensanchar `errors.iter()` o contar errores antes/después: confunde errores independientes, depende de la fase de emisión y contradice la causalidad normativa.
- Suprimir todo E0103 de JoinArrays, devolver Tainted por forma `Expr::Match`, o conservar casos por contaminante: oculta diagnósticos propios y válidos.
- Cambiar `branch_accept`, la inferencia de uniones o la guarda D48 para resolver el repro: amplía el contrato y puede cambiar main en funciones diferidas.
- El riesgo principal de la agregación es propagar taint a un hermano o perder un testigo parcial; los controles de §3 lo distinguen. El riesgo de pila se mide antes de cerrar. El costo debe ser constante por continuación ya visitada, sin escaneo de errores proporcional al programa.

## 3. Reproducción y regresiones exactas

C conserva tres referencias identificadas: (a) `c7ec7f0`, candidato de los informes; (b) `2472e52`, reparación previa que se audita; (c) main fijado al merge. Obtiene binarios propios o cachés verificadas por SHA, no usa un ejecutable sin identidad. La matriz mínima se ejecuta en `check` y `run`, debug y release, perfil CLI explícito `f0-0005-b-v1`, mismo nombre de archivo para comparar JSON.

Repro D, sin error extra de inicialización:

```nexo
fn Main(){var a=[1];let j=JoinArrays(match 1{1=>{value:a[0][0];},_=>{value:a[0][0];}},[1]);}
```

Esperado: exit 1, exactamente dos NX-E0102/not_indexable, uno por la indexación exterior de cada brazo, sin NX-E0103, NX-E0006 derivado ni error interno. Se fijan primario, token, `domain:array`, `found_type=I64`, relaciones y resto del JSON conforme a F0-0002 §13.15. Los offsets se transcriben para la fuente literal de la prueba y se revisan contra sus tokens; no se extraen de la salida candidata.

Gemelo de usuario:

```nexo
fn J(left:view Array<I64>,right:view Array<I64>)->Array<I64>{return left;}
fn Main(){var a=[1];let j=J(match 1{1=>{value:a[0][0];},_=>{value:a[0][0];}},[1]);}
```

El gemelo fija el mismo conjunto causal sobre ocurrencias correspondientes, con sus propios offsets; no se pretende igualdad bruta entre fuentes de longitudes distintas. Su JSON no reemplaza la transcripción normativa. Para el positivo se sustituyen ambos valores fallidos por `a`: el gemelo se acepta y JoinArrays llega a su única barrera L08, sin errores de tipo. Ese contraste verifica que la supresión no vuelva aceptable una fuente nueva antes de L08.

La regresión actual de 196 combinaciones se repara: todas sus fuentes declaran además `b=[1,true]`, comprueba solo ausencia de E0103 y `exit != 101`, y llama únicamente a check. No acredita las raíces del repro ni ausencia de un driver_error. Se mantienen los casos útiles, pero cada familia usa una raíz aislada, afirma exit 1, JSON válido, lista exacta de diagnósticos y check/run por separado. Se retiran los permisos amplios «a lo sumo un E0103» para Len: su caso fija el diagnóstico raíz que corresponda al contrato conservado. Los nombres describen la propiedad, no una ronda o cifra.

Matriz finita obligatoria para el valor del match: `a[0][0]`, `Len(Len(a))`, `-(true)`, `1+true`, `a[true]` y los dos matches interiores heterogéneos de D (uno une `()`/`2`, otro `true`/`3`). Cada uno en operando izquierdo y derecho de JoinArrays; brazo fallido primero, último y ambos; envoltura Group, reutilización por binding y consumo inline por JoinArrays exterior. Añadir el gemelo if y la llamada J. Se fijan todos los errores raíz y su orden, incluidos ambos NX-E1303 del repro anidado, sin pérdidas ni diagnósticos derivados.

Controles causales imprescindibles:

1. Un brazo con una sentencia inválida independiente y `value:1` válido frente a `value:[1]` válido, tanto en el intrínseco como en J: la sentencia conserva su error y el valor conserva sus comprobaciones independientes; ningún diagnóstico se elimina por estar dentro del mismo span. B coteja la expectativa con las reglas antes de C fijarla.
2. Un match con una continuación fallida y otra válida, y una unión exterior que consume su testigo parcial: no se pierde el diagnóstico independiente exterior ni cambia el primario del error original.
3. Ambos argumentos con errores raíz distintos, más un error independiente después de la llamada: se conservan todos; cambiar solo una raíz deja exactamente las otras.
4. Array válido, match exhaustivo de arrays homogéneos, agrupaciones y llamadas anidadas limpias: barrera L08 intacta, sin falsa contaminación.
5. Añadir a las fuentes el disparador `[]` y, separadamente, `(Some)(1)`, `(Ok)(1)` o `(Err)(true)` en la misma función y en otra función: identidad JSON completa con main por función D48; no basta check==run ni una regex de fuente.
6. `Len(Len(a))` directo y con match/if, sobre raíces válidas y contaminadas: conservar la regla de Len y los errores independientes ya existentes. No volver al retorno Tainted incondicional de Len.

Antes del arreglo causal, la nueva regresión mínima debe fallar en `c7ec7f0`. Para probar específicamente el reemplazo de HEAD, los controles de independencia tienen salida normativa revisada, y la mutación inversa de la agregación de fallo (con el escaneo por spans ya retirado) debe hacer fallar la regresión. Se guarda la salida obtenida; no se describe un fallo no medido.

## 4. Auditoría del span agrupado y j02

### n06: conservar la decisión expresa del propietario

D r9 describe `fn Main(){var a=[1];(Push)(edit a,2);}`: candidato `c7ec7f0` marca `Push`, su mutante marca `(Push)`. La instrucción posterior y específica del propietario para la corrección ordenó el primario completo `(Push)`, como main. Esa decisión prevalece sobre la lectura del informe: HEAD implementa `target.span().clone()` y la prueba `grouped_intrinsic_barrier_reports_the_unpeeled_target_span` exige el primario autorizado.

Se conserva esa implementación, su entrada de auditoría y la regresión, sin nueva mutación ni cambio de producción por n06. Las notas explican que la expectativa procede de la decisión posterior del propietario y distinguen la dirección del mutante descrito por D de la inversión que C ejecutó después. La puerta vuelve a ejecutar la regresión y la elección del primer objetivo cuando hay varias llamadas. No se modifica el ADR ni se presenta F5-H07 sin agrupación como una cita literal que resuelva por sí sola los paréntesis.

### j02: obligación de demostrar, no de buscar indefinidamente

El mutante de D' elimina `state.failed` del guard final y conserva `fact(call_fact).tainted`. La lectura actual permite esta prueba por transiciones:

1. `enter_array_intrinsic` inicializa `state.failed=false` y conserva el mismo `call_fact` durante toda la continuación.
2. La única asignación a true está en `Err(error)` no AnalysisLimit de `resume_array_intrinsic`. Antes se hace `visit=state.call_fact`; esa misma rama pone `graph.fact_mut(visit).tainted=true`.
3. Entre esa asignación y el guard no hay reset del hecho de llamada. El siguiente hijo se crea con taint vacío, pero el hecho padre se conserva; `merge_child(..., true)` acumula con OR y retira solo el hijo. AnalysisLimit abandona sin evaluar el guard.
4. Por inducción sobre los argumentos, al alcanzar el guard `state.failed => fact(state.call_fact).tainted`; por tanto `failed || tainted` y `tainted` son iguales en todos los estados alcanzables de esa continuación.

C verifica todas las escrituras y la identidad del hecho en el árbol final, y registra referencias a funciones/hunks, incluida la interacción con S1. Una prueba unitaria dedicada puede observar el invariante con fallo directo, fallo absorbido de match, primer/segundo argumento, argumento posterior limpio y positivo. No debe fabricar un estado imposible `failed=true,tainted=false` para matar un mutante equivalente. Si la prueba anterior deja de ser válida en el código final, C aporta un programa distinguidor, agrega regresión y lo adjudica; 600 programas sin diferencias no prueban equivalencia. No se simplifica producción por j02 en este plan: se conserva el guard y se documenta la equivalencia demostrada.

## 5. Documentación y pendientes

Los archivos se actualizan por secciones; no se reemplazan por un resumen nuevo. Se compara con el padre y con main para preservar decisiones de otros carriles.

1. **Texto:** revisar las 45 líneas señaladas con caracteres perdidos y todo el fichero de notas en UTF-8. `D?` se convierte en D' cuando esa es la cohorte; los separadores de diff en `→`; `?60` en `≥60`; «ciclo -18 ? estado» en un separador válido; restaurar tildes desde historia/evidencia. No hacer reemplazo global de `?`: es sintaxis legítima de Nexo y Rust. Verificar todas las ocurrencias restantes, U+FFFD y mojibake. La cifra 45 pertenece al informe r9; registrar el conteo encontrado, no forzarla.
2. **Historia mutacional:** rotular expresamente las tablas r3–r5 como históricas, con SHA de aplicación y veredicto de aquella ejecución. Sus recorridos contextuales retirados por D48 no son mutantes vivos de HEAD ni se trasladan a texto parecido. Conservar diff, prueba y hashes útiles; añadir estado actual «retirado por eliminación del mecanismo D48» para sitios ausentes. Los sitios todavía existentes se distinguen y requieren evidencia vigente, no se retiran en bloque por pertenecer a una cohorte antigua. Mantener la retractación de 42/42 y del falso PASS independiente de `bc4e966`. No sumar muertos de campañas/árboles distintos.
3. **Rutas:** buscar `directorio temporal` en las cuatro notas de estado. En HEAD inspeccionado esa cadena ya no aparece, pero persisten pseudo-rutas como «clon de trabajo de la rama…» y «JSONL externo…» entre backticks. Para cada una recuperar la ruta desde historia/log y verificar existencia/hash, o escribir prosa exacta: artefacto histórico no conservado, comando/commit/semilla/parámetros de reconstrucción conocidos y límite de reproducibilidad. No inventar una ruta ni afirmar que un SHA solo permite regenerar un archivo. El cerrojo es siempre `C:/nexo-work/heavy.lock`, no un directorio. Una ruta de clon histórico no se describe como clon actual.
4. **SHA:** `585e58b56fe5041cfde8e717001e50b27fc6ab8e` es el commit de código r8; el cierre documental/candidato juzgado por D/D' r9 fue `c7ec7f08f7382583dd4c7eda89a61bcf4d7a6209`. Corregir «commit final» con esa distinción; no reasignar una puerta ejecutada sobre 585e58b a otro árbol. El cierre actual registrará por separado commit de código, commit/árbol integrado evaluado y commit de evidencia, obtenidos de git cuando existan.
5. **Estado temporal:** los pendientes de r7/r8 se expresan como estado de aquella fecha y se enlazan al estado vigente. Mantener los FAIL independientes y distinguirlos de puertas de C. No afirmar D/D' PASS ni remotos iguales antes de recibirlos/comprobarlos. Corregir las cifras obsoletas de posiciones a 205+19=224 donde describan la matriz actual; diferida 126 en HEAD, con conteo real tras el trabajo.
6. **Perfiles/barridos:** mantener la retirada del barrido r8 con `f0-0002-b-v2` y auditar también el registro r5 «runtime default, 16.000 iguales». `--profile default` es de nextest; en CLI/sweep el runtime es `f0-0005-b-v1` explícito o su predeterminado comprobado. Un barrido que solo obtuvo unknown_profile/NX-E0101 no demuestra conservación. Se guarda el dato histórico como inválido con motivo, y el nuevo registro solo usa binarios finales identificados.

### Inventario [C] que debe quedar en Pending

Cada fila tendrá ID estable, fuente mínima completa o referencia versionada exacta que la contenga, observado/esperado o punto del ADR todavía no decidido, estado, dueño nominal **F5/types (coordinador para decisión normativa)** y fecha **2026-12-12**. Actualizar las menciones activas a 2026-12-19 y mantenerlas solo como historia explícitamente sustituida. No llamar «corregido» a lo meramente inventariado.

| Tema que no debe omitirse | Tratamiento |
|---|---|
| Raíz no-array con `edit`: span incluye permiso frente al nombre del gemelo | Conservar F5-L07B-SPAN-RAIZ-NO-ARRAY y su ejemplo exacto. |
| Push con valor internamente erróneo: E0102 adicional sobre valor completo (87 casos históricos) | Reproducir el mínimo del informe correspondiente y distinguir cascada ya resuelta por S1 de laguna todavía vigente. |
| JoinArrays con literal incompatible: `[2]` frente a `2` | Registrar ancla y pregunta normativa concreta. |
| `Push(edit a,Pop(edit a))`: E0102 sin E1105 | Registrar precedencia de tipos/propiedad; no imponer E1105 por intuición. |
| JoinArrays con operando escalar: not_indexable/operando completo frente a type_mismatch del gemelo | Faltaba en Pending según D y D'; añadir ambas posiciones y el gemelo. |
| `Len(<no array>)`, incluido `let n:Bool=Len(Len(a))` | Registrar not_indexable conservado y supresión del desajuste exterior; no fijar nueva semántica nominal de Len. |
| `Len(match … Pop …)` frente a if: pérdida de not_indexable conservando E1303 | Observación D r9; recuperar fuente completa de su corpus, volver a contrastar y adjudicar. No cerrar con mera descripción elíptica. |
| `Push(edit a,None)` frente a anotación escalar: E0103/E0113; `[]` independiente con valor inválido | Revisar los D5 históricos bajo D48; registrar como límite del dominio diferido si siguen idénticos a main, no como solución L07b. |
| Convención expected_type/found_type en mismatch JoinArrays `[I64]`/`[Bool]` | Mantener la falta de decisión documentada; no usar un mutante histórico M04 como oráculo normativo. |

Registrar aparte el hueco de generador `(Some)(1)`, `Len(Len(a))`, operandos if/match contaminados, con dueño F5/sweep y la misma fecha; `ALL_VARIANTS` público es mejora de andamiaje, no laguna semántica. La copia local extendida cubre ahora estos ejes sin editar el generador versionado. Los límites de I07c y D48 permanecen visibles con su dueño existente y revisión fechada; una fuente que revele defecto obligatorio se corrige o reabre, no se rebautiza como laguna para cerrar.

## 6. Orden de trabajo, merge y evidencia

1. B revisó este plan y los repros/esperados contra ADR/código. Su primer veredicto fue FAIL por una ruta de target en C:; A corrigió el mismo archivo y B dio PASS. C empezó la implementación después de ese PASS. La evidencia de A/B es lectura, no ejecución.
2. El coordinador fija `BASE_CANDIDATA=2472e52` y el SHA actualizado de main tras fetch. Integrar `origin/main` en `f5-b3b-l07b` mediante merge, sin rebase, force, cherry-pick sustitutivo ni sobrescritura global ours/theirs. Guardar los dos padres y revisar conflictos de Pending/HANDOFF/RECOVERY sección a sección; conservar decisiones de ambos. Si main trae código relevante, B revisa la aplicabilidad del plan antes de C.
3. C reprodujo el repro literal, el gemelo y el positivo; implemento S1 y sus regresiones S2 en el commit `1989c8c27a9ef31f6db00d8be4a9e28ce0f21829`, publicado por fast-forward. La mutacion inversa de S1 fallo la regresion y se restauro por SHA. Un commit por solución con ID en el mensaje, siempre en la rama autorizada, sin afirmar PASS. Se mantiene intacto el dominio D48 y la decisión n06 ya implementada.
4. C verifica j02, ejecuta la mutación inversa y realiza una sola pasada acotada sobre el núcleo nuevo. Cada parche lleva ID, SHA inicial, diff exacto, comando, primera aserción que falla, log y SHA tras restauración. La prueba aislada se repite en mutante/base; los veredictos usan todos los ejecutables de nextest `--profile default --retries 0`, sin filtro. Un fallo basta para muerte; supervivencia exige debug y release completos. Error de compilación/timeout no se cuenta como muerte. No se repiten poblaciones históricas retiradas.
5. C ejecuta el diferencial completo sobre los programas declarados sin cambio: TSV D48/diferida/contexto/F1 vigentes; corpus público heredado; batería de uniones/testigos parciales; S4 `contextual_owner_and_adjacent_fact_boundaries_match_b1b_cli`; y corpus de este plan. Compara JSON completo por verbo y build con main y con la base candidata. Solo las diferencias causales enumeradas por S1 y las transiciones L07b anteriores ya adjudicadas se admiten; cualquier otra tiene fuente, salidas, regla y adjudicación individual. No filtrar por código ni aceptar «sin pérdida neta» si se pierde una raíz.
6. Repetir sweep local desde el generador de main fijado, con al menos 25.000 fuentes y una semilla nueva registrada, agregando los ejes de §3, sin tocar `scripts/f5_sweep` versionado ni ampliar `added_codes`. Registrar conteos de fuentes únicas/invocaciones/eventos por separado, cero nuevos aceptados, errores internos, timeouts, no-JSON, pérdidas causales, divergencias check/run o debug/release y transiciones sin explicar. Verificar controles que efectivamente alcanzan tipos y L08 y funciones D48 exactas; no considerar válido un barrido vacuo por perfil.
7. Actualizar S4 con datos comprobados, publicar commits sin force y verificar HEAD remoto con fetch/ls-remote. Congelar el árbol de entrega y ejecutar la puerta completa en clon limpio con historia y HEAD exacto. No reutilizar la puerta de `07a6a2f` para la implementación nueva ni la puerta premerge para el árbol integrado.
8. D independiente revisa código, fidelidad, repros, diferenciales y registro completo. D' independiente, después de PASS de D, reproduce los repros y su propia puerta fría. Los nuevos defectos reproducibles vuelven al flujo de corrección correspondiente; ninguno se omite por número de ronda. Solo el coordinador integra a main con ambos PASS. Si main avanzó entretanto, merge nuevo y puerta del árbol real antes de integrar.

### Máquina y comandos de puerta

La instrucción específica del propietario, vigente desde el ciclo -23 y sus límites heredados, exige **todo el trabajo en D:**: worktree `D:/nexo-work/f5-l07b-r24`, clon limpio de puerta `D:/nexo-work/val/f5-l07b-r24-c`, `CARGO_TARGET_DIR=D:/nexo-work/target-f5-l07b-r24-c` y logs/resultados reconstruibles en `D:/nexo-work/val-f5/f5-l07b-r24-out/`. Compilación, binarios, puerta y mediciones se ejecutan allí. Configurar `TEMP`, `TMP` y `TMPDIR` en `D:/nexo-work/tmp`; ninguna copia, target ni temporal de este trabajo se crea en C:. Esta instrucción concreta prevalece sobre la ubicación general de compilación de AGENTS; no cambia los registros históricos. B/D/D' usan nombres propios de clon y target y el mismo protocolo de exclusión, sin compartir sus directorios de compilación. El único cerrojo compartido sigue en `C:/nexo-work/heavy.lock`, conforme a AGENTS; no se crea otro cerrojo en D:.

Configurar rustc 1.99.1 y cargo en PATH, `CARGO_BUILD_JOBS=4` (dentro del máximo de seis), y lanzar desde la raíz del clon:

```text
python -B scripts/heavy-lock.py run --session f5-l07b-r24-c -- sh scripts/validate.sh
```

La puerta incluye fmt, Clippy `-D warnings`, verificación de selección, todos los ejecutables debug y release con nextest `--profile default --retries 0` y las dos sondas TYPES 5/5 a 65 KiB. `validate-fast.sh` queda solo para iteración y no fundamenta ningún veredicto. El fallback es cargo test íntegro. No modificar puerta, selección, perfiles ni omisiones para pasar.

Además, verificar RD explícitamente con `python -B scripts/i07c_rd_conformidad.py --verify D:/nexo-work/target-f5-l07b-r24-c/debug/nexo.exe` y con `D:/nexo-work/target-f5-l07b-r24-c/release/nexo.exe`; self-test y snapshot; C0/auditor de spans; `python -B scripts/objetivo.py --actualizar` en el clon de evidencia. Conservar su salida sin introducir una actualización no autorizada en otro archivo de la rama. Medir `drive` y `resume_non_match` con rustc 1.99.1, perfil test con debuginfo, `/MAP` y `scripts/f5-frame-sizes.py`, usando target, ejecutable y mapa en D:. Registrar ambos marcos, suma y margen sobre 66.560 B; mínimo general +1.000 B y conservar el mínimo específico ya requerido al corte de +7.400 B. La referencia histórica es 55.720 B/+10.840 B, no una nueva medición.

Si el cerrojo está ocupado, coordinar con su dueño sin borrarlo ni matar sus procesos; dejar 60–90 s entre tomas propias. Un timeout se registra como fallo, se investiga aislado y no se reintenta silenciosamente. Solo detener PID propios. Al acabar borrar únicamente clones/artefactos reconstruibles propios, tras verificar rutas absolutas; no borrar el target compartido usado por otro carril ni logs necesarios de evidencia.

### Registro mínimo que permite revisar el resultado

Para cada ejecución: UTC, SHA de commit y árbol, padres de merge, estado limpio, rustc/cargo/nextest, variables relevantes, SHA de `validate.sh` del blob y comparación con main, comando literal, exit, recuentos por perfil, logs y su SHA-256, SHA de binarios, corpus/semilla/generador/transiciones. Para `/MAP`, registrar ejecutable y mapa exactos y método. Para un hallazgo: fuente completa, esperado derivado del ADR, obtenido y regresión que lo distingue. Para mutación: prehash, parche y restauración, además del veredicto.

Se usa la puerta completa directa: la instrucción específica heredada prohíbe `gate.sh --verify`, y este plan no lo ejecuta ni lo declara evaluado. El registro directo conserva identidad y evidencia con log/recuentos cotejables por D. Los logs son evidencia de ejecución, no firma de seguridad. Las notas versionadas contienen los comandos, hashes y resultados necesarios y una localización persistente real de los artefactos; no dependen de un archivo temporal ni de este encargo.

## 7. Fidelidad y condición de entrega

D revisa por separado `merge_base..padre_main`, la resolución del merge y `base_integrada..candidato`: así distingue novedades de main de S1–S4. Cada archivo nuevo/modificado de la solución debe estar autorizado arriba; toda excepción vuelve a A/B. Se cotejan los cuerpos de las tres rutas prohibidas y `docs/baseline/` contra sus blobs, sin hashes del checkout CRLF. Comprobar que no queda el escaneo de diagnósticos por spans, segunda ruta de evaluación, caso por texto fuente, constante para una prueba, código muerto ni test que compare candidato consigo mismo.

La entrega clasifica cada S como PASA/FALLA/NO EVALUADO/INCONCLUSO y enlaza su evidencia. Los registros históricos no se convierten en PASS del árbol final; j02 tiene demostración o distinguidor; las lagunas están adjudicadas con dueño/fecha; ningún hallazgo señalado queda sin clasificación. El estado final de los cuatro documentos distingue implementación, puerta, D, D', integración y aprobación de fase. Este plan no adelanta ninguno de esos resultados.


## Registro de C tras merge y mediciones (2026-12-07)

- **S1/S2: PASA por C; D pendiente.** El `match` contaminado conserva dos raíces exactas `not_indexable` en el repro y el gemelo J, en check/run; el positivo homogéneo llega a L08. Nextest dirigido: 39/39. La mutación inversa aislada reproduce E0103; la fuente se restauró al SHA registrado en las notas.
- **S3 j02: PASA por demostración de equivalencia.** En la máquina ArrayIntrinsic, `failed` solo se vuelve true en un error que marca tainted el mismo `call_fact`; las uniones posteriores OR-ean taint y AnalysisLimit sale antes del guard. No hay estado alcanzable que distinga el mutante.
- **S4: PASA por C.** Notas, HANDOFF, RECOVERY y Pending actualizados; 45 caracteres U+003F reparados en las notas, tablas r3–r5 declaradas históricas/retiradas por D48, SHA r8 etiquetado como histórico y tres pendientes [C] asignados al coordinador para 2026-12-12.
- **S5: merge y puerta/diferencial de C PASAN; D/D' pendientes.** Merge `5537423c08bf71daf1ead29dae20cae3cd63adfa`, padres `2472e520223d89beb519bf1bc1b1f42564b95120` y `9552ecba9847211c21ffffb64a2480a953c8b38c`; no rebase/force. Puerta limpia sobre `87d02491f5cdd9694c118dd165ed38413bb9ead9`: exit 0, debug 2.306, release 2.308, stack65 5/5 por sonda; RD 152/152 por perfil; C0 240 (+4); marcos 55.720 B y +10.840 B.
- Sweep desde `origin/main@9552ecba9847211c21ffffb64a2480a953c8b38c`, seed 20261207, `f0-0005-b-v1`: 25.006 fuentes únicas y 200.048 invocaciones, 17.079 iguales, 31.708 transiciones esperadas y cero cambios no explicados, pérdidas, divergencias o errores internos nuevos. Se anotaron cuatro fuentes contaminadas if/match con `container=int`, habilitando la regla existente `L07b-barrera`; no cambian las fuentes/salidas del sweep. 29 internal_error de elemento diferido/selector lógico son el defecto base ya adjudicado `F5-H1B-SELECTOR-ELEMENTO-DIFERIDO`.
- `i07c_span_audit.py --self-test`: INCONCLUSO por ancla auxiliar de línea 7078 obsoleta; la auditoría C0 y nombres/efectos/lowering sí pasan. La nota no lo cuenta como PASS.
- **D y D': NO EVALUADOS** al escribir este registro. D revisa ahora el commit de evidencia; D' solo tras D PASS, con reproducción y puerta fría propia. El ciclo no se integra a `main` ni aprueba fase por sí mismo.
