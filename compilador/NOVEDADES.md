# Novedades de Nexo

## 0.5 (en preparación)

**Nuevo**

- **Proyectos y librerías propias.** Con un `nexo.toml`, un programa usa otros proyectos de tu disco: `dinero = { path =
  "../dinero" }` y en el código `dinero.De(12, 5)`. Todas las órdenes lo entienden y valen sin decir el archivo. Los círculos,
  las carpetas que faltan, los nombres repetidos, las versiones que no cuadran y los traits implementados dos veces se rechazan
  diciendo qué escribir.
- `nexo.lock` guarda la versión de cada dependencia. Si una cambia de versión, el programa no compila hasta que lo aceptas con
  `nexo lock`; `nexo lock --check` dice si algo ha cambiado.
- `nexo doc` enseña lo que publica un programa, una dependencia o la biblioteca, con firmas, promesas y comentarios:
  `nexo doc std.json.Parse`. Con `--json`, para agentes.
- Cuando dos `impl` chocan, el error dice dónde está el otro.
- Está en `GUIA.md`: «Varios archivos y otros proyectos» y «Leer la documentación».
- **Todos los errores a la vez.** El compilador ya no se para en el primero de cada función: sigue después de un error de
  escritura o de tipos y los da todos en una vuelta, sin repetir los que solo son consecuencia de otro.
- Unos setenta errores dicen ahora qué escribir: la firma que se esperaba, los casos de un `enum`, el nombre parecido que
  sí existe, cómo soltar un préstamo, y qué usar en lugar de lo que otros lenguajes tienen y Nexo no.
- Diez programas largos de ejemplo, escritos solo con la guía: un intérprete, una máquina virtual, una hoja de cálculo, un
  inventario en varios archivos, un generador de webs, un compresor, una caché TCP y otros. Cada uno trae sus pruebas.
- `math.Min`, `math.Max` y `math.Abs` valen para cualquier número. Un `Json` y una fecha se pueden imprimir.
- `GUIA.md` explica lo que faltaba al escribirlos: funciones, letras, casos, constantes y «Lo que todavía no hay».
- `nexo check programa.n --costs` dice en qué sitios puede reservar memoria cada función, a quién llama hasta llegar y qué
  promesas de `with` cumple ya. Separa lo comprobado, lo que depende de los datos y lo que no se sabe. Con `--json`, para
  otras herramientas. Está en `GUIA.md`, «Dónde reserva memoria cada función».
- `dyn Trait`: un tipo en el que cabe cualquier valor que cumpla el trait. `Array<dyn Pago>` guarda juntos tipos distintos,
  `view dyn Pago` presta cualquiera sin copiarlo y `dyn (Call(view I64) -> I64)` guarda funciones. No reserva memoria. Está en
  `GUIA.md`, «Valores de tipos distintos juntos».
- `@derive(JsonDecode)` y `json.Decode<Cliente>(texto)`: un JSON se lee directamente como un tipo tuyo, con sus tipos y rangos
  comprobados, y el error dice el sitio: `clientes[2].edad: 300 no está entre 0 y 255`. Los enteros pequeños y `F32` se
  escriben también. Está en `GUIA.md`, «JSON y red».
- `std.persistent`: `History` guarda versiones de un valor para deshacer y rehacer, con un límite. `PersistentList` y
  `PersistentMap` comparten memoria entre versiones: guardar una de un millón de elementos y cambiar uno cuesta 0,002 ms, y no 2.
- `std.shared`: `Shared(x)` es un valor que comparten todas sus copias hasta que una lo cambia, con `PrepareUnique` o, sin
  reservar nunca, con `TryEdit`. Están en `GUIA.md`, «Muchas versiones de lo mismo».
- Una arena se clona con `Clone` o `CloneAs`: la copia tiene sus propios identificadores y sus enlaces apuntan a ella. Está en
  `GUIA.md`, «Arenas».
