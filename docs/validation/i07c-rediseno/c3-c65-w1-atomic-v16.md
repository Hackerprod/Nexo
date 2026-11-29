# C3a W1/W1a: primer testigo tras rechazo compuesto (en validación)

Base del subpaso: commit `499e3d5` de origen aplanado. La segunda unión
de W1/W1a tiene un primer operando diferido con tipo estructural que el
segundo operando rechaza. El `if_finish_join` anterior devolvía el tipo
del segundo porque `first` era `None`, aun cuando `first_for_anchor`
conservaba el testigo del primer operando. En W1a, ese resultado hacía
que el E1303 `[209,212)` esperase `Array^3<I64>` en vez del
`Array^4<I64>` fijado por el primer testigo.

La regla nueva completa `first_for_anchor` solo si el primer brazo no
falló, el segundo sí, no hay `first` nominal y el componente ya tiene
tipo concreto. Conserva un tipo nominal independiente para el resultado
parcial; no publica la igualdad rechazada ni reutiliza `EqualityId`.
Devolver el `Deferred` directamente suprimía el E1303 exterior y fue
descartado. `component_has_concrete` sigue intacto.

El oráculo completo de W1/W1a se transcribió a `c3-w1-full-v16.json`;
el verificador lo coteja con `r9-witness-discriminator.json` y las filas
dirigidas, y R9 fija el SHA del fixture y del runner. La puerta propia
v16 pasa 21/74 dirigidas, 5/45 matriz y 7/13 congeladas, cero fallos.
Los discriminadores C2 (34) y C3 (36) pasan. D12 corto: 1.000 fuentes
únicas, 1.000 salidas idénticas a C2; B r28: 32 invocaciones, 24 fallos
idénticos a P2a. Los mínimos 130/198 B mantienen la salida de P2a en
ocho invocaciones; el esperado ADR del 130 B sigue pendiente fuera de
estas filas. Faltan corpus completo, fuzz amplio, D14, validate.sh y
pila `/MAP`; no hay PASS ni referencia C3 cerrada.
