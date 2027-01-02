# Novedades de Nexo

## Sin publicar

- **`nexo build` ya no necesita un compilador de C** en Linux, en Windows ni en los Mac con Apple Silicon: el código máquina y el ejecutable los escribe Nexo, con
  `--debug` y optimizado. Con `--debug`, un programa pequeño se construye en unas 5 centésimas de segundo. Con `--cc`, `--cpu` o librerías de C sigue yendo por C,
  y en los Mac con Intel, siempre. En Windows, si se construye `nexo` sin clang, no lleva esta parte y todo va por C como antes.
- **Lo optimizado va a la par de lo que daba el compilador de C**, con la misma memoria. En los quince programas que se guardan, medidos en las máquinas de GitHub, la mediana va
  entre la de C y un 2 % por delante, y el que peor sale, un 6 % por detrás. Cien mil líneas se optimizan en unos 5 segundos y medio, cuando por C eran casi tres
  minutos.
- **Arreglado: un programa optimizado podía no construirse en Linux**, con el aviso «un local sin sitio», si una función tenía muchas cuentas seguidas.
- **Arreglado: en Windows, construir `nexo` dos veces daba dos archivos distintos**, porque uno de sus trozos llevaba la hora. Los programas ya salían iguales.
- **La recarga de esos ejecutables tampoco lo necesita**, ni al cambiar un tipo, y un cambio entra en unas 3 décimas de segundo en vez de 1. Un cambio puede
  usar ya cualquier cosa de la biblioteca, aunque el ejecutable no la usara.
- **Arreglado: `math.Bits32(0.1)`, con el decimal escrito ahí mismo**, daba otro número en los ejecutables de `--debug` que hace Nexo sin C.
- **Arreglado: `%` con un número negativo entre una potencia de dos** podía dar mal en los ejecutables de `--debug` que hace Nexo sin C: `-1 % 2` daba 0.
- **Arreglado: `nexo run` con un texto de más de 24 partes**, contando las letras fijas, se paraba con «faltan sitios de paso».
- **Todo lo que no es un número tiene el mismo `HashOf`**: el de `0.0 / 0.0` podía ser uno con `nexo run` y otro en el ejecutable.
- **Escribir un decimal tarda entre 6 y 20 veces menos**, con las mismas cifras de siempre.
- **Un mapa aguanta claves elegidas para hacerlo lento**, como las que puede mandar alguien a un servidor: 20.000 pasan de 567 ms a 1. El orden no cambia.
- **Más runtime en Nexo**: la memoria, el reparto de tareas entre hilos, los textos, los decimales, las regiones, los bloques, lo que se lee de la consola y cómo
  crece una lista ya no están en C. Lo que sigue en C, y por qué, está en `ARQUITECTURA.md`.
- **Copiar, soltar, comparar, ordenar y escribir un valor está hecho una sola vez** para `nexo run` y para los ejecutables. Es el primer paso del generador de
  código propio. De paso, soltar datos con cientos de miles de niveles ya no falla en `nexo run` por falta de pila.
- **`test.StorageOf(texto)`** dice desde una prueba qué memoria tiene un texto, si la comparte con otro y si ya se ha soltado.
- `nexo run` va hasta 1,2 veces más rápido en programas que usan mucho la biblioteca.
- Una función genérica que llama a otra promete `no_alloc`, `no_io` y lo demás con los tipos y las funciones que le da, también de una en otra, y no con lo
  que haría cualquiera: `r.OrErr(42)` ya cabe donde cabía `r.MapErr(…)`.
- **`http.NewClient()` reutiliza las conexiones**: guarda la de cada equipo y la usa para lo siguiente que se le pida, también cifrada y por partes, con límites
  de cuántas y cuánto tiempo. Nunca repite por su cuenta un `Post`. En la misma máquina, una petición cifrada baja de 1.276 a 47 µs, y una sin cifrar, de 49
  a 35. `http.Get` y las demás siguen abriendo una cada vez. Está en la guía, en «JSON y red».
- **`edit xs.EditParts(a, b, c, d, fn(uno: edit, otro: edit) { … })` cambia dos partes de una lista a la vez**, sin copiar nada, y da `false` si se pisan. Vale para
  listas, `Array` y vistas.
- **`edit m.TryReserve(n)` en un mapa**: guarda sitio para `n` claves más, y si no queda memoria da un error, con el mapa entero.
- **`nexo explain NX-E0105` dice qué significa un error**, con un programa que lo da y el mismo arreglado. Están los 83, también con `--json`, y quien ve un
  error ve cómo preguntarlo. Todos juntos están en `ERRORES.md`.
- **Dos equipos distintos sacan el mismo ejecutable**, byte a byte, con `--no-hot` y el mismo compilador de C. Ahora también en Windows y macOS.
- `nexo check` dice ya si `Main` está escrita y no sirve para empezar, y no solo `nexo run` y `nexo build`.
- **`fs.OpenNew` crea un archivo solo si no existe**, también con `Path`: si ya hay algo con ese nombre da -9203 y no lo toca, aunque lo intenten varios a la vez.
- `fs.Rename` no pisa nunca lo que hay: ahora lo impide el sistema al mover. Antes, si el disco daba un error al mirar el destino, podía reemplazarlo.
- Sacar un valor grande de un resultado y devolverlo en otro, como en `let x = f()?; return Ok(move x);`, ya no lo copia por el camino.
- Con gcc, cambiar bytes de sitio en grupos de cuatro, como pasar gris y transparencia a color, vuelve a ir unas tres veces más rápido.
- **`SortBy` con una clave entera es hasta cuatro veces más rápido** en listas grandes, con la misma memoria: 6,4 millones de números pasan de 428 a 111 ns cada uno.
- **`Reserve` y `TryReserve` también en una tabla**, por filas y por columnas.
- La recarga ya no toma por bueno un archivo a medio guardar cuando el disco va muy lento: uno que se queda vacío espera diez segundos, y no uno.

## 0.10

**El compilador de Nexo está escrito en Nexo.** Se construye a sí mismo con solo un compilador de C, y ya no lleva nada de Rust. El lenguaje es el mismo, y
los ejecutables salen iguales. La última revisión con los dos compiladores es `90f6fb10`.

