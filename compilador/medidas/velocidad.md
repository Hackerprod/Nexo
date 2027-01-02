# Nexo frente a Rust y C++

24 de diciembre de 2026. Los programas están en `medidas/velocidad`, y el informe de envíos, en `ejemplos/validacion/envios`. Cada fila es el
mismo programa en los tres lenguajes, y los tres escriben lo mismo, letra a letra: se comprueba en cada vuelta.

- **Cómo se mide**: segundos de procesador y la memoria más alta, mediana de nueve vueltas intercaladas después de una que no cuenta, todas
  en la misma CPU. «Antes» es Nexo 0.8.0 (c5bed2aa) con el mismo código fuente.
- **Con qué se compila**: Nexo, `nexo build` sin más. Rust, `-C opt-level=3`. C++, `-O3 -std=c++20` con g++ 13 en Linux y `/O2 /std:c++20`
  con Visual C++ 19.44 en el PC. Lo que Nexo escribe en C lo compila clang 18 con `-O2` en Linux (`-O3` desde el 26 de diciembre) y Visual C++ con `/O2` en el PC.
- **Para repetirlo**: `cd pruebas && nexo run medir.n velocidad`. `NEXO_ANTES=ruta` añade otro Nexo.

## Linux

| Programa | Nexo antes | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|---|
| envíos, copiando las claves | 0,784 s, 132 MB | 0,383 s, 93 MB | 0,459 s, 160 MB | 0,615 s, 105 MB | 0,83 | 0,62 |
| envíos, con vistas | 0,548 s, 85 MB | 0,242 s, 87 MB | 0,379 s, 108 MB | 0,563 s, 90 MB | 0,64 | 0,43 |
| palabras | 0,516 s, 78 MB | 0,300 s, 71 MB | 0,275 s, 28 MB | 0,225 s, 33 MB | 1,09 | 1,34 |
| claves | 1,463 s, 96 MB | 0,524 s, 96 MB | 0,553 s, 104 MB | 0,666 s, 87 MB | 0,95 | 0,79 |
| listas | 0,832 s, 48 MB | 0,522 s, 60 MB | 0,352 s, 52 MB | 0,582 s, 74 MB | 1,48 | 0,90 |
| cuerpos | 0,154 s, 6 MB | 0,173 s, 6 MB | 0,130 s, 6 MB | 0,165 s, 7 MB | 1,33 | 1,05 |

## PC del propietario, Windows

| Programa | Nexo antes | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|---|
| envíos, copiando las claves | 0,774 s, 137 MB | 0,344 s, 90 MB | 0,304 s, 162 MB | 0,249 s, 110 MB | 1,13 | 1,38 |
| envíos, con vistas | 0,489 s, 85 MB | 0,258 s, 84 MB | 0,216 s, 110 MB | 0,254 s, 95 MB | 1,20 | 1,02 |
| palabras | 0,499 s, 72 MB | 0,268 s, 70 MB | 0,203 s, 37 MB | 0,153 s, 31 MB | 1,32 | 1,75 |
| claves | 0,847 s, 86 MB | 0,418 s, 81 MB | 0,304 s, 107 MB | 0,922 s, 128 MB | 1,37 | 0,45 |
| listas | 0,738 s, 58 MB | 0,360 s, 58 MB | 0,209 s, 59 MB | 0,391 s, 62 MB | 1,72 | 0,92 |
| cuerpos | 0,174 s, 8 MB | 0,185 s, 8 MB | 0,112 s, 9 MB | 0,146 s, 9 MB | 1,65 | 1,27 |

## ARM

26 de diciembre de 2026, con c2f04dc4, en las máquinas de GitHub. Son equipos compartidos: valen para comparar los tres lenguajes entre sí, no con las otras tablas.

Linux, `ubuntu-24.04-arm`, con clang 18:

