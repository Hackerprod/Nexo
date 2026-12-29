# El compilador de Nexo, en Nexo

Aquí se pasa el compilador de Rust a Nexo, pieza a pieza, según `docs/proposals/autoalojamiento-plan.md`. No se instala ni se
reparte: el `nexo` que se usa es el de Rust, `compilador/src`, que además es la referencia. Lo que hay aquí tiene que dar lo mismo.

| Pieza | Archivos | Referencia |
|---|---|---|
| Leer | `lex.n`, `parse.n`, `ast.n`, `diag.n` | `lex.rs`, `parse.rs`, `ast.rs`, `diag.rs` |
| Dar formato, `nexo fmt` | `fmt.n`, `contracts.n`, `naming.n` | los mismos nombres |
| Comprobar y bajar a la IR | `check.n`, `check/`, `types.n`, `project.n`, `toml.n` | `check.rs`, `types.rs`, `lower.rs`, `lower/`, los pases (`loans.rs`, `split.rs`, `frames.rs`, `hooks.rs`, `dynamic.rs`, `derive.rs`…), `package.rs`, `toml.rs` |
| Calcular las constantes | `eval.n`, `constants.n` | la parte de `interp.rs` que se usa al compilar, `constants.rs` |
| Escribir el C | `ir.n`, `cgen.n`, `cgen/`, `wide.n` | `ir.rs`, `cgen.rs`, `cgen/` |
| Ejecutar sin construir | `vm.n`, `vm/`, `../std/raw.n`, `../rt/nx_vm.h` | `interp.rs`, `tasks.rs`, `rt.rs`, `net.rs`, `process.rs`: aquí no hay copia, sino otro diseño |
| Recargar en marcha | `hot.n`, `hot/`, `vm/turn.n`, `vm/alive.n`, `cgen/hot.n`, `cgen/alive.n` | `hot.rs`, `vivo.rs`, `morph.rs`, `cgen/hot.rs`, `cgen/alive.rs`; lo de `vm/` es otro diseño |
| Construir | `toolchain.n`, `cache.n`, `sha.n`, `runtime.n` | `toolchain.rs`, `cache.rs` |
| Las órdenes | `orders.n`, `orders/`, `lock.n`, `docs.n`, `examples.n`, `rename.n`, `python.n`, `times.n`, `check/cost.n`, `check/trust.n` | `main.rs`, `package.rs`, `docs.rs`, `doc.rs`, `testing.rs`, `rename.rs`, `python.rs`, `times.rs`, `cost.rs`, `trust.rs` |
| La consola, `nexo repl` | `repl.n`, `session.n`, `check/lower/cells.n`, `vm/keep.n` | `repl.rs`, `lower/session.rs`: otro diseño |

`main.n` es el mismo `nexo` de siempre, con las mismas órdenes. Solo falta `nexo fmt --migrate`, que adapta programas viejos y no se va a pasar.
`ir_read.n` y `ir_write.n` leen y escriben un programa ya comprobado, para comparar cada mitad por separado.

`eval.n` no es una copia del intérprete de Rust: guarda los valores en palabras, y no como un árbol.

**El intérprete no es el de Rust pasado a Nexo.** Guarda cada valor igual que un ejecutable, con el mismo tamaño y en el mismo orden, y
llama al mismo runtime en C para los textos, los archivos, la red, las tareas y los hilos: esa parte ya no está escrita dos veces.

- `vm/flat.n` convierte la IR en instrucciones planas, con los sitios ya calculados; `vm/run.n` las ejecuta; `vm/shape.n` copia, compara,
  resume y escribe un valor según su tipo.
- Una llamada es un trozo de la pila del programa, que no es la del intérprete. El de un generador o el de una función `async` está
  aparte, y delante lleva lo que el runtime sabe de un trabajo (`nx_future`).
- Cada hilo del programa es un hilo con su propio `Run`; el programa, las instrucciones y las formas se comparten sin cambiarlos.
- `std/raw.n` es memoria por su dirección. Para los demás programas no existe: hay que construir con `NEXO_INTERNO=1`, y `nexo check --trust`
  la cuenta como código en que se confía.
- `rt/nx_vm.h` llama por su nombre a todo lo que `std/` declara con `@extern`. Esa lista la escribe la prueba
  `what_is_outside_is_up_to_date` con `NEXO_ESCRIBE=1`, y falla si se queda vieja.

**Cómo recarga `nexo run`.** Un cambio se comprueba y se convierte en instrucciones aparte, mientras el programa sigue.

- Para avisar a un hilo se le pone a cero el límite de la pila, que cada llamada ya mira: los bucles que solo calculan no pagan nada.
- Un cambio de funciones no para a nadie: cada hilo lo toma en su siguiente llamada, vuelta de bucle o espera, y lo que estaba a medias sigue con lo suyo.
- Un cambio de tipos (`vm/alive.n`) para todos los hilos justo antes de una llamada, recorre sus variables, tareas y constantes, hace los valores
  nuevos aparte y solo los pone si todos han salido bien. Si alguien tiene prestado uno de esos valores, sigue el programa de antes y se vuelve a intentar.
- Quien llama a una función que solo calcula no para hasta que vuelve: le ha prestado algo.

**Cómo va la consola.** Lo escrito es un programa que crece: todas las entradas son un solo cuerpo, con una pausa detrás de cada una.

- Las variables están al principio de la primera llamada, siempre en el mismo sitio. Cada entrada se compila con todas las de antes y sigue desde
  su pausa, así que lo de antes no se ejecuta otra vez.
- El programa nuevo sustituye al anterior, y la memoria no crece con cada línea. Un generador que sigue vivo sabe qué código es el suyo: mientras
  haya uno, el programa nuevo se añade detrás.
- Si una entrada falla, se pierden las variables que movió o dejó a medias, y lo demás sigue como estaba. Si falla mientras hay tareas en otros
  hilos, la consola acaba: esos hilos siguen con lo que la entrada les prestó.

**Se compila a sí mismo**, desde el texto hasta el C: `nexo comparar compilar nexo/main.n`. La prueba `it_compiles_itself` lo hace tres veces, y otra con `nexo run`.

```
NEXO_INTERNO=1 nexo build --no-hot nexo/main.n -o nexo-nuevo      # se construye con el de Rust, o con él mismo
NEXO_STD=std NEXO_RT=rt ./nexo-nuevo run programa.n                # todavía no lleva dentro la biblioteca ni el runtime
```

Lo de `compare.n` y `dump.n`, con `nexo comparar`, es para comparar: escriben en texto todo lo que dan las piezas.

```
cargo test --release --test autoalojamiento                              # todos los programas del repositorio, y otros estropeados al azar
cargo test --release --test autoalojamiento measure -- --ignored --nocapture   # cuánto tardan los dos
NEXO_EN_NEXO=/ruta/al/compilador cargo test --release --test recarga --test tipos   # las pruebas de recarga, con este en lugar del de Rust
```

Si cambias en `src` algo de la tabla, la prueba te dice qué falta por cambiar aquí.
