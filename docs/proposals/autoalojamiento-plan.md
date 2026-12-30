# El compilador de Nexo, escrito en Nexo: plan por etapas

27 de diciembre de 2026, sobre `main` 46ade673 (0.9.0). **Aceptado por el propietario el mismo día, con cuatro ajustes**, que ya
están dentro: un trozo difícil del comprobador al principio (§5), medidas de extremo a extremo (§4.2), las garantías con pruebas
propias (§4.3) y lo que viene después escrito como compromiso (§9). Los ensayos que se citan están en
`compilador/ensayos/autoalojamiento/`, en la rama `autoalojamiento-plan`; no son el principio del paso y no se unen a `main`.

## 1. En corto

- **Merece la pena empezar ya.** Nexo escribe un compilador igual de rápido que Rust y con el mismo resultado. Faltan piezas
  pequeñas de biblioteca, ninguna del lenguaje que bloquee.
- **Aún no está demostrado que el compilador entero iguale a Rust.** Lo difícil es el comprobador, así que un trozo de verdad suyo va
  justo después de preparar, y no tras nueve sesiones.
- **Es largo:** unas 26 piezas del tamaño de una sesión.
- **Hasta el final no cambia nada para quien usa Nexo.** El compilador nuevo crece al lado, en su carpeta. `main` sigue
  saliendo con el de Rust hasta que el nuevo pasa todo, y entonces se cambia de una vez.
- **La recarga en caliente no queda nunca a medias.** Sigue entera en Rust hasta el cambio, y no hay cambio sin ella.
- **Quitar Rust es un hito, no el final.** Quedan el compilador de C y unas 5.000 líneas de runtime en C. Son deuda temporal (§9).

## 2. Qué se ha medido

En Linux, cuatro procesadores Xeon a 2,3 GHz, 15 GB, clang 18. Tiempos: la mejor de varias vueltas, que basta para
ensayos y no para cerrar etapas (§4.2). No se ha medido en Windows, en Mac ni en ARM.

### 2.1 Mismo resultado, mismo tiempo

| Ensayo | Con qué se compara | Resultado | Rust | Nexo |
|---|---|---|---:|---:|
| Lexer | los 1.575 `.n` del repositorio, 380.571 piezas | todas iguales | 27,3 ms | 21,5 ms |
| Parser | los mismos, 1,64 MB | el árbol entero, igual, con sus errores | 34,4 ms | 33,4 ms |
| Un pase de la IR (usar algo ya movido) | 57.759 funciones, 1,75 millones de instrucciones, 3.902 errores provocados | igual | 79 ms | 63 ms |
| Forma del comprobador (tablas de tipos, funciones compartidas) | 4.333 funciones | igual | 24 ms | 21 ms |

- **Memoria** al leer y analizar todo: 58 MB en Rust, 60 en Nexo.
- **Programas estropeados a propósito:** 60.000, con unos 42.000 errores y 210 mensajes distintos. Solo hay dos clases de
  diferencia: si una letra rara como `µ` cuenta como letra (falta en la biblioteca) y un decimal que un mensaje escribe `0`
  en vez de `0.0`.
- **Memoria segura:** los ensayos, compilados con los detectores de gcc, no dan ni un acceso malo ni una fuga.
- **Con `nexo run`** el lexer y el parser tardan 2,1 y 1,5 s, entre 45 y 75 veces más que en Rust. Sirve para comprobar, no para trabajar.

El tercer ensayo es solo un pase, y el cuarto copia la forma del comprobador y no sus reglas. Prueban que el modo de
escribirlo sirve; no prueban que las 13.500 líneas de comprobar y bajar a IR salgan a la primera.

### 2.2 El intérprete puede mejorar al pasar

Ensayo de un intérprete con la memoria seguida, como la de C, compilado con Nexo. Proceso entero, en milisegundos:

| Programa | `nexo run` de hoy | Ensayo |
|---|---:|---:|
| Fibonacci de 32 | 306 | 188 |
| Criba de 3 millones | 661 | 299 |
| Matrices de 160 | 505 | 215 |
| Puntos | 284 | 169 |

Es un núcleo: no lleva texto, ni hilos, ni recarga, ni el sitio de cada fallo. Parte de esa ventaja se perderá al ponerlos.

### 2.3 Aguanta el tamaño

Un programa de 79.137 líneas, 18 copias de los módulos de los ensayos. Es más grande que el compilador entero:

| Operación | Tiempo | Memoria |
|---|---:|---:|
| `nexo check` | 0,85 s | 161 MB |
| Construir sin optimizar, desde cero | 9,2 s | |
| Construir sin optimizar, tras un cambio | 2,9 s | |
| Construir optimizado | 158 s | 711 MB, del compilador de C |

El C que sale ocupa 13,4 MB, 2,4 comprimido, y es igual en todos los sistemas.

### 2.4 El comprobador sale igual (etapa P, hecha)