| Programa | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|
| envíos, copiando las claves | 0,456 s, 86 MB | 0,668 s, 159 MB | 0,752 s, 104 MB | 0,68 | 0,61 |
| envíos, con vistas | 0,362 s, 80 MB | 0,525 s, 107 MB | 0,701 s, 89 MB | 0,69 | 0,52 |
| palabras | 0,325 s, 72 MB | 0,459 s, 28 MB | 0,381 s, 33 MB | 0,71 | 0,85 |
| claves | 1,076 s, 80 MB | 0,782 s, 104 MB | 0,602 s, 86 MB | 1,38 | 1,79 |
| listas | 0,389 s, 47 MB | 0,299 s, 51 MB | 0,411 s, 73 MB | 1,30 | 0,95 |
| MATMUL | 0,084 s, 9 MB | 0,084 s, 8 MB | 0,089 s, 9 MB | 1,00 | 0,94 |
| STENCIL | 0,061 s, 54 MB | 0,050 s, 54 MB | 0,050 s, 55 MB | 1,22 | 1,22 |
| LEV | 0,139 s, 5 MB | 0,119 s, 5 MB | 0,090 s, 5 MB | 1,17 | 1,54 |
| BFS | 0,216 s, 20 MB | 0,187 s, 20 MB | 0,165 s, 21 MB | 1,15 | 1,31 |
| RADIX | 0,055 s, 25 MB | 0,050 s, 24 MB | 0,053 s, 26 MB | 1,10 | 1,04 |
| KMP | 0,119 s, 26 MB | 0,118 s, 25 MB | 0,097 s, 27 MB | 1,01 | 1,23 |
| MAP | 0,293 s, 49 MB | 0,219 s, 48 MB | 0,213 s, 50 MB | 1,34 | 1,38 |
| CRC32 | 0,158 s, 34 MB | 0,157 s, 33 MB | 0,160 s, 35 MB | 1,01 | 0,99 |
| RLE | 0,044 s, 35 MB | 0,069 s, 34 MB | 0,086 s, 67 MB | 0,64 | 0,51 |
| cuerpos | 0,236 s, 6 MB | 0,201 s, 5 MB | 0,249 s, 7 MB | 1,18 | 0,95 |

macOS, `macos-15`, con el clang de Xcode:

| Programa | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|
| envíos, copiando las claves | 0,383 s, 108 MB | 0,437 s, 179 MB | 0,571 s, 102 MB | 0,88 | 0,67 |
| envíos, con vistas | 0,265 s, 98 MB | 0,365 s, 132 MB | 0,544 s, 102 MB | 0,73 | 0,49 |
| palabras | 0,273 s, 94 MB | 0,390 s, 39 MB | 0,230 s, 49 MB | 0,70 | 1,19 |
| claves | 0,641 s, 132 MB | 0,390 s, 138 MB | 0,509 s, 113 MB | 1,64 | 1,26 |
| listas | 0,354 s, 47 MB | 0,214 s, 71 MB | 0,306 s, 114 MB | 1,65 | 1,16 |
| MATMUL | 0,119 s, 8 MB | 0,122 s, 8 MB | 0,122 s, 8 MB | 0,98 | 0,98 |
| STENCIL | 0,060 s, 53 MB | 0,057 s, 53 MB | 0,057 s, 53 MB | 1,05 | 1,06 |
| LEV | 0,206 s, 1 MB | 0,185 s, 2 MB | 0,185 s, 1 MB | 1,11 | 1,11 |
| BFS | 0,085 s, 23 MB | 0,079 s, 23 MB | 0,072 s, 23 MB | 1,07 | 1,17 |
| RADIX | 0,044 s, 24 MB | 0,037 s, 24 MB | 0,040 s, 24 MB | 1,20 | 1,09 |
| KMP | 0,123 s, 25 MB | 0,140 s, 25 MB | 0,106 s, 25 MB | 0,88 | 1,17 |
| MAP | 0,143 s, 48 MB | 0,095 s, 48 MB | 0,101 s, 48 MB | 1,49 | 1,41 |
| CRC32 | 0,197 s, 33 MB | 0,197 s, 33 MB | 0,204 s, 33 MB | 1,00 | 0,97 |
| RLE | 0,046 s, 34 MB | 0,089 s, 34 MB | 0,052 s, 65 MB | 0,51 | 0,89 |
| cuerpos | 0,182 s, 5 MB | 0,145 s, 8 MB | 0,198 s, 9 MB | 1,25 | 0,92 |

## La batería de nueve programas

25 de diciembre de 2026. Nueve programas clásicos que escribió otro agente, sin tocar, en `medidas/velocidad/bateria`, con los mismos datos
en los tres lenguajes. Aquí «antes» es c6f10f87, justo antes de que el compilador escribiera la copia rápida de los bucles
(`nexo/cgen/loops.n`, explicada en `ARQUITECTURA.md`). Solo cambia el compilador: el programa es el mismo.

