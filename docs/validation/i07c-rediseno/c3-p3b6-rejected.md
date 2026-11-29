# C3 P3b: experimento rechazado tras B r28

Estado: **rechazado, sin PASS**. El código volvió exactamente al blob P2a
`8f8fd32b7bb751d288adbe5cfce4528c272dfd46` de `types.rs`. El diff
reproducible de la última variante está en `c3-p3b6-rejected.patch.gz`; ninguna
de estas variantes se entrega como referencia C3.

| Variante | Discriminadores B r28 | Mínimos S4 130/198 B | Owned C3 | D12 corto 1.000 únicas |
| --- | --- | --- | --- | --- |
| P2a base | 24 fallos/32 invocaciones | 4 fallos/8 (130 B); 198 B=`main` | 19/24, 5/5, 5/9 | 0 cambios |
| P3b1, lectura privada en `array_next` | 4 fallos (origen E3) | 4 fallos (E0103 en 130 B) | no medido | no medido |
| P3b2, origen del primer diferido | 0 fallos | 4 fallos (130 B) | no medido | no medido |
| P3b3, igualdad compatible tras primer fallo | 0 fallos | 0 fallos | 7 fallos de fila; `B_M1` es nuevo | no medido |
| P3b4, filtra raíz determinada | 0 fallos | 0 fallos | 21/24, 5/5, 6/9; fallan M2/W1/W1a | 733 same, 218 improvement, **17 complete_defect**, **32 conserve_main** |
| P3b6, distribución solo en `if` y origen privado | 0 fallos | 0 fallos | 21/24, 5/5, 6/9; fallan M2/W1/W1a | 803 same, 147 improvement, **21 complete_defect**, **29 conserve_main** |

P3b4 produjo un origen falso en una fuente **sin `if`**: semilla 736,
`let a1=[right[x],left[0],tail[0]];...tail=[true];`. La NX-E0102
`[126,130)` pasó del origen `[94,101)` de P2a/main a `[85,93)`; el oráculo
independiente pide `[116,119)`, de modo que el nuevo origen tampoco sirve.
La variante P3b6 devolvió esa fuente a P2a/main, pero generó más defectos
en otros programas. Esto descarta tanto alterar `ArrayFrameState.item_origin`
para todos los operandos como suprimir el contexto del resultado completo
de un `if` sin distinguir la igualdad del consumidor.

El mínimo S4 de 130 B aisló otra causa: tras la primera E1303 en `c`, la
continuación compatible `a[0]` tenía `variable=Some(0)` y tipo nominal
ausente. La ruta que conservaba igualdades solo miraba el nominal, por lo
que omitía esa arista y fabricaba NX-E0103 `[16,18)`. P3b3 añadió la
igualdad diferida y quitó esa NX-E0103, pero P3b3 introdujo en `B_M1` una
NX-E0102 sobre la asignación final por publicar la variable `q` cuya raíz
Array ya estaba determinada. P3b4 distinguió raíces variables y determinadas;
ambos mínimos quedaron verdes. Esa mejora local no autoriza el paso: el
censo D12 siguió fallando.

En P3b6, el discriminador congelado `deferred_operand_origin_before_assignment`
terminó con `driver_error/internal_error` en cuatro invocaciones. La fila
ambigua `failed_nested_if_no_retroactive_index` conserva `main` por D9;
P3b6 añadió `not_indexable [63,67)`. El control
`synthesized_union_does_not_lend_projection_anchor` añadió NX-E0103 en
`[16,18)` y `[34,36)`. El auditor de las 63 semillas defectuosas y las 20
sin oráculo de S4b halló en P3b6 cinco defectos antiguos y once diferencias
D9 aún presentes. Son defectos reproducibles, no huecos de cobertura.

La siguiente variante necesita una reserva privada en el `JoinRecord` con
el testigo y su `OriginFact`, más un resultado sintético separado del contexto
distribuido para cada unión. Debe conservar la igualdad diferida válida tras
un rechazo sin prestarla a otra unión, y decidir la raíz en el `ReadContext`
del consumidor al entrar. El experimento demuestra que un booleano por
operando de Array y una llamada de unificación adicional no bastan. M2 y
W1/W1a siguen propios de C3; no se trasladan a C4/C5.
