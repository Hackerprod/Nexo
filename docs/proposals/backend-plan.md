# El generador de código propio: plan por etapas

Es el último paso de la sección 9 de [`autoalojamiento-plan.md`](autoalojamiento-plan.md). Quita el compilador de C y el enlazador: `nexo build` escribirá él el
ejecutable. La norma de fondo es [D17](../adr/F0-D17-autoalojamiento-y-backend.md), R34 a R40; donde D17 dice LLVM, aquí es el generador de C de hoy, que
hace el mismo papel: la referencia contra la que se compara, y la salida para producción hasta que el propio sea igual de rápido.

## 1. En corto

- **Primero la IR, y después el código máquina.** Hoy cada tipo tiene seis operaciones (copiar, soltar, comparar, ordenar, resumir y mostrar) escritas
  dos veces: en C por `cgen` y a mano en `nexo run`. Con un tercer generador serían tres. Pasan a escribirse una vez, en IR, y ese es el único camino
  de entrada (decisión 9).
- **Desarrollo antes que producción.** El primer uso del propio son `nexo build --debug` y los cambios de la recarga en caliente: ahí lo que duele es
  esperar al compilador de C, y no la velocidad del programa. Producción sigue por C hasta que se cumpla la barra de la sección 4.
- **Los cuatro sistemas, uno a uno**, en el orden de R35: Linux x86-64, Windows x86-64, macOS arm64 y Linux arm64.
- `main` se puede usar en cada etapa: lo que el propio aún no sabe hacer sigue por C, y se dice.

## 2. Qué recibe el generador

La misma IR de hoy, ya comprobada, con tres instrucciones más para que lo que hoy solo sabe `cgen` se pueda escribir en ella:

| Instrucción | Qué hace |
|---|---|
| `Word(d, lugar, k)` | La palabra `k` de un valor que es dueño de memoria: de una lista, dónde está, cuántos tiene y cuántos caben; de un `Shared`, dónde está |
| `FromWords(d, palabras)` | Un valor de esos, hecho con sus palabras |
| `Point(l, dirección)` | El local `IsRef` pasa a apuntar a esa dirección |

Con ellas, y con el runtime que ya está en Nexo, las seis operaciones son funciones normales. Las escribe `glue.n`: `De(programa, operación, tipo)` da una
`Func`. No van en el programa: cada generador las pide cuando le hacen falta, y así los pasos de antes (préstamos, efectos, bucles, recarga) siguen
viendo `Copy` y `Drop`, que es lo que entienden.

## 3. Las etapas

Cada una se cierra con las pruebas enteras en los cuatro sistemas y se une a `main`.

| Etapa | Qué queda hecho | Se cierra cuando |
|---|---|---|
| **B1. Una sola definición** (puerta de entrada) | `glue.n`, usado por el C y por `nexo run`. Closures y `Shared` incluidos: una closure ya es un registro y una función, y de un `Shared` falta crear, contar, copiar y soltar | Se borran las dos escritas a mano. Mismo resultado en los programas del contrato, y ni los ejecutables ni `nexo run` van más lentos |
| **B2. Ensayo** | Un generador mínimo de x86-64, fuera de `main`: enteros comprobados, control, llamadas y lugares | Se sabe cuánto tarda en escribir código y cuánto más lento va que `clang -O0` y `-O2`. Si no gana a `-O0` en las dos cosas, se cambia el diseño antes de seguir |
| **B3. Linux x86-64, desarrollo** | Selección directa, registros por recorrido lineal, y el ELF escrito aquí, sin enlazador. El runtime de `rt/*.n` pasa por él. Lo que hoy es C y llama al sistema se escribe en Nexo, con las estructuras de ese sistema puestas a mano | Todo el contrato da lo mismo que por C y que en `nexo run`, y 10.000 programas del generador de pruebas también. `nexo build --debug` deja de pedir un compilador de C en Linux |
| **B4. La recarga** | Un cambio en marcha se escribe con el propio, en memoria de un archivo, sin compilador de C | Las mismas pruebas de recarga, y H3 todo o nada. El cambio llega antes que hoy |
| **B5. Los otros tres** | PE para Windows, Mach-O con su firma para macOS, y arm64 | Lo mismo que B3 y B4 en cada uno, en su máquina de verdad |
| **B6. Producción** | Optimizar: funciones pequeñas dentro de quien las llama, comprobaciones que sobran, cuentas repetidas, bucles y vectores | La barra de la sección 4 |
| **B7. Sin C** | Salen `cgen`, las líneas de C de `rt/` y la semilla en C: `nexo` se construye con el `nexo` anterior | Tres generaciones idénticas en máquinas limpias sin compilador de C (R40) |

