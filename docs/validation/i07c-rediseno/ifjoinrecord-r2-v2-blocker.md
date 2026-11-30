# C3 R2 — barrido de G1+G2 v2; bloqueo del contrato P1

Estado: candidato local no publicado; sin PASS. Base R1 `128a544` / rama
documental `923d219`. Producto R1 y C2 dan la misma salida en el universo
congelado. Binario base release SHA-256
`4065a5a039b492bdf822878420928508c3f033703fd6d2637755fdb599ae501c`;
candidato v2 release SHA-256
`1070b17203e37d1d6263a3e7de574b725a3956cfbdcb9894f4ba6b1dd2ea36f0`.
El parche de fuente no publicado es `ifjoinrecord-r2-v2-unpublished.patch.gz`
(gzip determinista; SHA-256 del parche descomprimido
`7decc67c29e042bed1ed46681c420084857a53c242e3fb2eac71a54b79389640`),
contra el blob R1 `src/check/types.rs` SHA-256
`324481ee4636f1015f28a42952b1dae8df4ee3766c72a5181f339b22860ff41e`.

## Resultados medidos

La puerta dirigida de P1 previa a la batería r7 dio 103 filas, cambios
solo en 5 y 37, cero fallos; incluyó `:29`, `:46` y siete controles
reconstruidos. La batería r7 encontró después un delta correcto adicional
en `else-if-pending-1-r`: R1 E0103@47 + E1303@93, oráculo ADR y candidato
solo E0103@47. Los otros tres `else if` generados conservaron R1.
La puerta dirigida ampliada se repitió: 103 filas, 5/37 cambiadas,
`:29`/`:46` y 14 controles externos cotejados, **0 fallos**. Su JSON
es `ifjoinrecord-r2-v2-directed.json`; el gate puede reproducirse
desde `ifjoinrecord_commit_gate.py` y la batería versionada. Esta puerta
dirigida no anula el fallo del diferencial completo.

El diferencial release de los 20 corpus (`--previous` R1/C2) terminó:
151.188 filas, 145.049 pares únicos, 1.022 grupos cambiados que
representan 1.025 filas. `ifjoinrecord-r2-v2-corpus-diff.json` congela
todos los IDs, SHA fuente y SHA de stdout/exit/stderr; el informe es
`complete=true`, SHA-256 del archivo
`d8c29cba61616964ac5b0a8f0723d6d0de50bec58a1e290658f6eabb0c07a504`.
La salida de la herramienta fue 1 por esas diferencias. Todas están fuera
de las dos fuentes de las 103 autorizadas por P1; por ello el gate de R2
**FALLA**, aunque un delta resulte beneficioso.

`build_ifjoinrecord_r2_corpus_deltas.py` cotejó los 1.022 grupos con
fuente y diagnósticos completos, bajo el mismo cerrojo. El JSON
`ifjoinrecord-r2-v2-adjudication.json` (SHA-256
`4a1885bd9fa3b0aee156b7b0d588f96f1ad257a2bd45878318b22c661da65b4c`)
contiene antes, después, fuente y veredicto por grupo:

| Clase | Grupos | Evidencia / límite |
|---|---:|---|
| Reparación exacta por oráculo ADR | 540 | salida del candidato igual a la derivada |
| Reparación parcial por oráculo ADR | 141 | elimina solo E1303 no exigida; permanecen otros diagnósticos que G3 debe resolver |
| Oráculo incompleto | 341 | todos eliminan solo E1303, sin otro diagnóstico añadido ni cambio de outcome; el oráculo no modela plenamente wrapper/helper, `match`, bucle o forma sintáctica |

Las 341 últimas **no son deltas adjudicados**. La monotonía observada no
prueba corrección. También las 681 reparaciones del oráculo necesitan
declaración por fila/commit y revisión de B antes de ampliar P1. La
primera fuente pequeña que obliga a revisar P1 es
`b-projections-2026112401:14`: R1 E0103@52/@61/@70 + E1303@133;
candidato E0103@52/@61/@70. Está en el JSON con fuente, perfil y tipos.

## Disposición

R2 no recibe commit de producto ni push. P1 vuelve a A/B para decidir si
declara los 681 deltas demostrados y para ampliar el oráculo de los 341.
Ninguna excepción por ID, patrón de fuente o ruta legacy se introduce en
el producto. El parche queda como repro técnico, no como solución
aprobada. El candidato deberá repetir corpus completo, fuzz D12/D17,
cuotas L/L−1, D14 ≤ C2+10 %, `validate.sh`, `/MAP` y R9 en el árbol
definitivo. Esas puertas, salvo el diferencial release fallido, están
**NO EVALUADAS** en esta tanda. La base R1 tenía pareja de marcos 61.816 B,
margen 4.744 B; no se afirma una medición de pila del candidato.
