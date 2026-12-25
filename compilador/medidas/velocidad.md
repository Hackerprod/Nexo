# Nexo frente a Rust y C++

24 de diciembre de 2026. Los programas están en `medidas/velocidad`, y el informe de envíos, en `ejemplos/validacion/envios`. Cada fila es el
mismo programa en los tres lenguajes, y los tres escriben lo mismo, letra a letra: se comprueba en cada vuelta.

- **Cómo se mide**: segundos de procesador y la memoria más alta, mediana de nueve vueltas intercaladas después de una que no cuenta, todas
  en la misma CPU. «Antes» es Nexo 0.8.0 (c5bed2aa) con el mismo código fuente.
- **Con qué se compila**: Nexo, `nexo build` sin más. Rust, `-C opt-level=3`. C++, `-O3 -std=c++20` con g++ 13 en Linux y `/O2 /std:c++20`
  con Visual C++ 19.44 en el PC. Lo que Nexo escribe en C lo compila clang 18 con `-O2` en Linux y Visual C++ con `/O2` en el PC.
- **Para repetirlo**: `cargo test --release --test velocidad -- --ignored --nocapture`. `NEXO_ANTES=ruta` añade otro Nexo.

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

## La batería de nueve programas

25 de diciembre de 2026. Nueve programas clásicos que escribió otro agente, sin tocar, en `medidas/velocidad/bateria`, con los mismos datos
en los tres lenguajes. Aquí «antes» es c6f10f87, justo antes de que el compilador escribiera la copia rápida de los bucles
(`src/cgen/fast.rs`, explicada en `ARQUITECTURA.md`). Solo cambia el compilador: el programa es el mismo.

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

`tests/velocidad.rs` corre en la batería con un archivo de 300.000 líneas y falla si Nexo pasa de un tope frente a Rust, en tiempo o en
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
