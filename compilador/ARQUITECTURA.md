# Núcleo nuevo de Nexo

`compilador/` es el compilador e intérprete que se usa. El crate de la raíz es el prototipo F0: se conserva
como referencia y no se toca.

```
fuente .n -> lex -> parse (AST) -> check + lower (nombres, tipos, monomorfización) -> IR
             IR -> own (propiedad y contratos) -> split -> hooks -> constants -> interp  (nexo run)
                                                                              -> cgen    (nexo build)
```

| Archivo | Qué hace | Quién lo lleva |
|---|---|---|
| `src/ir.rs` | La IR y sus reglas. Es el contrato entre las partes | lenguaje |
| `src/lex.rs`, `parse.rs`, `check.rs`, `lower.rs` y `lower/`, `own.rs`, `loans.rs`, `interp.rs` | Lenguaje e intérprete | lenguaje |
| `src/derive.rs`, `hooks.rs`, `constants.rs` | `@derive`, comportamiento propio de un tipo, constantes | lenguaje |
| `src/dynamic.rs`, `lower/dynamic.rs` | `dyn`: qué traits valen, qué tipos lleva y las funciones que miran cuál | lenguaje |
| `src/lower/slices.rs` | `Slice`: crear una vista, sus límites y lo que deja prestado | lenguaje |
| `src/lower/numbers.rs` | Métodos de los números: `Try`, `Wrapping`, `Saturating`, conversiones y bits | lenguaje |
| `std/shared.n`, `std/persistent.n` | `Shared` y lo que se construye con él. En la IR, `TyDef::Shared`, `Unique` y `Alone` | lenguaje |
| `src/raw.rs`, `storage.rs`, `lower/raw.rs`, `cgen/raw.rs`, `rt/nx_raw.h`, `std/mem.n`, `std/alloc.n`, `std/atomic.n` | Bloques de memoria sin iniciar, asignadores y enteros atómicos | lenguaje |
| `src/split.rs`, `std/table.n` | Tablas por columnas | lenguaje |
| `src/hot.rs`, `interp.rs` (`renew`, `cross`) | Recarga en caliente: qué cabe, unir la IR nueva a la vieja y pasar a ella | lenguaje |
| `src/morph.rs`, `src/interp/alive.rs`, `std/reload.n` | Tipos que cambian con valores vivos: cómo se convierte cada uno y dónde sigue cada función; parar los hilos, convertir y pasar, todo o nada | lenguaje |
| `src/vivo.rs`, `src/cgen/hot.rs`, `rt/nx_hot.h` | La recarga de un ejecutable: lo que deja `nexo build` y el `nexo` que prepara cada cambio; dónde se puede cambiar de código, y la biblioteca con lo que cambia; quien la carga, dentro del ejecutable | nativo |
| `src/cgen/alive.rs`, `rt/nx_alive.h` | Lo mismo en un ejecutable: las tablas de lo que hay en cada sitio donde puede estar parado, y quien convierte, que va en la biblioteca del cambio | nativo |
| `src/interp/quick.rs` | Atajos de `nexo run` para las funciones de texto de la biblioteca | nativo |
| `src/fmt.rs`, `naming.rs`, `rename.rs`, `contracts.rs` | `nexo fmt`, la convención de nombres, `--fix-names` y `--add-contracts` | herramientas |
| `src/cost.rs` | `nexo check --costs`: dónde reserva cada función y con qué certeza | lenguaje |
| `src/trust.rs` | `nexo check --trust`: en qué se confía sin comprobarlo, y las tablas de CONTRATO.md | lenguaje |
| `src/notes.rs` | A qué se refiere cada nombre escrito, dicho por el comprobador si se le pide | lenguaje |
| `src/repl.rs`, `session.rs`, `lower/session.rs` | `nexo repl`: el texto y las órdenes; la sesión; su cuerpo en IR | herramientas |
| `src/testing.rs`, `doc.rs`, `std/test.n` | `nexo test` y los ejemplos de la documentación | herramientas |
| `src/package.rs`, `toml.rs` | `nexo.toml`, el grafo de dependencias y `nexo.lock` | herramientas |
| `src/docs.rs` | `nexo doc` | herramientas |
| `src/cgen.rs`, `rt/nx_core.h`, orden `build` | IR a ejecutable; memoria, String y List en C | nativo |
| `src/cgen/units.rs`, `cache.rs`, `toolchain.rs` | Un programa en muchos `.c`, lo ya compilado y el compilador de C | nativo |
| `src/times.rs` | `--times`: lo que tarda cada parte | herramientas |
| `std/*.n`, `src/rt.rs`, `rt/nx_std.h` | Biblioteca, y sus funciones externas en Rust y en C | biblioteca |

## Biblioteca

Se escribe en Nexo, en `std/<modulo>.n`, y va dentro del binario. Solo lo que no se puede escribir en Nexo, porque pide algo
al sistema o toca la memoria de un valor, se declara sin cuerpo:

```nexo
extend String {
    @extern("text_byte_len") pub fn ByteLen(self: view) -> I64 with no_alloc, no_block, no_suspend, no_io;
}
```

El texto se hace todo en `std/prelude.n` con seis piezas de fuera: leer un byte (`ByteAt`) o los ocho que hay desde un sitio (`WordAt`), un
trozo que comparte memoria (`Cut`), buscar un byte (`FindByte`, que en C es `memchr`), añadir (`Append`) y dejar sitio (`Room`). Leer y escribir
decimales está en `std/text.n`, con sus tablas de potencias. Donde se lee mucho seguido (cifras, JSON, espacios) se va con `WordAt` de ocho en
ocho bytes: `eachByte`, `eachTop`, `DigitRun` y `EightDigits`, en el preámbulo, son las cuentas que miran los ocho a la vez. Lo privado del preámbulo lo ven los demás módulos de la biblioteca y no los programas.
**Antes de añadir una externa, comprueba que no se puede hacer con las que hay.** `tests/biblioteca.rs` compara cada una en los dos
motores, y lo escrito en Nexo con lo que hace la biblioteca de Rust.

