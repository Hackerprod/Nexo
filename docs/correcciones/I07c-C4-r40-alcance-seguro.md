# I07c C4 r40 — alcance reducido y contrato de seguridad para B r41

Estado: diseño de A, **sin PASS** y sin código de producto. Base `26d7d79`
en `i07c-rediseno-c3-ref`. Este documento sustituye las reglas causales y
la titularidad propuestas en `I07c-C4-constructorduty-diseno.md` r39; sus
fuentes y expectativas históricas permanecen como datos. Autoridad:
F0-0002 §4.1.2.1–5, §13.9, §13.17, F0-0007 §§R1–R6 y el oráculo
`scripts/i07c_rd_oracle.py` (SHA-256 `afc2459d…`). Rige el criterio 83:
pérdida, alta falsa y retirada indebida de sitios exigidos = 0; las
mejoras se contabilizan aparte.

## Decisión D24: no implementar la regla amplia

B r40 mostró que la regla r39 no satisface el invariante. La exención
recursiva falla en V8, V10 y V11; la referencia de hechos acierta 47/54
fuentes homogéneas de B después de exigir otra instancia abierta, todavía
con siete fallos recursivos. La ablación de B elimina proyecciones en 124
variantes y **87 aún difieren de C3 en E1303/E0102**. Por tanto, una
proyección en la fuente no demuestra G1/G2. El r39 que atribuía W0-4 a
la retirada de E0103 es falso: C3 no emite E0103 en esa fuente.

C4 se reduce a estos mecanismos, cada uno condicionado a la puerta por
sitio y a B r41:

1. `ConstructorDuty` por ocurrencia en clases sin igualdad recursiva
   rechazada, sin lectura proyectada en la cadena causal y sin conflicto
   pendiente sin emitir. Cierre por cabeza de elemento publicada mediante
   igualdad compatible; una igualdad rechazada no publica esa cabeza.
   Positivos dirigidos: SB, atomic_78, W0 salvo W0-4, S_A,
   completion_unresolved, CD1 y CD2. Una fuente con factor no clasificado
   conserva íntegramente los E0103 de C3.
2. `ResultStatus` para RS1 y la variante M2-6: una continuación de `if`
   con condición inválida no aporta referencia a la comparación exterior.
   Solo se retira el E1303 **exterior** contaminado; el E0102 de condición
   y cualquier E1303 interno permanecen. B obtuvo 11/11 variantes
   dirigidas R1–R11, incluidas condiciones/ramas/arrays/asignaciones,
   doble contaminación y conflicto interno. Esta regla no depende de
   `ConstructorDuty` ni de reconocer el texto `if 1`.
3. T5 se conserva con E0103@36 y ningún otro E0103. `[q,IF]` aporta a
   `q` una cabeza Array por la continuación compatible `[r]`; el elemento
   de `r=[]` sigue libre. La condición `q` inválida no revierte la
   igualdad interior compatible. El conflicto `true`/`[r]` carece de tipo
   serializable mientras `r` emite E0103 (§4.1.2.2/.4–5, §13.9).
   `[q,[r]]` reduce el argumento a la misma regla general. El oráculo
   actual declara T5 y `[q,[r]]` no modelados; C4 conserva la salida C3
   y no reclama PASS de árbitro para esas fuentes. Hay que ampliar el
   oráculo antes de contar su adjudicación como cerrada.

## Exención recursiva corregida, fuera del subconjunto implementable

Una asignación `destino=[…,destino,…]` rechaza la igualdad infinita de
elementos, pero publica únicamente la **cabeza Array** del destino.
La instancia candidata a exención es el `ConstructorDuty` de la **última
asignación previa** al destino, nunca todas las ocurrencias de su clase.
Solo se exime si, en el instante del rechazo, queda otra instancia
compatible **abierta** en esa clase, distinta de la candidata, no exenta
por un evento anterior ni resuelta por una cabeza publicada. El rechazo
no resuelve ni exime a la otra instancia. Un constructor vacío asignado
posteriormente al destino puede heredar la cabeza Array publicada, sin
heredar un elemento finito del ciclo rechazado. Se comprueban deberes
por ocurrencia, en orden de asignación; no se decide por nombre o span.

Consecuencias observadas por B: `r=[s,r];s=[r,s];` deja solo E0103 de
`s`@25 (V8); `s=[r];r=[s,r];` deja E0103 de `r`@16 (V10);
`r=[s,r];r=[];` deja solo `s`@25 (V11). En g51 la instancia candidata
es el `r=[]` asignado inmediatamente antes del ciclo, no el `var r=[]`
original. g94, g129, g163, g187 y g37 aún no se derivan íntegramente
de la extracción mínima de hechos: ninguna exención recursiva entra en
C4 r40 hasta reproducirlas sin copiar el oráculo y superar 54/54 de B
y ≥40 variantes nuevas. El fallo conocido se preserva por fuente/sitio,
sin simular cierre exitoso.

## Regla transaccional de retirada de E0103

El cálculo no borra un E0103 al marcar `Resolved`. Propone primero un
delta de diagnósticos y lo confirma **atómicamente** solo si:

- la cabeza procede de igualdad compatible publicada y el deber no toca
  recursión rechazada, proyección ni reserva de conflicto sin resolver;
- el programa que C3 rechaza sigue teniendo un conflicto independiente
  E1303/E0102 **realmente emitido** por la misma ejecución de C4. El
  `ConflictReservationId` de ese diagnóstico debe estar enlazado en el
  libro de hechos a la igualdad/continuación que impedía cerrar ese
  deber; un error ajeno al deber no sirve. Una reserva o una predicción
  del oráculo no cuenta como emisión;
