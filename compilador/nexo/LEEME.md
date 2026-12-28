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

Del emisor faltan la recarga en marcha (`hot.rs`, `alive.rs`), que va con ella, y las entradas de Python y de `nexo test`, que van con sus órdenes.
Del comprobador faltan `nexo.lock` y las rutas con `\` de Windows, que van con las órdenes, como los costes, la confianza y la caché.
`ir_read.n` y `ir_write.n` leen y escriben un programa ya comprobado, para comparar cada mitad por separado.

`eval.n` no es una copia del intérprete de Rust: guarda los valores en palabras, y no como un árbol.

**Se compila a sí mismo**, desde el texto hasta el C: `main.n compilar nexo/main.n`. La prueba `it_compiles_itself` lo hace tres veces, y otra con `nexo run`.

`main.n` y `dump.n` son para comparar: escriben en texto todo lo que dan las piezas.

```
cargo test --release --test autoalojamiento                              # todos los programas del repositorio, y otros estropeados al azar
cargo test --release --test autoalojamiento measure -- --ignored --nocapture   # cuánto tardan los dos
```

Si cambias en `src` algo de la tabla, la prueba te dice qué falta por cambiar aquí.