Cada función externa se implementa en `src/rt.rs` (intérprete) y en `rt/nx_std.h` como `nx_text_byte_len` (nativo).
Las que quedan, y por qué, están en CONTRATO.md, «En qué se confía sin comprobarlo». Esa tabla la escribe el compilador (`src/trust.rs`), que cuenta lo mismo de cualquier programa con `nexo check --trust`.
Las de archivos son una llamada al sistema cada una (`file_read` lee un trozo, `dir_next` da un nombre), y todo lo demás está en
`std/fs.n`: juntar los trozos, mirar el UTF-8, ordenar y crear las carpetas de en medio. Reciben y dan las rutas en bytes. Dentro de la
biblioteca, una ruta que no es Unicode es un `String` con marcas, un NUL y lo que no se pudo leer: las pone `RawOf` y las leen `Shown`,
`RawBytes` y las demás de `std/prelude.n`. Solo lo ven `std/fs.n`, que lo guarda en `Path`, y `std/cli.n`.
En la red es igual: nada espera dentro de una externa salvo `net_find` (buscar un nombre), `net_wait` y `net_any`. Si hoy no se puede,
contestan `later`, y `std/net.n` espera en el hilo (`Hold`) o para la tarea (`Look` y `RawPause`). Lo recibido, las líneas, los topes y los
plazos están en `Pipe`, que comparten `Connection` y `Stream`. Una externa recibe una parte de una lista como `Slice<U8>`, que en C es `nx_part`.
El texto de cada código de error está en `Explain`, también en el preámbulo. Lo que escribe un programa cuyo `Main` devuelve un código
sale de `ReportOf`, que va siempre en el programa (`Program::report`) y lo llaman los dos motores.

`std/math.n` calcula con tablas y sumas cortas. Cada resultado son los mismos bits en todos los sistemas, y por eso el C se compila con
`-ffp-contract=off`. El error es de 0,56 veces la última cifra como mucho en 120.000 valores al azar de cada función, contra 0,52
de la biblioteca de C de Linux.

- Escalares por valor. `view` de un tipo compuesto: puntero de lectura. `edit`: puntero mutable. `move` o resultado:
  valor propio de quien lo recibe.
- Las externas no son genéricas. Lo genérico (Map, List, ordenación) se escribe en Nexo.
- `List<T>` crece. `Len`, `Push`, `Pop`, `JoinLists`, `==`, `<`, `HashOf` y el formato son del lenguaje.
- `Array<T, length: N>` y `Slice<T>` son structs del preámbulo con trato especial (`Special::array` y `slice`): así los
  genéricos, los nombres y las cotas salen gratis. Solo la IR los distingue, `TyDef::Array(T, n)` y `TyDef::Slice(T)`.
  `Checker::items(t)` da el elemento de los tres; úsalo en vez de mirar `Ty::List`.
- Un `Array` se crea con `MakeStruct`, con todos sus elementos o con ninguno. Vacío es todo a cero, y soltarlo no hace nada: por eso
  `core.MakeArray` puede crearlo así y llenarlo. `[]` solo da uno vacío dentro de la biblioteca.
- **Texto corto.** En C un `String` son 24 bytes, y si el texto tiene 23 o menos va dentro de ellos, sin búfer. Lo dice el bit alto del último
  byte. Por eso nada fuera de `nx_core.h` mira `p` y `n` de un `nx_str`: se leen con `nx_str_p` y `nx_str_n`, y valen mientras el valor no se
  mueva. Un trozo corto se copia en vez de compartir memoria, y así no retiene el texto del que sale.
- **Copiar elementos** de una vista a una lista es una instrucción, `Inst::Extend`: en C un `memcpy`, o copia a copia si el elemento lo pide.
  Es lo que hay detrás de `xs[a..<b]` como lista, `ToList`, `Append` y `JoinLists`. La vista que le llega no presta nada (`Facts::passing`).
- **Un trozo que solo se mira**, `F(xs[a..<b])` con `F(xs: view List<T>)`, no se copia al generar C (`cgen/lent.rs`): la lista que recibe `F`
  apunta a los elementos de `xs` y nadie la suelta. Solo si nada puede notarlo; ahí están las condiciones. `nexo run` y los costes siguen con
  la copia, así que ninguna promesa depende de esto.
- **`if c then a else b`** con los dos valores ya hechos se escribe `c ? a : b` (`cgen.rs`, `choice`), para que el compilador de C no ponga un
  salto imposible de acertar. `Sort` cuenta con ello.
- **Un bucle que cuenta se escribe dos veces** en un ejecutable optimizado (`cgen/fast.rs`): delante, una copia sin las comprobaciones que ya
  se sabe que se cumplen, y detrás, el bucle de siempre. Los índices que avanzan en línea recta se miran una vez, en la primera vuelta y en
  la última. Para los desbordes se hacen 256 vueltas sin parar, juntando los bits de lo que se lee, y se mira al final si algo pudo salirse.
  Ante la duda se deja todo como estaba y sigue el bucle de siempre: **solo él falla**, y por eso el mensaje, la vuelta y lo escrito antes son
  los mismos. Si el bucle añade a una lista en cada vuelta, pide todo el sitio al empezar. `tests/bucles.rs` compara con programas al azar el
  intérprete, el ejecutable sin copias (`NEXO_BUCLES=0` al construir) y el que las lleva, también con tandas de una vuelta (`NEXO_BUCLES=1`).
  Un bucle que solo añade ceros pide la memoria ya a cero (`nx_array_zeros`): de mucha, el sistema la da así, y no se toca.
- **Un bucle de pocas vueltas que solo hace cuentas** (`fast::few`: hasta ocho vueltas sabidas al compilar y 640 instrucciones en total,
  contando los que lleve dentro) va con `NX_WHOLE`, y clang lo escribe vuelta a vuelta. Los índices quedan en números, sobran sus
  comprobaciones y puede hacer dos operaciones a la vez. Solo no lo hace: para él, uno dentro de otro es demasiado grande.