Está en la rama `autoalojamiento-prueba`: 9.163 líneas de Nexo que leen, analizan, resuelven nombres y tipos, comprueban
genéricos, traits, `match`, closures y préstamos, y bajan a la IR. Se compara lo que da con lo que da Rust antes de rematar las funciones:
la IR instrucción a instrucción, con sus tipos y su sitio en el archivo, y los errores con su código, su texto y su ayuda.

| Con qué | Cuántos | Iguales |
|---|---:|---:|
| Programas del repositorio que cubre: 295 buenos y 553 malos | 848 | 848 |
| El propio comprobador, que se comprueba a sí mismo | 1.426 funciones | todas |
| Once copias suyas, 100.618 líneas | 11.894 funciones | todas |
| Programas estropeados al azar en sus tipos, préstamos y sentencias | 6.208 | 6.208 |
| Programas estropeados al azar en cualquier palabra | 10.190 | 10.188 |

Los dos que no: un mensaje escribía `3.0` donde Rust escribe `3`. Está corregido. Los estropeados dan 59 códigos de error distintos.

| Entrada | Nexo, mediana (p95) | Rust, mediana (p95) | Memoria, Nexo y Rust |
|---|---:|---:|---:|
| 9.163 líneas, 20 vueltas | 229 ms (280) | 309 ms (406) | 46 y 49 MB |
| 100.618 líneas, 6 vueltas | 1,95 s (2,46) | 3,13 s (3,95) | 382 y 382 MB |

**Lo que no cubre:** `async`, `dyn`, regiones, tablas, memoria a mano, bibliotecas de C y paquetes, ni las promesas de los contratos, que van
después de donde se compara. Por eso quedan fuera 706 de los 1.554 programas. Eso sigue siendo trabajo de E4 y ahí puede haber sorpresas.

### 2.5 Leer y dar formato (etapa E1, hecha)

Está en `compilador/nexo/`, y `tests/autoalojamiento.rs` lo compara con Rust en cada batería: piezas, árbol con sus posiciones, errores,
formato, contratos que faltan y nombres. Coinciden los 1.593 `.n` del repositorio como ejecutable, uno de cada ocho con `nexo run`, y
36.000 programas estropeados al azar.

| Entrada | Nexo, mediana (p95) | Rust, mediana (p95) | Memoria, Nexo y Rust |
|---|---:|---:|---:|
| 5.619 líneas, las suyas | 98 ms (130) | 144 ms (188) | 20 y 20 MB |
| 67.428 líneas en varios archivos | 1,1 s (1,3) | 1,7 s (2,1) | 20 y 20 MB |
| Un archivo de 85.750 líneas | 0,55 veces lo de Rust | | 529 y 705 MB |

### 2.6 Escribir el C (etapa E2, hecha)

El emisor en Nexo recibe el programa ya comprobado por Rust y escribe el mismo C, byte a byte, con las copias rápidas de los bucles:

| Con qué | Iguales |
|---|---:|
| Programas con `Main` del repositorio | 561 de 561 |
| Programas al azar: de tipos, de bucles que se desbordan y de préstamos | 1.372 de 1.372 |
| Repartido en varios `.c`, uno de cada seis | 87 de 87 |

| Entrada | Nexo, mediana (p95) | Rust, mediana (p95) |
|---|---:|---:|
| El propio compilador, 3 MB de C | 44 ms (47) | 94 ms (98) |
| 100.000 líneas, 16 MB de C | 281 ms (299) | 448 ms (486) |
| Lo mismo en varios `.c` | 327 ms (358), con un hilo | 364 ms (447), con cuatro |

Al compararlos salió un fallo de Rust: el C de una misma función podía salir distinto de una vez a otra, según el orden de una tabla. Está
corregido. La caché de lo ya compilado se hizo en E6, con quien lanza el compilador de C.

### 2.7 Comprobar y bajar (etapas E3 y E4, hechas)

Está todo el comprobador: módulos y paquetes, tipos, traits, genéricos, `match`, closures, `async`, `dyn`, regiones, tablas, memoria a mano,
bibliotecas de C, préstamos, promesas de los contratos, y las constantes, que se calculan al compilar. Los pases de E3 van dentro, porque
la IR de Rust sin ellos no se puede comparar. Se compara la IR final, instrucción a instrucción, con sus tipos y su sitio en el archivo, o
los errores, con su texto y su ayuda.

| Con qué | Iguales |
|---|---:|
| Los `.n` del repositorio: 561 buenos y 1.066 malos | 1.627 de 1.627 |
| Los que tienen `Main`, con lo que hace convertido en una constante | 1.224 de 1.224 |
| Programas al azar: de tipos, de bucles y de préstamos | 4.000 de 4.000 |
| Los mismos, convertidos en constante | 4.000 de 4.000 |
| Programas del repositorio estropeados al azar | 10.000 de 10.000 |

Aparte de las diferencias corregidas en Nexo, salieron dos fallos de Rust, ya corregidos: con dos préstamos abiertos en un `await`, el
error nombraba uno u otro según la vez; y si una constante fallaba dentro de la biblioteca, no decía en qué línea del programa.

