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

## Identidad

Base inicial: `86be04e1fdf5cde1b12d9abbf60cd3f88a03bd1b`, rama
`f5-b2b-l05b`. Al detectar que `origin/main` avanzó a `a738c18` mientras el
corte estaba en curso, se hizo fast-forward limpio; ese commit solo añade una
nota I07c y no cambia el código validado. El SHA del commit de solución y la
fecha: `027e10466002b60125886a457f6622e7db219229` (2026-12-01).