- Un índice o un identificador que no vale en `std.persistent` y `std.arena` se señala en tu línea, no en la de la biblioteca.
- `nexo check programa.n --expand` enseña el código que escribe cada `@derive` de JSON, listo para copiar y cambiar.
- Las funciones de un trait que no actúan sobre un valor se llaman por el tipo: `T.Nuevo()` y `I64.FromJson(dato)`.
- `nexo build --python programa.n` crea un módulo que Python importa, con las funciones `pub` del archivo: números, textos,
  `bytes`, listas y `None`. Un `Err` llega como excepción. El mismo archivo vale para Python 3.11 y siguientes, y para crearlo no
  hace falta tener Python. Está en `GUIA.md`, «Usar Nexo desde Python».
- Imprimir un struct, un enum o una lista ya no reserva memoria. Usar una constante de texto, tampoco, y `no_alloc` lo sabe.
- **Argumentos declarados.** `std.cli` lee las opciones que declara el programa (`Text`, `Int`, `Float`, `Path`, `Choice`,
  `Flag` y órdenes dentro de órdenes), las comprueba y escribe solo la ayuda de `--help` y los errores, con la opción más
  parecida si te equivocas al escribirla. Termina con código 0 tras la ayuda y 2 si un argumento no vale; `cli.Exit(3,
  "motivo")` da el que quieras, sin saltarse la limpieza. Está en `GUIA.md`, «Argumentos de la línea de órdenes».
- **Registro.** `std.log` escribe líneas con nivel, mensaje y campos en la consola, un archivo o la memoria, como texto o un
  objeto JSON por línea. Los campos de `hide:` y los valores de `log.Hide` salen como `[oculto]`, también en `Print` y
  `@derive(Format)`. Lo que no se puede escribir se cuenta y se avisa, nunca se pierde en silencio, y un registro en memoria
  lleno hace lo que se declaró. Está en `GUIA.md`, «Registro».
- **Pruebas con lo suyo preparado.** Una prueba puede recibir parámetros de tipos con `test.Fixture`: `nexo test` los prepara
  para cada prueba y los suelta al acabar, con su `Close` si lo tienen. Y un archivo que empieza por `// compile_fail
  NX-E0412` es una prueba de que ese programa no compila, y por ese error. Está en `GUIA.md`, «Probar tu código».

- **Letras.** `texto.Graphemes()` da las letras de un texto, cada una como otro texto: `for letra in t.Graphemes()`. Un acento
  suelto, una bandera o una familia de emojis van enteros, según Unicode 18.
- **Bytes.** `Bytes` guarda datos que no son texto, con todo lo de una lista. `ToBytes` y `ToText` pasan de uno a otro, y
  `fs.ReadBytes`, `fs.WriteBytes` y `fs.AppendBytes` leen y escriben cualquier archivo.
- **Enteros que avisan al convertirlos.** `n.TryU8()` da un error si no cabe, `n.WrappingU8()` da la vuelta y
  `n.SaturatingU8()` se queda en el límite, entre todos los tipos. `core.U8(n)?` hace lo mismo que el primero.
- **Bits.** `BitAnd`, `BitOr`, `BitXor`, `BitNot`, `ShiftLeft`, `ShiftRight`, `RotateLeft` y `RotateRight`, para enteros sin signo.
- **Listas.** `xs.Map(…)`, `xs.Filter(…)` y `edit xs.SortBy(…)`, que ordena por lo que dé una función, también lo que no se
  puede copiar, y con `descending: true` al revés.
- **Mapas.** `edit m.Edit(clave, fn(v: edit) { … })` cambia un valor donde está, sin copiarlo; `EditOr` lo añade antes si falta, y
  `View` lo mira. Todo esto está en `GUIA.md`, «Valores y texto», «Transformar, elegir y ordenar» y «Mapas».
- `ejemplos/sha256.n`, y otros cuatro ejemplos que usan lo nuevo.

Los programas sin `nexo.toml` no cambian en nada.

**Ahora se rechaza**

- Dar en la misma llamada algo con `edit` y una función escrita ahí mismo que lo lee: `Cambiar(edit xs, fn() { Print(xs); })`.
  Leía la lista mientras otro la cambiaba, y podía leer memoria ya soltada. Guarda antes una copia de lo que necesite.
- Si tu programa añadía con `extend` a una lista, un texto, un entero o un mapa un método que ahora trae la biblioteca (`Map`,
  `Filter`, `SortBy`, `Graphemes`, `ToBytes`, `Edit`, `EditOr`, `View`…), gana el de la biblioteca, como con los que ya
  había. Cambia el nombre del tuyo.

