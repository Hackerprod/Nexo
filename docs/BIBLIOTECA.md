# Biblioteca de Nexo, primera versión usable

Contrato entre el lenguaje, el intérprete y el generador nativo. La lista exacta de funciones está en
`src/stdlib/table.rs`; el comprobador, el intérprete y el generador leen esa misma tabla, así que añadir
una función es una fila, un cuerpo en Rust y un cuerpo en C.

## 1. Piezas

| Archivo | Contenido |
|---|---|
| `src/stdlib/table.rs` | Firma de cada función: ruta, parámetros, resultado, efectos y símbolo C |
| `src/stdlib/text.rs`, `host.rs`, `map.rs` | Cuerpos para el intérprete |
| `runtime/nexo_std.h` | Los mismos cuerpos en C, sin dependencias salvo libc y Win32 |

## 2. Cómo se usa desde Nexo

- Módulos con `use`: `std.console`, `std.fs`, `std.cli`, `std.parse`, `std.text`, `std.app`.
- Métodos sin `use`: los de `String`, `Array<T>` y `Map<K,V>`. Los que modifican piden `edit x.M(...)`.
- `List<T>` es otro nombre de `Array<T>` dinámico en esta versión; son el mismo tipo.
- `Map<K,V>` admite claves I64, Bool y String. Conserva el orden de inserción: cambiar un valor no mueve
  la clave; borrarla y volver a ponerla la lleva al final. Dos mapas son iguales si tienen los mismos
  pares, en cualquier orden. Se imprime `{a: 1, b: 2}`.
- `String` es UTF-8 válido siempre. Se copia al asignar, como hoy `Array`.

## 3. Errores

El error es un I64, como ya fijaba F0-0004. `app.Error` es un alias de I64. Los de la biblioteca son
negativos; un programa usa positivos para los suyos. `app.Describe(e)` da el texto.

| Código | Significado |
|---:|---|
| -9000 | Entorno simulado sin respuesta |
| -9001 / -9002 | Falla la lectura / la escritura de la consola |
| -9101 / -9102 | Número mal escrito / fuera de rango |
| -9110 / -9111 | Corte de texto fuera de rango / en medio de un carácter |
| -9120 | Los bytes no son UTF-8 válido |
| -9201 | No existe |
| -9202 | Sin permiso |
| -9203 | Ya existe |
| -9204 / -9205 | Es una carpeta / no es una carpeta |
| -9206 | Ruta no válida (vacía o con un carácter NUL) |
| -9207 | Disco lleno |
| -9208 | La carpeta no está vacía |
| -9209 | Otro programa lo está usando |
| -9299 | Otro error de archivo |
| -9301 | Falta un argumento |

Si `Main` devuelve `Err(e)`, el programa escribe en la salida de errores
`error -9201: no existe el archivo o la carpeta: ventas.txt` y termina con código 1. La ruta sale solo si
el último fallo de archivo tiene ese mismo código. Un fallo del lenguaje (índice, división por cero)
termina también con 1.

## 4. Conducta que deben compartir intérprete y nativo

- `ReadLine` quita un LF o CRLF final, vacía antes la salida pendiente y da `None` al acabar la entrada.
- `ReadText` quita la marca BOM inicial y no toca los saltos de línea. `WriteText` escribe los bytes tal cual.
- `Lines` corta por LF o CRLF; un salto final no crea una línea vacía.
- `ListDir` da solo nombres, ordenados por bytes, sin `.` ni `..`.
- `Trim`, `Words`: espacio en blanco Unicode, la misma lista que `char::is_whitespace` de Rust.
- `ToUpper` y `ToLower`: ASCII, Latin-1, Latin Extended-A, griego y cirílico básicos; uno a uno.
- Los índices de texto son bytes; `PadStart` y `PadEnd` cuentan escalares.
- Cada función de `fs` abre y cierra dentro de la llamada, también cuando falla.
- En Windows, rutas, argumentos y consola van por las funciones UTF-16 (`...W`).

## 5. Interfaz del intérprete

`stdlib::call(id, &args, &mut Host) -> Datum`. `Datum` es un valor simple (Unit, Bool, Int, Text, List,
Opt, Res) y `Text` es `Rc<String>`, para no copiar al cruzar. Un parámetro `edit` vuelve en
`Reply.edited`. Las operaciones de `Array` y `Map` llevan elementos de cualquier tipo, así que el
intérprete las aplica sobre sus propios valores; `map.rs` da el mapa ordenado genérico.

Propuesta para la representación interna: una sola operación nueva, `Intrinsic::Lib(LibId)`, y
`Value::Text(Rc<String>)`. El intérprete resuelve `Lib` en `src/interp/library.rs`.

## 6. Interfaz C

Tipos: `NxText {char *p; int64_t n, c;}` (`c == 0`: literal estático, no se libera; `NX_LIT("...")`),
y listas `{E *p; int64_t n, c;}`. Ayudas por tipo con los nombres del prototipo: `copy_T`, `drop_T`,
`eq_T`, `print_T`, y además `hash_T` para las claves de `Map`.

| En la firma Nexo | En C |
|---|---|
| `view` I64, Bool | por valor |
| `view` otro tipo | `const T *` |
| `edit` | `T *` |
| `move` | por valor; la función se queda con él |
| resultado simple | valor de retorno, propietario |
| `Option<T>` | `bool f(..., T *out)` |
| `Result<T, I64>` | `int64_t f(..., T *out)`; 0 es Ok, otro valor es el código. Con `()` no hay `out` |
| `Result<Option<T>, I64>` | `int64_t f(..., bool *some, T *out)` |

`out` solo se escribe si hay valor. `nx_std_start(argc, argv)` va al principio de `main` y
`nx_std_finish(code)` al final: vacía la salida y escribe el error de `Main`.

`NX_LIST(N, E)` y `NX_MAP(N, K, V)` generan el tipo y sus funciones para cada instancia.
`nexo_std.h` ya define `NxList_Text` y `NxList_I64`, que son los que usan sus propias funciones.

## 7. Fuera de esta versión

Red, concurrencia, archivos abiertos como recurso (`File`), bytes sin formato, fechas y números decimales
en la biblioteca. `File` entra cuando el lenguaje admita un recurso real; mientras, `ReadText`,
`ReadLines`, `WriteText` y `AppendText` cubren leer y escribir con cierre garantizado.
