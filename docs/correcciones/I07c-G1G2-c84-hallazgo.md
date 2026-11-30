# I07c G1+G2 — continuación 84: hallazgo de diseño, sin PASS

Rama `i07c-rediseno-c3-g1g2-ref`, base R1 `f78289d`. La muestra 25–30 y
las doce filas de ablación recibieron derivación **por sitio** en
`I07c-G1G2-diseno-conjunto.md`. La fe de errores de ese documento deja
pendiente la derivación completa por causa, tipo y relación. Las doce
ablaciones representan cuatro fuentes, cuatro alias idénticos y cuatro
renombrados; la ablación histórica perdió 12 sitios y 9 registros. No se
declara que el diseño cumpla la condición de 45 derivaciones exactas.

Se ensayó un libro de igualdades con dueño, causa, `target_component` y vista
de entrada en `src/check/types.rs`. El parche **rechazado**, reaplicable sobre
R1, se conserva comprimido en `c3-g1g2-c84-rejected.patch.gz`; el ejecutable release del
ensayo tuvo SHA-256 `ad28ac7269d2147434ff52193f39b721ac577bf54867932f32e33a735691ce2f`.
El árbol publicado volvió al blob R1 `6cda6df7e059fb0de8fe0481deb27a9feebf8196`.
Se recompiló el binario release desde R1; SHA-256
`a4ef1693d521d3f0a8a34ce346f276b18b9978616b4fdc0d275d448a9c607171`.

## Primera puerta adversa, en el orden exigido

`c3_g1g2_gate84.py` contrasta diagnósticos completos con el oráculo
independiente en D1–D3 y los mínimos de 127/160/159/162 bytes: **7/7
exactos en el ensayo**. Después comprueba los sitios exigidos de las 17
fuentes versionadas en `tests/fixtures/i07c/r2_g1_discriminators.tsv`, seguidas
de las doce filas de ablación. Se detuvo en la quinta de las 17,
`b-projections-2026112403:1866` (SHA fuente
`227ac7db7425c855ef663e9b5ea730dc7493323a4c081b5700c819ef3f81ccbd`):
el oráculo exige E1303 `[182,185)` y el ensayo la retira, añadiendo E1303
`[175,176)`. La salida y los campos completos están en
`c3-g1g2-c84-first-failure.json`. Es un fallo de núcleo reproducible; no se
continúa la lista.

La reducción reproducible `c3_g1g2_reduce84.py` eliminó dos declaraciones
sin uso y el binding del resultado: **194→164 bytes**, 26 fuentes evaluadas.
Fuente reducida SHA-256
`8f757a0661d4485d691ae0b4cdd8d616b140491e6ca02d317cf47eeb02570bc3`.
En ella R1 y el oráculo conservan E1303 `[152,155)`; el ensayo la pierde y
añade E1303 `[145,146)` que el oráculo rechaza. El JSON
`c3-g1g2-c84-reduced.json` guarda la fuente, los tres conjuntos de sitios,
las sustituciones y las identidades de los dos binarios. La fuente se deriva
sin lagunas del oráculo y `check` la rechaza por diagnósticos de tipos, no por
sintaxis accidental. Esta reducción refuerza que el defecto no depende de
`aar`, `r` ni del binding del `if`.

La causa de diseño es la pérdida de identidad de la proyección al guardar
solo el tipo aparente de la hoja. `s[0]` y `q[0]` necesitan conservar la
relación condicional con el elemento de su base, su `FactId`, la condición de
base/selector y el componente destino original. El ensayo eligió el primer
conflicto de la unión desde un testigo contaminado, consumió su reserva y
dejó sin denuncia la hoja independiente `[q]`. La regla de admisibilidad y
propiedad de reserva queda especificada como obligación pendiente en la fe
de errores del diseño (§§4.1.2.1–5 y 13.9 de F0-0002); el parche no la
implementa de forma completa. No se adopta un filtro por span, nombre o E0103.

## Alcance de los discriminadores

| Prueba | Demuestra si pasa | No cubre |
|---|---|---|
| D1–D3 exactos | Sitios, tipos y relaciones de las tres igualdades compatibles con condición fallida y sus reservas propias. | Proyecciones y familias externas a esas fuentes. |
| 127/160/159/162 B exactos | Una E0103 anterior no retira por sí sola una reserva tras completar el constructor. | Completitud de todas las continuaciones anidadas. |
| 17 G1 por sitio | Conservación de sitios causales publicados por B. | Registros completos ni los controles privados no versionados de B. |
| 12 de ablación | Cada sitio que desaparecía al quitar el replay histórico. | Los doce controles reconstruidos de r37; son otro conjunto. |
| Auditoría 852, ≥2.000 G1, 100.000 previos | Detectarían pérdidas/altas falsas con el criterio corregido de 83. | No evaluados para el ensayo porque la puerta anterior falló. |

No se ejecutaron 852, 2.000, 100.000, 300.000/100.000 nuevos, gate completo,
cuota, D14, `/MAP`, censo ni muestra 5 para el ensayo. La referencia sigue
siendo R1, sin PASS ni aprobación de fase. El JSON ajeno
`c2-r25-trace-3.json` permaneció intacto.

Tras la reducción, `src/check/types.rs` volvió al blob R1 y se recompiló
release desde el árbol final: SHA-256
`1ba00c4f5ce783e7c6d1bcf01e5797f5c3a80a3cb8ac11f97606b6de511d18a6`.