**Corregido**

- En código genérico, llamar a un método de un trait con argumentos con nombre, o dejando los que tienen valor por defecto,
  fallaba si el `impl` llamaba a los parámetros de otra forma. Ahora mandan los nombres del trait.
- Un fallo dentro de la biblioteca, como una región llena, se señala en la línea del programa que la llamó y no en la de la
  biblioteca.
- Una función genérica con promesas de `with` se rechazaba de más al llamar a otra con los tipos ya sabidos.
- Una función genérica que se llamaba a sí misma con un tipo que lleva dentro el suyo, como `Nodos(h)` con un `Arbol<T>`, no
  compilaba sin escribir los tipos.
- `nexo run` se paraba con un argumento que no era UTF-8; ahora llega con `U+FFFD` en su sitio, como en el ejecutable. Y el
  primer `--` detrás del archivo ya no llega al programa: separa lo de `nexo` de lo suyo.
- `parse.F64` y leer números de un JSON reservaban memoria sin decirlo. Ya no reservan.
- `no_alloc` dejaba pasar las funciones de `std.fs` y `std.net` que preparan una ruta para el sistema, y
  `text.FromBytes` y `text.FromScalars`. Ahora las rechaza: un programa que lo prometía no lo cumplía.

## 0.4

Control de la memoria: tablas por columnas, regiones y arenas. Tus programas dan lo mismo que con la 0.3.

**Nuevo**

- `std.table`: `Table<T, layout: Aos>` guarda las filas una detrás de otra y `Table<T, layout: Soa>`, cada campo en su
  lista. El programa es el mismo con las dos. EX03, el tercer objetivo del contrato, se cumple ya con las dos.
- `with tabla.PrepareUnique() as v { … }`: la tabla entera para `v` mientras dura el bloque, sin reservar memoria.
- `region r(capacity: bytes) { … }` y `std.memory`: listas en un bloque de tamaño fijo que se devuelve entero al salir. El
  compilador rechaza todo lo que intente salir de él.
- `std.arena`: nodos que se enlazan por identificadores. Uno viejo no llega nunca al nodo que ocupa su sitio, ni a otra arena.
- `no_alloc` prohíbe también ocupar sitio en una región; `no_heap_alloc` lo permite. Sin regiones siguen siendo lo mismo.
- Un `for` sobre una lista mira su longitud una vez y no comprueba cada índice: hace menos trabajo por vuelta.
- Está en `GUIA.md`: «Tablas», «Regiones» y «Arenas».

**Cambia**

- Tres nombres más en la biblioteca, `std.arena`, `std.memory` y `std.table`. Un archivo tuyo que se llame igual sigue siendo tuyo.

**Pendiente en regiones**

- Abrir una región dentro de un generador, `executor:` y las tareas, que llegan con la concurrencia.
- Mapas y textos dentro de una región: hoy los textos de una lista de región se guardan fuera de ella.

## 0.3

Herramientas: dar forma, probar y probar cosas sueltas. El lenguaje es el de la 0.2 y tus programas dan lo mismo: 54 de
las versiones anteriores lo vigilan.

**Nuevo**

- `nexo fmt` da a los programas la forma oficial sin cambiar lo que hacen, y `nexo fmt --check` comprueba que la
  tienen. Está explicado en `GUIA.md`, «Dar forma al código».
- `nexo fmt --fix-names` cambia en todo el programa los nombres fuera de la convención, sin cambiar lo que hace. Si uno
  choca con otro no cambia nada y dice cuál.
- `nexo fmt --add-contracts` añade `with unrestricted` a las funciones públicas que no dicen su contrato.
- Los nombres internos de la biblioteca siguen la convención. Los públicos ya la seguían y no cambia ninguno, así que
  tus programas no notan nada.
- `nexo test` ejecuta las pruebas, que son funciones `fn TestAlgo()`, cada una en su propio proceso. Dice qué línea
  falla y por qué, y `--json` lo da para otra herramienta. `std.test` tiene las comprobaciones.
- `@test(fails: "motivo")` delante de una prueba dice que tiene que fallar, y por qué; `timeout` y `memory` le ponen su
  propio límite. Es opcional.
