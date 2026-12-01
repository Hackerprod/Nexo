# D14 lecturas: tablas de medición (A, sin PASS)

Fuente: `fn Main(){let p=true;var q=[];var r=[];` + N copias de `let aI=[q[0],(if p then q else r)];` + `q=[1];}`. N=8.000 SHA-256 `aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870`. Comando `check --profile f0-0003-b-v1 --format json`, release, misma ruta en `C:`, una pasada por N, bajo `heavy-lock`. Binarios SHA-256: main `fa3ff906…`, C2-PERF `27cad58a…`, C3 `4ca72518…`. Exit/stdout/stderr coinciden en 18/18 invocaciones. Objeto completo con hashes y tiempos: `d14-read-curve.json`.

| N | main s | C2-PERF s | C3 s | C2/main | C3/main | C3/C2 |
|---:|---:|---:|---:|---:|---:|---:|
| 500 | 0,243 | 0,372 | 0,451 | 1,53 | 1,85 | 1,21 |
| 1.000 | 0,557 | 1,598 | 1,641 | 2,87 | 2,94 | 1,03 |
| 2.000 | 2,154 | 5,037 | 5,477 | 2,34 | 2,54 | 1,09 |
| 4.000 | 6,359 | 23,804 | 20,954 | 3,74 | 3,30 | 0,88 |
| 8.000 | 23,736 | 110,557 | 114,739 | 4,66 | 4,83 | 1,04 |
| 16.000 | 90,930 | 437,268 | 554,176 | 4,81 | 6,09 | 1,27 |

Exponente logarítmico 500→16.000: main **1,709**, C2 **2,040**, C3 **2,053**. Tramo 4.000→16.000: **1,919 / 2,100 / 2,363**. La única lectura C3 de 16.000 exige repetición intercalada antes de concluir que incumple la antigua tolerancia +10 % respecto de C2; la deuda ≤3× main sí se reproduce holgadamente en 4.000/8.000/16.000.

Instrumentación temporal aplicada a una copia de `3ec6f89` por `d14_read_instrument.py`, compilada con rustc 1.99.1 y retirada del árbol publicado. Binario instrumentado SHA-256 `3fb267a4…`. Cotejo exit/stdout idéntico al C2 normal en 5/5 fuentes; marcas solo en stderr. Datos íntegros: `d14-read-counters.json`. `cierre` cuenta miembros extendidos desde `published_members`; `registros` cuenta cada iteración del bucle de `equality_records`, antes del filtro `Waiting`.

| N | capturas / componentes | journal | scopes copiados | conexiones / miembros movidos | cierre | registros |
|---:|---:|---:|---:|---:|---:|---:|
| 500 | 8.511 / 12.028 | 8.025 | 0 | 3.509 / 1.185 | 2.012.000 | 126.752 |
| 1.000 | 17.011 / 24.028 | 16.025 | 0 | 7.009 / 2.343 | 8.024.000 | 503.502 |
| 2.000 | 34.011 / 48.028 | 32.025 | 0 | 14.009 / 4.714 | 32.048.000 | 2.007.002 |
| 4.000 | 68.011 / 96.028 | 64.025 | 0 | 28.009 / 9.322 | 128.096.000 | 8.014.002 |
| 8.000 | 136.011 / 192.028 | 128.025 | 0 | 56.009 / 18.664 | 512.192.000 | 32.028.002 |

Máximo por captura: 4 componentes. Clones de `Checker` y pushes/copias de `branch_join_scopes`: cero. El cierre sigue exactamente `8N²+24N`; el bucle de registros, `N²/2+3,5N+2`. Capturas (`17N+11`), componentes (`24N+28`), entradas de journal (`16N+25`) y conexiones (`7N+9`) son lineales. La instrumentación no autoriza atribuir un porcentaje preciso del tiempo a cada contador; exige medir el candidato.
