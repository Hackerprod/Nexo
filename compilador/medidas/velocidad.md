# Nexo frente a Rust y C++

24 de diciembre de 2026. Los programas están en `medidas/velocidad`, y el informe de envíos, en `ejemplos/validacion/envios`. Cada fila es el
mismo programa en los tres lenguajes, y los tres escriben lo mismo, letra a letra: se comprueba en cada vuelta.

- **Cómo se mide**: segundos de procesador y la memoria más alta, mediana de nueve vueltas intercaladas después de una que no cuenta, todas
  en la misma CPU. «Antes» es Nexo 0.8.0 (c5bed2aa) con el mismo código fuente.
- **Con qué se compila**: Nexo, `nexo build` sin más. Rust, `-C opt-level=3`. C++, `-O3 -std=c++20` con g++ 13 en Linux y `/O2 /std:c++20`
  con Visual C++ 19.44 en el PC. Lo que Nexo escribe en C lo compila clang 18 con `-O2` en Linux y Visual C++ con `/O2` en el PC.
- **Para repetirlo**: `cargo test --release --test velocidad -- --ignored --nocapture`. `NEXO_ANTES=ruta` añade otro Nexo.

## Linux

@LINUX@

## PC del propietario, Windows

| Programa | Nexo antes | Nexo | Rust | C++ | Nexo / Rust | Nexo / C++ |
|---|---|---|---|---|---|---|
| envíos, copiando las claves | 0,774 s, 137 MB | 0,344 s, 90 MB | 0,304 s, 162 MB | 0,249 s, 110 MB | 1,13 | 1,38 |
| envíos, con vistas | 0,489 s, 85 MB | 0,258 s, 84 MB | 0,216 s, 110 MB | 0,254 s, 95 MB | 1,20 | 1,02 |
| palabras | 0,499 s, 72 MB | 0,268 s, 70 MB | 0,203 s, 37 MB | 0,153 s, 31 MB | 1,32 | 1,75 |
| claves | 0,847 s, 86 MB | 0,418 s, 81 MB | 0,304 s, 107 MB | 0,922 s, 128 MB | 1,37 | 0,45 |
| listas | 0,738 s, 58 MB | 0,360 s, 58 MB | 0,209 s, 59 MB | 0,391 s, 62 MB | 1,72 | 0,92 |
| cuerpos | 0,174 s, 8 MB | 0,185 s, 8 MB | 0,112 s, 9 MB | 0,146 s, 9 MB | 1,65 | 1,27 |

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