Linux, con clang 18:

| Programa | Nexo antes | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|---|
| MATMUL | 0,101 s, 9 MB | 0,102 s, 8 MB | 0,101 s, 9 MB | 0,099 s, 10 MB | 1,00 | 1,03 |
| STENCIL | 0,230 s, 55 MB | 0,089 s, 54 MB | 0,080 s, 54 MB | 0,088 s, 55 MB | 1,12 | 1,01 |
| LEV | 0,179 s, 6 MB | 0,171 s, 6 MB | 0,158 s, 6 MB | 0,130 s, 6 MB | 1,09 | 1,32 |
| BFS | 0,155 s, 21 MB | 0,121 s, 20 MB | 0,106 s, 20 MB | 0,106 s, 21 MB | 1,14 | 1,15 |
| RADIX | 0,099 s, 33 MB | 0,081 s, 25 MB | 0,067 s, 25 MB | 0,082 s, 26 MB | 1,20 | 0,98 |
| KMP | 0,151 s, 26 MB | 0,164 s, 26 MB | 0,146 s, 26 MB | 0,159 s, 27 MB | 1,12 | 1,03 |
| MAP | 0,254 s, 50 MB | 0,213 s, 49 MB | 0,157 s, 49 MB | 0,169 s, 50 MB | 1,36 | 1,26 |
| CRC32 | 0,183 s, 34 MB | 0,183 s, 34 MB | 0,181 s, 34 MB | 0,190 s, 35 MB | 1,01 | 0,96 |
| RLE | 0,092 s, 67 MB | 0,050 s, 34 MB | 0,068 s, 34 MB | 0,079 s, 67 MB | 0,72 | 0,63 |

PC del propietario, con Visual C++:

| Programa | Nexo antes | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|---|
| MATMUL | 0,061 s, 13 MB | 0,064 s, 13 MB | 0,051 s, 10 MB | 0,051 s, 10 MB | 1,24 | 1,24 |
| STENCIL | 0,121 s, 60 MB | 0,067 s, 58 MB | 0,044 s, 56 MB | 0,054 s, 55 MB | 1,53 | 1,25 |
| LEV | 0,134 s, 7 MB | 0,132 s, 7 MB | 0,101 s, 4 MB | 0,120 s, 4 MB | 1,31 | 1,10 |
| BFS | 0,069 s, 32 MB | 0,064 s, 24 MB | 0,050 s, 22 MB | 0,058 s, 22 MB | 1,30 | 1,11 |
| RADIX | 0,045 s, 35 MB | 0,037 s, 29 MB | 0,031 s, 27 MB | 0,038 s, 26 MB | 1,20 | 0,96 |
| KMP | 0,119 s, 31 MB | 0,127 s, 31 MB | 0,103 s, 28 MB | 0,111 s, 27 MB | 1,24 | 1,15 |
| MAP | 0,139 s, 55 MB | 0,104 s, 53 MB | 0,062 s, 51 MB | 0,073 s, 50 MB | 1,67 | 1,42 |
| CRC32 | 0,108 s, 39 MB | 0,107 s, 39 MB | 0,118 s, 36 MB | 0,120 s, 35 MB | 0,91 | 0,90 |
| RLE | 0,083 s, 70 MB | 0,055 s, 70 MB | 0,041 s, 36 MB | 0,047 s, 67 MB | 1,33 | 1,18 |

- Ninguno pasa de 1,5 veces lo de C++ con el compilador del mismo equipo. Frente a Rust, en el PC pasan **MAP** (1,67) y, por poco, **STENCIL**
  (1,53): Rust usa LLVM y Nexo pasa por Visual C++. A C++ con Visual C++ le pasa parte de lo mismo.
- En MAP y en BFS queda la comprobación de los índices que salen de los datos (`tabla[pos]`, `d[w]`). No se puede hacer antes, y se deja.
- Con gcc en vez de clang, en Linux, BFS y MAP quedan cerca de 1,3 veces C++, y LEV en 1,2.
- En RLE, C++ y Nexo en el PC escriben los ceros; Rust y clang piden la memoria ya a cero, y por eso ocupan la mitad.
- Envíos, palabras, claves, listas y cuerpos salen igual o algo mejor que en las tablas de arriba.

