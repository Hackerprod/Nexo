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
- Baseline en el ejecutable de ese commit, perfil F5, `check` y `run`: los seis repros/control dan los mismos códigos y spans en ambos verbos. `JoinArrays(...)+1` = `NX-E0103 + NX-E0102`; `Pop(...)+1` = `NX-E0103 + NX-E0102`; CEX `d06` = dos `NX-E0102`; laguna `Push(edit p,Len(Pop(edit a[1+true])))` = un `NX-E0102`; control anidado `a[true]` = dos `NX-E0102`; control `if Len(JoinArrays(a,a[true]))` = dos `NX-E0102`. No son resultados de B.
- La matriz de r15 encontró 90/1.080 combinaciones con E0103; solo llamada fallida a la izquierda de `+ - * / %`, sin variable intermedia. El mutante `d06` tiene CEX reproducible y sobrevivió las suites completas debug; `u06/u12` difieren en 428/80 programas del barrido de 11.041, pero sus pruebas de suite quedaron NO EVALUADAS. D' reporta 90 fallos en su matriz y deja sin medir los barridos de 20.000 y `f5_sweep` de r15.
- **B no tiene aún prototipo semántico ni barrido medido.** La sonda anterior solo midió valores intermedios del código actual. No se atribuye a B la suite actual ni los resultados del generador. Antes de decidir B como implementación, su prototipo debe ejecutar los cuatro repros (incluido el distinguidor exacto de `u06/u12` de los artefactos D), `gen_np`/barridos r15, `f0005_l07b` y `pending_f5`, y comparar diagnósticos byte a byte con el gemelo de función.

## Recomendación

Recomiendo investigar B como solución de raíz: el control con función de usuario apunta a que el resultado tipado elimina la dependencia del contexto sintáctico. Pero la evidencia disponible no demuestra que se pueda reconstruir `T` con operandos fallidos; en particular, el tipo de Pop/JoinArrays depende de estructura genérica de argumentos. No aprobaría eliminar la maquinaria hasta que el prototipo anterior pase los casos y barridos. Si no reconstruye `T` sin cascadas ni diferencias en programas aceptados, elegir A y conservar explícitamente el alcance pendiente.
