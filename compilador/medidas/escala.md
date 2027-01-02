# Compilación a escala (T26)

Lo que tarda Nexo con programas de 10.000 y 100.000 líneas, y las puertas que pone §4.3 del plan. Se repite con una orden, que
tarda un par de minutos y escribe estas tablas:

```
cd pruebas && nexo run medir.n escala
```

Con `completa` detrás hace lo que pide el plan, cien cambios de cada clase y diez compilaciones limpias, y tarda más de
una hora. El programa es **sintético**: lo escribe `pruebas/generadores/corpus.n`, con módulos distintos entre sí, tipos con código
derivado, traits y genéricos, préstamos, closures, generadores y errores, y todo lo que declara se ejecuta. Mide capacidad; no
dice cómo es el día a día con un programa de verdad de ese tamaño, que el plan pide para F6.

«Construir tras un cambio» cuenta desde dar la orden hasta tener el ejecutable enlazado. «Desde cero» es sin nada guardado; Nexo
y el compilador de C ya están instalados. La caché de archivos del sistema está caliente en todas.

## Linux

Máquina virtual con cuatro procesadores Intel Xeon a 2,1 GHz y 15 GB, clang 18. 24 de diciembre de 2026, Nexo 0.6.0, la medida
completa.

#### 10369 líneas, 23 módulos, 666 funciones

| Operación | Veces | Mediana | p95 | Máximo | §4.3 |
|---|---:|---:|---:|---:|---|
| construir desde cero, sin optimizar | 10 | 1,23 s | 1,60 s | 1,60 s | llega a la meta (meta 30 s, puerta 60 s) |
| construir desde cero, optimizado | 10 | 16,23 s | 16,71 s | 16,71 s | llega a la meta (meta 30 s, puerta 60 s) |
| construir sin haber cambiado nada | 10 | 0,27 s | 0,29 s | 0,29 s |  |
| construir tras un cambio: el cuerpo de una función | 100 | 1,11 s | 1,40 s | 1,50 s | llega a la meta (meta 2 s, puerta 4 s) |
| construir tras un cambio: unas líneas más, arriba del archivo | 100 | 0,86 s | 1,39 s | 1,45 s |  |
| construir tras un cambio: una closure nueva | 100 | 1,09 s | 1,36 s | 1,49 s |  |
| construir tras un cambio: la firma de una función pública | 100 | 1,07 s | 1,34 s | 1,52 s |  |
| construir tras un cambio: los campos de un tipo del módulo | 100 | 0,98 s | 1,24 s | 1,34 s |  |
| construir tras un cambio: los nombres de un tipo derivado | 100 | 0,92 s | 1,19 s | 1,40 s |  |
| construir tras un cambio: un genérico que usan todos | 100 | 0,93 s | 1,22 s | 1,33 s |  |
| construir tras un cambio: los campos de un tipo que usan todos | 100 | 1,18 s | 1,41 s | 1,51 s |  |
| comprobar tras cambiar una función | 100 | 0,11 s | 0,16 s | 0,16 s | llega a la meta (meta 0,5 s, puerta 0,75 s) |
| comprobar tras equivocarse en una función | 100 | 0,10 s | 0,14 s | 0,17 s | llega a la meta (meta 0,5 s, puerta 0,75 s) |

- Desde cero, sin optimizar: compilar C 82 %, enlazar 5 %, escribir C 3 %, nombres y firmas 2 %, comprobar funciones 2 %, leer y analizar 2 %, escribir lo derivado 1 %, comprobar lo genérico 1 %.
- Desde cero, optimizado: compilar C 99 %.
- Tras un cambio local: compilar C 78 %, enlazar 6 %, escribir C 4 %, comprobar funciones 3 %, nombres y firmas 3 %, leer y analizar 2 %, escribir lo derivado 1 %, comprobar lo genérico 1 %, tipos y constantes 1 %, rematar funciones 1 %, promesas 1 %.
- Comprobar: nombres y firmas 24 %, comprobar funciones 23 %, leer y analizar 20 %, escribir lo derivado 9 %, comprobar lo genérico 5 %, tipos y constantes 5 %, rematar funciones 4 %, promesas 4 %, arrancar 2 %.
- Memoria, como mucho: 25 MB al comprobar, 34 MB al construir, y 166 MB el compilador de C al optimizar.
- Lo ya compilado: 5 partes, 3 MB.

