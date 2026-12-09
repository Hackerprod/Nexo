# F5-L07b: simplificar la taint de intrínsecas

## Causa raíz demostrada

En `src/check/types.rs:11317-11402`, `resume_array_intrinsic` registra el diagnóstico raíz del operando, marca `state.failed`/`call_fact.tainted` y devuelve `Type::Tainted` en vez de terminar la llamada con su tipo de resultado. En la llamada normal, la firma del callee conserva el resultado aun si falla un argumento. La llamada intrínseca, en cambio, usa reglas especiales: el resultado tainted se consume según el contexto y puede producir o suprimir un diagnóstico derivado.

La marca sintáctica dedicada vive en `Fact.inside_array_intrinsic_operand` (`:2814`) y se copia a `MatchProgress.array_intrinsic_operand` (`:2472`). Hay seis escrituras: inicialización (`:3689`), activación al entrar a la intrínseca (`:10710`) y cuatro limpiezas por closure/condición/sentencia/brazo (`:10791, :10997, :12784, :16659`). A ellas se suman la herencia en `child_fact` (`:3748, :3762`) y la captura/decisión de `match` (`:11201, :16644-16646`). Se borrarían esas seis escrituras, la copia heredada, el campo/captura de `MatchProgress` y la conversión especial al cerrar `match`; `tainted` global no es parte de esa cuenta.

El corto circuito explícito está en `:11393`: `state.failed || call_fact.tainted => Type::Tainted`. El evaluador de resultados dependientes de argumentos vuelve a abortar ante `Tainted` en `array_intrinsic_element` y `check_f5_array_intrinsic` (`:17328-17469`). Esto explica por qué mover una limpieza solo desplaza el hueco entre `match`, condiciones, bloques y operadores.

La sonda temporal compilada en el clon, aplicada al repro `JoinArrays(a,[1+true])+1`, observó `failed=false`, valores `[Some(Array(I64)), Some(Tainted)]` y tipos de expresión `[Some(Array(I64)), Some(Tainted)]`: parte de los errores no llega como `Err`; llega como tipo tainted en el flujo normal. Por tanto, cambiar solo la rama `state.failed` no resuelve la familia.

## Opciones

**A — parche local de r15.** Corregir la propagación que da E0103 a una llamada fallida como operando izquierdo aritmético; agregar regresión del CEX `d06` y corregir la discrepancia de taint anidada; resolver los distinguidores `u06/u12` con regresiones. El costo inicial es menor, pero conserva las limpiezas por contexto y el mecanismo que produjo 15 rondas de huecos nuevos.

**B — resultado tipado.** Evaluar/diagnosticar todos los argumentos y completar el resultado como hace una llamada con firma: `Push -> Unit`; `Pop -> Option<T>`; `JoinArrays -> Array<T>`; `Len -> I64`. El tipo genérico `T` debe venir de tipos parciales recuperables del argumento y/o del contexto esperado; no puede ser `Tainted`. Con ello podrían desaparecer `inside_array_intrinsic_operand`, `array_intrinsic_operand`, las cuatro limpiezas y la traducción especial de `match`; `tainted` global y `call_fact` siguen teniendo otros consumidores y no se deben borrar sin una búsqueda independiente.

## Evidencia y límites de esta propuesta

- Clon limpio en D fijado a `fb2998130bf774f944e5efcff7ac85d9f2ed9842`; árbol del producto intacto. `f0005_l07b`: **53/53** con nextest `--profile default`; `pending_f5`: **8/8** con el mismo perfil.
- Baseline en el ejecutable de `fb29981`, perfil F5, `check` y `run`: ambos verbos dan los mismos códigos/spans. `JoinArrays(...)+1` y `Pop(...)+1`: `NX-E0103 + NX-E0102`; CEX `d06`: dos `NX-E0102`; laguna `Push(edit p,Len(Pop(edit a[1+true])))`: dos `NX-E0102`; controles de raíz y condición: dos `NX-E0102`.
- Prototipo semántico B en rama separada `f5-l07b-taint-proto`, commit `de69ff9` (solo para revisión): `JoinArrays(...)+1` cambia el E0103 a un E0102 adicional en la llamada, así que no iguala el gemelo; `Pop(...)+1` conserva E0103+E0102; el CEX `d06` conserva códigos pero mueve el primario derivado de `48:107` a `52:106`; la laguna exacta mantiene los dos E0102. CEX u06 de artefactos D (`JoinArrays([1],a[((1+true))])+1`) pasa de E0103+E0102 a E0102+E0102; CEX u12 (`let t=1+true; ... Push(edit a,Push(edit a,true));`) agrega un tercer E0102.
- `gen_np` r15, semillas 31–33, 1.000 programas por semilla, check/run debug contra baseline: **3.000 programas, 0 diferencias y 0 internal/timeout**. `f5_sweep` r15 (semilla `20261509`, 6.000; baseline y B en debug/release): **5.971 iguales**, 58 cambios correcto→distinto sin explicar, 58 divergencias debug/release, 0 internal_error nuevo y 0 pérdida neta. Los ceros de `gen_np` no cubren los CEX dirigidos.
- Suites en B con `--profile default`: `pending_f5` **8/8**. `f0005_l07b` se detuvo por fallos: **28 pasaron, 4 fallaron, 21 no se ejecutaron**; fallan `contaminated_match_operands_keep_only_their_root_array_diagnostics`, `failed_nonfinal_match_arms_keep_taint_across_array_intrinsic_joins`, `failed_match_in_array_intrinsic_place_indexes_matches_function_twins_exactly` y `array_intrinsic_taint_matrix_matches_fixed_f1_expectations`. Baseline `f0005_l07b` fue 53/53. Estos son resultados experimentales, no PASS de D/D'.

## Recomendación

Recomiendo B como dirección de raíz, porque 15 rondas muestran que el filtro contextual sigue abriendo huecos. El prototipo actual no se adopta: cambia diagnósticos y falla cuatro regresiones. El coordinador debería decidir si reabre diseño para especificar recuperación de `T` y su contrato de diagnóstico antes de otra implementación; A es la salida acotada si se decide priorizar cerrar solo los defectos reproducidos. No borrar la maquinaria hasta tener un prototipo que iguale los gemelos, las suites y barridos sin cambios no explicados.
