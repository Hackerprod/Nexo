# F0-0005 L08 c4 — barrido del testigo de elemento

`scripts/f5_sweep/push_witness.py` generó **302.400 fuentes únicas** con 24 trabajadores: `Push`/`Pop`/`JoinArrays` × cuatro órdenes × siete envolturas × array simple/anidado × positivo/conflicto × valor directo/binding × 450 marcadores. SHA-256 del corpus deduplicado: `d0a8b7f890b76ac3f4949ab41f9b83615e8444ba802c25c974e5cfa86478b029`. Cada fuente pasó por `check` en `main@7736e61` y `d2cc7d0`, y por `check` y `run` debug/release en el candidato: **1.814.400 invocaciones**, sin divergencia debug/release ni `check`/`run`.

| Categoría | Fuentes | Adjudicación |
| --- | ---: | --- |
| Aceptado; ambas bases NX-E0103 | 151.200 | El testigo de `Push` fija `I64`; `run` termina en `unit` y los `AssertEq` se cumplen. |
| Conflicto esperado; ambas bases NX-E0103 | 151.200 | El segundo valor `true` da NX-E0102/`type_mismatch`, primario sobre `true`, `expected_type=I64`, `found_type=Bool`, igual en `check`/`run` y ambos modos. |
| Inesperado | **0** | Sin ejemplos sin adjudicar. |

[JSON íntegro](F0-0005-L08-c4-push-sweep.json), SHA-256 del blob de Git `6f88d463fb27f45c499571d90a6e5e226332113119a3ddcd24f4db7a597c83b8`; el informe bruto con finales de línea Windows en `D:/nexo-work/sol-b4-c4-push-sweep.json` tiene SHA-256 `f7c56babec4e92c82205354bb455a43876f677296ebf1022430577ebea161918`. Comando reproducible desde `D:/nexo-work/sol-b4-c4` con los binarios de las revisiones indicadas:

```text
python -B scripts/f5_sweep/push_witness.py --main C:/nexo-work/target-sol-b4-c4-main/debug/nexo.exe --previous D:/nexo-work/sol-b4-c3-final-gate-target/debug/nexo.exe --debug C:/nexo-work/target-sol-b4-c4/debug/nexo.exe --release C:/nexo-work/target-sol-b4-c4/release/nexo.exe --values 450 --jobs 24 --temp C:/nexo-work/tmp --output D:/nexo-work/sol-b4-c4-push-sweep.json
```

Binarios SHA-256, en el orden del comando: `42aec6221d894667ab5961f7027b67f7b01d955860b456fede37d0d9f9b94447`, `e8920bdde62e01110969649e201feb4dca60d77b75d51926ae360dbccd737a9c`, `3516cb2299ec326d0e26f6bd8c8a04d17bef75a672febf7bdf19bfe7c7776b09`, `249888c0a1b3a456018037f93e5c917f1d8891663cf599417c21de6b5a7092b9`.