## Frente a Blood

26 de diciembre de 2026. Veintiún casos que escribió otro agente para comparar Nexo 5e9224ff con Blood 0.0.19, en `medidas/velocidad/blood`, sin
tocar. Los datos y cómo repetirlo: `datos.py` y `medir.py`, ahí mismo.

**Blood no se ha ejecutado aquí.** Lo publicado dice cuántas veces tardaba Nexo lo de Blood en la máquina de aquel agente; aquí se miden, en otra, los dos
Nexo, y se multiplica. «De serie» es `nexo build`. «Con todo» es como se midió allí: `-O3 -march=x86-64-v3`, que pide un procesador de 2013 o
posterior y por eso no es lo de serie: ya no hace falta para nada de esto.

| Caso | Antes | Ahora | Ahora / antes | Antes / Blood | Ahora / Blood | Con todo, antes | Con todo, ahora |
|---|---|---|---|---|---|---|---|
| nbody | 290 ms | 198 ms | 0,68 | 1,58 | 1,08 | 1,76 | 1,28 |
| norma espectral | 1892 ms | 416 ms | 0,22 | 4,43 | 0,97 | 0,95 | 0,94 |
| fannkuch | 257 ms | 239 ms | 0,93 | 1,06 | 0,98 | 0,98 | 1,02 |
| mandelbrot | 1200 ms | 1199 ms | 1,00 | 1,00 | 1,00 | 0,99 | 0,99 |
| árboles | 712 ms | 299 ms | 0,42 | 1,89 | 0,80 | 1,81 | 0,83 |
| JSON, twitter | 235 ms | 138 ms | 0,59 | 5,20 | 3,05 | 4,85 | 2,82 |
| JSON, citm catalog | 190 ms | 91 ms | 0,48 | 6,56 | 3,16 | 5,78 | 2,80 |
| JSON, canada | 393 ms | 182 ms | 0,46 | 6,73 | 3,11 | 6,22 | 2,84 |
| JSON, gsoc-2018 | 247 ms | 150 ms | 0,61 | 2,87 | 1,74 | 2,59 | 1,72 |
| JSON, filtro de 15 MB | 167 ms | 100 ms | 0,60 | 6,60 | 3,94 | 6,32 | 3,76 |
| decimales, canada | 19 ms | 16 ms | 0,85 | 4,58 | 3,87 | 4,67 | 4,02 |
| decimales, mesh | 9 ms | 8 ms | 0,90 | 4,26 | 3,85 | 4,45 | 4,10 |
| decimales, floats | 295 ms | 248 ms | 0,84 | 5,12 | 4,32 | 5,35 | 4,53 |
| URL | 169 ms | 158 ms | 0,94 | 1,41 | 1,32 | 1,35 | 1,33 |
| CSV, plain ascii | 159 ms | 117 ms | 0,73 | 2,35 | 1,72 | 1,70 | 1,63 |
| CSV, plain ascii (fnv) | 157 ms | 111 ms | 0,71 | 1,77 | 1,26 | 1,24 | 1,29 |
| CSV, plain ascii (suma) | 156 ms | 110 ms | 0,70 | 2,51 | 1,76 | 1,75 | 1,77 |
| CSV, mixed quotes | 158 ms | 131 ms | 0,83 | 3,35 | 2,77 | 2,82 | 2,82 |
| CSV, heavy escapes | 130 ms | 124 ms | 0,96 | 2,13 | 2,04 | 2,12 | 2,32 |
| CSV, wide 50col | 274 ms | 225 ms | 0,82 | 2,50 | 2,04 | 2,20 | 2,14 |
| CSV, unicode utf8 | 153 ms | 125 ms | 0,82 | 2,95 | 2,41 | 2,49 | 2,46 |

En JSON, la medida es contra el documento compacto de Blood, que apunta al texto de entrada. Contra sus valores propios, que es lo que da Nexo,
queda en 1,00 (twitter), 0,42 (citm), 0,63 (canada) y 0,95 (gsoc).