- **Una función pequeña** (`small`, hasta 40 instrucciones y sin llamarse a sí misma) sale como `static inline`. Al compilador de C le parece más
  grande de lo que es, porque cada suma lleva su comprobación, y sin el aviso la deja como llamada y no hace varias vueltas a la vez.
- **Un texto que nadie cambia** mientras dura la función (`cgen/texts.rs`) se mira una vez al entrar: dónde empieza y cuánto ocupa, que si es
  corto va dentro del valor. `ByteAt` y `WordAt` leen de ahí. Se sabe siguiendo a quién se le pasa cada parámetro; ante la duda, se mira siempre.
- **Memoria pequeña.** Lo que ocupa hasta 1024 bytes sale de trozos de 64 KB, uno por tamaño (`nx_get` y `nx_free`, en `nx_core.h`), y lo
  demás, de `malloc`. Pedir y soltar son tres o cuatro instrucciones. De quién es un puntero se sabe por su dirección: todos los trozos están en
  un mismo tramo de 64 GB, que se reserva sin ocuparlo. Los que quedan vacíos se vuelven a usar, y si sobran muchos su memoria vuelve al sistema.
  Con `executor: migrable` cada hilo tiene sus trozos (`nx_heap_s`), y pedir o soltar lo suyo no lleva cerrojo ni instrucción atómica. Lo que
  suelta un hilo y es de otro se deja en una pila de su dueño (`back`), que la recoge cuando se le acaba un trozo. Los de un hilo que termina los
  hereda el siguiente que empiece. En un módulo de Python, en 32 bits, con `NX_PLAIN` (que es como se usa con AddressSanitizer) y si no se puede
  reservar el tramo, todo va con `malloc`. Una versión que entra en marcha usa los trozos de la primera.
- **UTF-8.** Lo que viene de fuera se mira de 32 en 32 bytes mientras sea ASCII, y si no, con una tabla de 256 filas en la que cada byte desplaza
  la suya (`nx_utf8_valid`): ningún salto depende de qué letra es, así que un texto en español o en chino cuesta por byte lo mismo.
- **Atajos de `nexo run`.** `src/interp/quick.rs` hace en Rust las funciones de texto más usadas del preámbulo, porque interpretarlas letra a
  letra cuesta cien veces más. Mandan las de Nexo, que son las del ejecutable. Un atajo que no sabe contestar deja que se interprete. Quien
  cambie una de esas funciones cambia su atajo; `tests/biblioteca.rs` y `tests/comparar.rs` comparan los dos motores.
- Un `Slice` es un puntero y un tamaño (`Inst::Slice`), y se pasa por valor también con `edit` (`by_ref`): si fuera la dirección de un
  temporal, dos tareas lanzadas en un bucle verían la misma. `lower/slices.rs` lo crea donde se espera uno y apunta de dónde sale
  (`Lower::sliced`), para que los trabajos `async` lo sepan. De quién es lo lleva `loans.rs`, esté guardado donde esté.
- Una vista se copia, y las dos miran lo mismo. Por eso poder escribir es de la variable y no del tipo: solo por la que se recibe con
  `edit` o la que se hace con `var s: Slice<T> = edit xs[a..<b]` (`slices::edit_view`). Están en `Lower::cutters`, para `can_change`, y en
  `Facts::cutters`, para que `loans.rs` preste lo que miran entero y no las deje cruzar un `await`. La que solo lee tiene prestado para
  leer, venga de donde venga. Otra hecha de esa lleva `What::Through`, y mientras exista no se escribe por la primera.
- Un genérico no recibe con `edit` una vista de fuera: va por valor, y cambiarla entera no llegaría a quien llama. `can_change` lo rechaza.

## Librerías de C

En un `unsafe mod`, `@extern` nombra una función de C y no una de la biblioteca. `src/foreign.rs` decide qué puede cruzar
(tabla en `GUIA.md`), y cada uso queda en `Program::foreign` con tipos concretos; la llamada es `Inst::CallC`.
`src/cgen/foreign.rs` convierte los argumentos y escribe, por cada closure, la función de C que la llama. Un puntero de C
es `TyDef::Handle`: con `close` es un recurso, y al cerrarse libera las closures que C se guardó con él. El intérprete no
llega a C: `nexo run` compila y ejecuta.

## Módulos de Python

`python.rs` elige qué se exporta (lo `pub` del archivo principal) en cuanto hay firmas, y rechaza lo que no puede cruzar con
los demás errores. `cgen/python.rs` escribe por cada función la de C que la llama, y `rt/nx_python.h` tiene lo común. Se decidió:

- **Sin cabeceras de Python.** Se declaran las cuarenta y pocas funciones que se usan, todas de la ABI estable de 3.11. En Linux
  son símbolos débiles, para que el enlazador siga avisando de lo que falte en una librería de C. En Windows se buscan en la DLL
  que llamó a `PyInit_…`, y así no hace falta `python3.lib`.
- **Todo se copia**, y se convierte antes de entrar en Nexo: convertir puede ejecutar código de Python.
- **La pila es la del hilo de Python** que llama, no los 256 MB de un ejecutable. Se mira una vez por hilo.
- **La salida va a `sys.stdout`**, y escribir ahí puede dar paso a otro hilo que entre en el módulo. `nx_out` guarda y repone lo
  que es de la llamada. No se suelta el GIL en ningún otro sitio: el contador de los textos no es atómico.
- Un valor por defecto, aunque sea un literal, se pide con la función de su constante.
- El texto de un `Err` lo da una función de la IR (`text_of`), porque puede ser un `Format` del programa.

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

