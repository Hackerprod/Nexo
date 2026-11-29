# C3, continuación 68: conflicto de alcance de G1 (sin PASS)

Base `i07c-rediseno-c3-ref` `5ddf6ddb` (código C2). Se leyó entero el diagnóstico
independiente de B r30 y se inspeccionó su parche solo como diagnóstico. El
prototipo local G1 usó un `IfJoinRecord` compartido con `reference` y
`consumed`; no se integró porque falló la guarda de identidad fuera de D6.

Medición release del prototipo: `c3_d6_isolated.py` dio 2/15 esperados ADR
(filas 5 y 37); `c3_d6_audit.py` dio D6 2/15, conservación `match` 88/88 y
exteriores 7/7. La fila D6 72 también cambió, sin alcanzar su esperado. El
primer lote de 10.000 fuentes únicas del barrido de los 20 corpus llevaba
342 diferencias candidato–C2; se interrumpió al reproducir una diferencia
fuera de D6, de acuerdo con la regla de que un fallo basta para fallar.
No hay censo global completo ni puerta verde para G1.

Repro reducido, 82 bytes (`f0-0002-b-v2`):

```nexo
fn Main(){let p=true;var q=[];let a=(if p then true else (if p then q else [1]));}
```

`main` y C2 dan `NX-E0103` `[27,29)` y `NX-E1303` `[75,78)`
`Bool`/`Array<I64>` con origen `[47,51)`. G1 da solo `NX-E0103` `[27,29)`.
El oráculo independiente `candidate_gate.py` clasifica G1 como B (candidato
igual al ADR, `main` distinto). La primera fuente congelada que expuso la
misma causa es `b-projections-2026112401:14`; su salida C2 contiene además
`NX-E1303` `[133,135)` y G1 la elimina, conservando las tres `NX-E0103`.
`c3-c68-g1-scope-conflict.json` congela la fuente, su SHA-256
`4cac2391506030621d6a9a727ebf3f88091831423c5c7235a2779143089be8e8`,
el perfil, las tres firmas, el oráculo y los SHA-256 de los binarios medidos.

El mecanismo general de G1 comparte la única incompatibilidad de la unión
entre los `if` anidados. Lo exigen tanto D6 5/37 como el repro de 82 bytes.
Limitarlo a esas filas, a su sintaxis o a un brazo de `match` contradiría el
algoritmo único y la prohibición de parches por patrón de fuente. Por tanto,
la exigencia de corregir el `if` general y la de hacer que las 15 D6 sean las
únicas diferencias con C2 son incompatibles con esta evidencia. Hace falta
decidir el alcance antes de continuar con G2–D5. No se afirma PASS.
El parche experimental se retiró del árbol de código; `src/check/types.rs`
vuelve exactamente al blob de C2.