En el PC del propietario, con Visual C++ y los datos inventados de `datos.py`, de antes a ahora: árboles, de 1159 a 344 ms; JSON, entre 0,47 y 0,61;
el filtro, de 230 a 134 ms; los dos millones de decimales, de 357 a 257; norma espectral, de 620 a 517; fannkuch, de 227 a 162; nbody, igual (365);
URL, de 256 a 245. En CSV va de 0,70 a 1,30 según el archivo y la vuelta, con mucho ruido: no se puede decir que cambie. Mandelbrot escribe en
`/dev/stdout`, que en Windows no existe.

Qué lo frenaba:

- **Decimales.** El lector comprobaba letra a letra y multiplicaba 64 por 64 bits a trozos. Además, dos tercios del tiempo de esas tres filas son del
  programa, que saca los bits de cada número a base de restas, porque no había otra forma. Con `math.Bits` y `text.NumberAt`
  (`blood/con_lo_nuevo/float.n`), los dos millones de números bajan de 248 a 108 ms, 1,9 veces Blood.
- **JSON.** Cada texto y cada número se copiaban antes de leerlos.
- **Árboles y JSON.** `malloc` para bloques de 16 a 100 bytes.
- **Norma espectral.** Una función de tres líneas con sus comprobaciones le parecía grande al compilador de C, y no la metía en el bucle.
- **nbody.** Bucles de cinco vueltas dentro de otro de cinco, que el compilador de C no desplegaba.

Qué queda por encima y por qué:

- **CSV y URL** recorren el archivo byte a byte y hacen una cuenta con cada uno. Lo mismo en C, sin ninguna comprobación, tarda entre un 0 y un 18 % menos que Nexo.
  Blood usa ahí su biblioteca de CSV, que salta de ocho en ocho bytes: la diferencia es del programa.
- **El filtro** hace el árbol entero de 15 MB para mirar dos campos de cada fila.
- **nbody**, 1,08: quedan las comprobaciones al cambiar cada elemento.

En los quince programas de arriba, que no son de esta comparación, la media baja un 4 %. Los peores son KMP (+4 %) y LEV (+2 %); el mejor, envíos copiando
las claves (-24 %). Compilar un programa de 10.000 líneas cuesta lo mismo, y su ejecutable pasa de 371 a 429 KB.

## La aplicación de transacciones

26 de diciembre de 2026, en Linux, 4 procesadores. La escribió otro agente para comparar Nexo 06e8b1da con Blood, C++ y Rust: lee 6,4 millones de filas de
JSONL y CSV (2,3 GB), hace sus índices en memoria y contesta 1.200 consultas, por lote o por HTTP. Aquí va con los datos enteros y **su programa sin
tocar** (`app.n`), con el Nexo de antes y con el de ahora, y con las versiones en Rust y C++ de la misma comparación. `otra.n` es la misma aplicación,
con las mismas respuestas, escrita de otra manera. Medianas de tres vueltas, y todas las salidas son iguales. Cómo repetirlo: `medidas/velocidad/transacciones`.

| Hilos | | app.n, antes | app.n, ahora | otra.n, ahora | Rust | C++ |
|---|---|---|---|---|---|---|
| 1 | cargar e indexar | 23,2 s | 16,9 s | 10,9 s | 11,4 s | 14,3 s |
| 1 | las 1.200 consultas | 3,48 s | 2,92 s | 0,38 s | 0,33 s | 1,05 s |
| 1 | HTTP, 16 clientes | 365/s | 353/s | 2407/s | 2276/s | 1930/s |
| 1 | memoria | 3,39 GiB | 3,27 GiB | 3,33 GiB | 2,02 GiB | 3,26 GiB |
| 4 | cargar e indexar | 8,9 s | 7,6 s | 3,7 s | 4,0 s | 6,0 s |
| 4 | las 1.200 consultas | 3,51 s | 3,15 s | 0,14 s | 0,18 s | 0,74 s |
| 4 | HTTP, 16 clientes | 668/s | 654/s | 3559/s | 3007/s | 3190/s |
| 4 | memoria | 3,51 GiB | 3,38 GiB | 3,35 GiB | 2,10 GiB | 3,34 GiB |
| 8 | cargar e indexar | 8,9 s | 7,9 s | 3,7 s | 3,9 s | 5,7 s |
| 8 | las 1.200 consultas | 3,37 s | 2,99 s | 0,14 s | 0,19 s | 0,78 s |
| 8 | HTTP, 16 clientes | 627/s | 652/s | 2868/s | 3160/s | 3051/s |
| 8 | memoria | 3,52 GiB | 3,42 GiB | 3,35 GiB | 2,25 GiB | 3,40 GiB |