`--fix-names` (`rename.rs`) no busca texto. El comprobador apunta en `Notes` qué es cada nombre que resuelve, y un
recorrido del árbol sigue las variables y los parámetros de tipo por su ámbito. Con eso cada sitio tiene su declaración;
el método de un `impl` es el mismo nombre que el de su trait. Después de cambiar se vuelve a compilar en memoria y se
pide que la tabla de sitios sea la misma y el IR igual salvo nombres. Así, un sitio que falte por apuntar impide el
cambio en vez de romper el programa: **quien añada sintaxis con nombres los añade a `Walk`**, y la prueba que renombra
todo el repositorio lo dirá. Se decidió:

- Un choque para toda la orden y no se inventan sufijos (D14 §2.3). Para decir cuáles chocan se prueba a mitades.
- Lo que el programa enseña (`observed`) no se cambia ni impide cambiar el resto.
- Los archivos se escriben todos o ninguno, y nunca si otro programa del mismo sitio usa el módulo.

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

## Paquetes locales

El contrato es F0-D13 §11: el manifiesto dice nombre, raíz y dependencias directas con alias; el grafo apunta origen, nombre,
versión e integridad; cada paquete tiene una sola revisión y no hay círculos. El nombre `nexo.toml` es del roadmap (§5). No
fija cómo se escribe por dentro, y se eligió lo que menos inventa: las tablas de Cargo y nada más que lo que pide el
contrato. Una clave desconocida es un error, no se ignora.

- **Un paquete es una raíz.** `Checker::load_packages` carga el grafo entero como módulos sin padre, primero los que no
  dependen de nadie, y apunta en cada raíz a quién llama cada alias (`Module::deps`). Las reglas de coherencia, de
  privacidad y de extensiones son las que ya había: solo miran de qué raíz cuelga cada módulo.
- **Quién es quién** lo dice la carpeta sin enlaces (`Package::id`), no la ruta escrita ni el alias.
- **Un alias es un nombre más** que se mira el último, como `std`. Un elemento del archivo principal no puede llamarse igual.
- **Compilar no escribe.** `package::graph` lee y `check` lo usa; solo las órdenes llaman a `settled`, que mira `nexo.lock`.
- **`nexo.lock`:** añadir o quitar una dependencia lo cambia solo, porque se acaba de pedir en `nexo.toml`; que una cambie de
  versión es un error hasta que se pide `nexo lock`. La huella es SHA-256 del manifiesto, los módulos y los `.c`, sin contar los
  saltos de línea de Windows. No se rehace en cada edición: con librerías en el mismo repositorio, cada cambio tocaría el
  `nexo.lock` de todos los que las usan.
- Otro programa de la carpeta, un ejemplo de la documentación y la consola ven el proyecto desde fuera, por su nombre. Solo
  se carga si lo nombran.
- El registro, bajar paquetes y retirar versiones son de F4.

## Documentación

`docs.rs` parte del programa comprobado: el comprobador dice qué es público, de dónde viene un `pub use` y de quién es cada
`extend`. Las firmas y los comentarios se leen del texto con la forma de `nexo fmt`, así que salen igual los escriba quien los
escriba, y la línea se da en el archivo original. De una dependencia se compila solo ella: su documentación no puede
depender de que el programa que se está escribiendo compile. `LANGUAGE` son las funciones que no están en `std/`; una prueba
las compara con `INTRINSICS`.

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
  va como primer parámetro por referencia. No hay llamada indirecta. Si su cuerpo entrega una captura con `move`
  (`Calls::Once`), empieza llevándose todas las suyas a locales y las suelta él: quien la llama no suelta nada. Que sea así se
  mira en el texto del cuerpo antes de bajarlo (`Seen::gone`). Una closure con punteros no dura más que
  lo que mira; lo garantiza `loans.rs`.
- **Generador:** `gen fn` es una `Func` con `generator: Some(item)`. `MakeGen` crea su marco con los parámetros;
  `Next` lo reanuda y da `Option<item>`; `Yield` lo suspende. `Drop` de un marco a medias suelta los locales que
  sigan vivos (los demás están vacíos), así que no hace falta saber dónde se paró.
- **Recurso:** `TyDef::Resource("MockResource")` no se copia. Se crea con `CallExt("mock_open")` y su destructor
  corre en `Drop`, en orden inverso al de creación dentro de cada ámbito. Los eventos salen por la salida de
  errores, con el formato del prototipo: `mock-resource:open:<número desde 0>:<etiqueta>`, `inspect`, `close`.

## Contratos

- **Los que faltan los apunta el analizador** (`parse::Gap`): qué falta, dónde y el texto exacto que lo arregla. El comprobador los da
  como errores al final, con lo que la función cumple hoy (`own::kept`); `contracts.rs` los escribe. Es una sola lista para los dos.
- Un contrato que falta no corta nada: el resto del programa se comprueba igual y todo sale junto.
- **Una función recibida** lleva en su cota cuatro máscaras: `mask`, de llamarla, y `Rest`, de crearla, copiarla y soltarla.
  `Lower::meets_rest` mira la que se entrega. En un cuerpo genérico, `own::closing` y `own::deep` descuentan lo que la cota promete.
- **La biblioteca** no puede callar el suyo: `tests/formato.rs` pide que no falte ninguno y que cada uno sea verdad. Lo que hacen las
  funciones escritas en Rust y C está en `own::outside`, por su nombre: **quien añada una lo mira ahí**.

## Tareas

Ninguna magia en los motores: una función `async` es un generador que entrega `()` cada vez que se para, y el
reparto está escrito en Nexo, en `std/task.n`.

- **Función `async`:** una `Func` con `task: Some(Task)`. `MakeFuture` crea su marco sin empezarlo; `Poll` lo avanza hasta que
  se para o acaba, y `Finish` saca el resultado, que vive en un local del marco. `Ty::Future(T, presta)` es un puntero sin tipo a un
  marco cualquiera: en C, los primeros campos son `run`, `drop`, dónde está el resultado y si el marco es de otro (`kept`).
