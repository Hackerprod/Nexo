# Núcleo nuevo de Nexo

`compilador/` es el compilador e intérprete que se usa. El crate de la raíz es el prototipo F0: se conserva
como referencia y no se toca.

```
fuente .n -> lex -> parse (AST) -> check + lower (nombres, tipos, monomorfización) -> IR
             IR -> own (propiedad y contratos) -> hooks -> constants -> interp  (nexo run)
                                                                     -> cgen    (nexo build)
```

| Archivo | Qué hace | Quién lo lleva |
|---|---|---|
| `src/ir.rs` | La IR y sus reglas. Es el contrato entre las partes | lenguaje |
| `src/lex.rs`, `parse.rs`, `check.rs`, `lower.rs` y `lower/`, `own.rs`, `interp.rs` | Lenguaje e intérprete | lenguaje |
| `src/derive.rs`, `hooks.rs`, `constants.rs` | `@derive`, comportamiento propio de un tipo, constantes | lenguaje |
| `src/fmt.rs`, `naming.rs` | `nexo fmt` y la convención de nombres | herramientas |
| `src/lsp.rs` y `lsp/`, `json.rs`, `notes.rs`, `lower/soft.rs`, `editor/` | `nexo lsp` y la extensión de VS Code | herramientas |
| `src/repl.rs`, `session.rs`, `lower/session.rs` | `nexo repl`: el texto y las órdenes; la sesión; su cuerpo en IR | herramientas |
| `src/testing.rs`, `doc.rs`, `std/test.n` | `nexo test` y los ejemplos de la documentación | herramientas |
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

## Librerías de C

En un `unsafe mod`, `@extern` nombra una función de C y no una de la biblioteca. `src/foreign.rs` decide qué puede cruzar
(tabla en `GUIA.md`), y cada uso queda en `Program::foreign` con tipos concretos; la llamada es `Inst::CallC`.
`src/cgen/foreign.rs` convierte los argumentos y escribe, por cada closure, la función de C que la llama. Un puntero de C
es `TyDef::Handle`: con `close` es un recurso, y al cerrarse libera las closures que C se guardó con él. El intérprete no
llega a C: `nexo run` compila y ejecuta.

## Formateador

`fmt.rs` no imprime el árbol. `parse_marked` apunta, además del árbol, qué papel tiene cada token que el texto no
aclara (`Mark`: `<` de tipos o de comparar, dónde acaba una sentencia sin `;`…), y el formateador recorre los tokens
con esas marcas. Quien añada sintaxis al analizador pone ahí sus marcas; `tests/formato.rs` lo comprueba con todos los
programas del repositorio. Antes de dar un resultado lo vuelve a leer: si el árbol, los tokens o los comentarios no
son los mismos, no escribe nada.

La norma es F0-D15 §5. Para lo que llegó después se decidió:

- Campos, variantes, brazos y miembros van uno por línea; campos con `;`, variantes y brazos con `,` menos el último.
- Un cuerpo de closure, o un `match` con valor, se sangra desde la línea en que empieza.
- Un comentario dentro de una lista la parte: los corchetes o paréntesis van en su línea y cada salto es el del
  comentario. Fuera de una lista, lo que sigue al comentario lleva una sangría más.
- Un comentario ante un `;` o una `,` pasa detrás.
- Se quedan los paréntesis escritos, también en `else (if …)`; `else if …` sin ellos es igual de bueno. No se quitan
  pares repetidos, aunque §5.1 deje uno solo tras `else`.
- Las declaraciones de una línea seguidas no se separan. Dentro de un bloque se conserva una línea vacía escrita.
- Los huecos `{…}` de un texto son parte del literal y no se tocan.
- Nombres: `n: I64` en `<…>` es un valor y va en `camelCase`; una función `@extern` privada se llama como quiera,
  porque suele acompañar a la pública; un patrón con mayúscula puede ser una variante, así que no se juzga.

## Editor

Los errores salen de `check::compile_open`: es el mismo camino que `nexo check`, con los textos abiertos en vez de los
del disco. Cada uno lleva en `data` el JSON de `nexo check --json`, y una prueba compara los dos en todos los programas.

Lo demás sale de `check::study`, que mira el programa sin parar en los errores y apunta en `Notes` a qué se refiere cada
nombre y de qué tipo es cada expresión. Tiene `Checker::notes`; sin él, todo va por el camino de siempre.

- **Leer:** `lex_soft` y `parse_soft` dan por escrito lo que falta y saltan lo que no se entiende, sentencia a sentencia.
- **Tipos:** uno que no se entiende vale por cualquiera (`NEVER`). Una declaración que no deja seguir se quita y se empieza
  otra vez sin ella.