Con 8 hilos no hay más que 4 procesadores. El cliente de HTTP es Python y no da para mucho más de 3.500 por segundo: entre los tres últimos no dice quién gana.
**Blood no se ha ejecutado aquí.** En la máquina de aquel agente tardaba, con 1, 4 y 8 hilos, 18,7, 9,6 y 8,4 s en todo el lote; Nexo, 44,9, 24,0 y 17,7;
C++, 21,3, 10,2 y 7,9; y Rust, 16,6, 7,8 y 6,1.

Qué era de Nexo, y ya no:

- **La memoria con varios hilos** salía entera de `malloc`. Ahora cada hilo tiene la suya.
- **Mirar que un texto es UTF-8** costaba un salto por letra, y los textos de estos archivos tienen acentos.
- **Añadir a un texto vacío** copiaba el otro.

Qué es del programa:

- **Esperas.** Lee los archivos, contesta las consultas y atiende las conexiones en tandas: cada una espera al más lento de la suya. Por eso HTTP no
  cambia con el Nexo de ahora.
- **Su lector de JSON** es una copia del que tenía la biblioteca, letra a letra, y no le llega lo que ha mejorado el de `std.json`. Copia cada línea y monta un árbol
  por fila.
- **Las filas** ocupan 96 bytes y van enlazadas: recorrer las de una cuenta es ir a buscar cada una a la memoria. En Rust y en C++ son listas ordenadas, y
  en `otra.n` también.

Qué le faltaba a la biblioteca: leer un texto o un número en su sitio sin copiarlo (ya están `ByteAt` y `text.NumberAt`, y es lo que usa `otra.n`). Siguen
faltando un `std.csv`, saber si un JSON repite una clave, y que `std.http` entregue un cuerpo que no es UTF-8 en vez de rechazarlo él.

En los 21 casos de Blood y en los quince programas, estos últimos cambios no se notan: entre 0,96 y 1,03 con el ruido de la máquina.

## Qué se compara

- **Envíos** lee un millón de líneas y saca un informe en JSON. En «copiando las claves», cada guía ya vista se guarda como un texto propio. El
  de Nexo es `ejemplos/validacion/envios/main.n`, la referencia fija, sin tocar. En «con vistas», las guías son trozos del archivo y no se copia
  ninguna: `envios_vistas.n`, con los `Slice` que se pueden guardar desde la 0.8, frente a los programas de la prueba de la 0.7 en Rust y C++.
  De una fila a otra cambia el programa, no el lenguaje. De «antes» a «ahora», al revés.
- **Palabras** monta, parte y cuenta dos millones de palabras. **Claves** pone, busca y quita
  millones de números en un `Map`. **Listas** ordena tres
  millones de números, los recorre y hace una criba. **Cuerpos** es cuenta con decimales.

## Cómo leerlo

- Rust usa por defecto un hash más lento, que aguanta que alguien elija las claves para que choquen. El de Nexo no lo aguanta, como tampoco el
  de C++. Es parte de la ventaja en envíos y en palabras.
- En el PC, Rust usa LLVM y Nexo pasa por Visual C++, que optimiza menos. Por eso ahí la comparación justa del lenguaje es la de C++, y con clang
  Nexo se acercaría a lo de Linux.

## Lo que queda por encima de 1,5

- **Listas en el PC**, frente a Rust: casi todo es `Sort`, y tarda menos que `std::sort` con el mismo compilador. En Linux, ordenar tres
  millones de enteros son unos 230 ms, y en Rust 87: su ordenación escoge otro algoritmo para los números.
- **Cuerpos en el PC**, frente a Rust: Visual C++. En C++ pasa lo mismo.
- **Palabras en el PC**, frente a C++: partir el texto en palabras da una `List<String>` entera, y en C++ se lee una a una. De ahí también la
  memoria, dos veces y media la de Rust.

## El aviso

`pruebas/velocidad.n` corre en la batería con un archivo de 300.000 líneas y falla si Nexo pasa de un tope frente a Rust, en tiempo o en
memoria. Los topes dejan sitio al ruido de una máquina ocupada; con la 0.8.0 fallarían claves, listas, palabras y envíos copiando las claves.