| Entrada | Nexo, mediana (p95) | Rust, mediana (p95) | Memoria, Nexo y Rust |
|---|---:|---:|---:|
| El propio compilador, 42.600 líneas | 528 ms (643) | 699 ms (999) | 96 y 90 MB |
| 100.000 líneas | 1,0 s (1,2) | 1,3 s (1,7) | 171 y 191 MB |

### 2.8 Se compila a sí mismo (hito, hecho)

Con el comprobador y el emisor encadenados, el compilador en Nexo escribe su propio C: 7,7 MB, runtime incluido, en 0,6 s, y Rust en 0,9 s.

- **Primera generación,** construida con Rust: escribe el mismo C que Rust, byte a byte.
- **Segunda y tercera:** el mismo C, y ejecutables iguales byte a byte.
- **Por el otro camino,** con el `nexo run` de Rust: el mismo C, en 28 s.

Lo vigila `it_compiles_itself` en cada batería. Rust sigue haciendo falta: `nexo run`, la recarga, las órdenes y lanzar el compilador de C son suyos.

### 2.9 Ejecutar sin construir (etapa E5, hecha)

El `nexo run` en Nexo no es el de Rust traducido. Guarda los valores como un ejecutable y llama al mismo runtime en C para textos, archivos,
red, tareas e hilos, así que esas 2.100 líneas de Rust no se pasan: sobran.

| Con qué se compara con el `nexo run` de hoy | Iguales |
|---|---:|
| Los programas del repositorio que se pueden ejecutar: salida, fallo y su línea | 351 de 354 |
| Programas al azar de `tests/fuzz.rs`, unos generados y otros de préstamos | 4.200 de 4.200 |
| El compilador comprobándose a sí mismo | la misma IR |

De los tres que no, uno juega con números al azar, otro guarda datos en la carpeta donde corre, y `partes.n` solo escribe distinto el error
del comprobador, que es de E7. Con el detector de memoria no sale nada. El de carreras entre hilos encontró dos en el intérprete nuevo, y
ya no avisa. El propio ensayo encontró un programa bueno que el comprobador rechazaba, en los dos compiladores: corregido.

Tiempo entero, con el arranque, mediana de 3 a 7 vueltas alternadas en Linux x86-64. Los programas de las comparaciones guardadas no se han tocado:

| Programa | Rust | Nexo | Veces |
|---|---:|---:|---:|
| Envíos, la referencia fija | 811 ms | 311 ms | 2,6 |
| Envíos con préstamos | | | 2,3 |
| Los de la comparación guardada (MATMUL, STENCIL, LEV, RADIX, BFS, KMP, MAP, CRC32, RLE) | | | 1,5 a 2,9 |
| binary-trees, fannkuch, mandelbrot, nbody, spectral | | | 1,9 a 3,3 |
| Bucles, llamadas y listas, sueltos | | | 2,9 a 5,3 |
| El compilador comprobándose a sí mismo | 28,4 s | 7,8 s | 3,6 |

La memoria es igual o menor en todos: 156 MB frente a 247 en el último. El compilador ya construido tarda lo mismo con el intérprete dentro:
453 ms (p95 469) en comprobarse, y antes 451 (480).

**Lo que pasa a otras etapas:** la recarga en marcha es E6. La consola y `nexo test` van con sus órdenes, en E7. Las bibliotecas de C no
cambian: un programa que las usa ya se construye para ejecutarse.

### 2.10 Recargar en marcha (etapa E6, hecha)

La recarga está entera en Nexo: vigilar los archivos, decidir qué cambio cabe, unirlo al programa en marcha y pasar los valores vivos a sus
tipos nuevos, en `nexo run` y en los ejecutables. Pasa las pruebas de hoy de `tests/recarga.rs` y `tests/tipos.rs` sin cambiarlas, en Linux
x86-64, Linux ARM y Windows, y el C que deja en un ejecutable para recargarse es el de Rust, letra a letra, en todos los programas del
repositorio y en 1.636 cambios de tipos hechos al azar. Los detectores de memoria y de carreras no avisan de nada.

En `nexo run` un hilo solo mira si hay un cambio donde ya miraba si cabe en la pila, al llamar a una función, así que poder recargar no cuesta:
las comparaciones guardadas tardan lo mismo con la recarga que en E5 sin ella. En los bucles de una función que ya tiene otra se
pone una instrucción que lo mira, y solo entonces.

Desde que se guarda el archivo hasta que está dentro, mediana de 7 cambios seguidos en Linux x86-64. El grande tiene 1.500 funciones y 1.500
tipos, y los dos, 100.000 valores vivos del tipo que cambia:

| Programa | Cambia | Rust | Nexo |
|---|---|---:|---:|
| `nexo run`, pequeño | una función | 71 ms | 74 ms |
| | un tipo, con todos sus valores | 146 ms | 84 ms |
| `nexo run`, grande | una función | 330 ms | 256 ms |
| | un tipo, con todos sus valores | 428 ms | 323 ms |
| Ejecutable, pequeño | una función | 361 ms | 373 ms |
| | un tipo, con todos sus valores | 921 ms | 850 ms |

