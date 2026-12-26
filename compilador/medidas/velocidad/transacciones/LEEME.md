# La aplicación de transacciones

La comparación es de otro agente: una aplicación que lee 6,4 millones de filas de 64 archivos JSONL y 64 CSV, hace sus índices en memoria y contesta 1.200
consultas, por lote o por HTTP. Está escrita en Nexo, Blood, C++ y Rust, y su archivo es `Nexo-Real-App-Benchmark.zip`. De ahí salen `impl/nexo/app.n`,
que es la medida fija y no se toca; `scripts/generate.py`, que hace los datos (2,3 GB), y las respuestas buenas.

`otra.n` da las mismas respuestas y los mismos errores escrita de otra manera. Sirve para saber cuánto de la diferencia es de Nexo y cuánto del programa. Lo que
cambia está en sus primeras líneas.

```
nexo build app.n -o app        # con el Nexo de antes y con el de ahora
nexo build otra.n -o otra
python3 medir.py ./app data/full batch.jsonl 4            # por lote, 4 hilos
python3 medir.py ./app data/full http.jsonl 4 http 16     # HTTP, 4 hilos y 16 clientes
```

`medir.py` da los segundos hasta estar listo y de consultas, la memoria más alta y un resumen de lo que contestó: tiene que ser `592705325d74c450` por
lote y `3db1c83bca132525` por HTTP. Su cliente de HTTP es Python y no pasa de unas 3.500 peticiones por segundo: por encima se mide él.
Los resultados están en `medidas/velocidad.md`.