#### 100017 líneas, 225 módulos, 6423 funciones

| Operación | Veces | Mediana | p95 | Máximo | §4.3 |
|---|---:|---:|---:|---:|---|
| construir desde cero, sin optimizar | 10 | 9,10 s | 10,17 s | 10,17 s | llega a la meta (meta 180 s, puerta 300 s) |
| construir desde cero, optimizado | 2 | 182,91 s | 186,25 s | 186,25 s | pasa la puerta (meta 180 s, puerta 300 s) |
| construir sin haber cambiado nada | 10 | 2,04 s | 2,45 s | 2,45 s |  |
| construir tras un cambio: el cuerpo de una función | 100 | 2,60 s | 3,24 s | 3,61 s | llega a la meta (meta 8 s, puerta 15 s) |
| construir tras un cambio: unas líneas más, arriba del archivo | 100 | 2,42 s | 3,04 s | 3,91 s |  |
| construir tras un cambio: una closure nueva | 100 | 2,80 s | 3,46 s | 4,82 s |  |
| construir tras un cambio: la firma de una función pública | 100 | 3,01 s | 3,67 s | 4,09 s |  |
| construir tras un cambio: los campos de un tipo del módulo | 100 | 3,90 s | 4,45 s | 4,66 s |  |
| construir tras un cambio: los nombres de un tipo derivado | 100 | 2,64 s | 3,20 s | 3,67 s |  |
| construir tras un cambio: un genérico que usan todos | 100 | 3,42 s | 4,17 s | 4,36 s |  |
| construir tras un cambio: los campos de un tipo que usan todos | 100 | 10,48 s | 11,27 s | 11,48 s |  |
| comprobar tras cambiar una función | 100 | 1,35 s | 1,47 s | 1,52 s | llega a la meta (meta 1,5 s, puerta 2 s) |
| comprobar tras equivocarse en una función | 100 | 1,22 s | 1,32 s | 1,37 s | llega a la meta (meta 1,5 s, puerta 2 s) |

- Desde cero, sin optimizar: compilar C 82 %, escribir C 4 %, comprobar funciones 3 %, nombres y firmas 2 %, leer y analizar 2 %, enlazar 2 %, escribir lo derivado 1 %, tipos y constantes 1 %, comprobar lo genérico 1 %, rematar funciones 1 %, promesas 1 %.
- Desde cero, optimizado: compilar C 99 %.
- Tras un cambio local: compilar C 37 %, escribir C 15 %, comprobar funciones 13 %, nombres y firmas 8 %, leer y analizar 8 %, enlazar 7 %, escribir lo derivado 4 %, tipos y constantes 2 %, comprobar lo genérico 2 %, promesas 2 %, rematar funciones 2 %, arrancar 1 %.
- Comprobar: comprobar funciones 32 %, nombres y firmas 18 %, leer y analizar 18 %, escribir lo derivado 9 %, tipos y constantes 6 %, comprobar lo genérico 5 %, promesas 5 %, rematar funciones 4 %, arrancar 2 %.
- Memoria, como mucho: 169 MB al comprobar, 208 MB al construir, y 783 MB el compilador de C al optimizar.
- Lo ya compilado: 33 partes, 30 MB.

Se pasan todas las puertas y se llega a todas las metas menos una: optimizar las 100.000 líneas de golpe tarda 6 segundos más
que la meta. Va en un solo `.c` a propósito, para que el compilador de C pueda meter unas funciones en otras. Cambiar los campos
de un tipo que usan todos los módulos cuesta lo mismo que empezar de cero, porque todas las partes dependen de él.

### La 0.9, con la recarga en caliente

Lo de arriba es de la 0.6, sin recarga. Esto es la medida corta de la 0.9, en otra máquina virtual de Linux, así que las dos tablas no
se comparan segundo a segundo.

| Operación | 10.369 líneas, mediana (p95) | 100.017 líneas, mediana (p95) |
|---|---:|---:|
| construir desde cero, sin optimizar | 1,83 s (2,00) | 11,93 s |
| construir desde cero, optimizado | 19,66 s | 171,7 s, una vez |
| construir sin haber cambiado nada | 0,38 s | 2,96 s |
| construir tras cambiar una función | 1,37 s (1,94) | 3,28 s (3,43) |
| comprobar tras cambiar una función | 0,16 s | 1,79 s (1,95) |
| comprobar tras equivocarse en una función | | 1,61 s |