Tras 40 cambios seguidos de tipo en el grande, el proceso llega a 128 MB; con Rust, a unos 150. Las funciones que se cambian con el programa a
medias de ellas dejan su código de antes: con un `Main` de 1.500 llamadas son 10 MB por cambio de tipo, y 4 con Rust. Se puede quitar sabiendo
quién sigue a medias, que en un cambio de tipos se sabe; se hará si un programa de verdad lo pide.

**Lo que encontró en el compilador de hoy**, ya corregido en los dos y en `main` (07ac8865): se caía al recargar un programa con varias
closures `async`, y tras una recarga una función a medias podía leer un texto con el tamaño que tenía antes de crecer.

### 2.11 Las órdenes (etapa E7, hecha)

El compilador en Nexo ya es un `nexo` entero: `run`, `check` (con `--costs`, `--trust` y `--expand`), `build` (con `--python`), `test`, `doc`,
`fmt`, `lock`, `repl` y `version`. Con su ejecutable en el sitio del de Rust pasan todas las pruebas que usan el ejecutable, sin tocarlas, en
Linux x86-64, Linux ARM y Windows. Quedan fuera dos, las de `nexo fmt --migrate`, que adapta programas viejos y no se pasa.

| Con qué se compara | Iguales |
|---|---:|
| `check --costs`, `--trust` y `--expand`, en cada archivo del repositorio | 1.604 de 1.604 |
| Cambiar todos los nombres de un programa sin cambiar lo que hace (`fmt --fix-names`) | 1.711 de 1.711 |
| El C, los errores y lo que describe un módulo de Python | 117 de 117 |
| La consola: programas escritos entrada a entrada | 328 de 331 |
| La consola: sesiones al azar, con entradas que fallan a mitad | 699 de 700 |

La consola no es la de Rust traducida: ejecuta lo mismo que `nexo run`. De las cuatro diferencias, dos son un fallo mientras hay tareas en
otros hilos, que ahora acaba la consola en vez de seguir; otra es por qué salida se escribe la ayuda de `std.cli`; y la última, si se da por
perdida una lista vacía que se movió antes de fallar.

**Lo que tarda y gasta**, con la medida completa de `tests/escala.rs` (`against_another`): los dos por turnos, 20 a 40 vueltas, 10 al
construir desde cero las 100.000 líneas y 2 al optimizarlas. Linux x86-64; el compilador de C es el mismo y va incluido:

| Programa | Operación | Mediana, Nexo y Rust | × | p95, × | Memoria, × |
|---|---|---:|---:|---:|---:|
| Envíos | comprobar tras un cambio | 45 y 58 ms | 0,78 | 0,77 | 0,86 |
| | construir desde cero | 965 y 982 ms | 0,98 | 1,08 | 0,97 |
| | construir tras un cambio | 150 y 169 ms | 0,89 | 0,97 | 0,93 |
| 10.000 líneas | comprobar tras un cambio | 83 y 115 ms | 0,72 | 0,73 | 0,86 |
| | construir desde cero | 1.429 y 1.283 ms | 1,11 | 1,00 | 0,98 |
| | construir tras un cambio | 223 y 270 ms | 0,82 | 0,80 | 0,94 |
| 100.000 líneas | comprobar tras un cambio | 646 y 964 ms | 0,67 | 0,66 | 0,87 |
| | construir desde cero | 6,2 y 6,4 s | 0,97 | 1,09 | 0,97 |
| | construir tras un cambio | 1,19 y 1,80 s | 0,66 | 0,58 | 0,96 |
| | construir optimizado | 95 y 94 s | 1,01 | (2 vueltas) | 0,90 |

Los programas de las comparaciones guardadas, sin tocarlos: 65 de 65 dan el mismo C, así que sus ejecutables son los mismos. Con `nexo run`,
el nuevo tarda entre 1,3 y 2,9 veces menos en los 16 que se miden (envíos, 223 ms frente a 547), con menos memoria o la misma.

**Lo que encontraron las pruebas** en el intérprete de E5, que aún no se reparte: `math.Abs` con decimales no estaba hecho, y un
desbordamiento al restar un número fijo decía «al sumar».

### 2.12 El cambio (etapa E8, hecha)

En `main` ya no hay Rust: ni el compilador, ni sus pruebas, ni el prototipo de la raíz. La última revisión con los dos es `90f6fb10`, la
`nexo-bootstrap-r0` de D17; `059be6b1` tiene además el prototipo en su sitio y con sus pruebas. Las dos están en la historia de `main`.