- **Dónde vive el marco** (`src/frames.rs`): si el trabajo se espera, se suelta o cambia de variable en la misma función, en un hueco del
  marco de esa función o de su pila, y prepararlo no reserva. Lo dice el último dato de `MakeFuture`, `Some(hueco)`, y lo leen los contratos,
  los costes y el C. Dos trabajos que no viven a la vez comparten hueco. Va aparte, con `malloc`, el que sale de ahí, el que se llama a sí
  mismo, el de un `dyn` y el que pasa de 64 KB. Al intérprete le da igual dónde esté.
- **Closure `async`:** son dos funciones. `Lower::job` hace la del trabajo, una `async` cuyos primeros parámetros son las capturas;
  `Lower::starts`, la de la closure, que solo las pasa con `MakeFuture`. `ClosureInfo::makes` dice cuál es la primera, y así se sabe
  qué hace al esperarla.
- **`await`** es un bucle: `Poll`; si se paró, `Yield`. Así, parar una función para a todas las que la esperan hasta la tarea.
- **Soltar a medias:** `make_closers` escribe para cada función `async` otra, `Nombre.soltar`, que suelta lo que siga vivo en su
  marco. Es IR corriente: sus efectos son los de `cancel` y `drop` en el contrato, y los comprueba el de siempre.
- **Región:** si alguien lanza algo en ella, lleva un `task.Group`, un recurso que se cierra antes que lo que usan las tareas. Todo
  lo que ya hacía salir de un bloque cerrando recursos (`return`, `?`, `break`, cancelar) vale para las tareas sin más código.
- **Reparto:** `src/tasks.rs` y `rt/nx_task.h` solo saben de números: qué tarea está lista, cuál espera a cuál, los despertadores y
  las conexiones que se miran. El orden es una fila, así que los dos motores dan la misma salida. Un `task.Run` dentro de otro
  abre un reparto aparte (`Level`) y el de fuera se queda parado.
- **Cancelar** marca la tarea y la despierta. No se ejecuta nada suyo: en su turno, `Step` suelta el marco.
- **Préstamos** (`lower/tasks.rs`): lo que un futuro tiene prestado sigue prestado mientras exista, y va con él: `move x` pasa
  los préstamos de `x` al valor que sale (`Borrow::owner`). Al lanzarlo, hasta el final
  de la región, y tiene que estar declarado fuera de ella: por eso no hacen falta marcas de duración ni comprobar nada al
  ejecutar. Lo abierto para cambiarlo (una closure con `edit`, un `with`) no puede seguir abierto en un `await`.
- **`Mutex`** es `Ty::Common`: un valor con cuenta y una marca de abierto. `with m.Lock() as v` da un `Held`, que la quita al
  acabar. Los canales y los actores son Nexo corriente encima. Quien espera en un canal se apunta y vuelve a mirar al
  despertar; se despierta a todos, porque avisar solo a uno que justo se cancela perdería el aviso.
- **Red:** los sockets de una tarea contestan `LATER` en vez de esperar. La operación guarda lo que lleva hecho y se vuelve a
  llamar igual. Cuando no queda ninguna tarea lista, el reparto espera con `poll` a la primera conexión o al primer
  despertador. El intérprete conecta esperando, porque la biblioteca de Rust no da otra cosa; el ejecutable, no.
- **Varios hilos** (`rt/nx_task.h`, solo si el programa usa `executor: migrable`): cada hilo tiene su reparto entero y nadie
  toca el de otro. Una tarea que se manda se queda en su hilo hasta el final; aquí queda un resguardo, un sitio sin trabajo que
  recibe el marco con el resultado dentro. Entre hilos solo hay recados: hazla, párala, despierta, está hecha. Al salir de
  la región se espera a que suelten las que quedan (`task_settle`), y mientras se siguen atendiendo recados: si dos hilos se
  esperan el uno al otro, los dos avanzan.
- **Listas de una región:** la región reparte su bloque con una suma atómica (`nx_region_room`, `Room::find`), porque dos tareas pueden llenar
  a la vez dos listas suyas.
- **Contar sin mezclar:** en esos programas todas las cuentas son atómicas (`NX_ATOMIC`), y en los demás, ninguna. No hay que
  convertir nada al publicarlo ni saber quién lo comparte. Por lo mismo, el préstamo a una tarea de otro hilo es el de siempre:
  leer a la vez es seguro, y cambiar es de uno solo hasta el final de la región.
- Quien trabaja en otro hilo ejecuta `Labor`, de `std/task.n`, que es el mismo bucle que `Run`. Un hilo que mira conexiones se
  despierta con un UDP que se escribe a sí mismo: es lo único que `poll` mira igual en Linux y en Windows.
- **En el intérprete** es lo mismo, con `Homes` (`src/tasks.rs`) y un `Machine` por hilo sobre un `Shared` común. `share::Rc` cuenta con
  atómicos solo desde que empieza un programa que reparte, y lo que el programa abre (`rt::World`) va detrás de un cerrojo por cosa.
- **En un módulo de Python** los otros hilos no tocan Python: lo que imprimen y su fallo van en un recado a quien llamó (`nx_far_say`),
  que es quien tiene el cerrojo de Python.
- **HTTP:** una tarea recibe conexiones y hasta `maxConnections` las atienden, y se hacen según hacen falta. La función del
  usuario la llama siempre la primera: por eso puede capturar con `edit`. Al cerrar se cancelan las que no piden nada, se espera a
  las demás `graceMs` y la región hace el resto.
- **HTTP por partes:** la conexión y lo que falta por leer y escribir van en un `Wire`, que `Exchange` y el servidor comparten.
  Quien lee o escribe se lo lleva entero y lo devuelve al acabar: si se cancela a medias, la conexión se cierra sola. La espera
  a quien va despacio no necesita nada más, porque escribir ya espera a que quepa.

## Cifrado

`std/tls.n` lee PEM y DER; `src/tls.rs` y `rt/nx_tls.h` hablan con el proveedor del sistema. Se decidió:

