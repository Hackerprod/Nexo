# F5-L05b — evidencia de implementación

## Alcance y mecanismo

L05b tipa ambos extremos de `..<` y `..=` como I64, permite el rango únicamente
como iterando directo de `for` (con agrupaciones), y registra en `InferredTypes`
los `for` que seleccionaron la estrategia Range. `lower` usa esa estrategia
solo cuando recibe la marca producida por el verificador de tipos. Range no es
un tipo de fuente: rangos como valor y como selector de slice siguen rechazados.
Se retiró solo el pendiente L05; L06 para Array `for` y L07 para `Push` siguen
activos.

El alta de `span_key(upper.span())` en `resume_range_for` consulta `ResultStatus`
del extremo superior, de forma análoga a `resume_non_match`. El auditor C0 lo
registra como sitio revisado; la identidad se migraría a `OccurrenceId` si se
retoma esa migración. El inventario congelado no cambió: SHA-256 del blob base
`docs/validation/i07c-rediseno/c0-span-key-usos.json`:
`01929eeaec2d9d25278b6d408f52dda72dc4f51559ee5faa9186935e17f4c32d`.

## Diferencial G2b

La sonda de control previa a L05b usó `for i in 0..<2{}` con `check` y `run`
en el perfil `f0-0005-b-v1`; ambos devolvían `NX-E0006`, etapa `types`,
`pending_scope=L05`, primario `[10,13)`. Tras L05b, ambos devuelven
`NX-E0006`, etapa `lower`, `pending_scope=L08`, primario `[19,24)`, por la
barrera de L08. Los extremos inválidos de B03 y B09 devuelven el JSON normativo
`NX-E0102/type_mismatch`, etapa `types`, `expected_type=I64`,
`found_type=Bool`, con primarios `[19,23)` y `[23,27)` respectivamente, en
`check` y `run`. Sus positivos alcanzan L08.

Los controles de no regresión conservan `for x in [1]{}` en `L06/types`,
primario `[10,13)`, y `Push(edit a,2)` en `L07/types`, primario `[20,24)`,
para `check` y `run`. El medidor de programas objetivo permanece en 15/29;
este corte no retira la barrera L08.

## Verificaciones

- Los pares dirigidos de `tests/f0005_b1b.rs` fijan los esperados B03/B09
  transcritos del ADR, positivos de rango directo y agrupado, y rechazos de
  rangos ordinarios y slices. La suite completa del árbol final pasó en debug
  (2.245/2.245, 75 omitidas) y release (2.247/2.247, 76 omitidas), perfil
  `default`, sin reintentos.
- `f5-stack65.py` pasó `option_match126` y `result_match126` 5/5 a 65 KiB;
  SHA-256 del ejecutable medido:
  `5f45b45020e8dd4030ca985381090c3114552b72218b4fd5d66bf1e633799b12`.
- Con rustc 1.99.1, perfil de test por defecto con debuginfo y `/MAP`,
  `drive=25.840 B`, `resume_non_match=33.240 B`, pareja `59.080 B` y margen
  `+7.480 B` frente a 66.560 B. El ayudante nuevo `enter_for=504 B`. SHA-256
  del ejecutable/mapa: `d0330303b47193e84f0e80692d1ada6929b0749d085c767f18ddb197bfa79c5f` /
  `6640b52cc04eb4a00cfe86f7fc4d73e42b8e3b4577f186e7c950b3aad77336b4`.
- RD pasó sus 152/152 pares `check`/`run`; el snapshot tuvo cero diferencias
  informativas. El medidor objetivo continúa en 15/29.
- `scripts/i07c_c0_span_audit.py` informa 240 sitios base más dos sitios
  revisados adicionales (R1 y L05b); su auto-prueba pasa. El SHA del inventario
  permanece congelado.
- `scripts/i07c_span_audit.py --self-test-names-effects-lowering` y
  `scripts/f5-frame-sizes.py --selftest` pasan.
- Las tres mutaciones inversas dirigidas mataron sus pares con
  `--profile default --retries 0`: quitar la clasificación I64 hizo fallar
  `f5_range_endpoints_require_i64_at_the_adr_spans`; omitir el permiso de
  contexto directo hizo fallar `f5_typed_for_ranges_reach_the_l08_lower_barrier`;
  omitir la marca de estrategia hizo que ese par detectara `internal_error`.
  Después de cada mutación y al final, `src/check/types.rs` se restauró al
  SHA-256 `33923856892fd08f760d81a46967b3683ba00035c70c8abc993012d2dada01b1`.