- **Se construye con solo un compilador de C**, desde una semilla de 2,5 MB: 1 min 46 s en Linux, o 16 s sin optimizar.
- **Se reproduce:** tres generaciones seguidas escriben el mismo C, y es una prueba de las de siempre.
- **Por otro camino da lo mismo** (D17, R26): el `nexo run` de Rust ejecutó el compilador en Nexo, con el código final, y salió el mismo C, byte a byte.
- **Las pruebas están en Nexo**, las 37 baterías y las del compilador por dentro. La que comparaba los dos compiladores sobra.
- **Frente al de Rust**, con la medida completa: en el peor caso, el mismo tiempo en la mediana, 0,98 veces en el p95 y 1,04 la memoria.
- **Lo que salió al pasar las pruebas:** un programa que lanza otros desde varios hilos podía fallar al arrancar uno recién escrito, porque otro proceso lo tenía
  aún abierto para escribir. Les pasaba a todos los programas de Nexo. Corregido.
- **Sigue abierto un corte de red en Windows.** Con las pruebas en Rust, una petición a un servidor de la misma máquina se cortó 2 de cada 15 vueltas. Con las
  de Nexo no se ha repetido en 385 vueltas ni en 24.000 peticiones seguidas. No se sabe la causa ni se ha corregido nada: puede que solo salga con varias
  pruebas a la vez, como las lanzaba cargo.

## 3. Qué le falta a Nexo

Las faltas de biblioteca y la de sintaxis tienen su programa en `faltas/`. Ninguno compila hoy, salvo `copia.n`, que compila y es una trampa.

### 3.1 Biblioteca: se añade en la etapa 0

| Falta | Programa | Para qué |
|---|---|---|
| `std.process`: lanzar, esperar y leer lo que dice | `proceso.n` | llamar al compilador de C y al enlazador. Hoy se puede con `@link` y C a mano |
| Variables de entorno, carpeta temporal, ruta absoluta, fecha y permisos de un archivo, ruta del propio ejecutable, si la salida es una terminal | (las mismas) | la caché, encontrar el compilador de C, los colores |
| Gastar una lista elemento a elemento | `consumir.n` | `for x in move xs` presta cada uno. El ensayo lo rodea con un generador |
| `MapErr` en `Result` | `maperr.n` | cambiar un error sin escribir el `match` entero |
| Saber si un carácter de Unicode es letra | `letra.n` | la única diferencia de verdad del lexer |

### 3.2 No bloquea

- **Traer todos los nombres de un módulo** (`todo.n`): se escriben uno a uno.
- **Enteros de 128 bits** (`entero128.n`): basta con el signo aparte y un `U64`.
- **Meter archivos al compilar:** la biblioteca y el runtime en C van dentro del compilador. Un módulo generado con 649 KB de
  textos se comprueba en 0,02 s y sale igual byte a byte.
- **Guardar una referencia dentro de un tipo:** el comprobador de Rust lo hace. En Nexo se pasa `c: edit Checker` de función en
  función, y el ensayo no ha perdido velocidad.
- **Pequeñeces que salieron al escribir el comprobador:** no hay `if let` ni forma de escribir un carácter por su número (`\u{…}`); un
  módulo nombra a su abuelo con `package.…`, porque `super.super` no se admite; y una llamada no puede recibir `edit c` y a la vez leer
  algo de `c`, así que ese valor se guarda antes en un `let`.

### 3.3 Sintaxis: la única que hacía falta pedir

Varios casos en un mismo brazo de `match` (`alternativas.n`), aceptada y añadida en la etapa 0:

```
match op {
    Op.Add(x) or Op.Sub(x) => { return x; },
    Op.Nop => { return 0; },
}
```

El compilador de Rust lo usa en 524 líneas, con 1.238 casos. Sirve también con números, textos y dentro de otros datos. Todos los casos
dan los mismos nombres, con el mismo tipo y recibidos igual; el préstamo de lo que se examina es uno, se entre por donde se entre; y cada
caso cuenta para que no falte ni sobre ninguno.

### 3.4 Velocidad y errores

- **Copias calladas** (`copia.n`): `let f = p.Funcs[0];` copia la función entera, con su lista. `nexo check --costs` lo enseña,
  así que cada pieza se mira con él antes de cerrarla.
- **Los mensajes de error** han bastado: 1.900 líneas del lexer y el parser dieron 4 errores al primer intento, y los cuatro
  decían qué hacer.
- **Los fallos que han aparecido** son dos, al medir y al probar la etapa 0, y están corregidos: con la recarga encendida, escribir el
  C crecía con el cuadrado del programa; y en un ejecutable se mezclaban las líneas de error de varios programas a la vez.

## 4. Cómo se trabaja

### 4.1 Las reglas

1. **Carpeta propia en `main`** (`compilador/nexo/`), que no se instala ni se reparte. Volver atrás es, en cualquier etapa,
   no usarla.
2. **El compilador de Rust es la referencia.** En cada frontera los dos escriben lo mismo en texto y se compara byte a byte:
   piezas, árbol, errores, programa con formato, IR y C.
3. **Corpus:** todos los `.n` del repositorio (unos 980 son los programas del contrato), los de escala, y programas estropeados con
   semilla fija.
