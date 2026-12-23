# Núcleo nuevo de Nexo

`compilador/` es el compilador e intérprete que se usa. El crate de la raíz es el prototipo F0: se conserva
como referencia y no se toca.

```
fuente .n -> lex -> parse (AST) -> check (nombres, tipos, monomorfización, bajada) -> IR -> own (propiedad)
                                                                                      |-> interp  (nexo run)
                                                                                      |-> cgen    (nexo build)
```

| Archivo | Qué hace | Quién lo lleva |
|---|---|---|
| `src/ir.rs` | La IR y sus reglas. Es el contrato entre las partes | lenguaje |
| `src/lex.rs`, `parse.rs`, `check*.rs`, `own.rs`, `interp.rs` | Lenguaje e intérprete | lenguaje |
| `src/cgen.rs`, `rt/nx_core.h`, orden `build` | IR a ejecutable; memoria, String y Array en C | nativo |
| `std/*.n`, `src/rt.rs`, `rt/nx_std.h` | Biblioteca, y sus funciones externas en Rust y en C | biblioteca |

## Biblioteca

Se escribe en Nexo, en `std/<modulo>.n`, y va dentro del binario. Lo que no se pueda escribir en Nexo se declara
sin cuerpo:

```nexo
@extern("text_byte_len") pub fn ByteLen(s: view String) -> I64;
extend String {
    @extern("text_trim") pub fn Trim(self: view) -> String;
}
```

Cada función externa se implementa en `src/rt.rs` (intérprete) y en `rt/nx_std.h` como `nx_text_byte_len` (nativo).

- Escalares por valor. `view` de un tipo compuesto: puntero de lectura. `edit`: puntero mutable. `move` o resultado:
  valor propio de quien lo recibe.
- Las externas no son genéricas. Lo genérico (Map, List, ordenación) se escribe en Nexo.
- `Array<T>` ya es dinámico. `Len`, `Push`, `Pop`, `JoinArrays`, `==`, `<`, `HashOf` y el formato son del lenguaje.

## Hash estructural

FNV-1a de 64 bits sobre estos bytes y, al final, una mezcla `h ^= h >> 32; h *= 0x9E3779B97F4A7C15; h ^= h >> 29`:
enteros y Bool, 8 bytes en orden little-endian con extensión de signo; decimales, los 8 bytes de su F64 (-0 cuenta
como 0); String, sus bytes y luego 0xFF; Array, su longitud y sus elementos; Struct, sus campos; Enum, su etiqueta
como entero y su payload; Unit, nada.

## Formato

Bool `true`/`false`; Unit `()`; String tal cual, y entre comillas con escapes si está dentro de otro valor; Array
`[1, 2]`; struct `Punto(x: 1, y: 2)`; enum `Some(3)`, `None`, `Lectura.Dato(3)`; decimales, la forma más corta que
vuelve al mismo valor, siempre con punto (`1.0`, `0.1`).

## Salida del programa

`Main` devuelve `()` u `Ok(())`: código 0. `Err(e)`: `error: <formato de e>` en la salida de errores y código 1.
Un fallo: `fallo: <mensaje> en <archivo>:<línea>:<columna>` y código 101.