- `nexo test --doc` ejecuta los ejemplos de los `.md` y de los comentarios, y comprueba los que no deben compilar.
  Las dos cosas están en `GUIA.md`, «Probar tu código».
- `nexo repl` abre una consola: escribes código y ves el valor y el tipo. Recuerda variables, funciones y tipos, sigue
  después de un error, y tiene `:type`, `:effects`, `:cost`, `:load` y `:reset`. Está en `GUIA.md`, «Probar cosas en la
  consola».

**Corregido**

- `nexo check` se caía con un programa que tenía a la vez un `with` y un generador que guarda un recurso y un texto o
  una lista.

**Pendiente en la consola**

- Buscar en lo escrito y completar nombres con el tabulador. En Windows, las flechas ya recuperan lo anterior.
- Llamar a librerías de C.

**Pendiente en el formateador**

- Cambiar el nombre de un módulo, que es cambiar el de su archivo. Hoy lo dice y lo haces tú.
- `--add-contracts` no completa las funciones que se reciben (`F: Call(…)`), que también llevarán contrato.

## 0.2

Los 39 puntos del contrato para el núcleo del lenguaje se cumplen, medidos con 277 programas (`CONTRATO.md`).

**Nuevo**

- JSON, TCP y HTTP: `std.json`, `std.net` y `std.http`.
- Tipos asociados en los traits, y parámetros constantes: `struct Bloque<n: I64>`.
- Operadores, `a[i]` y `for` para tus propios tipos, con `Add`, `Index`, `Iterator` y los demás traits.
- Igualdad, orden, hash y texto propios de un tipo, escritos a mano o con `@derive`.
- Recursos propios: `impl Resource` se cierra solo y una vez.
- Entregar un solo campo con `move x.campo`.
- Porciones de lista: `xs[1..<3]`.
- `TryAdd`, `WrappingAdd`, `SaturatingAdd` y sus restas y productos en todos los enteros.
- Constantes y valores por defecto calculados al compilar.
- Contratos `with` también en traits, closures y funciones que se reciben.
- `if … else if …` con valor, sin paréntesis.

**Ahora se rechaza**

El contrato ya lo prohibía y la 0.1 lo dejaba pasar.

| Qué | Cómo arreglarlo |
|---|---|
| Copiar un `T` en un genérico que no lo pide, como en `fn Id<T>(x: view T) -> T { return x; }` | Añade `T: Copy`, o recibe el valor con `move` y entrégalo con `move` |
| Una constante o un valor por defecto que escribe, lee o mira la hora | Llama a esa función desde el programa |
| Un `with` que un trait o una closure promete y su código no cumple | Quita la promesa o lo que la rompe; el error dice qué llamada es |
| Usar métodos que otro módulo añade con `extend` a un tipo ajeno | Añade `use extension modulo.Tipo;` |
| Un caso de `match` que nunca se alcanza | Bórralo o ponlo antes |
| Una guarda `if` de `match` que cambia algo o tiene efectos | Haz esa parte dentro del caso |
| `impl Resource` con condiciones, como `impl<T: Format> Resource for Caja<T>` | Pon la condición en el tipo: `struct Caja<T: Format>` |
| Comparar, ordenar o resumir (`PartialEq`, `Order`, `Hash`) con código que escribe o espera | Haz solo el cálculo |
| Un `Result` que nadie mira | Usa `?`, `match`, o `let _ = …` |
| Recorrer con `for` un tipo que tiene `Next` y no dice que es un iterador | Añade `impl Iterator for Tipo` |
| Una función o un `impl` público que enseña un tipo o un trait privado | Ponle `pub` |
| Importar dos veces lo mismo, o dos cosas con igual nombre | Borra una o usa `as` |
| Dos traits con el mismo método en un tipo, sin decir cuál | `Trait.Metodo(x)` |

Muchos errores tienen ahora el código exacto del catálogo (`docs/adr/F0-CODIGOS.md`). Si una herramienta tuya mira
esos códigos, revísala.

De los programas del repositorio, solo dos de prueba necesitaron cambios, por la copia de `T`. Los otros 44 de la 0.1
dan lo mismo que daban, y ahora una prueba lo vigila.

## 0.1

El compilador nuevo: `nexo run`, `check` y `build`, la biblioteca básica y las librerías de C.