- Se pasan todas las puertas. Con 100.000 líneas, comprobar no llega a la meta de 1,5 s en esta máquina.
- Optimizando, el compilador de C se lleva el 98 % del tiempo en los dos tamaños: 169,0 de 171,7 segundos con 100.000 líneas. Sin optimizar,
  el 76 % desde cero y el 34 % tras un cambio.
- Memoria con 100.000 líneas: 191 MB al comprobar, 238 MB al construir y 773 MB el compilador de C al optimizar.
- Al medir salió un fallo de la 0.9.0, ya corregido: escribir el C con la recarga encendida crecía con el cuadrado del programa. Con 100.000
  líneas, construir tras cambiar una función tardaba 12,41 s, y desde cero, 20,06. `pruebas/escala.n` lo vigila.

## Con el generador propio

30 de diciembre de 2026, Linux x86-64, cuatro procesadores Intel Xeon a 2,1 GHz. Desde ese día, `nexo build --debug` escribe el ejecutable sin compilador de C.
«Antes» es 608c995e, por turnos en la misma máquina (`medir.n contra`): diez construcciones limpias y veinte cambios de cada uno.

| Programa | Operación | Antes, mediana | Ahora | Antes, p95 | Ahora |
|---|---|---:|---:|---:|---:|
| envíos | construir desde cero | 1,54 s | 0,10 s | 2,06 s | 0,13 s |
| envíos | construir tras un cambio | 0,21 s | 0,09 s | 0,24 s | 0,12 s |
| transacciones | construir desde cero | 1,76 s | 0,12 s | 2,07 s | 0,14 s |
| transacciones | construir tras un cambio | 0,25 s | 0,11 s | 0,26 s | 0,11 s |
| sintético, 10.000 líneas | construir desde cero | 1,88 s | 0,17 s | 2,03 s | 0,20 s |
| sintético, 10.000 líneas | construir tras un cambio | 0,32 s | 0,17 s | 0,35 s | 0,24 s |

- Comprobar tarda lo mismo. La memoria de `nexo` al construir desde cero sube como mucho un 25 % (de 32 a 40 MB en envíos), y ya no hace falta la del compilador de C.
- Con 100.000 líneas, la medida corta: 1,25 s desde cero y entre 1,2 y 1,7 s tras cualquier cambio, también el de un tipo que usan todos. Son 252 MB.
- No se guarda nada de una vez para otra: siempre se escribe entero, así que da igual qué haya cambiado.

### Lo optimizado

2 de enero de 2027, Linux x86-64, otra máquina virtual con cuatro procesadores. Desde ese día `nexo build` tampoco pasa ahí por C.

| Programa | Por C, la 0.9 | Ahora |
|---|---:|---:|
| sintético, 10.369 líneas | 19,66 s | 0,84 s |
| sintético, 100.017 líneas | 171,7 s | 5,5 s |

- Las dos columnas no son de la misma máquina. Con los 85 programas del repositorio, por turnos en una sola, son 14,5 segundos de procesador en vez de 118,5, y ninguno
  pasa del 28 % de lo que tarda por C.
- Con 100.000 líneas son 464 MB, cuando el compilador de C llegaba a 773. Se va en escribir el código el 86 % del tiempo.

## Windows, en el PC del propietario

Intel Core i7-13700F, Windows, el compilador de C de Visual Studio (`cl`). 24 de diciembre de 2026, la medida corta.

| Operación | 10.000 líneas | 100.000 líneas | Puerta de §4.3 | Meta |
|---|---:|---:|---:|---:|
| comprobar tras cambiar una función | 0,30 s | 1,01 s | 0,75 / 2 s | 0,5 / 1,5 s |
| construir tras cambiar una función | 1,23 s | 2,50 s | 4 / 15 s | 2 / 8 s |
| construir desde cero, sin optimizar | 1,37 s | 4,96 s | 60 / 300 s | 30 / 180 s |
| construir desde cero, optimizado | 4,74 s | sin medir | 60 / 300 s | 30 / 180 s |

Es lo que más tardó de cinco veces con 10.000 líneas y de tres con 100.000; desde cero, de tres y de una. Memoria de Nexo con
100.000 líneas: 169 MB.
