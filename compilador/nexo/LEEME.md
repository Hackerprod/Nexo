# El compilador de Nexo, en Nexo

Aquí se pasa el compilador de Rust a Nexo, pieza a pieza, según `docs/proposals/autoalojamiento-plan.md`. No se instala ni se
reparte: el `nexo` que se usa es el de Rust, `compilador/src`, que además es la referencia. Lo que hay aquí tiene que dar lo mismo.

| Pieza | Archivos | Referencia |
|---|---|---|
| Leer | `lex.n`, `parse.n`, `ast.n`, `diag.n` | `lex.rs`, `parse.rs`, `ast.rs`, `diag.rs` |
| Dar formato, `nexo fmt` | `fmt.n`, `contracts.n`, `naming.n` | los mismos nombres |
| Escribir el C | `ir.n`, `cgen.n`, `cgen/`, `wide.n` | `ir.rs`, `cgen.rs`, `cgen/` |

Del emisor faltan la recarga en marcha (`hot.rs`, `alive.rs`), que va con ella, y las entradas de Python y de `nexo test`, que van con sus órdenes.
Mientras el comprobador no esté aquí, el programa se lo da ya comprobado la prueba, escrito con `tests/autoalojamiento/ir.rs`, y lo lee `ir_read.n`.

`main.n` y `dump.n` son para comparar: escriben en texto todo lo que dan las piezas.

```
cargo test --release --test autoalojamiento                              # todos los programas del repositorio, y otros estropeados al azar
cargo test --release --test autoalojamiento measure -- --ignored --nocapture   # cuánto tardan los dos
```

Si cambias `src/lex.rs`, `parse.rs`, `fmt.rs`, `contracts.rs`, `naming.rs`, `ir.rs` o `cgen/`, la prueba te dice qué falta por cambiar aquí.