- La medición de reservas de marcos con `/MAP` del árbol final queda pendiente
  antes del commit.

## H4/H4b — pares de regresión aportados por D'

Se añadieron tres pruebas nuevas a `tests/f0005_b1b.rs`, perfil
`f0-0005-b-v1`; todos los negativos comparan el JSON completo para `check` y
`run`, incluidos código, subcausa, etapa, primario, relaciones, datos y salida
vacía. No cambia el producto.

- **Extremo izquierdo lógico**: `and` y `or`, cada uno con `..<` y `..=`.
  Fuentes: `fn Main(){for i in (true or false)..<3{}}`,
  `fn Main(){let t=true;for i in (t or t)..=3{}}`,
  `fn Main(){for i in (true and false)..<3{}}` y
  `fn Main(){let t=true;for i in (t and t)..=3{}}`.
  F0-0005 §3.1 exige I64 en ambos extremos, informa el primer extremo
  incompatible de izquierda a derecha y especifica `NX-E0102/type_mismatch`,
  `expected_type=I64`, `found_type=Bool`, con la única relación `found_type`
  sobre ese operando. Los primarios incluyen la expresión agrupada completa.
  Las variantes I64 positivas alcanzan la barrera L08.
- **Inferencia diferida de Array vacío**: se fijaron las fuentes de D' con
  `fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in true..<a[0]{}}}`
  y `fn Main(){var a=[];var b=[];for i in a[0]..<b[0]{}a=[1];b=[true];}`,
  ambas frente al análogo aritmético `+`.
  diagnóstico completo, incluida la pareja `NX-E0103` sobre `[]` en `[47,49)`
  y `NX-E0102` sobre `true` en `[60,64)` para el primer programa; el segundo
  conserva `NX-E0102` sobre `b[0]` en `[59,63)`. Se conserva el comportamiento
  del análogo aritmético `+`, conforme al dominio I64 y a la inferencia
  posterior de F0-0005 §3.1 y §9.2.2 (F5-A01/F5-A03). El ADR no enumera
  literalmente estos dos cruces de rango con Array vacío; se registra la
  laguna de especificación de ese cruce, cuyo oráculo de diagnóstico es la conservación
  del análogo aritmético indicado en §9.2.2.
- **I64 escalar como iterando**: `fn Main(){for i in 3{}}` conserva un único
  `NX-E0102/type_mismatch` con `expected_type=domain:iterable`,
  `found_type=I64` y `found_type` `[19,20)`; F0-0005 §9.2.1 define ese dominio
  y la fuente I64 no es un rango.

Los seis mutantes se reprodujeron en una copia aislada, limpiando el paquete
antes de cada variante (`--profile default`, reintentos 0, dos trabajos). En
cada variante, el filtro previo (22 pruebas F5 existentes, excluidos los tres
tests H4) pasó. Y1, Y3 y Y10 fallaron
`f5_range_endpoint_delayed_array_inference_preserves_arithmetic_diagnostics`;
Y2 y Y7 fallaron
`f5_range_endpoint_domain_covers_left_logical_expressions`. Tras cada variante
`src/check/types.rs` volvió al SHA-256
`33923856892fd08f760d81a46967b3683ba00035c70c8abc993012d2dada01b1`.

**LU1 inconcluso**: la reproducción del parche de D' (`types.rs`, línea 10689,
quitar `matches!(op.as_str(), "..<" | "..=")`) también pasa el filtro previo,
pero pasa los tres tests H4; el SHA quedó restaurado al mismo valor. Esto no
coincide con la atribución del informe D' a los ejemplos de inferencia diferida.
No se cuenta LU1 como muerto ni se afirma que H4 cierre todos los mutantes
hasta resolver esa discrepancia.

La puerta completa de este fixup pasó fmt, clippy `-D warnings`, selección de
nextest, debug 2.248/2.248 (75 omitidas), release 2.250/2.250 (76 omitidas) y
`f5-stack65`: `option_match126` y `result_match126`, ambas 5/5 a 65 KiB. RD
pasó 152/152 pares `check`/`run`; el medidor objetivo permaneció en 15/29.
`scripts/f5-frame-sizes.py` ya apunta a `enter_for` en lugar de la función
retirada `for_range_error`; su selftest pasa sin cambiar la tolerancia de
marcos ausentes.