### Cómo va

- **B1**, hecha: `glue.n` es la única definición, con closures y `Shared`.
- **B2**, hecha: escribir el código del compilador entero cuesta menos de un segundo, y lo escrito va por delante de `clang -O0`. Se sigue con ese diseño.
- **B3**, hecha en Linux x86-64: `own/write.n` sabe toda la IR y `own/link.n` escribe el ejecutable. El compilador se construye a sí mismo así, y la
  segunda vez sale idéntico byte a byte.
- **B4**, hecha en Linux x86-64: los ejecutables de `nexo build --debug` se cambian en marcha sin compilador de C, también los tipos con valores vivos. Las
  pruebas de recarga pasan con los tres motores, y un cambio pequeño entra en unas 3 décimas de segundo, cuando por C es cerca de 1.
- **B5**, hecha en Windows x86-64, Linux arm64 y macOS arm64: construyen y recargan sin compilador de C. Lo que cambia entre ellos está en
  «El generador propio» de `ARQUITECTURA.md`.
- **B6**, en marcha: lo optimizado sale de `own/` donde ya cumple la barra de la sección 4, sistema a sistema, y en los demás sigue por C. Cada uno se enciende en
  `toolchain.Alone` cuando la cumple en todas las máquinas de GitHub donde se ha medido. Las cifras están en `medidas/velocidad.md`, y los pasos, en `ARQUITECTURA.md`.
- **Las barras de desarrollo se cumplen** (`medidas/escala.md`, `medidas/velocidad.md`): construir desde cero tarda entre 11 y 16 veces menos que por C y tras un
  cambio, la mitad; y ningún programa de los guardados va más lento que con el C sin optimizar.

**Un cambio de diseño en la B3.** Decía que lo que hoy es C y llama al sistema se escribiría ya en Nexo. En su lugar, ese C se compila una sola vez, al
construir `nexo`, y va dentro de él (`runtime/N.o`, uno por cada combinación de hilos y vigilancia). `nexo build --debug` lo une con el programa, así que
quien usa Nexo ya no necesita compilador de C. Para construir `nexo` mismo sigue haciendo falta, y pasar esas líneas a Nexo queda en la B7, que es donde
se quita. Así cada pieza se cambia con las pruebas del propio ya en marcha, y no a la vez que él.

## 4. La barra de velocidad

- **Al construir:** `--debug` más rápido que con C en el corpus de 10.000 y 100.000 líneas (`medidas/escala.md`), limpio y tras un cambio. Medianas y p95.
- **Al ejecutar:** los benchmarks guardados (`medidas/velocidad.md`), sin reescribirlos. Desarrollo: como mucho lo que tarda hoy `--debug`. Producción: la
  mediana no pasa de la de hoy por C, y ninguno se va más de un 10 %. Mientras no se cumpla, producción sigue por C. **No se baja la barra para poder borrar el C.**

## 5. Lo que no se pierde

Recarga en caliente de serie, H3, concurrencia, contratos, diagnósticos y comprobaciones: las mismas en desarrollo y en producción. Las pruebas que ya hay se
pasan con cada generador (`NEXO_PRUEBA` y una opción), y se comparan tres resultados: `nexo run`, C y propio.

