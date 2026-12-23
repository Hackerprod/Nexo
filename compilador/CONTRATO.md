# Contrato de F1 frente a la realidad

Qué pide el [roadmap](../docs/baseline/Nexo_ROADMAP_rev0.2.md) al núcleo del lenguaje (principios P, decisiones D y pruebas
T) y qué hace hoy el compilador. El estado de cada regla sale de ejecutar los programas de `contrato/`: los válidos
en el intérprete y como ejecutable, y los inválidos con el error y el lugar exactos. `cargo test --test contrato` falla
si esta tabla no dice la verdad. La sintaxis es la de [F0-D15](../docs/adr/F0-D15-sintaxis-oficial.md), y los códigos, los del
[catálogo](../docs/adr/F0-CODIGOS.md).

CUMPLE: pasan todos sus programas. PARCIAL: pasa una parte. FALTA: no pasa ninguno.

| Regla | Qué exige | Estado | Programas |
|---|---|---|---|
| P02 y T01 | Copiar da un valor independiente, también en lo anidado | CUMPLE | `p02_copia_anidada` `p02_copia_de_struct` |
| P02 y T02 | Un recurso no se duplica, ni escondido en un struct, un enum o una lista | CUMPLE | `p02_enum_con_recurso_vacio` `p02_copiar_recurso` `p02_copiar_recurso_en_struct` `p02_copiar_recurso_en_enum` `p02_copiar_lista_de_recursos` `p02_sacar_recurso_de_campo` |
| P02 y T02 | Lo entregado con `move` ya no se usa | FALTA | `p02_uso_tras_mover` `p02_uso_tras_mover_en_rama` `p02_mover_en_bucle` `p02_uso_tras_soltar` `p02_numero_tras_mover` |
| P02 y T17 | Duplicar un `T` exige pedir `Copy` | PARCIAL 2/4 | `d08_sin_copiar_generico` `d08_copiar_con_cota` `p02_generico_copia_recurso` `p02_generico_sin_copy_en_uso` |
| P03 | Leer se comparte; cambiar es exclusivo | PARCIAL 3/10 | `p03_lectura_repetida` `p03_campos_distintos` `p03_edit_visible` `p03_dos_edit` `p03_edit_y_view` `p03_edit_y_view_numero` `p03_edit_del_todo_y_de_la_parte` `p03_cambiar_lo_recorrido` `p03_cambiar_en_match` `p03_cambiar_lo_capturado` |
| P03 | El permiso para cambiar se ve y no se inventa | FALTA | `p03_let_no_cambia` `p03_view_no_cambia` `p03_view_no_se_mueve` `p03_edit_no_se_vacia` `p03_falta_edit_al_llamar` `p03_metodo_sin_edit` |
| P03 | Un préstamo no sobrevive a lo que presta | FALTA | `p03_escapa_prestamo` |
| P05 | `no_alloc`, `no_io` y `no_block` se comprueban a través de las llamadas | PARCIAL 2/6 | `p05_no_alloc_transitivo` `p05_contrato_en_mapa` `p05_reserva_prometida` `p05_reserva_transitiva` `p05_escribe_prometido` `p05_bloqueo_al_soltar` |
| P05 y D10 | `no_suspend` incluye avanzar un generador | FALTA | `p05_generador_suspende` |
| P05 y T17 | Los contratos de traits, closures y cotas obligan | PARCIAL 1/6 | `p05_closure_con_contrato` `p05_impl_incumple_trait` `p05_trait_sin_contrato` `p05_operador_que_reserva` `p05_closure_incumple_cota` `p05_closure_incumple_su_contrato` |
| P05 | Un contrato mal escrito se rechaza | FALTA | `p05_contrato_repetido` `p05_contrato_mezclado` `p05_operacion_inadmisible` |
| D02 y T08 | `Result` y `?`: el error se ve, no se convierte solo y no se pierde | PARCIAL 3/5 | `d02_propagar_error` `d02_error_de_main` `d02_result_ignorado` `d02_propagar_otro_error` `d02_propagar_sin_result` |
| D03 | `comptime` calcula con funciones, bucles, listas y texto | CUMPLE | `d03_comptime_recursivo` `d03_comptime_bucle` `d03_constantes_en_ciclo` |
| D03 | `comptime` es puro y tiene un límite de trabajo | FALTA | `d03_constante_con_io` `d03_constante_con_io_oculta` `d03_constante_con_recurso` `d03_constante_sin_fin` `d03_constante_profunda` `d03_constante_que_falla` |
| D03 y T20 | `@derive`: Format, PartialEq, Eq, Order y Hash, solo donde valen | PARCIAL 3/8 | `d03_derivar` `d03_derivar_generico` `d03_derivar_format_recurso` `d03_derivar_eq_decimal` `d03_derivar_eq_sin_partial` `d03_derivar_repetido` `d03_derivar_copy` `d03_derivar_en_funcion` |
| D07 y T07 | Orden de evaluación, valor inicial obligatorio y sin nulos | CUMPLE | `d07_orden_de_evaluacion` `d07_sin_iniciar` `d07_sin_nulos` |
| D07 y T07 | Enteros comprobados, sin mezclas, y decimales según IEEE 754 | CUMPLE | `d07_limites` `d02_fallo_desborde` `d07_flotantes_especiales` `d07_literal_fuera` `d07_mezcla_de_enteros` |
| D07 | Enteros que avisan, dan la vuelta o se quedan en el límite | FALTA | `d07_enteros_try` `d07_enteros_modulares` `d07_enteros_saturados` |
| D08 y T17 | Traits con `impl` explícito, métodos por defecto y cotas | PARCIAL 5/11 | `d08_trait_nominal` `d08_metodo_por_defecto` `d08_where` `d08_impl_condicional` `d08_instancias_por_tipo` `d08_sin_conformidad` `d08_falta_metodo` `d08_metodo_de_mas` `d08_firma_distinta` `d08_requisito_no_pedido` `d08_comparar_sin_cota` |
| D08 | Tipos asociados | FALTA | `d08_tipo_asociado` `d08_tipo_asociado_fijado` `d08_tipo_asociado_con_cota` `d08_falta_tipo_asociado` `d08_tipo_asociado_distinto` `d08_tipo_asociado_sin_cota` |
| D08 | Parámetros constantes | FALTA | `d08_parametro_constante` `d08_constante_distinta` |
| D08 y T17 | Operadores de tipos propios: `+ - * / %`, signo, `+=`, `==`, `x[k]` y cómo se muestra | FALTA | `d08_sumar_propio` `d08_mas_igual_propio` `d08_suma_generica` `d08_igualdad_propia` `d08_format_propio` `d08_indice_propio` `d08_sumar_sin_cota` `d08_operador_ausente` `d08_mas_igual_sobre_let` |
| D08 y T17 | Qué método se llama: el propio gana, y lo ambiguo se califica | FALTA | `d08_metodo_propio_gana` `d08_llamada_cualificada` `t17_traits_ambiguos` |
| D08 y T17 | Una sola implementación por tipo, y solo de quien le toca | PARCIAL 1/6 | `t17_disjuntos` `t17_solapados` `t17_solapados_por_cotas` `t17_repetido_por_alias` `t17_ajeno_para_ajeno` `t17_ajeno_para_lista_de_propio` |
| D08 y T17 | Las extensiones se activan con `use extension` | PARCIAL 1/4 | `d13_extension_activada` `d13_extension_sin_activar` `d13_extensiones_ambiguas` `d13_metodo_repetido` |
| D08 | Copiar y otras propiedades de seguridad las decide el compilador | FALTA | `d08_implementar_copy` |
| D08 y T17 | El número de versiones de un genérico tiene límite | CUMPLE | `t17_crece_sin_fin` |
| D10 y T22 | El trait `Iterator`, para tipos propios y generadores | FALTA | `d10_iterator_propio` `d10_iterator_generico` `d10_iterator_next_cualificado` `d10_for_sin_iterator` |
| D10 y T22 | Generadores perezosos que se cierran una vez | PARCIAL 1/4 | `d10_generador_perezoso` `d10_generador_retiene_prestado` `d10_generador_devuelve_valor` `d10_yield_fuera` |
| D10 y T21 | Porciones de lista y de texto con límites comprobados | PARCIAL 2/5 | `d10_porcion_de_lista` `d10_porcion_fuera` `d10_porcion_de_recursos` `d10_texto_unidades` `d10_indexar_texto` |
| D10 y T21 | Interpolación | PARCIAL 2/4 | `d10_interpolacion` `d10_interpolar_sin_format` `d10_llave_suelta` `d10_hueco_vacio` |
| D10 y T21 | Argumentos con nombre y por defecto | PARCIAL 3/7 | `d10_argumentos` `d10_defecto_independiente` `d10_posicional_tras_nombre` `d10_argumento_repetido` `d10_etiqueta_cambiada` `d10_defecto_con_io` `d10_defecto_recurso` |
| T08 | Los recursos se cierran una vez, en orden inverso, también con errores | CUMPLE | `t08_cierre_inverso` `t08_inicio_a_medias` |
| P02 y T08 | Tipos propios con limpieza | FALTA | `t08_recurso_propio` `t08_recurso_propio_transferido` `t08_recurso_propio_con_error` `d08_copiar_recurso_propio` `d08_cerrar_a_mano` `d08_mover_con_limpieza` |
| D13 | `match` exhaustivo, sin brazos imposibles y con guardas que solo miran | PARCIAL 1/5 | `d13_match_anidado` `d13_match_incompleto` `d13_match_incompleto_anidado` `d13_brazo_inalcanzable` `d13_guarda_con_efectos` |
| D13 | Ramas, `return`, condiciones y `break` | PARCIAL 1/4 | `d13_rama_sin_valor` `d13_falta_return` `d13_condicion_no_bool` `d13_break_fuera` |
| D13 | Módulos en archivos | PARCIAL 2/5 | `d13_modulos` `d13_modulo_ausente` `d13_modulo_dos_veces` `d13_importar_dos_veces` `d13_alias_choca` |
| D13 | Lo privado no sale de su módulo | PARCIAL 2/4 | `d13_privado` `d13_campo_privado` `d13_reexportar_privado` `d13_tipo_no_exportado` |
| D13 | Definiciones sin principio | PARCIAL 1/2 | `d13_alias_en_ciclo` `d13_tamano_infinito` |

## Lo que no se mide aquí

| Qué | Por qué |
|---|---|
| `dyn`, `region`, vistas prestadas (`from`, `retains`) y `Table` con almacenamiento intercambiable | F3. El objetivo EX03 corre con un `Array`: no cuenta como cumplido |
| `async` y tareas | F5 |
| `add_proven` (D07) | No existe. Si se añade, tendrá que exigir una prueba, no una afirmación |
| Dos revisores del corpus de F0, comprensión de los mensajes y aprobar F1 | Lo hacen personas. Pendiente |

## Decisiones que faltan

Las toma el propietario; hasta entonces el compilador sigue como en 0.1.

1. **Reglas que rechazan programas que 0.1 acepta.** Son los programas inválidos de la tabla que hoy se aceptan.
2. **`with` obligatorio.** D13 §9 y D15 §3.3 lo piden en cada `pub fn` y en cada cota de función. En 0.1 no escribirlo
   significa no prometer nada.
