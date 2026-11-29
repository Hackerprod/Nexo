# Evidencia C2

Base de implementación: C1 `65061157934aefe05b143d7b6e96848fc3fd7ea5` (publicado). Referencia C2: `origin/i07c-rediseno-c2-min` en `4116b2a`; contrato v15f: `origin/i07c-rediseno-c2-ref` en `bdb4f45`. Se portó `dabf7eb` + `4116b2a` y se eliminaron los campos de `ReadComponent` sin lector y los tres `#[allow(dead_code)]` nuevos. Clippy queda limpio sin introducir `allow`; las dos pruebas nuevas de esta solución verifican el contexto concreto conservado.

## Puertas funcionales

- `scripts/validate.sh`: PASS; debug 2.227/2.227 ejecutables (73 omitidos por perfil), release 2.229/2.229 (74 omitidos). Ejecutado con `heavy-lock`, `CARGO_TARGET_DIR=D:/nexo-work/target-luna-c0`.
- `cargo fmt --check`: PASS. `cargo clippy --all-targets -- -D warnings`: PASS.
- Pila, rustc 1.99.1: `drive` 27.584 B; pareja `drive` + `resume_non_match` 60.520 B; margen sobre 66.560 B: 6.040 B. `f5-stack65.py`: 5/5 para ambas sondas.
- `owned_rows_gate.py`: C1 3/74, 0/45, 0/13; C2 8/74, 0/45, 2/13; F06 = main; cero fallos en release y debug.
- `c2_discriminator_gate.py`: 34 pares; cero fallos en release y debug.
- `candidate_gate_parallel.py` sobre el binario de este árbol: 20 corpus, 151.188 filas; A=0, D=0, A-unmodeled=0, fallos=0. Clases: OK 62.755, C 16.678, U 71.753, H 2. El mapa por fila coincide exactamente con C2-min v15f; C1 y C2 conservan la línea base salvo las filas declaradas. Binario release SHA-256 `5152b0dbffd583a5cb1415d47a2bad4f7285c7d1c188cae542ae5334425025ed`; debug `f4b8d357b1e8d268181d9248d84a3cd3f55ee31c56351763a3bdfb54533d5594`.
- El gate D12 oficial (`c2_min_cross_gate.py`) pasó con 151.188 filas, 0 miembros históricos y 0 fallos usando los reportes v15f congelados de la referencia C2, binarios release/debug `76c692e53fde9878fe6da5744c60919ae3ec736eac0ed7d9f00ec1d68797e497` / `39676e3daa9f2ff64573d3148bf37555f07ddf569e16f1b3a400aae850e70513`. También se corrieron los generadores D12 contra el binario de este árbol: iteración 120/120, miembros 0; encuesta 5.000; variados 60.100 (60.087 únicos); B fuzz 18.000; fallos duros 0 en cada reporte. El cruce de esos reportes locales señala únicamente que su SHA no coincide con el binario/hash de iteración fijado por el censo v15f; no se modificaron los artefactos congelados. El mapa de clases del binario actual sí coincide bit a bit con el mapa v15f.

## Rendimiento

Mediciones de `check --profile f0-0003-b-v1` en `main` y este candidato, fuentes idénticas y salidas diagnósticas con la misma firma:

| Fuente | Bytes | SHA-256 | Main release | C2 release | Main debug | C2 debug |
|---|---:|---|---:|---:|---:|---:|
| `rp3.n` (peor caso) | 327 | `35179eec010b3c970e1b4955b7f940960cc5efd5768ce61df86e5d7f1bf6d074` | 1,112 s | 6,298 s | 53,960 s | 58,180 s |
| fuente reducida | 148 | `09d0a104e65b0e98f784960c7f8376a5881c9196a64cd8ff17a2dbf607d53b82` | 0,487 s | 1,839 s | 14,764 s | 14,580 s |
| `q=[r]; r=[q];` repetido 3.200 veces | 38.429 | `0e7287466478deb40fb9c9241f4cd62dbaaf324478fce346d0df7f617530c60c` | 10,491 s | >240 s (timeout) | >240 s (timeout) | >240 s (timeout) |
| `q[0]=MockOpen(1)` + 4.000 pares | 116.707 | `96729af3bc5220c1bb0a4bd8d47ebf5ac1016915393b57228da9eea533e05999` | 0,405 s | 0,341 s | 1,025 s | 1,324 s |

No se encontró una optimización mecánica que preserve el resultado del gate; no se improvisó un cambio de algoritmo. El ciclo `q/r` demuestra una regresión grande y los tres timeouts se registran como tal, no como éxito. La firma de diagnóstico del caso `MockOpen` coincide en los cuatro binarios; la medición de 327 B también conservó salida y firma. Reportes de medición y SHA de fuentes/binarios quedaron en el directorio de resultados reconstruibles `D:/nexo-work/luna-c2`.

## Contrato y artefactos

Los artefactos v15f se importaron desde `bdb4f45`; `verify_r9_contract.py` verificará sus blobs tras quedar en HEAD. SHA-256 comprobados antes de la validación: `candidate_gate.py` `48df7fb62c839a165fd99b40af2e626385e70476b2def09d7422cda600f1281c`; `r9-commit-gates.json` `a1f97e5681408680d5c18e970db8c1630d0b9ffc25692f805c46b50874d5ce37`; `owned_rows_gate.py` `1820ce8bb26374c9630d309a9abc509cf4e9452d0e9cce25e76df80959fb3e78`; `c2_discriminator_gate.py` `42f6ecce99f752dd1184019888264c485f5021987a95f80bb70b41b530683b88`; `verify_r9_contract.py` `db49ca487ef1b52c4905651c07800afe6986ab08ef38ca58b96675b24cbbe859`.
