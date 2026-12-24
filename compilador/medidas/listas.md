# Listas, `Array` y vistas

Linux, el mejor de varias pasadas. 24 de diciembre de 2026.

| Qué | Con `List` | Con `Array` o `Slice` |
|---|---|---|
| Multiplicar 5 millones de matrices de 3 por 3 | 234 ms | `Array`: 26 ms |
| Sumar un millón de números partiendo por la mitad, 10 veces | copiando cada mitad, 1401 ms | `Slice`: 67 ms |

Los métodos de las listas pasaron a `Slice`, y no van más despacio que en la 0.7, con tres millones de números:

| Qué | 0.7 | Ahora |
|---|---|---|
| `Sort` | 732 ms | 659 ms |
| `SortBy` | 977 ms | 941 ms |
| `Contains` e `IndexOf`, 200 veces | 481 ms | 474 ms |
| Recorrer, 100 veces | 1432 ms | 1363 ms |
| `Map` y `Reverse`, 100 veces | 1380 ms | 1249 ms |