- la revisión por sitio contra el árbitro no halla pérdida, alta falsa
  ni retirada indebida. Para programas que el oráculo no modela se
  conserva la salida C3.

Si falta el conflicto compensador, el delta se cancela y queda E0103 de
C3. Esto incluye A1/A3 (el E1303@124 que falta en C3 depende de la
igualdad recursiva rechazada) y B7 (el E0102@111 que falta depende de
la cadena de proyección G1/G2). No se inventa el conflicto ni se retira
su E0103 para aparentar una mejora. El contador de aceptación compara
main, C3, el delta y el oráculo. La garantía estructural del subconjunto
es que ninguna retirada puede quitar el último diagnóstico de rechazo:
existe un conflicto no E0103 emitido antes del commit del delta. Esto
no sustituye la comparación completa por código, subcausa y primario.

## Titularidad y evidencia por sitio

`c4-r40-site-inventory.json` conserva fuente SHA, falta y extra exactos
de las 49 filas mixtas. La columna `projection` es descriptiva.
La nueva ablación `c4-r40-ablation.json` repite las 124 variantes de B:
124/124 modeladas y 87 aún con diferencia E1303/E0102 tras quitar la
proyección. En las 41 filas mixtas con selector hay 111 variantes de
ablación y 86 persistencias: M2 7/7, W1 34/36, W1a 34/36, W2 11/25,
F06 0/7. Por tanto, F06 depende de la proyección en estas variantes,
pero su mecanismo sigue sin estar aislado; W2 mezcla dependencias. Cada
ID guarda sus claves de ablación y el delta no E0103. El mínimo de B
sin selector y con E1303@124, más M2/W1/W1a persistentes, identifican
la limitación de la igualdad recursiva rechazada; no se llama G1/G2 a
ninguna persistencia por compartir sentencia con un selector.
RS1-0/1/2/4/5/9 y M2-6 tienen causa de `ResultStatus` contrastada por
ablación de condición sana/contaminada y 11 variantes de B; son
candidatas C4. Las restantes 42 son **conocidas por sitio**:
M2/W1/W1a muestran limitación del libro de igualdades recursivas,
W2/F06 interacción igualdad/continuación aún no aislada, y W0-4
conflicto E0102@89 ausente sin E0103 que retirar. Ninguna de esas 42
se adjudica a G1/G2 por mera presencia de selector.

Las once filas contractuales mixtas W1, W1a, M2_partial, W2, F06,
M2, O01, O03, O07, O08 y w1 quedan **conocidas**; su salida íntegra
esperada y C3, por código y primario, figura en `mixed_contract11` del
inventario. C4 no cambia sus sitios. En seis de once el E0103 aislado
no explica E1303/E0102; declarar la fila C4 ocultaría un defecto. C6
es candidato a estudiar la igualdad recursiva y la reserva de conflicto,
pero no recibe propiedad hasta una ablación causal y un diseño validado.
En W2, en particular, C3 tiene E0102@85 sobrante mientras falta
E0103@77; sustituir uno por otro no corrige automáticamente E1303.

## Puertas para un C4 implementable

La referencia `c4_duty_reference.py` y el generador
`c4_r40_refgen.py` son modelos de hechos, no código de producto.
Sus siete fallos recursivos actuales delimitan el alcance reducido.
`c4_r40_variants.py` deriva 40/40 variantes nuevas sin recursión,
cruzando ocho formas de constructor con cinco contextos escalares distintos;
el oráculo solo compara la derivación ya congelada. Esto verifica el
subconjunto, no recupera los siete fallos de B.
`c4_r40_ideal_gate.py` ejecuta el contrafactual **raw** (C3 menos E0103
ausentes del oráculo) y el **guarded** (retirada solo con conflicto no
E0103 emitido), en las 30.000 fuentes semilla 391188, las 150 de B r39
y las 39+12 de B r40, estas últimas congeladas junto con las 150 en
`c4-r40-extra-sources.json` para repetir el gate sin las carpetas de B.
El oráculo arbitra el experimento, no genera la
salida propuesta. El contador `guarded_accept_oracle_reject` debe ser 0;
raw documenta los contraejemplos. El gate contrafactual comprueba solo
**existencia** del conflicto en la salida C3; no modela su
`ConflictReservationId`, que B deberá exigir en el diff de código. La
puerta con binario C4 real, suite
completa, diferencial y pila siguen pendientes tras PASS de B r41.

**Resultado del gate r40 (SHA de fuentes `08abba73…`; binarios main
`fa3ff906…`, C3 `4ca72518…`):** 30.201 fuentes únicas, 27.379
modeladas, 2.822 no modeladas; main rechazó 29.926 y coincidió con C3
en 30.201/30.201 salidas por código y primario. El raw acepta
indebidamente 84 fuentes que el oráculo rechaza: 34 con E1303/E0102
exigido y ausente en C3, 50 con E0103 exigido en otro sitio. Incluye
A1 y A3 (E1303@124) y B7 (E0102@111), índices 30150, 30152 y 30164
del JSON. El guarded conserva el E0103 en 2.485 fuentes donde no hay
conflicto no E0103 emitido y tiene **0 aceptaciones indebidas** frente
al oráculo. Esta cifra verifica el invariante de aceptación del
contrafactual; el propio filtro de elegibilidad usa al árbitro para
construir el experimento y no representa código C4. Los defectos por
sitio de C3 y los siete fallos recursivos de la referencia siguen
abiertos. No se declara PASS ni se amplía el subconjunto por este gate.