- **`nexo run` va entre 1,5 y 5,3 veces más rápido** en los programas de cálculo, sin gastar más memoria, y guarda los valores igual que un ejecutable.
- **Comprobar y construir programas grandes tarda menos**: comprobar 100.000 líneas, 0,65 s en vez de 0,96; construir tras un cambio, 1,2 en vez de 1,8.
- **Se instala con `sh construir.sh`**, o con `construir.cmd` en Windows: unos dos minutos, y sin conexión.
- En Windows, `fs.RealPath` da la ruta como se escribe siempre, `D:\carpeta`, sin `\\?\` delante.
- Un programa que lanza otros desde varios hilos ya no falla de vez en cuando con «el archivo está en uso» al arrancar uno recién escrito.

**Nuevo**

- **Varios casos de un `match` pueden compartir cuerpo**: `Op.Suma(x) or Op.Resta(x) => { … }`, también con números y textos y dentro de otros datos. Todos dan
  los mismos nombres, y uno que no se alcanza nunca se rechaza, como un caso de sobra. Está en la guía, en «Tipos propios».
- **Lanzar otros programas**, con `std.process`: esperar a que acaben, recoger lo que escriben, dejarlos en marcha y pararlos. Los argumentos llegan enteros, sin
  pasar por una consola. Y `std.env`: variables del entorno, la carpeta en que corre el programa, la de paso, su propio archivo y si es Windows.
- `fs.RealPath`, `fs.Modified` y `fs.CopyRights`; `console.OutputIsTerminal`; `text.IsLetter`, para las letras de cualquier alfabeto;
  `core.Each(move lista)`, que da los elementos ya propios en un `for`, y `MapErr` en un `Result`.
- **`nexo check --trust` dice en qué se confía sin comprobarlo**: las librerías de C, los módulos `unsafe mod` del programa y de sus paquetes, y lo que usa
  de la biblioteca que no es Nexo. De cada función, qué hay detrás, qué contrato se le cree, a cuáles llega y quién la llama. Con `--json`, para otro
  programa. Está en la guía, en «En qué se confía sin comprobarlo».
- **Un trabajo recibido sin saber cuál es dice qué promete**: `(Future<T> with {create(…), resume(…), cancel(…), drop(…)})`. Con él, quien lo espera, lo
  guarda, lo lanza como tarea o lo cancela puede prometer también. Se pide en una función `pub`, en el campo de un tipo y en lo que devuelve una función
  recibida, y un programa que ahí ponía `Future<T>` a secas ya no compila; `nexo fmt --add-contracts` lo escribe.
- **Los datos de una variante pueden llevar nombre**: `Caja(ancho: I64, alto: I64)` se crea con `Forma.Caja(3, alto: 2)`. El de `Some`, `Ok` y `Err` se
  llama `v`. Si un cambio en marcha los cambia de nombre o de sitio, pide `reload.Upgrade`, como con los campos de un `struct`.
- **`console.ReadLine` está escrita en Nexo**, y varios hilos pueden pedir líneas a la vez.
- **`pub(package)`**: lo ven todos los módulos del proyecto y ningún otro proyecto. Va en funciones, tipos, traits, constantes, alias, campos, `mod` y `use`.
  Está en la guía, en «Módulos».
- **Lo público solo nombra lo que se puede nombrar desde fuera**: una función `pub` que se alcanza desde otro proyecto y da un tipo de un `mod` privado ya no
  compila. Se arregla con `pub use package.modulo.Tipo;`, con `pub mod`, o poniendo `pub(package)` en la función. Vale también para campos, requisitos,
  alias y lo que recibe una función.
- **`Print` y lo que escribe en la consola no caben en una función con `no_block`**: en una tubería llena esperan a quien la lee. Tampoco cerrar un archivo, que
  puede tener algo por llegar al disco. Se arregla quitando `no_block`, o no escribiendo ahí; `no_alloc` y `no_suspend` siguen valiendo.
- **Una salida que ya nadie lee es un error que se puede atender**, también en un ejecutable: `console.Flush()` y las demás lo dan, en vez de que el sistema acabe el
  programa. Con `Print`, que no lo puede dar, acaba como antes, y ahora también en `nexo run`.
- `Writer.Finish`, `fs.WriteText`, `fs.WriteBytes` y las de añadir dan el fallo del cierre de verdad, no el de una copia.
- **Un número del código puede llevar exponente**: `1e-6`, `1E+3`, `6.02e23`. Es siempre un decimal, con los mismos bits que escrito entero.
- **Leer por partes**: `fs.OpenRead` y `Read`, con un tope de bytes y el mismo búfer, y `console.ReadBytes` para la entrada tal como llega.
- **Escribir por partes**: `fs.OpenWrite`, con `Write`, `WriteText` y `Finish`, que dice si algo no ha llegado. `fs.WriteBytes` y `fs.AppendBytes` toman también un
  trozo prestado, `list[a..<b]`. `console.WriteBytes` escribe bytes en la salida, y `console.Flush` la vacía ya, para avisar a otro programa.
- `text.CheckUtf8` mira si unos bytes son texto sin reservar nada, y dice dónde dejan de serlo. `xs.TryReserve(n)` da un error si no queda memoria.
  `time.CpuTicks` mide el tiempo de procesador que gasta el programa.
- **Cada `cli.Exit` guarda su código y su mensaje**: se pueden hacer varios, también en varias tareas, y devolver el que toque.
- **Un método por defecto de un trait promete solo lo que diga el trait**: una función genérica que prometía apoyándose en lo que hace el de por defecto ya no
  compila, porque otro tipo puede traer el suyo. Se arregla con `with` en la firma del método, dentro del trait.
- Una función genérica puede prometer aunque llame a otra con una closure escrita allí, como en `r.MapErr(fn(e: move I64) -> Fallo { … })`: cuenta lo que hace esa closure.
- `nexo build --map-path CARPETA=NOMBRE` cambia en el ejecutable el principio de las rutas del código: sale igual se compile donde se compile. `nexo version --verbose`
  dice de qué revisión salió el compilador.
- `nexo` empieza con menos memoria cuando hay un límite (`ulimit -v`), y `nexo.lock` se rechaza si sus tablas no son las que escribe Nexo.
- **Más maneras de leer y escribir números**: `parse.F32` con un solo redondeo, `parse.U64`, `parse.LooseF64`, y `text.ReadF64` y `text.ReadF32`, que dicen dónde acaba el
  número y si se ha perdido algo, y leen también `0x1.8p+1`, `inf` y `nan` si se les pide. `text.General` escribe con las cifras que cuentan, como `%.9g`.
- En `std.math`: `IsFinite`, `Bits32` y `FromBits32`, `Fma`, `Fmod`, `Hypot`, `Log1p`, `Expm1`, `Frexp`, `Ldexp`, `NextAfter`, `LeadingZeros`, `TrailingZeros` y `MulHigh`.
- En un `Map`: `Reserve`, `Visit`, para recorrerlo sin copiar, y `SetEntry`. En una lista: `EditTwo` y `Capacity`. `Map` en un `Option`.
- En un texto: `IndexOfByte`, `IsBoundary`, `Compact` y `text.ScalarAt`. En unos bytes: `AppendText` y `AppendScalar`.
- `@test` vale en una prueba que recibe un `test.Fixture`.
- `nexo help build` y `nexo build --help` explican cada orden, `nexo run -- uno dos` da los argumentos del proyecto de la carpeta, y `nexo build` tiene
  `--stack`, para la pila del programa, y `--cpu`, para las instrucciones de un procesador concreto.

**Arreglado**

- Con dos préstamos abiertos en un `await`, el error nombraba uno u otro según la vez; ahora, siempre el mismo.
- Una closure podía no compilar si miraba una variable hecha con `and` o `or` y listas o textos de paso: `let v = a or [n] != [1]`.
- Si el cálculo de una constante falla dentro de la biblioteca, el error dice en qué línea del programa.
- El C de una función con un bucle que se desborda podía salir distinto de una vez a otra, y entonces se recompilaba sin haber cambiado.
- En un ejecutable, si varios hilos llamaban a la vez a `console.ReadLine`, se perdían y se mezclaban líneas.
- `nexo fmt` ya no pide quitar el `_` de un nombre como `type_`, que sin él sería una palabra reservada.
- Un número con decimales sale en los errores como se escribe: `3.0`, y no `3`.
- Las líneas de `console.PrintError` de varios hilos o de varios programas a la vez ya no se mezclan en un ejecutable.
- Reconstruir un programa grande con la recarga encendida tardaba más con el cuadrado de su tamaño: con 100.000 líneas, 12,4 segundos tras cambiar
  una función. Vuelve a tardar 3,3.

- `math.Abs(-0.0)` da `0.0`, y el de un NaN, uno sin signo.
- `Lines` ya no se come un retorno de carro suelto al final, y `Replace` no se queda con más memoria de la que hace falta.
- Quitar una clave de un `Map` suelta su clave y su valor en ese momento, y no al crecer el mapa.
- `nexo lock` falla si no puede escribir `nexo.lock`, un proyecto con `path` y versión dice los dos, y un fallo del compilador de C dice si es de Nexo
  o de la instalación.
- `nexo check --trust` dice cuándo se copia un texto y cuándo se comparte.

**Más rápido, con el mismo programa**

- Un bucle que solo lee un número recibido con `edit`, como la posición donde se escribe, va igual de rápido que con una copia suya hecha antes: con GCC,
  hasta 20 veces más que antes. Y cuatro bytes seguidos, como los de un punto de color, se escriben de una vez: de 1,5 a 6 veces más rápido.
- Un valor grande que se mete en un campo, como en `Par(tabla, tabla)`, no pasa por una copia de en medio.
- Al recorrer un texto por letras, `s.ByteAt(i)` no vuelve a mirar si `i` cabe cuando la condición del bucle o un `if` ya lo ha dicho y nada ha cambiado desde entonces.
- Un `Map` ya no recalcula ningún hash al crecer, y quitar claves no lo deja más lento.
- **Leer una constante no la crea**: ya no solo las listas de números y textos, también las de `struct` y `enum`, un `Map`, un `Array` o un `struct` con
  todo eso dentro. Van hechas en el ejecutable, y `tabla[i].campo` cabe en una función `no_alloc`. Cambiar en marcha el tipo de una constante que alguien
  está recorriendo también vale.
- Sacar un elemento de una lista constante de textos ya no construye la lista: devolver uno de 119 no reserva nada.
- Leer líneas de la consola tarda menos de la mitad en un ejecutable si son cortas, 35 ns en vez de 84, y casi la cuarta parte menos si son de cien letras. La salida
  se muestra al ir a esperar más entrada, y no antes de cada línea: un programa que lee y escribe líneas tarda la tercera parte. Con `nexo run`, lo mismo
  que antes.
- `nexo run` contesta sin entrar en ella a una función que da siempre el mismo número o el mismo `Bool`, como la de un trait que no hace nada.
- `nexo run` hace más deprisa las cuentas con enteros y las llamadas: un bucle que solo calcula tarda un 40 % menos.

## 0.9

Un programa cambia sin pararlo, con sus datos vivos, y reparte el trabajo entre varios hilos también con `nexo run`. Lo mismo escrito va más
deprisa: en las comparaciones con Rust y C++ de `medidas/velocidad.md`, casi todo queda por debajo de vez y media. Y todas las pruebas se pasan en
Linux, Windows y macOS, en x86-64 y en ARM.

**Nuevo**

- **Cambiar un programa sin pararlo.** Si guardas un cambio mientras corre, entra sin reiniciar, con las variables, las conexiones y las tareas como
  estaban, también dentro de un bucle que no acaba y con varios hilos. Viene de serie en `nexo run` y en los ejecutables de `nexo build`, donde se
  construyeron; `--no-hot` lo quita. Lo que no cabe en un programa en marcha se dice, con su causa, y sigue el anterior. Con `--json`, un aviso por
  línea. Está en la guía, en «Cambiar un programa sin pararlo».
- **Cambiar un tipo sin perder los datos.** En `nexo run` y en un ejecutable, si cambia lo que lleva un `struct` o un `enum`, los valores vivos se convierten: solos, o con
  `impl reload.Upgrade<UsuarioV1> for Usuario` si hay que decir cómo. Todos o ninguno: si una conversión falla, el programa sigue como estaba. Módulo
  nuevo: `std.reload`.
- **Una vista para cambiar, en una variable.** `var s: Slice<T> = edit xs[a..<b];` da un trozo de la lista con el que se leen y se cambian sus
  elementos, sin copiar ni reservar. Vale para listas, campos, `Array`, bloques de `std.mem` y otra vista. Mientras existe, nadie más usa la
  lista: el compilador rechaza leerla, cambiarla, hacerla crecer, soltarla o hacer otra vista, y que `s` dure más que ella. No se duplica:
  copiada, guardada o devuelta, solo lee. Está en la guía, en «Tamaño fijo y vistas», y los casos dudosos en `CONTRATO.md`.
- **`executor: migrable` usa varios hilos también con `nexo run`, `nexo test` y en los módulos de Python.** Antes solo lo hacía un
  ejecutable. No hay que cambiar nada: el mismo cálculo tarda la mitad con cuatro procesadores.
- **Llamar a una función `async` y esperarla ya no reserva memoria.** Su marco va dentro del de quien la espera, y `with no_alloc` y
  `create(no_alloc)` se pueden prometer. Sigue reservando si el trabajo se devuelve, se guarda dentro de otra cosa, se lanza con `Spawn`, viene
  de un `dyn`, se llama a sí mismo o su marco pasa de 64 KB; si se había prometido que no, el error dice cuál es.
- **`edit xs.Reserve(n)` guarda sitio de una vez para `n` elementos más**, y `core.FillList(valor, n)` y `core.MakeList(n, f)` crean una lista
  ya llena, como `FillArray` y `MakeArray` con un `Array`.
- **Leer un texto sin copiarlo ni cortarlo.** `t.ByteAt(i)` da un byte, `text.NumberAt(t, i)` lee el número que empieza ahí y dice dónde acaba, y
  `math.Bits(x)` y `math.FromBits(n)` pasan un decimal a sus 64 bits y al revés.
- **Linux y macOS en ARM.** Todas las pruebas se pasan ya también en máquinas ARM de verdad con los dos sistemas. En macOS, para HTTPS hace falta
  `brew install openssl@3`, y el nombre de un archivo es siempre UTF-8: crear uno que no lo sea da el error de ruta que no vale.
- En una función genérica, `await x.Leer()` cuenta lo que promete el trait de `x`. Antes no se podía prometer nada.

**Arreglado**

- `parse.F64` y JSON leían como 0 un número con muchas cifras algo mayor que la mitad del más pequeño que existe,
  `2.4703282292062327208…e-324`. Todo decimal se lee ahora como el más cercano.
- Dos tareas de `executor: migrable` que llenaban a la vez dos listas de una misma `region(capacity: …)` se pisaban los datos.
- Después de prestar dos variables con `edit` a dos tareas de una región, la segunda seguía sin poder usarse al acabar la región.
- `nexo build --debug` de un programa grande fallaba si repartía tareas entre hilos y se compilaba con gcc, o si usaba una librería de C.
- Cada cambio en marcha de un ejecutable dejaba 1,5 MB más en el `nexo` que los prepara. Tras cien cambios se queda en 28 MB en vez de 172, y un servidor
  pequeño, en 5 en vez de 11.
- Con `nexo run`, un cambio que llegaba mientras un hilo esperaba a que otro soltase un `Mutex` podía parar el programa con «este `Mutex` ya está abierto aquí».
- Un ejecutable podía estropear su memoria si le llegaba una línea por la consola en el momento justo en que se convertían los valores de un tipo cambiado.
  Y si le habían llegado varias juntas, las que aún no había pedido se perdían con ese cambio.
- Un ejecutable con tareas entre hilos dejaba de recibir cambios después de cambiar un tipo tres veces, y seguía con lo último que tenía.
- Guardar un archivo despacio, cuando el editor primero lo vacía y luego lo escribe, ya no avisa de un programa con errores.
- En Linux, un ejecutable con una librería `.so` hecha sin decirle su nombre solo la encontraba donde estaba al construirlo. Ahora también a su lado.
- Un ejecutable perdía un cambio si en ese momento el sistema no le dejaba lanzar `nexo`. Ahora lo vuelve a intentar.
- `nexo repl` se cerraba al escribir una función `async` con una región sin haber puesto antes `use std.task`.

**Más rápido, con el mismo programa**

- **Los bucles `for i in a..<b` ya no comprueban en cada vuelta lo que se puede comprobar una vez**: los índices que avanzan con `i`, y los
  desbordes cuando los números son pequeños. Un programa que se sale o se desborda falla igual que antes, en la misma vuelta y con el mismo
  mensaje. Un filtro de imagen tarda la mitad.
- Un bucle que añade a una lista en cada vuelta pide el sitio de una vez.
- Leer un JSON tarda la mitad, y leer un número escrito, la tercera parte: van de ocho en ocho bytes y sin copiar cada trozo antes.
- Pedir y soltar memoria en trozos pequeños cuesta mucho menos: un programa que hace y deshace árboles tarda menos de la mitad.
- Lo mismo vale con varios hilos: cada uno pide y suelta en lo suyo, sin esperar a los demás.
- Leer un archivo con acentos o con letras que no son latinas cuesta menos: mirar que sea UTF-8 no depende ya de qué letras lleva. Y añadir un texto a
  otro vacío no lo copia.
- Los bucles de pocas vueltas, como los de un vector de tres o una matriz de cuatro por cuatro, se escriben vuelta a vuelta, y las funciones pequeñas
  se meten en quien las llama. Con números decimales se nota entre un tercio y cuatro veces.
- `nexo build` pide a gcc y a clang `-O3` en vez de `-O2`. Compilar cuesta lo mismo y un ejecutable ocupa un 15 % más. Sigue valiendo para cualquier
  procesador de 64 bits.
- Una cadena de funciones `async` que se esperan unas a otras tarda la tercera parte.
- Un texto de hasta 23 bytes va dentro del propio valor: crearlo, copiarlo y soltarlo no reserva memoria. Pasar un entero a texto, tampoco.
- `Map` guarda la clave junto a su valor y parte de su hash en la tabla, y el hash va de ocho en ocho bytes en vez de uno en uno. `HashOf`
  da otros números que antes.
- Copiar una lista o una parte suya se hace de una vez y con el sitio justo. Nuevo: `edit xs.Append(ys)`, con una lista, un `Array` o un trozo.
- `Sort` tarda la tercera parte con números, y no pide otra lista a cada vuelta.
- `F(xs[a..<b])`, donde `F` recibe `view List<T>` y nada más por donde cambiar `xs`, ya no copia el trozo en un ejecutable. Los costes de
  `nexo check --costs` lo siguen contando.
- Con Visual Studio 2022 17.14, las cuentas con enteros comprueban el desborde con el indicador del procesador.
- `nexo run` vuelve a ir deprisa con textos: `Words`, `Split`, `Trim`, `Replace`, `ToLower` y las demás de siempre se hacen de una vez.

Lo medido frente a Rust y C++, y cómo repetirlo: `medidas/velocidad.md`.

## 0.8

Dos formas de trabajar con el mismo lenguaje: arriba se programa sin pensar en memoria, y abajo se escriben colecciones propias, con todo
comprobado. Las firmas dicen qué promete cada función y de quién es lo que presta, y mucho más de la biblioteca está escrito en Nexo. Lo que hay
que cambiar en un programa de la 0.7 está en «Cambia».

**Cambia**

- **`with` es obligatorio en toda función `pub`.** Una que no lo lleva es un error, `NX-E1310`, y el error dice lo que cumple hoy:
  «escribe `with no_block, no_suspend, no_io`». Si no se quiere prometer nada, `with unrestricted`. En lo que no es `pub`, y en los
  métodos de un trait, sigue siendo opcional.
- **También en una función recibida o guardada**, sea pública o no: `F: Call(view I64) -> I64 with {call(unrestricted)}`, y lo mismo en un
  `dyn (Call(…) -> …)`. Si es parte de algo `pub`, dice las cuatro operaciones, `create`, `copy`, `call` y `drop`. Y una `async` que es
  `pub`, las suyas: `create`, `resume`, `cancel` y `drop`.
- Arreglo para las tres cosas: `nexo fmt --add-contracts`, con un archivo o la carpeta, escribe los que faltan sin prometer nada.
- **La lista que crece se llama `List<T>`.** Antes era `Array<T>`, que ahora es un error, `NX-E0111`: ese nombre queda para lo que
  tiene un tamaño fijo. También cambian `JoinLists`, `memory.RegionList`, `memory.NewList` y `memory.CopyList`, `x.ToList()` y
  `PersistentList.FromList`, que acababan en `Array`. `[1, 2, 3]` se escribe igual. Arreglo: `nexo fmt --migrate programa.n`, o
  con la carpeta, lo cambia todo de una vez en el programa y en sus módulos, sin tocar textos, comentarios ni la forma. Antes de
  escribir comprueba que el programa hace lo mismo. Guía: «Poner al día un programa».
- **Una función que guarda o devuelve algo de un tipo cualquiera, `T`, lo dice en su firma**, también con `T: Copy`. `T` puede ser una vista o
  una closure que mira variables de fuera, y quien llama tiene que saberlo. Es un error, con la cláusula que falta: `NX-E1319` si guarda, `NX-E1310` si es pública y
  devuelve. Arreglo: escribir lo que dice el error, `retains(x, in: self)` o `from(x)`.
- Una función o un método de la biblioteca que mira una parte de una lista, `xs[a..<b].IndexOf(x)`, y `for x in xs[a..<b]` ya no la
  copian: mientras tanto `xs` no se puede cambiar. Arreglo: guarda antes la parte, `let parte = xs[a..<b];`.
- `puerto.AcceptReady()` y `http.ServeOne(server, …)` piden `edit`, porque el puerto guarda las conexiones que aún no han dicho nada:
  `edit puerto.AcceptReady()?`, `http.ServeOne(edit server, …)`. `conexion.Async()` ya no puede fallar: sobra el `?`.

**Listas, tamaño fijo y vistas**

- **`Array<T, length: N>`**, con N elementos dentro del propio valor: ni crece ni reserva memoria. `let m: Array<F64, length: 9> = […]`
  tiene que llevar justo nueve. `core.FillArray`, `core.MakeArray` y `core.CopyArray` lo crean sin escribirlos. Una matriz de 3 por 3
  se multiplica nueve veces más rápido que con una lista. Va y viene de JSON.
- **`Slice<T>`**, una vista de una lista, de un `Array` o de una parte: `fn Suma(xs: view Slice<I64>)` recibe `xs`, `a` y
  `xs[1..<4]` sin copiar nada, y con `edit` los cambia donde están. Mientras existe, lo que mira no se puede cambiar.
  Guía: «Tamaño fijo y vistas».
- Los métodos que no cambian cuántos elementos hay, como `Sort` o `Map`, valen también para un `Array` y para una parte:
  `edit xs[0..<10].Sort()`.

**Préstamos en las firmas**

- **Devolver y guardar algo prestado.** Una closure con `view` o `edit`, o un trabajo `async` que usa variables de fuera, ya puede salir de
  una función y vivir dentro de un `Option`, un `Result`, un struct, un enum, una lista o un mapa, mientras exista lo que mira. Antes
  se rechazaba siempre. La firma dice de quién es con `from(x)`, `result_from(x)` y `retains(x, in: lista)`. Un programa que dejara
  un préstamo suelto no compila. Guía: «Devolver y guardar algo prestado».
- **Un `Slice` también sale de una función y se guarda** en un struct, un `Option`, una lista o un mapa: los campos de una línea son
  trozos de ella, y sirven de clave de un `Map`, sin copiar nada. `ToText()` vale para un trozo de bytes. Por una vista guardada solo se
  lee; para cambiar lo que mira, `edit xs[a..<b]` en una llamada.

**Contratos**

- La biblioteca dice qué promete cada una de sus funciones: se ve con `nexo doc std.json.Parse`.
- Al recibir una función se puede exigir algo de crearla, copiarla y soltarla, no solo de llamarla. Con `drop(no_io)`, quien la recibe
  con `move` ya puede prometer `no_io`. Una closure puede prometer lo mismo de sí misma.
- El contrato de una función de C cuenta: con `with no_io` en su `unsafe mod`, quien la llama puede prometerlo también.
- Una función genérica que en un `match` trata el `None` aparte ya puede prometer `no_io`: antes se le contaba que cerraba lo que
  ahí no hay.
- Guía: «Promesas de una función».

**Memoria a mano**

- **Memoria a mano.** En un `unsafe mod`, `std.mem` da bloques con sitios vacíos (`Allocate`, `Init`, `Take`, `Free`, `b[i]`) y
  `std.alloc`, quien los reparte: `Heap`, `NewBudget` con un tope de bytes, o uno propio con el trait `Allocator`. Con eso se
  escribe en Nexo una lista que crece, también de recursos. Todo se comprueba al ejecutar: un sitio vacío o fuera del bloque
  para el programa y dice dónde. `mem.SizeOf<T>()` y `mem.AlignOf<T>()` valen en cualquier módulo. Guía: «Memoria a mano»;
  ejemplo: `ejemplos/lista`.
- En la memoria a mano, `b[0..<n]` da un `Slice` de esos sitios, `mem.Disown` y `mem.Adopt` dejan que un bloque tenga varios dueños, y
  `mem.OffsetOf<T>("campo")` dice dónde empieza un campo.
- **`@storage`**: una colección propia que se copia con `let b = a;`, como las del lenguaje. Encima del struct,
  `@storage(element: T, copy: Copiar, drop: Soltar)` dice qué guarda y con qué funciones se copia y se suelta. Se copia si se copia lo que
  guarda. Guía: «Que se copie como las del lenguaje»; ejemplo: `ejemplos/lista`.
- **`std.atomic`**: un número que cambian varias tareas a la vez, en varios hilos, sin abrir nada: `let vistos = atomic.New(0)` y
  `vistos.FetchAdd(1)`. También con un sitio de un bloque. Guía: «Varias cosas a la vez».

**La biblioteca, en Nexo**

- **El texto y los números están escritos en Nexo.** Buscar, partir, recortar, cambiar, mayúsculas, letras con `Graphemes`, y leer y
  escribir números eran 23 funciones hechas dos veces, en Rust y en C. Hacen lo mismo, con los mismos errores. En un ejecutable, los
  decimales van de 2 a 10 veces más rápido y `Graphemes`, de 2 a 3; lo demás tarda entre lo mismo y el doble, siempre menos de
  una millonésima de segundo en un texto corto.
- **`std.math`, los textos de los errores y las rutas, también en Nexo.** Son otras 17 funciones. `Exp`, `Ln`, `Pow`, `Sin`, `Cos` y `Atan2` dan
  ahora exactamente lo mismo en Linux, en Windows, en `nexo run` y en un ejecutable. Antes cada sistema ponía las suyas, así que en
  uno de cada 500 resultados cambia la última cifra. En un ejecutable tardan lo mismo que las de C, y con gcc `Exp` pasa de 3 a 6
  milmillonésimas de segundo; en `nexo run`, de 10 a 70 millonésimas.
- **`std.fs`, también en Nexo.** Leer hasta el final, mirar que el texto sea UTF-8, ordenar una carpeta, crear las de en medio o borrar uno de
  solo lectura en Windows se hacía en Rust y en C. Fuera queda una llamada al sistema por función. Los errores y sus textos son los mismos.
- **`std.net`, también en Nexo.** Las líneas, los topes, los plazos, probar cada dirección de un equipo y guardar las conexiones calladas se
  hacían en Rust y en C. Fuera queda abrir, recibir, enviar y esperar, y el cifrado, que es el del sistema. Un servidor en un ejecutable
  atiende entre un 3 y un 10 % más de peticiones por segundo que en la 0.7.
- **Lo que cuesta.** `nexo run` interpreta la biblioteca como el resto del programa, así que ahí el texto va de 10 a 100 veces más lento que en la
  0.7 (partir una línea en palabras, 25 millonésimas de segundo) y un servidor atiende la mitad de peticiones. En un ejecutable, las
  funciones de texto cortas tardan hasta el doble. Para mucho
  texto o mucha carga, `nexo build`.
- `texto.Repeat(n)` con muchas vueltas es de 10 a 20 veces más rápido, y `ToLower` y `ToUpper` no copian lo que ya está como se pide.
- Lo que la biblioteca no hace en Nexo está contado en CONTRATO.md, función por función y con su motivo.

**Lo demás**

- Leer una lista constante de números o textos no reserva memoria ni la crea cada vez.
- Un programa que se queda sin pila con valores grandes lo dice y no se cae.
- Una constante que lleve un `task.Mutex` se rechaza diciendo por qué. Antes decía que el valor era demasiado grande.

**Arreglado**

- Con `executor: migrable`, una tarea que seguía trabajando al acabar su región podía leer una variable declarada dentro de ella y ya
  soltada. Ahora se acaba primero con las tareas.
- Con `executor: migrable`, dos tareas que añadían texto a copias del mismo `String` podían escribir una encima de la otra.
- `nexo fmt --fix-names` se negaba a cambiar nombres en un programa con una constante que no es un número, como `0.0 / 0.0`.

## 0.7

Tres aplicaciones enteras escritas con Nexo, y lo que hubo que arreglar para que funcionaran bien con mucha carga. Todo lo que la 0.6
aceptaba sigue compilando y da lo mismo, salvo lo de «Cambia».

**Cambia**

- Un programa que no pudo escribir toda su salida, por ejemplo porque el disco se llenó, termina con código 1 y lo dice. Antes
  terminaba con 0 y dejaba un trozo que parecía bueno. No hay que cambiar nada. Un programa sin salida, como uno de ventanas, sigue
  igual.

**Lenguaje y biblioteca**

- **Nombres de campo en JSON.** Encima de un campo, `@json(name: "full_name")` cambia cómo se llama en JSON y `@json(skip)` lo
  deja fuera, con `@derive(JsonEncode, JsonDecode)`. Al leer, un campo que se deja fuera es `None`, así que tiene que ser un
  `Option`. `nexo doc` enseña los dos, y `nexo fmt --fix-names` ya puede cambiar el nombre de un campo que lleva el suyo en
  JSON. Guía: «JSON y red».
- Con un campo abierto con `with`, o recorrido con `for edit`, los demás campos del mismo valor se pueden leer:
  `with self.cuenta.Lock() as n { n += self.paso; }`. Antes había que copiarlos fuera.
- `resultado.OrErr(otro)` cambia el error de un `Result`, como ya hacía con un `Option`.

**Red**

- Un servidor aguanta una avalancha de llamadas. Con 200 clientes de golpe en Linux, una de cada cien tardaba un segundo; ahora,
  40 milésimas. En Windows se rechazaban las que no cabían en la cola, y ya no.
- Abrir una conexión a una dirección escrita con números, como `127.0.0.1`, cuesta en Windows la mitad.

**Errores más claros**

- `edit` delante de un valor nuevo dice que hay que guardarlo antes.
- Al llamar a una función que un tipo no tiene, `tls.Trust.Load(…)`, o a una variante que no existe, se dicen las que hay.
- Abrir como principal un archivo que usa `super.` explica que hay que abrir el que lo carga.

**Ejemplos**

- Tres aplicaciones enteras en `ejemplos/validacion`: una orden, un servidor y una simulación, cada una en su versión sencilla y
  en la que hace más. Las cifras están en `medidas/aplicaciones.md`.

## 0.6

Varias cosas a la vez, HTTPS, letras, datos que no son texto y programas de cien mil líneas. Todo lo que la 0.5 aceptaba sigue
compilando y da lo mismo, salvo lo de «Cambia».

**Cambia**

- Se rechaza dar en la misma llamada algo con `edit` y una función escrita ahí mismo que lo lee:
  `Cambiar(edit xs, fn() { Print(xs); })`. Leía la lista mientras otro la cambiaba, y podía leer memoria ya soltada.
  Arreglo: guarda antes una copia de lo que la función necesite.
- `move f(…)` entrega la closure `f`, y después ya no se puede usar. Antes ese `move` no hacía nada. Arreglo: quítalo si la
  llamas otra vez.
- Si tu programa añade con `extend` a una lista, un texto, un entero o un mapa un método que ahora trae la biblioteca (`Map`,
  `Filter`, `SortBy`, `Graphemes`, `ToBytes`, `Edit`, `EditOr`, `View`…), gana el de la biblioteca, como con los que ya
  había. Arreglo: cambia el nombre del tuyo.
- El servidor ya no corta la conexión después de cada respuesta, salvo que se lo pidan con `Connection: close`. Arreglo, en un
  cliente hecho a mano que leía hasta el corte: manda esa cabecera, o mira `Content-Length`.
- `http.Get("https://…")` ya no da el error -9603: hace la petición. No hay que cambiar nada, salvo que contaras con ese error.
- `fs.ListDir` da el error -9211, y no el del contenido de un archivo, si un nombre de la carpeta no es texto. Arreglo: mira
  ese número, o usa `fs.Path`, que lleva cualquier nombre.
- Un tipo que llevaría dentro más de cien mil campos es un error, `NX-E0003`. Antes el compilador se quedaba colgado. Arreglo:
  guarda parte de él en una lista.
- Hay tres módulos nuevos, `std.core`, `std.task` y `std.tls`. Un archivo tuyo que se llame igual sigue siendo tuyo.

**Varias cosas a la vez**

- **Tareas.** `async fn` y `await`, y tareas que se lanzan en una región con `r.Spawn(…)`: al salir de ella ninguna queda
  suelta, y lo que tenían se cierra. Se pueden cancelar y poner un tiempo límite. El compilador rechaza que dos tareas cambien
  lo mismo, también a través de una closure; para compartir hay `task.Mutex`, canales con sitio limitado y actores. Con
  `executor: migrable`, las tareas de una región se reparten entre los procesadores. Guía: «Varias cosas a la vez».
- **Closures `async`.** `async fn [move datos](…) -> T { … }` escribe un trabajo donde se usa, también para lanzarlo como
  tarea. Se llama una vez, con `move f(…)`.
- **Métodos `async` en un `dyn`.** `await fuente.Leer()` con cualquier tipo que cumpla el trait.
- **Pruebas `async`.** `nexo test` ejecuta también las `async fn TestAlgo()`.

**Red**

- **HTTPS.** `http.Get("https://…")` y las demás funciones, comprobando siempre quién contesta, y `edit server.Secure(identidad)?`
  para servirlo con tu certificado. El cifrado es el del sistema: Schannel en Windows y OpenSSL en Linux. `std.tls` lee los
  certificados, y `Secure` cifra también las conexiones de `std.net`. Guía: «HTTPS».
- **El servidor HTTP atiende muchas conexiones a la vez**, mantiene abierta la de quien pide varias cosas y se cierra bien: con
  Ctrl+C o `server.Stopper()` deja acabar lo que está en curso y vuelve. Con `http.AttendAsync`, tu función puede esperar
  a otro servidor mientras se contesta a los demás. Los programas que ya usaban `http.Serve` no hay que tocarlos.
- **HTTP por partes.** `http.AttendParts`, `http.Open` y `http.Upload` leen y escriben cuerpos a trozos, también de bytes, sin
  tenerlos enteros en memoria. En `std.net`, `Read` y `WriteBytes` hacen lo mismo sin HTTP.
- **Rutas de un servidor.** `req.Match(http.Method.Get, "/libros/:id")` da lo que hay en cada hueco.

**Programas grandes y velocidad**

- `nexo build --debug` compila un programa grande por partes, varias a la vez, y guarda lo ya compilado: tras un cambio solo se
  vuelve a compilar lo que toca. Con cien mil líneas en Linux, de 36 segundos a 10 la primera vez y a 3 las siguientes. Está al
  principio de la guía, y las medidas, en `medidas/escala.md`.
- `nexo check` tarda menos de la mitad en un programa así, y una lista con decenas de miles de valores ya no lo atasca.
- `--times`, con `nexo check` o `nexo build`, dice cuánto ha tardado cada parte y la memoria usada.
- Recorrer una lista con un índice calculado, como `datos[i * n + j]`, es hasta tres veces más rápido, con las mismas
  comprobaciones. Multiplicar matrices tarda ya lo mismo que en C.

**Funciones, listas y mapas**

- **Closures de un solo uso.** Una closure puede entregar con `move` lo que capturó: se llama con `move f(…)`, y quien la
  recibe la pide con `CallOnce`. Guía: «Funciones».
- `xs.Map(…)`, `xs.Filter(…)` y `edit xs.SortBy(…)`, que ordena por lo que dé una función, también lo que no se puede copiar,
  y con `descending: true` al revés. Guía: «Transformar, elegir y ordenar».
- `edit m.Edit(clave, fn(v: edit) { … })` cambia un valor de un mapa donde está, sin copiarlo; `EditOr` lo añade antes si falta,
  y `View` lo mira. Guía: «Mapas».

**Texto, archivos y números**

- `texto.Graphemes()` da las letras de un texto, cada una como otro texto: `for letra in t.Graphemes()`. Un acento suelto, una
  bandera o una familia de emojis van enteros, según Unicode 18. Guía: «Valores y texto».
- `Bytes` guarda datos que no son texto, con todo lo de una lista. `ToBytes` y `ToText` pasan de uno a otro, y `fs.ReadBytes`,
  `fs.WriteBytes` y `fs.AppendBytes` leen y escriben cualquier archivo.
- **Nombres de archivo que no son texto.** `fs.Path` lleva cualquiera, con las funciones de `std.fs` como métodos:
  `carpeta.ListDir()?`, `ruta.ReadBytes()?`. En `std.cli`, `args.Path("archivo")` y `cli.Paths()?`. Guía: «Consola y archivos».
- `n.TryU8()` convierte y da un error si no cabe, `n.WrappingU8()` da la vuelta y `n.SaturatingU8()` se queda en el límite,
  entre todos los enteros. `core.U8(n)?` hace lo mismo que el primero. Guía: «Porciones, enteros y constantes».
- `BitAnd`, `BitOr`, `BitXor`, `BitNot`, `ShiftLeft`, `ShiftRight`, `RotateLeft` y `RotateRight`, para enteros sin signo.

Hay dos ejemplos nuevos, `sha256.n` y `particulas.n`, que reparte un cálculo entre procesadores. Otros cuatro usan lo de arriba:
`registros.n` tiene 137 líneas menos.

## 0.5

Memoria que se puede explicar, valores de tipos distintos juntos, versiones de lo mismo, proyectos propios y la biblioteca
de cada día. Todo lo que la 0.4 aceptaba sigue compilando y da lo mismo, salvo lo de «Cambia».

**Cambia**

- **`no_alloc` es más estricto.** Se rechaza una función que lo promete y llama a algo de `std.fs` o `std.net` que prepara
  una ruta o una dirección para el sistema, a `text.FromBytes` o a `text.FromScalars`: reservan memoria y antes no se decía.
  Arreglo: quita `no_alloc` de esa función, o llama a eso fuera de ella y pásale el resultado. `nexo check programa.n --costs`
  dice el sitio exacto y a quién llama hasta llegar.
- El primer `--` detrás del archivo ya no llega al programa: separa lo de `nexo` de lo suyo. Si tu programa lo espera, escríbelo
  dos veces.
- Tres nombres más en la biblioteca: `std.log`, `std.persistent` y `std.shared`. Un archivo tuyo que se llame igual sigue siendo
  tuyo.

**Memoria**

- `nexo check programa.n --costs` dice en qué sitios puede reservar memoria cada función y qué promesas de `with` cumple ya.
  Separa lo comprobado, lo que depende de los datos y lo que no se sabe. Guía: «Dónde reserva memoria cada función».
- `std.persistent`: `History` guarda versiones de un valor para deshacer y rehacer, con un límite. `PersistentList` y
  `PersistentMap` comparten memoria entre versiones: guardar una de un millón de elementos y cambiar uno cuesta 0,002 ms, y no
  2. A cambio, leer al azar es unas diez veces más lento que en un `Array`. Guía: «Muchas versiones de lo mismo».
- `std.shared`: `Shared(x)` es un valor que comparten todas sus copias hasta que una lo cambia, con `PrepareUnique` o, sin
  reservar nunca, con `TryEdit`. Guía: «Un valor compartido».
- Una arena se clona con `Clone` o `CloneAs`: la copia tiene sus propios identificadores y sus enlaces apuntan a ella. Guía:
  «Arenas».
- Imprimir un struct, un enum o una lista ya no reserva memoria. Usar una constante de texto, leer números de un JSON y
  `parse.F64`, tampoco, y `no_alloc` lo sabe.

**Lenguaje**

- `dyn Trait`: un tipo en el que cabe cualquier valor que cumpla el trait. `Array<dyn Pago>` guarda juntos tipos distintos,
  `view dyn Pago` presta cualquiera sin copiarlo y `dyn (Call(view I64) -> I64)` guarda funciones. No reserva memoria. Guía:
  «Valores de tipos distintos juntos: `dyn`».
- Las funciones de un trait que no actúan sobre un valor se llaman por el tipo: `T.Nuevo()` y `I64.FromJson(dato)`.

**Biblioteca**

- **JSON a tus tipos.** `@derive(JsonDecode)` y `json.Decode<Cliente>(texto)` comprueban tipos y rangos, y el error dice el
  sitio: `clientes[2].edad: 300 no está entre 0 y 255`. Los enteros pequeños y `F32` se escriben también. `nexo check
  programa.n --expand` enseña el código que escribe cada `@derive` de JSON. Guía: «JSON y red».
- **Argumentos.** `std.cli` lee las opciones que declara el programa (`Text`, `Int`, `Float`, `Path`, `Choice`, `Flag` y órdenes
  dentro de órdenes), las comprueba y escribe solo la ayuda de `--help` y los errores. Termina con código 0 tras la ayuda y 2
  si un argumento no vale; `cli.Exit(3, "motivo")` da el que quieras, sin saltarse la limpieza. Guía: «Argumentos de la línea
  de órdenes».
- **Registro.** `std.log` escribe líneas con nivel, mensaje y campos en la consola, un archivo o la memoria, como texto o un
  objeto JSON por línea. Los campos de `hide:` y los valores de `log.Hide` salen como `[oculto]`. Lo que no se puede escribir
  se cuenta y se avisa. Guía: «Registro».
- `math.Min`, `math.Max` y `math.Abs` valen para cualquier número. Un `Json` y una fecha se pueden imprimir.

**Proyectos y herramientas**

- **Proyectos y librerías propias.** Con un `nexo.toml`, un programa usa otros proyectos de tu disco: `dinero = { path =
  "../dinero" }` y en el código `dinero.De(12, 5)`. Sin `nexo.toml` no cambia nada. Guía: «Varios archivos y otros proyectos».
- `nexo.lock` guarda la versión de cada dependencia. Si una cambia, el programa no compila hasta que lo aceptas con
  `nexo lock`; `nexo lock --check` dice si algo ha cambiado.
- `nexo doc std.json.Parse` enseña lo que publica un programa, una dependencia o la biblioteca, con firmas, promesas y
  comentarios. Guía: «Leer la documentación».
- **Pruebas con lo suyo preparado.** Una prueba puede recibir parámetros de tipos con `test.Fixture`, que `nexo test` prepara y
  suelta. Un archivo que empieza por `// compile_fail NX-E0412` prueba que ese programa no compila, y por ese error. Guía:
  «Probar tu código».