## Lo que cuesta poder recargar

Un ejecutable se puede cambiar en marcha sin pedirlo. Los mismos programas, hechos con `--no-hot` y sin él, en Linux, sin cambiar nada mientras corren:

| Programa | Con `--no-hot` | De serie |
|---|---|---|
| envíos, copiando las claves | 0,483 s, 86 MB | 0,486 s, 86 MB |
| envíos, con vistas | 0,317 s, 79 MB | 0,321 s, 79 MB |
| palabras | 0,376 s, 71 MB | 0,392 s, 72 MB |
| claves | 0,735 s, 80 MB | 0,753 s, 80 MB |
| listas | 0,649 s, 48 MB | 0,646 s, 48 MB |
| MATMUL | 0,098 s, 8 MB | 0,095 s, 9 MB |
| STENCIL | 0,075 s, 54 MB | 0,074 s, 54 MB |
| LEV | 0,166 s, 6 MB | 0,166 s, 6 MB |
| BFS | 0,099 s, 20 MB | 0,102 s, 20 MB |
| RADIX | 0,065 s, 25 MB | 0,066 s, 25 MB |
| KMP | 0,159 s, 26 MB | 0,169 s, 26 MB |
| MAP | 0,187 s, 49 MB | 0,176 s, 49 MB |
| CRC32 | 0,180 s, 34 MB | 0,180 s, 34 MB |
| RLE | 0,047 s, 34 MB | 0,049 s, 34 MB |
| cuerpos | 0,172 s, 6 MB | 0,174 s, 6 MB |

Casi todas las diferencias son las de repetir la medida. Con treinta pares seguidos o más, BFS sale un 2 % más lento, y palabras, entre un 2 y un 5 %. El archivo
crece 13 KB en un programa mínimo, y arrancar cuesta 0,3 ms más.

Un bucle que a veces escribe mira si hay cambios solo después de hacerlo. Antes miraba en cada vuelta, y en uno como el de BFS, que recorre un millón de
números y casi nunca escribe, eso costaba un 10 %.

**Al cambiar algo.** Con un millón de `struct` vivos en una lista, cada uno con un texto, el programa se para esto para cambiarles el tipo:

| Cambio | En un ejecutable | En `nexo run` |
|---|---|---|
| Otro orden de los campos | 32 ms | 1,2 s |
| Un campo más, con `Upgrade` | 48 ms | 0,7 s |

Mientras se construye el cambio, que tarda unos 0,7 s, el programa sigue. En la conversión llega a tener los dos juegos de valores: 63 y 116 MB, en vez de 32.

**Memoria tras cien cambios** en un servidor pequeño con conexiones abiertas, antes y después de guardar de cada cambio solo lo que lleva:

| | Antes | Ahora |
|---|---|---|
| Linux, `nexo` que prepara los cambios | 172 MB | 28 MB |
| Linux, el servidor | 10,7 MB | 5,3 MB |
| PC, `nexo` que prepara los cambios | 187 MB | 33 MB |
| PC, el servidor | 21,7 MB | 9,7 MB |

## `nexo run`

Veinte mil llamadas con palabras cortas, o una con un texto de veinte mil palabras, en milisegundos:

| | 0.7 | 0.8.0 | Ahora |
|---|---|---|---|
| `Words` | 2,2 | 100 | 2,0 |
| `ToLower` | 11,8 | 197 | 3,7 |
| `Trim` | 13 | 20 | 7 |
| `Contains` | 6,4 | 22 | 8,8 |
| `Replace` | 13,9 | 141 | 6,8 |
| Leer un número | 11 | 46 | 8,8 |
| `Split` | 3 | 52 | 3 |
| `ScalarLen` | 0,016 | 81 | 0,12 |

## Leer líneas de la consola

26 de diciembre de 2026, Linux x86-64, un contenedor con cuatro procesadores de 2,1 GHz. Nanosegundos por línea, la mediana de cinco vueltas o más. «Antes» es la 0.9, con
la lectura en C y en Rust; «ahora», escrita en Nexo. La entrada es un archivo de 3 millones de líneas de unos 15 bytes, y otro de 1 millón de unos 120, con el salto de Windows.