4. **Las mismas pruebas:** de los 28 archivos de pruebas, 26 lanzan el ejecutable. Apuntándolos al nuevo sirven sin
   traducirlos. Los otros dos se sustituyen por esas comparaciones.
5. **Una pieza se cierra** cuando todo sale igual, pasan sus pruebas propias (§4.3) y las medidas cumplen (§4.2).
6. **Un solo cambio al final** (D17, R29). Nunca se mezclan trozos de Rust y de Nexo en un compilador que se reparta, ni hay una
   opción para elegir.

### 4.2 Qué se mide

La mejor de varias vueltas no cierra nada. Se alternan los dos compiladores con las mismas entradas y se dan **mediana, p95 y memoria
máxima**:

| Qué | Con qué | Cuándo |
|---|---|---|
| Comprobar, construir limpio y construir tras un cambio | los programas de 10.000 y 100.000 líneas y las clases de cambio de `medidas/escala.md` | cada etapa, en lo que ya cubra; entero en el hito y en E8 |
| Lo mismo, con programas de verdad | `ejemplos/validacion/envios`, la aplicación de transacciones y el propio compilador | igual |
| Lo que tardan los programas ya construidos y con `nexo run` | las dos comparaciones guardadas, **sin tocar los programas** | E2, E5 y E8 |

- **Límite de cada pieza:** mediana y p95 hasta 1,2 veces los de Rust, memoria hasta 1,3. D17 deja llegar a 2.
- **Límite del cambio (E8):** no perder nada frente a lo que haya en `main` ese día.
- **Dónde se va el tiempo:** el compilador de C es el 98 % de una construcción optimizada, con 10.000 líneas y con 100.000, medido
  con la 0.9 en la etapa 0 (`medidas/escala.md`; en la 0.6 era el 99 %). Pasar el compilador a Nexo no baja ese tiempo: lo hará el backend propio (§9).

### 4.3 Garantías que no se pierden

Que el C sea igual no basta: si los dos se equivocan igual, no se ve. Cada una tiene pruebas que ejecutan programas y miran lo que hacen,
sin preguntar a Rust, y son condición de E8:

| Garantía | Prueba propia |
|---|---|
| Recarga en caliente nativa, encendida de serie, en `nexo run` y en ejecutables | `pruebas/recarga.n` |
| Cambiar tipos con datos vivos: todo o nada (H3) | `pruebas/vueltas.n`, con conversiones que fallan a medias |
| Concurrencia y tareas en varios hilos | `pruebas/carreras.n` y los programas de tareas, con el detector de carreras |
| Contratos y promesas | `pruebas/contrato.n`: programas que deben pasar y programas que deben rechazarse |
| Mensajes de error | los del contrato, `pruebas/errores.n` y los estropeados al azar |
| Seguridad de la memoria | los programas al azar de `pruebas/fuzz.n`, con los detectores de memoria |

### Tres diferencias con D17

D17 se escribió para el compilador viejo. Aprobar este plan aprueba esto:

- **El orden de escribir.** D17 pone el emisor quinto. Aquí va segundo, porque se comprueba solo, con la IR que da Rust.
  Al final se exigen las mismas seis filas.
- **Dónde vive.** D17 pide una copia aislada del repositorio. Aquí es una carpeta de `main`, para que las pruebas la vigilen
  cada vez que cambie el lenguaje.
- **La semilla.** D17 guarda un ejecutable por sistema. Aquí es el C generado: un archivo para todos, que se lee y que compila
  cualquier compilador de C.

## 5. Las etapas

Una pieza es lo que cierra una sesión: código, comparación, medidas y unión a `main`.

| Etapa | Qué pasa a Nexo | Rust hoy | Piezas | Cómo se comprueba |
|---|---|---:|---:|---|
| **E0** Preparar | Las faltas de §3.1, varios casos por brazo y las herramientas de comparar y medir | | 3 | pruebas nuevas en `nexo run` y como ejecutable |
| **P** Prueba del comprobador | Un trozo de verdad de E4, sobre el parser del ensayo: tipos, genéricos con traits, `match` y préstamos | | 2 | misma IR y mismos errores que Rust. Si no sale, se para (§7) |
| **E1** Leer y dar formato **(hecha)** | Lexer, parser, `nexo fmt`, nombres y contratos escritos | 235 KB | 2 | piezas, árbol, errores y formato iguales |
| **E2** Escribir C **(hecha)** | De la IR al C, en uno y en varios archivos | 236 KB, sin la recarga | 3 | con la IR de Rust, el mismo C |
| **E3** Pases de la IR **(hecha, con E4)** | Propiedad, marcos, cortes y el evaluador de `comptime`. Costes y confianza pasan a E7 | parte de 550 KB | 2 | misma IR a la salida, mismos errores |
| **E4** Comprobar y bajar **(hecha)** | Tipos, traits, genéricos, préstamos, promesas, y pasar a IR | 282 KB y el resto de 550 | 5 | misma IR función a función, mismos errores con su texto |
| **Hito (hecho)** | El compilador se compila a sí mismo | | 1 | tres generaciones (§6) |
| **E5** Intérprete **(hecha)** | `nexo run`, tareas, hilos y red. `nexo test` y la consola pasan a E7 | 211 KB | 3 | mismas salidas y fallos, más rápido o igual que hoy |
| **E6** Recarga en caliente **(hecha)** | Los tres niveles, en `nexo run` y en ejecutables. De E7 vinieron buscar el compilador de C, construir y la caché | 179 KB | 2 | las pruebas de recarga de hoy, sin tocarlas |
| **E7** Órdenes **(hecha)** | `check`, `build`, `run`, `test`, `doc`, consola, módulo de Python; los costes, la confianza y `nexo.lock` | 87 KB, y lo que viene de E2 a E4 | 2 | las pruebas del ejecutable, enteras |
| **E8** El cambio **(hecha)** | Sale Rust y entra Nexo | | 2 | todo a la vez, en los cuatro sistemas |