- **OpenSSL en Linux y en macOS (el de Homebrew) y Schannel en Windows**, buscados al ejecutar (`dlopen`, `LoadLibrary`) la primera vez que se cifra algo.
  Así construir no pide cabeceras ni librerías, nada cambia en `toolchain.rs`, y quien no lo usa no lo carga. El C solo va en el
  ejecutable si el programa puede llegar a `net_secure` o `net_identity`: uno que solo sirve sin cifrar no lo lleva, y uno que
  pide páginas sí, porque la dirección no se conoce hasta ejecutar.
- **El cifrado no ve la conexión.** Lo que llega se le da (`feed`) y lo que hay que enviar queda en `out`. Lo usan solo las dos
  funciones que reciben y envían en `nx_net.h` y `net.rs`, y así todo lo de encima (líneas, plazos, tareas, HTTP), que es Nexo, no se entera.
  Leer puede tener que enviar, y al revés: `net_watch` mira lo que de verdad falta (`writing`).
- **Un puerto lleva la identidad** y la da a cada conexión que acepta. El acuerdo se hace al leer o escribir por primera vez,
  dentro del plazo de esa operación: quien se conecta y calla no para a nadie.
- **Validar no es opcional.** En Windows se hace a mano al acabar el acuerdo (`verify`), porque es la única forma de elegir en quién
  se confía, sin tocar los almacenes del sistema. Los códigos de error son los mismos en los dos.
- **Cortar sin despedirse es un error**, no un final. Al cerrar se despide sin esperar, menos si algo quedó a medio enviar.
- **La clave, en Windows,** no puede estar solo en la memoria: Schannel trabaja en otro proceso. Se guarda con un nombre que lleva el
  número del programa y se borra al cerrar el puerto; las que dejó un programa que se cortó las borra el siguiente.

## Traits

- `conforms` responde si un tipo cumple un trait: por un `impl`, por una cota del genérico o porque el lenguaje lo da.
  Un tipo asociado sin resolver es `Ty::Assoc`, y `subst` lo resuelve en cuanto se sabe el tipo.
- Un genérico se comprueba una vez con sus cotas. Qué método llama se decide ahí y se guarda en `chosen`: al
  especializarlo no puede cambiar porque el tipo concreto tenga otro con el mismo nombre.
- `Close`, `Equals`, `Compare`, `Hash` y `Format` propios: la bajada escribe siempre la instrucción estructural (`Drop`,
  `Eq`…), y `hooks.rs` la cambia por una llamada donde el tipo, o algo de dentro, lo define. Los motores no saben de traits.
- Un tipo con `Close` lleva la marca `close` en su `TyDef`: guarda si sigue vivo, y así se cierra una sola vez.
- `Ty::Dyn` lleva sus cotas y contesta a `bounds_of` como un parámetro de tipo, así que casi todo el comprobador lo trata
  sin saberlo. Al ejecutar es un `TyDef::Enum` con una variante por cada tipo que el programa convierte a él: el programa se
  conoce entero, y no hace falta ni tabla de despacho ni reservar. `MakeEnum` convierte y `Wrap` presta, montando el enum
  alrededor de un valor que sigue siendo de otro.
- Una llamada a un `dyn` va a una función de `dynamic.rs` que mira la variante. Esas funciones se hacen al final y se rehacen
  mientras aparezcan tipos nuevos, porque bajar un método puede traer más. Sus efectos no salen de su cuerpo, sino de lo que
  promete el trait: si no, un tipo nuevo en un archivo rompería una promesa en otro. Si el método es `async`, la función solo
  prepara el futuro, y otra que nadie llama (`What::Work`) lleva lo que promete el trabajo.
- En la consola cada tipo conserva su número de una entrada a la siguiente (`Dyns::order`): un valor vivo solo sabe ese número.

## Tablas y regiones

- **Tablas:** se comprueban como si `Table<T, L>` fuera siempre `struct { rows: List<T> }`, así que préstamos, contratos y
  errores no dependen de la disposición. Con `Soa` y un struct, `split.rs` cambia al final cada `rows[i].campo` por
  `columna[i]`; desde ahí `Checker::physical` hace que `parts` dé las columnas. Solo se reparte el primer nivel.
- Una fila entera no existe en memoria: `Gather` la monta aparte para leerla o prestarla, sin reservar, y `Scatter` la
  devuelve tras la llamada si iba con `edit`, o tras cada llamada a la closure que la capturó.
- `UniqueTableView` es la misma tabla con otro nombre: `with … as` toma un `Ref` y un préstamo exclusivo. No comprueba
  nada al ejecutar, porque una lista de Nexo tiene siempre un solo dueño.
- **Regiones:** cada `region` del programa crea un tipo, `Ty::Region(n)`, y `RegionList<T, R>` lo lleva dentro. Lo que
  escaparía no encaja de tipo; lo que se deduce (`return` en una closure, `value:`, generadores) se mira en
  `Lower::stays`. Al acabar, `erase_regions` los hace todos iguales, y una función genérica vale para todas.
- En la IR, `TyDef::Regional` es una lista normal más su región. Se lee como la lista; solo `Push` y `Room` saben buscar
  sitio. El intérprete no guarda ahí los valores, pero lleva las mismas cuentas (`ir::layout`): se llena en el mismo punto.
- **Arenas:** Nexo corriente. Lo único de fuera es un número distinto para cada una, `arena_tag`.

## Préstamos

`loans.rs` sabe qué tiene prestado cada valor, esté dentro de lo que esté. Trabaja sobre la IR de un cuerpo, como `own.rs`:

- **Un préstamo** es un sitio (`What::Place`: un local y sus campos) o lo que un parámetro ya tenía prestado (`What::Of`), y si es para
  cambiarlo. Cada local lleva un conjunto, y cada instrucción lo pasa al valor que hace. En una lista, un enum o un campo cuenta el
  valor entero: se une al guardar, y solo se vacía al cambiar o entregar la variable completa. En un cruce se unen los de todos los caminos.