- **Cuerpos:** tras un error, `lower/soft.rs` mira lo que quedó sin mirar. Esa función no se ejecuta ni se comprueba más.
- **Variables a la vista:** por cómo está escrito el archivo (`lsp/scope.rs`), así que se saben aunque falte su tipo.
- **Posiciones:** el protocolo cuenta en UTF-16 y el compilador en bytes; solo `lsp/text.rs` pasa de unas a otras.
- **La biblioteca** va dentro del binario. Para abrirla se copia a la carpeta de caché del usuario, `nexo-std`.
- **Contratos:** se separa lo que la función promete, y si está comprobado o es una suposición sobre código de C, de lo que
  hace hoy, que sale de `own::explain`, como `:effects`.
- No se proponen arreglos automáticos: P09 pide que no debiliten un contrato, y harían falta sus propias pruebas.
- La extensión no usa ningún paquete de npm. `editor/nexo.vsix` lo escribe `tests/editor.rs` con `NEXO_VSIX=escribir`.

## Pruebas de los programas

El roadmap (§3 «Documentación ejecutable», §6.7 `std.test`, F2) pide aserciones, fixtures, ejemplos, negativos de
compilación, aislamiento y salida estructurada, y que no haya red si no se pide. No dice cómo se escribe una prueba.
Se decidió lo que no añade sintaxis:

- Es prueba la función de módulo llamada `Test` y luego mayúscula o número, sin parámetros, que devuelve `()` o
  `Result<(), E>`. `check::compile_tests` las busca. Una que solo falla en la firma da un aviso: si no, nadie sabría que
  no se ejecuta.
- `@test(fails: …, timeout: …, memory: …)` es opcional y solo añade opciones a esa función; no marca nada por sí solo, y
  sin opciones es un error. Va con nombres, como los argumentos, y los de los límites son los de la orden. `fails` pide un
  texto porque «falla» a secas daría por buena una errata; colgarse o cerrarse de golpe nunca cuenta. El
  analizador mira la forma y `check_specs`, en cualquier orden, que la función pueda ser una prueba.
- Un proceso por prueba, en serie: comparten la carpeta de trabajo y a la vez se podrían pisar. `testing::case` es la orden
  interna `test-caso`, que vuelve a compilar el programa y empieza por esa función. Con librerías de C se hace un solo
  ejecutable con todas las entradas, y `NEXO_TEST` elige.
- El resultado se lee de lo que el proceso ya da: código 0, 1 o 101 y su última línea en la salida de errores. Por eso
  vale igual para los dos motores.
- Un fallo dentro de `std/test.n` se señala en quien la llamó, también con `nexo run` y en nativo (`nx_caller`).
- Un módulo se prueba desde el programa que lo carga, y una sola vez aunque lo carguen varios.
- Un ejemplo de la documentación ocupa en `Example::source` las mismas líneas y columnas que en su archivo, y así los
  errores señalan el sitio bueno sin traducir nada. Una palabra desconocida en la valla es un fallo, no se ignora.

## Consola

El contrato es D10 (roadmap, «REPL») y T23. La idea es que no haya reglas nuevas:

- **Una entrada es un módulo** (`Module::cell`) cuyo padre es la entrada anterior. Ve todo lo suyo y puede taparlo. Lo
  viejo no ve lo nuevo (`Checker::later`), así que sigue con su versión de cada función, tipo, trait y método.
- **Las sentencias de todas las entradas son un solo cuerpo**, que se vuelve a comprobar entero cada vez. Por eso un
  `move`, un préstamo o una variable tapada cuentan igual que en un archivo. Cada entrada acaba en una pausa,
  `Yield(Unit)`, y se ejecuta solo desde la última: nada se repite. Al salir se ejecuta el final del cuerpo, que cierra
  todo en orden inverso.
- **Un valor vive en un hueco que no se mueve** (`interp::Slots`), y el local de cada programa apunta a él. Un
  generador vivo cambia su número de función al del programa nuevo.
- **Si una entrada falla**, sus sentencias se quitan del cuerpo y sus declaraciones se quedan. Se mira qué variables
  anteriores quedaron vacías o a medias: esas se marcan como perdidas (`Said::lost`), y se cierran los recursos que ya
  no tiene nadie. Las demás siguen. Como con `nexo run`, tras un fallo no se llama a los `Close` escritos a mano de lo
  que se pierde. `?` sí suelta lo de su entrada en orden.
- **Un valor vivo no cambia de forma.** `impl Resource` va en la entrada que declara el tipo, y antes de ejecutar se
  compara la forma de cada variable (`session::shape`): si cambiaría, la entrada se rechaza.

Lo que el contrato no decía y se decidió: una función ya escrita no adopta la versión nueva de otra, y la consola lo
avisa; todo valor se enseña, aunque su tipo no tenga `Format`; `()` y `Ok(())` no se enseñan; un `Result<(), E>` con
error se cuenta como si llevara `?`; `:cost` dice sitios comprobados en el código y no inventa cantidades. Con llaves
abiertas se sigue leyendo aunque ya haya un error, para que el resto de una función pegada no se ejecute suelto.

