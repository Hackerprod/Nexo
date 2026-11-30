# I07c G1 r38 — libro de continuaciones (diseño A, sin PASS)

Autoridad: F0-0002 §4.1.2.2, §4.1.2.4–5 y §13.9; R6-final §7; diagnóstico estructural r38. Este documento delimita la implementación G1 en la rama candidata R2; R1 queda intacta.

## Registro e identidad

Cada `IfJoinRecord` posee un `Vec<ContinuationEntry>` con el ordinal del recorrido normativo de §4.1.2.1: contexto al entrar, hijos en orden escrito y comparación del resultado después de sintetizarlo; el offset de inicio no sustituye ese ordinal. Cada entrada guarda la ocurrencia y el span del valor, su `Type` o variable pendiente, el `OriginFact`/causa de constructor, el componente destino de la unión y la igualdad causal como operandos y `EqualityId` si ya se intentó; distingue `Valid`, `FailedCondition`, `FailedContext` y `FailedOwnValue`, y distingue igualdad `Waiting`, `Committed` o `Rejected`. `Valid` significa que la hoja tiene valor independiente: un fallo de la condición, del contexto exterior o de una hermana no borra esa validez interna.

El destino es la identidad del componente compartido del registro, nunca la última referencia elegida por `legacy`; el ID se resuelve a raíz actual solo al aplicar la entrada. Se aplana el `if` anidado en una continuación **posterior** a la referencia exterior, incluyendo su primera hoja; un `if` anidado en la **primera** continuación sintetiza antes su unión propia y entrega solo el testigo parcial válido. Cada unión conserva su identidad y se evita intentar dos veces la misma igualdad por el mismo consumidor.

## Captura y cierre

`if_advance` anota el resultado de cada valor al volver de `branch_accept`, aun cuando la condición ya falló; `if_after_first` fija la primera hoja y su causa antes de elegir el ancla. `if_else_context` transmite la identidad de la cadena y su destino sin heredar una referencia contaminada; `if_finish_join` anota la segunda hoja y el resultado de cada intento de igualdad, también por las salidas tempranas de ancla, contexto o condición. Una hoja con error propio no aporta igualdad; sus diagnósticos y las hojas válidas hermanas siguen en el libro.

Al cierre de la función, antes de resolver reservas, se recorren las entradas y las igualdades de usos posteriores en orden de fuente. Cada igualdad compatible se aplica una vez al componente compartido; una incompatible revierte solo su intento, no las entradas ni los hechos compatibles anteriores. Solo después se pregunta si el deber del constructor de **la misma causa** tiene solución finita: únicamente una E0103 causal todavía vigente consume el sitio E1303 reservado. La presencia histórica de E0103, `read_plan`, spans o el bit `FailedJoin` no sustituye esa comprobación.

## Atomicidad, coste y límites

La tentativa usa el `NodeJournal` y `EqualityRecord` existentes; su rollback restaura nodos y obligaciones, y el libro conserva el estado causal del intento rechazado sin publicarlo. El libro vive en `IfJoinRecord`, se clona/restaura con `InferenceGraph` en planificación y `AtomicEnd`, y se vacía con el grafo al comenzar otra función: no hay caché global ni relojes reutilizados.

El coste es lineal en hojas e intentos registrados más la ordenación de entradas al cierre; se deduplican por `(consumidor, ocurrencia, sitio)` y se aplica una sola vez cada `EqualityId`. D14 N=8.000 exige R2/R1 ≤ 1,10. Los bits `legacy` siguen describiendo la ruta de diagnóstico C2, pero no deciden propiedad G1; G3 conserva el primer origen válido y G4 solo completa componentes de la forma ya admitida. Si una traza exige cambiar esa semántica, G2, D5 o sus cuotas, se detiene G1 y se reabre diseño: no se incorpora una excepción por patrón de fuente.
