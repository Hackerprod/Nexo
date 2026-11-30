# I07c G1+G2, continuación 85: parada definitiva de implementación

**Sin PASS.** Rama `i07c-rediseno-c3-g1g2-ref`, base R1 `f78289d` intacta
en `i07c-rediseno-c3-ref`. La derivación manual de 164 B y ocho fuentes
adicionales, junto con la regla necesaria de libro, está en
`I07c-G1G2-c85-proyecciones.md`.

## Ensayo y primera puerta adversa

Se reaplicó el parche c84 sobre R1 y se probaron dos correcciones generales:
no crear igualdad adicional entre hermanas cuando hay contexto o ancla
heredada concreta; no prestar al padre continuaciones de una unión hija
fallida. Cada variante compiló release con `CARGO_TARGET_DIR=D:/nexo-work/target-sol`,
cuatro workers y `heavy-lock` sesión `i07c-rediseno`. Cada una pasó D1–D3
exactos y los cuatro mínimos exactos (127/160/159/162 B). En cada repetición,
la secuencia se detuvo en el **quinto** de los 17 contraejemplos,
`b-projections-2026112403:1866`: falta E1303 `[182,185)` y aparece E1303
`[175,176)` que el oráculo no admite. Los cuatro anteriores conservan el
sitio exigido. El parche final rechazado se conserva como
`c3-g1g2-c85-rejected.patch.gz`, SHA-256 descomprimido
`a769c20a45b1c116bfffcdb6daf4a3b011ccb3fe556209d9737575ece8234bbf`;
binario release SHA-256
`7de332afb11c62ab51c7912a067d4c24e2a28db025f16ef29a007db97ed82db4`.

El último cambio incluso empeoró el repro de 164 B: emitió E0103
`[38,40)`, E1303 `[79,80)` con tipo `Array<Array<I64>>` y E1303
`[145,146)`; perdió E1303 `[98,100)`, E1303 `[152,155)` y E0102
`[160,162)`. En la fuente completa emitió E0103 `[52,54)` y `[61,63)`,
E1303 `[102,103)` y la falsa `[175,176)`; faltaron las otras dos E1303
y E0102. Es un defecto de núcleo reproducible, no una discrepancia de
formato. Las dos correcciones afectan al síntoma y no guardan todavía la
cadena base–selector–elemento en el punto de posposición. Por ello se
rechazan juntas; no se publican como producto.

La primera puerta adversa impidió, por el orden del encargo, probar los
12 controles, la auditoría nueva de 852, ≥2.000 G1, el barrido previo
de 100.000, 300.000/100.000 nuevos, `validate.sh`, D14, cuota, `/MAP` y
la muestra 5. No hay cifras de esas puertas para el binario c85. No se
traspasan resultados de R1 ni de otro ensayo a este candidato.

## Residuales conocidos y propuesta de D22

El censo histórico de 852 de `c3-g1g2-no-replay-audit.json` tenía 12 filas
con pérdida de sitio exigido (nueve registros completos), cero altas;
corresponden a las cuatro familias `2853`, `1954`, `2557`, `2567` y sus
alias/renombrados. El ensayo de replay previo tenía 562 filas con defecto
duro frente al oráculo corregido de la continuación 83. Estos son **datos
históricos**, no un censo del binario c85. El repro 164 B y la quinta fuente
completa siguen como defectos conocidos del mecanismo de proyecciones.

El inventario reproducible `c3_g1g2_c85_scope.py` cruza las 852 fuentes por
SHA con el ensayo histórico sin replay. De 852, 442 no contienen lectura
proyectada de la forma `nombre[...]`; tres de esas 442 aún pierden un sitio.
El subconjunto más estrecho de **232** fuentes sin esa lectura y con dos
inicializadores `=[]` tuvo **0/232** pérdidas y **0** altas en ese ensayo;
los 232 SHA y los doce residuales están en `c3-g1g2-c85-scope.json`.
Este resultado identifica una frontera **verificable para estudiar**, pero
no acredita todavía una implementación G1+G2: ese ensayo sin replay falla
D1–D3 y no pasó los barridos de 2.000/100.000 como candidato nuevo.

**Propuesta al coordinador para D22:** conservar R1 y reducir G1+G2 a
igualdades de continuaciones con operandos de binding directo, sin lectura
proyectada, sin resultado hijo fallido y con un único componente pendiente
capturado al posponer. Prohibir que el subconjunto se seleccione por nombre,
span o código diagnóstico; esos son criterios estructurales del AST y del
grafo. Antes de adoptar algo, demostrar que la implementación restringida
mejora D1–D3 y satisface (a)=(b)=(c)=0 en **las 852 fuentes**, incluyendo
las doce familias residuales, y repetir íntegros los barridos de ≥2.000 y
100.000. Si el alcance restringido no permite reparar esos residuales, deben
permanecer declarados como defectos conocidos para decisión expresa del
coordinador; no se cuentan como PASS ni se silencian. La alternativa es
reabrir el diseño de la representación de proyecciones antes de D22.

`src/check/types.rs` volvió al blob de R1. No se tocó `main`, la rama de R1,
el JSON ajeno `c2-r25-trace-3.json`, ni se declara aprobada ninguna fase.