### H4 revisión — LU1 exacto, 2026-12-02

Esta sección reemplaza el veredicto previo «LU1 inconcluso» y corrige los spans
de un byte anotados en el registro de D': la reproducción exacta determina que
LU1 añade un diagnóstico en `a=[]` con span completo `[38,40)`.

La reproducción solicitada usa el cambio exacto de D' en una copia de
`d0a63ab`: solo el `enter_binary` de `drive` en `src/check/types.rs` pasa de
`is_arithmetic(...) || matches!(op.as_str(), "..<" | "..=")` a
`is_arithmetic(...) || false`; los otros diez sitios permanecen intactos.
SHA-256 base: `33923856892fd08f760d81a46967b3683ba00035c70c8abc993012d2dada01b1`;
SHA de la copia mutada: `85a4f49e3d747b78ff6ef9bafbc363eCA1CBF1B0FFE1018D97ED0F870332A8AD`.

Derivación normativa para
`fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in a[0]..<true{}}}`
(y sustituyendo `..<` por `..=`): F0-0005 §3.1 da expected I64 a ambos
extremos; el contexto de `a[0]` determina `a` como `Array<I64>` conforme a
F0-0002 §§4.1.1–4.1.2.2. El `b=[]` sin restricción conserva NX-E0103 en el
constructor completo `[47,49)` (F0-0005 F5-A01 y F0-0002 §13.17). `true`
es el único extremo incompatible: NX-E0102/type_mismatch en `[67,71)`,
expected_type=I64, found_type=Bool y la única relación found_type sobre ese
operando (F0-0005 §§3.1 y 9.2.2). El orden emitido sigue esos sitios fuente.
El ADR determina la inferencia y el resultado mediante el análogo aritmético
`+` (F5-A01/A03); la laguna genérica señalada en el bloque previo queda
resuelta por esta derivación y no queda como pendiente.

La salida del candidato coincide con esa derivación en `check` y `run`, para
ambos operadores. La copia LU1 añade NX-E0103 independiente sobre `a=[]`,
`[38,40)`, antes del NX-E0103 de `b=[]` `[47,49)`; conserva el NX-E0102 de
`true` `[67,71)`. El parche cambia así el primario observado de NX-E0103 de
`[47,49)` a `[38,40)` y además conserva ambos constructores irresueltos. El
registro previo de D' indicaba spans de un byte; la salida reproducida y
F5-A01 señalan el constructor completo `[]` (dos bytes).

Se añade el par d en `tests/f0005_b1b.rs`: los negativos fijan el JSON
completo derivado para `..<` y `..=` en `check`/`run`; los controles numéricos
resuelven ambos arrays y alcanzan L08. No cambia `src/`.

Con la fuente LU1 exacta, pero sin el par d, la suite íntegra del clon mutado
pasó en `default`: debug 2.248/2.248 (75 omitidas) y release 2.250/2.250
(76 omitidas), sin reintentos. Al añadir d, el test dirigido falló por el
JSON esperado frente al NX-E0103 adicional `[38,40)` de LU1 (0/1 passed),
para `..<`; la comprobación de ambos operadores está en el mismo test. Al
terminar la mutación, `src/check/types.rs` se restauró y su SHA-256 volvió a
`33923856892fd08f760d81a46967b3683ba00035c70c8abc993012d2dada01b1`.

La puerta completa final de este árbol, con a/b/c/d, pasó fmt, clippy
`-D warnings`, selección nextest, debug 2.249/2.249 (75 omitidas), release
2.251/2.251 (76 omitidas), y ambas sondas de `f5-stack65` 5/5 a 65 KiB.
El selftest del medidor de marcos pasa; el auditor C0 pasa su selftest y la
auditoría completa (240 sitios, +2 revisados). RD pasa 152/152 pares
`check`/`run` con cero diferencias del snapshot. `objetivo.py` confirma 15/29.

## Identidad

Base inicial: `86be04e1fdf5cde1b12d9abbf60cd3f88a03bd1b`, rama
`f5-b2b-l05b`. Al detectar que `origin/main` avanzó a `a738c18` mientras el
corte estaba en curso, se hizo fast-forward limpio; ese commit solo añade una
nota I07c y no cambia el código validado. El SHA del commit de solución y la
fecha: `027e10466002b60125886a457f6622e7db219229` (2026-12-01).