| Programa | Antes | Ahora |
|---|---|---|
| Ejecutable, contar líneas cortas | 84 | 35 |
| Ejecutable, contar líneas largas | 119 | 92 |
| Ejecutable, leer líneas largas y escribirlas | 279 | 99 |
| `nexo run`, contar líneas cortas | 642 | 635 |
| `nexo run`, contar líneas largas | 706 | 728 |

- El intérprete varía hasta un 20 % de una vez a otra en esta máquina: ahí no se distingue el antes del ahora.
- Leer y escribir gana más porque la salida se muestra al ir a esperar más entrada, y no antes de cada línea.

## Lo que escribe el generador propio

1 de enero de 2027, fb0ed007, en las máquinas de GitHub: el trabajo `velocidad` de `ci.yml`. Los programas de siempre, sin tocarlos, con la recarga en caliente, que es
lo normal. Cada cifra es lo que tarda por C (`clang -O3`) entre lo que tarda el propio, con la mediana de cada uno y las vueltas por turnos: por encima de 1, el propio
va más rápido. Cada columna es una máquina distinta.

| Programa | Linux | Linux | Linux | Windows | Windows | Linux arm64 | Linux arm64 | Mac M1 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| envíos, copiando las claves | 1,067 | 1,058 | 1,069 | 0,995 | 1,110 | 0,935 | 0,951 | 1,085 |
| envíos, con vistas | 1,079 | 1,074 | 1,079 | 1,144 | 1,135 | 0,916 | 0,909 | 0,907 |
| palabras | 1,068 | 1,041 | 1,061 | 0,938 | 1,219 | 0,915 | 0,915 | 0,797 |
| claves | 0,986 | 0,974 | 0,989 | 0,981 | 0,964 | 0,974 | 0,994 | 1,102 |
| listas | 1,024 | 1,021 | 1,023 | 1,002 | 0,974 | 1,017 | 1,017 | 1,069 |
| MATMUL | 1,007 | 1,003 | 1,006 | 1,012 | 1,000 | 1,001 | 1,000 | 0,975 |
| STENCIL | 0,956 | 0,949 | 1,065 | 1,006 | 0,950 | 1,002 | 1,015 | 0,965 |
| LEV | 1,413 | 1,390 | 1,413 | 1,356 | 1,243 | 1,129 | 1,129 | 1,392 |
| BFS | 1,023 | 0,990 | 0,998 | 1,000 | 1,009 | 1,105 | 1,030 | 0,880 |
| RADIX | 1,027 | 0,988 | 0,941 | 1,033 | 1,043 | 1,088 | 1,089 | 1,074 |
| KMP | 1,028 | 0,996 | 1,043 | 0,923 | 0,892 | 1,011 | 1,016 | 1,007 |
| MAP | 1,019 | 1,013 | 1,023 | 1,018 | 0,967 | 1,008 | 1,036 | 0,993 |
| CRC32 | 0,986 | 1,003 | 1,010 | 0,999 | 1,007 | 0,996 | 0,997 | 0,985 |
| RLE | 1,006 | 1,026 | 1,059 | 0,991 | 0,982 | 1,015 | 1,072 | 1,009 |
| cuerpos | 1,010 | 1,011 | 1,012 | 0,988 | 0,979 | 0,985 | 0,985 | 0,783 |
| **Mediana** | 1,023 | 1,011 | 1,023 | 1,000 | 1,000 | 1,002 | 1,015 | 0,993 |
| **El peor** | 0,956 | 0,949 | 0,941 | 0,923 | 0,892 | 0,915 | 0,909 | 0,783 |

- **En Linux x86-64 se cumple la barra** de `docs/proposals/backend-plan.md` en todas las máquinas, y por eso `nexo build` ya no pasa ahí por C. En los demás la mediana
  iguala a la de C, pero algún programa se acerca al 10 % por detrás o lo pasa: siguen por C hasta que tengan margen.
- La memoria es la misma, con 0,2 o 0,3 MB de diferencia en Linux. El p95 también va a la par.
- En el Mac las máquinas de GitHub son virtuales y varían mucho de una vuelta a otra: el p95 llega a doblar la mediana, también por C.
- Lo que era el 30 de diciembre, antes de optimizar nada: una mediana de 0,63 y el peor, envíos, en 0,20.
