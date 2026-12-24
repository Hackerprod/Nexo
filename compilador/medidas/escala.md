# Compilación a escala (T26)

Lo que tarda Nexo con programas de 10.000 y 100.000 líneas, y las puertas que pone §4.3 del plan. Se repite con una orden, que
tarda un par de minutos y escribe estas tablas:

```
cargo test --release --test escala measure -- --ignored --nocapture
```

Con `NEXO_MEDIDA=completa` hace lo que pide el plan, cien cambios de cada clase y diez compilaciones limpias, y tarda más de
una hora. El programa es **sintético**: lo escribe `tests/escala/corpus.rs`, con módulos distintos entre sí, tipos con código
derivado, traits y genéricos, préstamos, closures, generadores y errores, y todo lo que declara se ejecuta. Mide capacidad; no
dice cómo es el día a día con un programa de verdad de ese tamaño, que el plan pide para F6.

«Construir tras un cambio» cuenta desde dar la orden hasta tener el ejecutable enlazado. «Desde cero» es sin nada guardado; Nexo
y el compilador de C ya están instalados. La caché de archivos del sistema está caliente en todas.

## Linux

Máquina virtual con cuatro procesadores Intel Xeon a 2,1 GHz y 15 GB, clang 18. 24 de diciembre de 2026, la medida corta: con tan
pocas veces, el p95 es la peor.

#### 10369 líneas, 23 módulos, 666 funciones

| Operación | Veces | Mediana | p95 | Máximo | §4.3 |
|---|---:|---:|---:|---:|---|
| construir desde cero, sin optimizar | 3 | 1,07 s | 1,39 s | 1,39 s | llega a la meta (meta 30 s, puerta 60 s) |
| construir desde cero, optimizado | 1 | 14,72 s | 14,72 s | 14,72 s | llega a la meta (meta 30 s, puerta 60 s) |
| construir sin haber cambiado nada | 10 | 0,22 s | 0,28 s | 0,28 s |  |
| construir tras un cambio: el cuerpo de una función | 10 | 0,85 s | 1,28 s | 1,28 s | llega a la meta (meta 2 s, puerta 4 s) |
| construir tras un cambio: unas líneas más, arriba del archivo | 10 | 0,91 s | 1,08 s | 1,08 s |  |
| construir tras un cambio: una closure nueva | 10 | 0,85 s | 1,02 s | 1,02 s |  |
| construir tras un cambio: la firma de una función pública | 10 | 1,00 s | 1,34 s | 1,34 s |  |
| construir tras un cambio: los campos de un tipo del módulo | 10 | 0,96 s | 1,11 s | 1,11 s |  |
| construir tras un cambio: los nombres de un tipo derivado | 10 | 0,96 s | 1,19 s | 1,19 s |  |
| construir tras un cambio: un genérico que usan todos | 10 | 0,96 s | 1,22 s | 1,22 s |  |
| construir tras un cambio: los campos de un tipo que usan todos | 10 | 0,28 s | 1,24 s | 1,24 s |  |
| comprobar tras cambiar una función | 10 | 0,15 s | 0,16 s | 0,16 s | llega a la meta (meta 0,5 s, puerta 0,75 s) |
| comprobar tras equivocarse en una función | 10 | 0,13 s | 0,14 s | 0,14 s | llega a la meta (meta 0,5 s, puerta 0,75 s) |

- Desde cero, sin optimizar: compilar C 81 %, enlazar 5 %, escribir C 4 %, leer y analizar 2 %, comprobar funciones 2 %, nombres y firmas 2 %, escribir lo derivado 1 %, comprobar lo genérico 1 %, tipos y constantes 1 %.
- Desde cero, optimizado: compilar C 99 %.
- Tras un cambio local: compilar C 76 %, enlazar 6 %, escribir C 5 %, nombres y firmas 3 %, comprobar funciones 3 %, leer y analizar 3 %, escribir lo derivado 1 %, comprobar lo genérico 1 %, tipos y constantes 1 %, rematar funciones 1 %, promesas 1 %.
- Comprobar: comprobar funciones 24 %, nombres y firmas 23 %, leer y analizar 20 %, escribir lo derivado 9 %, comprobar lo genérico 5 %, tipos y constantes 5 %, promesas 4 %, rematar funciones 4 %, arrancar 2 %.
- Memoria, como mucho: 25 MB al comprobar, 33 MB al construir, y 166 MB el compilador de C al optimizar.
- Lo ya compilado: 5 partes, 3 MB.

#### 100017 líneas, 225 módulos, 6423 funciones

| Operación | Veces | Mediana | p95 | Máximo | §4.3 |
|---|---:|---:|---:|---:|---|
| construir desde cero, sin optimizar | 2 | 9,25 s | 9,63 s | 9,63 s | llega a la meta (meta 180 s, puerta 300 s) |
| construir sin haber cambiado nada | 3 | 1,98 s | 1,98 s | 1,98 s |  |
| construir tras un cambio: el cuerpo de una función | 3 | 2,96 s | 3,04 s | 3,04 s | llega a la meta (meta 8 s, puerta 15 s) |
| construir tras un cambio: unas líneas más, arriba del archivo | 3 | 2,49 s | 3,15 s | 3,15 s |  |
| construir tras un cambio: una closure nueva | 3 | 2,52 s | 2,85 s | 2,85 s |  |
| construir tras un cambio: la firma de una función pública | 3 | 2,34 s | 2,36 s | 2,36 s |  |
| construir tras un cambio: los campos de un tipo del módulo | 3 | 3,10 s | 3,40 s | 3,40 s |  |
| construir tras un cambio: los nombres de un tipo derivado | 3 | 2,74 s | 2,77 s | 2,77 s |  |
| construir tras un cambio: un genérico que usan todos | 3 | 2,86 s | 3,00 s | 3,00 s |  |
| construir tras un cambio: los campos de un tipo que usan todos | 3 | 1,96 s | 9,89 s | 9,89 s |  |
| comprobar tras cambiar una función | 3 | 0,94 s | 0,96 s | 0,96 s | llega a la meta (meta 1,5 s, puerta 2 s) |
| comprobar tras equivocarse en una función | 3 | 0,97 s | 1,28 s | 1,28 s | llega a la meta (meta 1,5 s, puerta 2 s) |

- Desde cero, sin optimizar: compilar C 83 %, escribir C 4 %, comprobar funciones 3 %, leer y analizar 2 %, nombres y firmas 2 %, enlazar 2 %, escribir lo derivado 1 %, tipos y constantes 1 %, comprobar lo genérico 1 %.
- Tras un cambio local: compilar C 40 %, escribir C 14 %, comprobar funciones 12 %, nombres y firmas 8 %, leer y analizar 7 %, enlazar 6 %, escribir lo derivado 3 %, tipos y constantes 2 %, comprobar lo genérico 2 %, promesas 2 %, rematar funciones 2 %, arrancar 1 %.
- Comprobar: comprobar funciones 29 %, leer y analizar 19 %, nombres y firmas 19 %, escribir lo derivado 9 %, tipos y constantes 6 %, comprobar lo genérico 5 %, promesas 4 %, rematar funciones 4 %, arrancar 2 %.
- Memoria, como mucho: 169 MB al comprobar, 208 MB al construir.
- Lo ya compilado: 33 partes, 30 MB.

Optimizar las 100.000 líneas de golpe tarda unos 210 segundos: pasa la puerta y no llega a la meta. Va en un solo `.c` a propósito.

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