- **Quién puede llevar uno:** `Checker::lends(t, open)`. Con los tipos sin saber, también un `T` sin una cota que lo impida. Cada versión
  concreta se vuelve a mirar entera. **Quien añada un tipo que apunte a algo que no es suyo lo pone ahí**, y si lo crea una
  instrucción nueva, en `Pass::step`; si es una función de fuera, basta con que su firma lleve `from`.
- **Una llamada** hace lo que dice `Flow`: `from`, `later` (`result_from`) y `retains`, por el número de cada parámetro. `fn_flow` lo da
  para quien llama: lo escrito, o lo de todos los parámetros si es privada y no dice nada. `Origin::deep` separa prestar el
  propio valor de pasar lo que él tenía. El cuerpo se comprueba contra ese mismo `Flow`, así que los dos lados no pueden discrepar. El de
  una closure sale de su cuerpo; en una cota tiene que caber en lo que la cota dice.
- **Lo que la IR no dice** lo apunta `lower.rs` en `Facts`: a quién llama cada instrucción y con qué modos (`emit_call`), desde dónde y
  hasta dónde existe cada variable, y dónde se escribió cada valor.
- **Se rechaza** cambiar, entregar o soltar un sitio que alguien vivo tiene prestado, leerlo si es para cambiarlo, que alguien siga
  después de que acabe lo que mira, y devolver o guardar lo que la firma no dice. Una variable con nombre está viva hasta que se
  entrega, se suelta o acaba su bloque; un valor sin nombre, mientras se vaya a usar.
- `Lower::borrows` sigue llevando lo que dura una sentencia o un bloque (`for`, `match`, `with`, los argumentos de una llamada), y en la
  consola también lo de cada closure con nombre.
- `tests/fuzz.rs` (`nothing_borrowed_outlives_its_owner`) escribe programas que prestan, guardan y sueltan al azar. Lo que se acepta se ejecuta,
  y cada closure comprueba que no ha cambiado lo que mira. Con `NEXO_CC` y AddressSanitizer se ve además la memoria.

## Bloques de memoria

- `mem.RawAllocation<T>` es un tipo del compilador, `TyDef::Raw`, y todo lo que se hace con él es una instrucción, `Inst::Raw`, con
  su `RawOp`. `raw.rs` traduce el nombre de cada `@extern` a la suya y guarda los bloques del intérprete, con los mismos textos de
  fallo que `nx_raw.h`.
- En C un bloque es como una lista, `{p, n, c}`: `n` son siempre los sitios llenos seguidos desde el primero. Así `b[i]` cuesta lo mismo
  que en una lista, y el compilador de C quita la comprobación de un bucle hasta `Filled`. Los llenos que van sueltos detrás se
  apuntan en un mapa de bits que está tras los valores, con una fila encima por cada 64 sitios: encontrar el siguiente hueco mira una
  o dos palabras por fila. Mientras no hay sueltos los bits no se tocan. Delante de los valores hay una cabecera con la dirección
  que dio `malloc`, cuántos hay sueltos, la alineación y la marca del asignador. Un bloque sin sitios no tiene memoria.
- `b[a..<z]` donde se espera un `Slice` es `RawOp::Span`, que comprueba que están todos llenos, y después `Inst::Slice`.
- Un bloque sin dueño (`Disown`) vive en una ficha que no se mueve ni se devuelve nunca. `RawHandle` es la dirección de la ficha y su
  edad, que cambia cada vez que se recupera. `View` y `Edit` son Nexo: piden prestado el bloque (`Lend`), llaman a la función y lo
  devuelven (`Return`). `open` cuenta cuántos lo miran, o vale -1 si alguien lo cambia, y se cambia de forma atómica.
- Un `atomic.Atomic<T>` es un `task.Mutex<T>` que no se abre: su entero se cambia con `AtomAdd` y las demás. Sin varios hilos
  (`NX_ATOMIC`) son operaciones normales. En el intérprete, siempre.
- `lower/raw.rs` decide dónde se puede: las funciones de `std.mem` que nombran `RawAllocation` y mirar `b[i]` piden un `unsafe mod`
  o la biblioteca (NX-E1601). No se pueden usar como valor, porque una closure se saltaría esa pregunta.
- `@storage` (`storage.rs`): el comprobador mira la forma y las firmas, y `cap` dice que el struct se copia si se copia su elemento.
  Copiar es un gancho más de `hooks.rs`: donde un valor lleva dentro un `@storage`, `Inst::Copy` pasa a ser una llamada a una función
  hecha en IR que copia parte por parte y llama a la del programa, y `Inst::Unique` hace lo mismo al separar un `Shared`. Soltar es
  el gancho `Close` de siempre. Sin ningún `@storage` en el programa, nada de esto cambia. Para `loans.rs` una
  copia lleva lo que ya tenía prestado el original, así que a la función que copia se le exige justo eso (`fn_flow`).
- `hooks.rs`: `prune` quita los cierres de un enum por el camino de una variante que no guarda nada, para que un asignador
  escrito en Nexo pueda prometer `no_io` aunque no se sepa qué hace `T` al cerrarse.

## Contratos y constantes

`own.rs` resume qué hace cada función (reserva, E/S, espera) siguiendo sus llamadas, y comprueba cada `with`, cada guarda
y cada constante contra ese resumen. El código que solo prepara un fallo no cuenta. `constants.rs` ejecuta cada
constante con el intérprete, con un máximo de pasos, llamadas y memoria, y deja su valor como literal. Una lista de números o
de textos que solo se lee no se crea: `Inst::Static` apunta a una tabla fija del ejecutable. `lower::constants_in_place` decide cuándo.

## Costes

`cost.rs` parte de los efectos de `own.rs` y añade qué se sabe de cada sitio: seguro, según los datos o desconocido. «Reserva
siempre» es que todo camino hasta un `return` pasa por un sitio seguro; «como mucho N», que ninguno está en un bucle ni en
una recursión. Una función genérica se cuenta por su definición (`Draft::points`), y aparte se dice con qué tipos reserva.
**Quien añada una instrucción que reserve la pone en `effects_of` y en `cause`**: `generate_audited` escribe el programa de
forma que cada instrucción compruebe al ejecutarse lo que se dijo de ella, y `tests/costes.rs` lo hace con todo el repositorio.