**Por qué P va delante de todo:** es donde está el riesgo. Lleva reglas difíciles de verdad, no la forma: funciones genéricas con cotas,
el tipo que se deduce, `match` que lo cubre todo y préstamos que atraviesan una llamada genérica. Lo que salga bien es ya parte de E4.

**Por qué E1 va después:** es la que más hecha está, y todo lo demás lee de ella.

**Por qué E2 va antes que el comprobador:** no necesita nada más que la IR, y «el mismo C» no admite dudas. Cuando llegue E4,
lo que haya detrás ya estará probado, y un fallo será del comprobador.

**E4 por dentro**, en este orden: módulos, tipos y firmas; traits, genéricos y derivados; expresiones, `match` y llamadas;
closures, `async` y regiones; préstamos y promesas; mensajes exactos. Lleva una cuenta a la vista: cuántos de los 1.575
archivos salen iguales.

**E5 no se traduce, se rediseña.** El intérprete de hoy tiene su propio runtime en Rust (texto, red, cifrado, tareas), que
repite el de C. El nuevo usa la memoria como la de C y llama al mismo runtime que los ejecutables. Desaparecen unas
2.100 líneas en vez de pasarse, y `nexo run` y el ejecutable dejan de poder separarse en eso (§2.9).

### Qué queda fuera de Nexo en cada momento

| | Hasta E4 | Tras el hito | Tras E5 a E7 | Tras E8 |
|---|---|---|---|---|
| El `nexo` que se instala | Rust | Rust | Rust | **Nexo** |
| `nexo run` | Rust | Rust | Rust; el nuevo, en pruebas | Nexo |
| Recarga en caliente | Rust y C | Rust y C | Rust y C; la nueva, en pruebas | Nexo y C |
| Compilador de C | fuera | fuera | fuera | fuera |
| Runtime en C (unas 5.000 líneas) | C | C | C | C |
| Cifrado de red | el del sistema | igual | igual | igual |
| Módulo de Python | Rust escribe C | igual | igual | Nexo escribe el mismo C |
| Rust y cargo | hacen falta | hacen falta | hacen falta | **ya no** |

### La recarga en caliente

- **Mientras dure el paso** funciona como hoy, encendida de serie, en `nexo run` y en los ejecutables. No se toca.
- **La nueva ya existe (E6, §2.10)**, en `nexo run` y en los ejecutables, y pasa las pruebas de hoy sin tocarlas.
- **El cambio (E8) está cerrado** hasta que las pruebas de recarga de hoy pasen enteras con el compilador nuevo, sin costar más
  que ahora.

## 6. Que se reproduce a sí mismo

1. Rust compila el compilador en Nexo: **primera generación**.
2. La primera lo compila otra vez: **segunda**.
3. La segunda, otra vez: **tercera**.
4. La segunda y la tercera tienen que ser iguales byte a byte, en el C y en el ejecutable.

Eso no descarta que Rust haya metido un fallo que se copie solo. Para eso, antes de retirarlo, se compila también por otro
camino: el compilador en Nexo ejecutado con el `nexo run` de Rust. Tiene que dar el mismo C. A la velocidad medida serían minutos.

En E8, además: Rust queda en la historia, con su última revisión apuntada (`90f6fb10`), y sale de `main`; la semilla en C entra con las
versiones; y el instalador pide un compilador de C en lugar de cargo. **Volver atrás** tras el cambio es volver a esa revisión.

## 7. Riesgos, y dónde pararía

| Riesgo | Qué se hace |
|---|---|
| El lenguaje se mueve mientras se copia: cientos de cambios en cuatro días | Las novedades del lenguaje se pausan durante E4 (§8) |
| Comprobar y bajar a IR es casi la mitad del código, y el ensayo no lo cubre | La prueba P va delante de todo lo demás |
| Un mismo error en los dos | Pasan también las pruebas de siempre, no solo la comparación |
| Construir el compilador optimizado tardará más de un minuto, y hoy cargo tarda 35 s | Se trabaja sin optimizar, 3 s por cambio. El optimizado, solo para medir y repartir |
| Windows y Mac | Las máquinas de GitHub en cada etapa. La velocidad en Windows, cuando vuelva tu PC |

