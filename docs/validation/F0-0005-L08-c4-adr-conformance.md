# F0-0005 L08: conformidad automática del ADR (§§8–12)

El lector `scripts/f5_sweep/adr_conformance.py` extrae las fuentes, los diagnósticos, los datos y las variantes positivas de las tablas Markdown, bloques JSON y recetas del [ADR](../adr/F0-0005-operators-control-collections.md). El [resultado completo](F0-0005-L08-c4-adr-conformance.json) enumera cada ID con estado, fuente, oráculo y salidas de `check` y `run` en debug y release. No se generan esperados a partir del compilador.

| Universo | PASA | FALLA | PENDIENTE-NORMATIVO |
| --- | ---: | ---: | ---: |
| 92 IDs, 96 casos base, 33 positivos ejecutables | 74 | 0 | 18 |

Hubo 384 invocaciones base y 132 de positivos; las 60 invocaciones base de casos futuros se registran sin declarar conformidad. F5-A03 da `NX-E0102/type_mismatch` en `[46,50)` con `I64`/`Bool` y origen del primer valor `[31,32)`; el positivo con `2` se acepta. Las recetas F5-Q01–Q03 se comprobaron con sus salidas de cuota. Comando reproducible desde el clon con ambos binarios del mismo árbol:

```text
python -B scripts/f5_sweep/adr_conformance.py --debug <target>/debug/nexo.exe --release <target>/release/nexo.exe --output docs/validation/F0-0005-L08-c4-adr-conformance.json
```

Pendientes por `const` en L09/L10, conforme a §8.2, §9.5 y §10: B06, H10–H11, N02–N03, N06–N09, P01–P03, P07–P09 y Q04–Q06. Sus motivos individuales y las fuentes presentes en el ADR figuran en el JSON.

## FALLA

Ninguna.