## Programas grandes

`nexo build` optimizado escribe un solo `.c`, para que el compilador de C pueda meter unas funciones en otras. Con `--debug`, si
el C del programa pasa de 400 KB (`NEXO_UNIT` lo cambia), `cgen/units.rs` lo reparte en varios. Cada uno declara solo los tipos
y las funciones que nombra, y nada en él depende del resto del programa: las funciones se llaman por un resumen de su nombre
y su firma, y lo demás se numera dentro de la parte. Así, el texto de una parte solo cambia si cambia algo suyo.

- **Dónde va cada función:** con las de su archivo; lo derivado y las instancias de un genérico, con quien las pide primero.
- **El principal** lleva `nx_std.h`, `main` y el estado de `nx_core.h`. Toda variable de ese archivo se declara con `NX_STATE`,
  que en las demás partes es `extern`; una con `static` sería otra en cada parte, y una prueba lo mira.
- **La caché** (`cache.rs`) guarda cada objeto con el SHA-256 de su texto en C y de todo lo que lo compila: la versión de Nexo,
  el compilador (ruta, tamaño y fecha), su entorno y las opciones. No hay lista de dependencias que se pueda quedar corta: si un
  cambio de trait, de efecto, de valor por defecto o de tipo llega al C, la clave es otra; si no llega, el objeto vale.
  Analizar, comprobar y escribir el C se hace entero cada vez. Un objeto que no se deja enlazar se vuelve a hacer.

El C que se escribe importa para lo que tarda y para lo que corre:

- `unset` decide qué locales hay que vaciar al entrar en una función. Vaciarlos todos hacía crecer con el cuadrado lo que tarda
  clang en una función larga.
- `postponed` une la comprobación de una suma o una resta con la del límite de la lista cuando el resultado solo se usa de índice.
  Si la cuenta se sale, casi siempre da un negativo, que no pasa el límite; el otro caso, dos negativos, se mira aparte. El fallo
  dice lo mismo y en el mismo sitio, porque al fallar se repiten las cuentas pendientes en su orden.

Un tipo que llevaría dentro más de cien mil campos y más de sesenta mil funciones ya especializadas se rechazan con un error.

## Pruebas

| Archivo | Qué comprueba |
|---|---|
| `tests/contrato.rs` | Cada regla de `CONTRATO.md`, con los programas de `contrato/` |
| `tests/python.rs` | El módulo de Python, con cada Python que haya en el equipo |
| `tests/compatibilidad.rs` | Lo que una versión publicada aceptaba sigue dando lo mismo |
| `tests/pruebas.rs` | `nexo test`: qué encuentra, qué dice y cómo aísla |
| `tests/paquetes.rs` | Proyectos: cada orden, los errores de `nexo.toml` y cuándo cambia `nexo.lock` |
| `tests/documentacion.rs` | Qué enseña `nexo doc` |
| `tests/consola.rs` | La consola da lo mismo que `nexo run`, y las sesiones de `tests/consola/` y de la guía |
| `tests/fuzz.rs` | Programas al azar y programas estropeados, en los dos motores; los primeros, también optimizados. `NEXO_FUZZ=5000` para más |
| `tests/costes.rs` | Lo que dice `nexo check --costs`, contando las reservas de verdad |
| `tests/confianza.rs` | Que en lo que dice `nexo check --trust` no falte nada de lo que de verdad se ejecuta, y que CONTRATO.md lleve sus tablas |
| `tests/lineas.rs` | `console.ReadLine` con toda clase de entradas, a trozos y con varios hilos |
| `tests/escala.rs` | Un programa de miles de líneas, la caché tras cada clase de cambio y lo desmesurado. Con `-- --ignored --nocapture`, la medida de `medidas/escala.md` |
| `tests/recarga.rs`, `tipos.rs` | Cambios en un programa en marcha, y cambios de tipo con valores vivos, en los dos motores |
| `tests/carreras.rs` | Con ThreadSanitizer, que dos hilos no toquen lo mismo a la vez: tareas entre hilos y recarga. En x86 ve también lo que solo falla en ARM |
| `tests/comparar.rs`, `errores.rs`, `guia.rs` | Los dos motores, los mensajes y la guía |

## Hash estructural

Se multiplican dos números de 64 bits y se juntan las dos mitades del producto: `mezcla(h, a, b) = alto ^ bajo` de
`(h ^ a) * (b ^ 0x9E3779B97F4A7C15)`. Cada parte del valor mezcla lo que lleva dentro, y al final `h ^= h >> 32`:
enteros y Bool, el número con extensión de signo como `a` y 0 como `b`; decimales, los bits de su F64 (-0 cuenta como 0); String,
`List<U8>` y `Slice<U8>`, primero `h ^= tamaño * 0x9E3779B97F4A7C15` y luego sus bytes de 16 en 16, los ocho primeros en `a` y los otros en
`b`, con ceros en lo que falte del último trozo; las demás listas, su longitud y sus elementos; Struct, sus campos; Enum, su
etiqueta como entero y su payload; Unit, nada. Los dos motores dan el mismo número.

## Formato

Bool `true`/`false`; Unit `()`; String tal cual, sin comillas, también dentro de otro valor; List
`[1, 2]`; struct `Punto(x: 1, y: 2)`; enum `Some(3)`, `None`, `Lectura.Dato(3)`; decimales, la forma más corta que
vuelve al mismo valor, siempre con punto (`1.0`, `0.1`).

## Salida del programa

`Main` devuelve `()` u `Ok(())`: código 0. `Err(e)`: `error: <formato de e>` en la salida de errores y código 1.
Un fallo: `fallo: <mensaje> en <archivo>:<línea>:<columna>` y código 101.
