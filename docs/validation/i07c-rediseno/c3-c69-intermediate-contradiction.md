# C3 continuación 69: P-G1 aislado no es publicable (sin PASS)

Base `3a3ae26` de `i07c-rediseno-c3-ref`, producto idéntico a C2 (blob
`src/check/types.rs` `39b2af8fc3ed9902e2c5accc578067324724fac3`).
Se leyó entero B r30 y su prototipo se usó solo como diagnóstico. Se probó un
`IfJoinRecord` propio compartido por los `if` de una cadena, con referencia y
consumición; un `if` del primer brazo sin ancla heredada abre otro registro.
Los dos experimentos se retiraron: el árbol de producto vuelve al blob base.
El parche rechazado de G1+G2 y las salidas completas están congelados junto a
este informe en `c3-c69-g1g2-rejected.patch` y
`c3-c69-intermediate-contradiction.json`.

| Experimento release | D6 aislado = ADR | D6 en match = ADR | 88 match = main | 7 exteriores = main |
| --- | ---: | ---: | ---: | ---: |
| C2 base | 0/15 | 0/15 | 88/88 | 7/7 |
| P-G1 (consumo pendiente y registro compartido) | 2/15 (5, 37) | 2/15 | 88/88 | 7/7 |
| P-G1+G2 (continuación posterior unificada en silencio) | 7/15 | 7/15 | 84/88 | 7/7 |

**Bloqueante D17 de P-G1.** En `b-projections-2026112401:46` (175 bytes,
SHA-256 `cf381d5a9726f48780ad8c0d19a2a27963cbbff21827c2729f6b692520d95269`),
main/C2 y el oráculo completo de F0-0002 §4.1.2.4–5 coinciden: E1303
`[141,145)` `Array<Array<I64>>`/`Array<I64>` con referencia `[105,123)`, y
E0102/type_mismatch `[167,171)` `I64`/`Bool` con origen `[151,154)`.
P-G1 da solo E1303 `[141,145)` `Array<Array<Bool>>`/`Array<Bool>` y pierde
E0102. La supresión de la comparación posterior también impide conservar la
igualdad compatible que determina el elemento antes de la asignación. Es A,
distancia mayor que C2=oráculo, y falta un diagnóstico obligatorio. D17(a)
prohíbe incluirla en la familia de mejoras. El barrido `--limit 1000` de
`candidate_gate.py` se interrumpió al detectar A/D en los primeros corpus;
no constituye gate completo. El cerrojo huérfano propio se reclamó por
`heavy-lock.py` después de sus 600 s, sin tocar procesos ajenos.

**Bloqueantes de P-G1+G2.** La unificación silenciosa corrige la fila 46,
pero en `b-projections-2026112401:29` (fuente y salida exactas en el JSON)
añade E1303 `[142,143)` ausente de main/C2 y del oráculo completo: A y falso
positivo nuevo, contrario a D17(a). También cambian las filas 58, 66, 75 y
76 de las 88 de `match`, que D5 exige idénticas a main. El `ResultStatus`
hacia el consumidor y la reserva de emisión de la E1303 deben pertenecer al
registro: un booleano compartido más la ruta antigua de `FailedJoin` no
distinguen la igualdad compatible de la obligación de diagnosticar ni
preservan la interfaz del brazo. G3/G4/D5 no se implementaron ni se midieron.

La contradicción nueva invalida la premisa de que P-G1 sea el primer commit
seguro. La siguiente propuesta debe tratar G1+G2 y el estado hacia el brazo
como una unidad de validación, con un registro que conserve las igualdades
compatibles y una sola reserva diagnóstica; B debe revisar el orden revisado
antes de que se publique código. No se reclaman mejoras D17 congeladas a partir
de este experimento. C3, v16, corpus completo, fuzz, D14, validate, /MAP y
referencia final siguen abiertos; no se declara PASS.