**Pararía o cambiaría de camino si:**

- una pieza pasa de 1,2 veces el tiempo de Rust o de 1,3 la memoria: se para y se mejora Nexo antes de seguir;
- la prueba P no sale igual, o tarda más de 1,5 veces: se para y se te cuenta antes de seguir;
- E5 no iguala al `nexo run` de hoy: se traduce el de ahora tal cual, sin rediseñarlo;
- hace falta otra sintaxis nueva: te la pregunto.

**Si se deja a medias**, `main` no lo nota. Quedan de provecho las piezas de biblioteca de E0 y las herramientas de comparar.

**Lo que no puedo prometer:** 26 piezas es un cálculo por el tamaño del código de Rust y por lo que costaron los ensayos. E4 y
E5 son las que más se pueden ir.

## 8. Lo decidido

El propietario, el 27 de diciembre:

1. **Se sigue por C por ahora.** LLVM sería otra dependencia que luego habría que quitar, y con C se comparan las salidas.
2. **Las novedades del lenguaje se pausan durante E4.** Solo arreglos y la biblioteca imprescindible.
3. **`A(x) or B(x) =>` en `match`:** sí, por útil para cualquiera. Respeta tipos, préstamos y que no falte ningún caso.

Por delegación del propietario, el 29 de diciembre:

4. **El orden sigue siendo este:** E6, E7, E8, las dos capas, el runtime de C a Nexo y el backend propio. El cifrado sigue siendo el del sistema.
5. **Sin novedades grandes del lenguaje hasta tener el backend propio.** Solo arreglos y la biblioteca imprescindible.

Por delegación del propietario, el 30 de diciembre:

6. **El prototipo de la raíz sale de `main` con la E8**, y no solo el compilador en Rust: `src/`, `tests/`, `scripts/` y lo suyo. El roadmap lo define como
   desechable, y §9.1 de los acuerdos pide no depender de Rust. Sus programas objetivo, los que pasaban y los que se rechazaban están en `compilador/pruebas`,
   y cada regla que rechazaban tiene su programa en `compilador/contrato/invalido`, menos una: hoy un recurso sí puede ir en una lista.
Al hacerlo, el 30 de diciembre:

7. **El runtime en Nexo se pasa a C una vez y va dentro del compilador**, en vez de compilarse con cada programa: así no cuesta nada a quien construye, y
   `nexo run` y los ejecutables usan la misma función. Es el camino de las dos capas y del runtime. Cómo, en `compilador/ARQUITECTURA.md`.
8. **Un `Map` cambia de hash solo si le llegan claves que chocan.** Con un hash al azar desde el principio, `HashOf` daría otra cosa en cada proceso.

Por delegación del propietario, el 30 de diciembre:

9. **Lo que el generador escribe para cada tipo pasa a la IR al empezar el backend propio**, y no antes: copiar, soltar, comparar, ordenar, resumir y mostrar un
   valor, las closures y `Shared`. D16 ya pone la limpieza y las etiquetas en el núcleo de la IR, y su M10, que una closure sea un registro y una función.
   Hacerlo hoy en el generador de C sería escribir algo que se tira. M10 y M13a quedan abiertos en esa parte. **Hecho el mismo día**: `glue.n`, usado por los
   dos. Queda de M13a que `List` y `Shared` sean tipos de la biblioteca.

## 9. Lo que sigue: E8 no es el final

Con E8 el compilador deja de necesitar Rust. **No es la independencia total que pide el roadmap**: siguen el compilador de C y el
runtime en C. Los dos son deuda temporal y no decisiones definitivas. Se quitan después, en este orden, ya aprobado:

| Paso | Qué quita | Se cierra cuando |
|---|---|---|
| **Las dos capas** | `List`, `String`, closures, `Shared`, `Mutex`, regiones y tablas dejan de ser piezas del compilador y pasan a Nexo | dan lo mismo y no tardan más que las de hoy. Cerradas el 30 de diciembre, salvo lo de la decisión 9: la lista, en `CONTRATO.md` |
| **El runtime** | Lo que pueda escribirse en Nexo de esas líneas de C. En C quedaría, si queda algo, la llamada al sistema | hay una lista de lo que sigue en C, con el porqué de cada parte. Hecha el 30 de diciembre: «Qué sigue en C, y por qué», en `ARQUITECTURA.md` |
| **Backend propio** | El compilador de C y el enlazador | **Puerta de entrada:** lo de la decisión 9 está en la IR, con una sola definición para `nexo run` y los ejecutables; antes no se emite código máquina. Después, hace los programas de los cuatro sistemas, con la misma velocidad y la misma recarga |

El backend es además lo que puede bajar el tiempo de una construcción optimizada, que hoy es casi todo del compilador de C. Ocupa el
sitio de E2, con las mismas etapas alrededor.