`tests/consola.rs` escribe los programas del repositorio sentencia a sentencia y compara con `nexo run`.
`tests/consola/*.txt` son sesiones tal como se ven.

## Closures, generadores y recursos

- **Closure:** cada literal es un tipo propio, `TyDef::Closure`, con sus capturas en línea. `copy` y `move` guardan
  el valor; `view` y `edit`, un puntero al local de fuera. Se crea con `MakeClosure` y se llama con `Call`: el entorno
  va como primer parámetro por referencia. No hay llamada indirecta. Una closure con punteros no puede salir del
  ámbito donde se creó; lo garantiza el comprobador.
- **Generador:** `gen fn` es una `Func` con `generator: Some(item)`. `MakeGen` crea su marco con los parámetros;
  `Next` lo reanuda y da `Option<item>`; `Yield` lo suspende. `Drop` de un marco a medias suelta los locales que
  sigan vivos (los demás están vacíos), así que no hace falta saber dónde se paró.
- **Recurso:** `TyDef::Resource("MockResource")` no se copia. Se crea con `CallExt("mock_open")` y su destructor
  corre en `Drop`, en orden inverso al de creación dentro de cada ámbito. Los eventos salen por la salida de
  errores, con el formato del prototipo: `mock-resource:open:<número desde 0>:<etiqueta>`, `inspect`, `close`.

## Traits

- `conforms` responde si un tipo cumple un trait: por un `impl`, por una cota del genérico o porque el lenguaje lo da.
  Un tipo asociado sin resolver es `Ty::Assoc`, y `subst` lo resuelve en cuanto se sabe el tipo.
- Un genérico se comprueba una vez con sus cotas. Qué método llama se decide ahí y se guarda en `chosen`: al
  especializarlo no puede cambiar porque el tipo concreto tenga otro con el mismo nombre.
- `Close`, `Equals`, `Compare`, `Hash` y `Format` propios: la bajada escribe siempre la instrucción estructural (`Drop`,
  `Eq`…), y `hooks.rs` la cambia por una llamada donde el tipo, o algo de dentro, lo define. Los motores no saben de traits.
- Un tipo con `Close` lleva la marca `close` en su `TyDef`: guarda si sigue vivo, y así se cierra una sola vez.

## Contratos y constantes

`own.rs` resume qué hace cada función (reserva, E/S, espera) siguiendo sus llamadas, y comprueba cada `with`, cada guarda
y cada constante contra ese resumen. El código que solo prepara un fallo no cuenta. `constants.rs` ejecuta cada
constante con el intérprete, con un máximo de pasos, llamadas y memoria, y deja su valor como literal.

## Pruebas

| Archivo | Qué comprueba |
|---|---|
| `tests/contrato.rs` | Cada regla de `CONTRATO.md`, con los programas de `contrato/` |
| `tests/compatibilidad.rs` | Lo que una versión publicada aceptaba sigue dando lo mismo |
| `tests/pruebas.rs` | `nexo test`: qué encuentra, qué dice y cómo aísla |
| `tests/consola.rs` | La consola da lo mismo que `nexo run`, y las sesiones de `tests/consola/` y de la guía |
| `tests/editor.rs` | `nexo lsp`, con un editor de mentira y programas a medio escribir; y el paquete de la extensión |
| `tests/fuzz.rs` | Programas al azar y programas estropeados, en los dos motores. `NEXO_FUZZ=5000` para más |
| `tests/comparar.rs`, `errores.rs`, `guia.rs` | Los dos motores, los mensajes y la guía |

## Hash estructural

FNV-1a de 64 bits sobre estos bytes y, al final, una mezcla `h ^= h >> 32; h *= 0x9E3779B97F4A7C15; h ^= h >> 29`:
enteros y Bool, 8 bytes en orden little-endian con extensión de signo; decimales, los 8 bytes de su F64 (-0 cuenta
como 0); String, sus bytes y luego 0xFF; Array, su longitud y sus elementos; Struct, sus campos; Enum, su etiqueta
como entero y su payload; Unit, nada.

## Formato

Bool `true`/`false`; Unit `()`; String tal cual, sin comillas, también dentro de otro valor; Array
`[1, 2]`; struct `Punto(x: 1, y: 2)`; enum `Some(3)`, `None`, `Lectura.Dato(3)`; decimales, la forma más corta que
vuelve al mismo valor, siempre con punto (`1.0`, `0.1`).

## Salida del programa

`Main` devuelve `()` u `Ok(())`: código 0. `Err(e)`: `error: <formato de e>` en la salida de errores y código 1.
Un fallo: `fallo: <mensaje> en <archivo>:<línea>:<columna>` y código 101.