- `nexo build --python programa.n` crea un módulo que Python importa, con las funciones `pub` del archivo. Un `Err` llega como
  excepción. Vale para Python 3.11 y siguientes. Guía: «Usar Nexo desde Python».
- Para agentes, `--costs`, `--expand` y `nexo doc` tienen también salida con `--json`.
- Diez programas largos de ejemplo, cada uno con sus pruebas: un intérprete, una máquina virtual, una hoja de cálculo, un
  inventario en varios archivos, un generador de webs, un compresor, una caché TCP y otros.

**Errores**

- El compilador da todos los errores en una vuelta, sin repetir los que solo son consecuencia de otro.
- Más de setenta dicen ahora qué escribir: la firma que se esperaba, los casos de un `enum`, el nombre parecido que sí existe,
  cómo soltar un préstamo, y qué usar en lugar de lo que otros lenguajes tienen y Nexo no.
- Un fallo dentro de la biblioteca, como una región llena o un índice que no vale, se señala en tu línea y no en la suya.
- Cuando dos `impl` chocan, el error dice dónde está el otro.

**Corregido**

- En código genérico, llamar a un método de un trait con argumentos con nombre, o dejando los que tienen valor por defecto,
  fallaba si el `impl` llamaba a los parámetros de otra forma. Ahora mandan los nombres del trait.
- Una función genérica con promesas de `with` se rechazaba de más al llamar a otra con los tipos ya sabidos.
- Una función genérica que se llamaba a sí misma con un tipo que lleva dentro el suyo no compilaba sin escribir los tipos.
- `nexo run` se paraba con un argumento que no era UTF-8; ahora llega con `U+FFFD` en su sitio, como en el ejecutable.

**Pendiente**

- Cambiar el nombre de un campo en JSON, o dejarlo fuera.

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