## 6. Decidido, por delegación, el 30 de diciembre

1. **Empieza ya, y no después de publicar la 1.0**, como decía R33: el propietario puso este paso a continuación del runtime el 27 y el 29 de diciembre.
2. **Las llamadas al sistema van primero por la biblioteca del sistema** (`libc.so.6`, `kernel32.dll`, `libSystem`), que carga el propio sistema: no hace falta C ni
   enlazador para construir. En Linux, hablar directamente con el núcleo, como pide R40, es de la B7: los programas con HTTPS o con librerías de C
   seguirán necesitando la del sistema, porque el cifrado es suyo.
3. **El C no sale hasta que producción sea igual de rápida.** Son dos hitos distintos: no pedir un compilador de C para desarrollar (B3 a B5) y no tenerlo (B7).
4. **Se sigue con la B6, y producción va por C mientras tanto.** Al cerrar la B5 la mediana es 1,60, por encima de la puerta de la sección 7, pero es la de un generador que
   aún no optimiza nada, así que no contesta a la pregunta. Dejar C de forma indefinida, no: es deuda temporal (acuerdos, §9.1 y §9.2). Encaja con D17: R38 deja el
   optimizador de siempre como opción mientras falte rendimiento, y R34 solo pedía que el primer generador no optimizara.

### Cómo se hace la B6

Los mismos programas con clang a menos nivel dicen de dónde sale la diferencia: `-O1` conserva casi todo lo que gana `-O3`, y los vectores pesan en tres o cuatro. Lo que falta
es lo clásico. Son cuatro piezas, de una en una, como pasos de IR a IR siempre que se pueda:

| Pieza | Qué hace |
|---|---|
| **1. Elegir sin saltar** | `if` que solo escoge entre dos valores ya hechos, sin un salto que el procesador no puede adivinar |
| **2. Pegar funciones** | Más de las que se pegan hoy, y no solo las de la biblioteca |
| **3. Campos en registros** | Un struct que nadie mira entero son sus campos, cada uno por su cuenta |
| **4. No repetir** | Cuentas, longitudes y comprobaciones que ya están hechas, y las que se pueden hacer una vez antes de un bucle |

Condiciones:

- **Cada pieza se mide** al ejecutar y al construir, y se compara en tres motores: `nexo run`, C y propio. Lleva además su par de programas que falla si el paso se equivoca (R38).
- **`nexo run` ejecuta también lo optimizado, y se compara con lo de sin optimizar.** Si solo se mirara lo optimizado, un fallo del paso saldría igual en los dos lados.
- **Una comprobación solo se quita si está demostrado que se cumple.** Nada pensado para un programa concreto.
- **La recarga en caliente sigue de serie**, también con funciones pegadas dentro de otras, y se prueba aparte.
- **`--debug` no puede acabar tardando más en construir que por C.**
- **Tras las cuatro se vuelve a medir**, en calma y con los mismos quince programas sin tocar. Por encima de 1,5, se para y se decide con el desglose por programa y lo que
  costaría lo siguiente. Por debajo, se sigue hacia la barra de la sección 4, que no baja.
- **Desde el 30 de diciembre a las 21:26 UTC manda el objetivo del propietario**, que sustituye al tope de 1,5: «Continúa B6 sin relajar el objetivo: mediana igual o mejor
  que C optimizado, ningún programa más de un 10% por detrás y sin regresiones de memoria, corrección o recarga en caliente. Mantén C para producción hasta cumplirlo».

## 7. Riesgos, y dónde pararía

- **La velocidad de producción (B6)** es lo más difícil: lo que hay enfrente es LLVM. Si tras las cuatro piezas de la B6 la mediana sigue a más de 1,5 veces, se para y
  se decide.
- **Los tres resultados pueden diferir en decimales**: se comparan los bits, sin tolerancia.
- **macOS firma**: un ejecutable sin firma no arranca en arm64. La firma local es un hash por página, y se escribe aquí.
