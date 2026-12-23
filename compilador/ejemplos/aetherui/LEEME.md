# AetherUI desde Nexo

`aether.n` declara la parte de la ABI de C de AetherUI que usa `demo.n`: leer HTML y CSS, calcular los estilos,
maquetar midiendo el texto en Nexo y preguntar qué hay en un punto.

Compila antes el motor (`aether_core`) y di dónde está:

```
cd ejemplos/aetherui
nexo build demo.n -L CARPETA_DEL_MOTOR
demo
```

En Windows, `CARPETA_DEL_MOTOR` tiene `aether_core.lib` y `aether_core.dll`; la DLL se copia junto a `demo.exe`.
`demo.out` es la salida esperada.
