# El contrato frente a la realidad

Qué pide el [roadmap](../docs/baseline/Nexo_ROADMAP_rev0.2.md) al núcleo del lenguaje (F1), a las herramientas (F2) y al control de la memoria (F3) (principios P, decisiones D y pruebas
T) y qué hace hoy el compilador. El estado de cada regla sale de ejecutar los programas de `contrato/`: los válidos
en el intérprete y como ejecutable, y los inválidos con el error y el lugar exactos. `nexo test pruebas/contrato.n` falla
si esta tabla no dice la verdad. La sintaxis es la de [F0-D15](../docs/adr/F0-D15-sintaxis-oficial.md), y los códigos, los del
[catálogo](../docs/adr/F0-CODIGOS.md).

CUMPLE: pasan todos sus programas. PARCIAL: pasa una parte. FALTA: no pasa ninguno.

| Regla | Qué exige | Estado | Programas |
|---|---|---|---|
| P02 y T01 | Copiar da un valor independiente, también en lo anidado | CUMPLE | `p02_copia_anidada` `p02_copia_de_struct` `p02_copia_de_enum` `p02_muy_anidado` `t07_compartido_se_separa` |
| P02 y T02 | Un recurso no se duplica, ni escondido en un struct, un enum o una lista | CUMPLE | `p02_enum_con_recurso_vacio` `p02_copiar_recurso` `p02_copiar_recurso_tras_salir` `p02_copiar_recurso_en_struct` `p02_copiar_recurso_en_enum` `p02_copiar_lista_de_recursos` `p02_sacar_recurso_de_campo` |
| P02 y T02 | Lo entregado con `move` ya no se usa | CUMPLE | `p02_uso_tras_mover` `p02_uso_tras_mover_en_rama` `p02_mover_en_bucle` `p02_uso_tras_soltar` `p02_numero_tras_mover` `p02_campo_entregado` `p02_campo_repuesto` `p02_mover_y_volver_a_llenar` `p02_uso_de_parte_entregada` `p02_todo_tras_entregar_parte` |
| P02 y T17 | Duplicar un `T` exige pedir `Copy` | CUMPLE | `d08_sin_copiar_generico` `d08_copiar_con_cota` `p02_generico_copia_recurso` `p02_generico_sin_copy_en_uso` |
| P03 | Leer se comparte; cambiar es exclusivo | CUMPLE | `p03_lectura_repetida` `p03_campos_distintos` `p03_edit_visible` `p03_dos_edit` `p03_edit_y_view` `p03_edit_y_view_numero` `p03_edit_del_todo_y_de_la_parte` `p03_cambiar_lo_recorrido` `p03_cambiar_en_match` `p03_cambiar_lo_capturado` `p03_intercambiar` `p03_campo_junto_a_otro_abierto` `p03_mismo_campo_abierto` `p03_todo_con_campo_recorrido` |
| P03 | El permiso para cambiar se ve y no se inventa | CUMPLE | `p03_let_no_cambia` `p03_let_no_cambia_por_dentro` `p03_view_no_cambia` `p03_view_no_se_mueve` `p03_edit_no_se_vacia` `p03_falta_edit_al_llamar` `p03_metodo_sin_edit` `p03_entregar_captura` |
| P03 | Un préstamo no sobrevive a lo que presta | CUMPLE | `p03_escapa_prestamo` `p03_closure_presta` `p03_guardar_closure_prestada` `p03_closure_mira_lo_que_se_cambia` `p03_closure_mira_otra_cosa` `p03_mirar_un_o` |
| P05 | `no_alloc`, `no_io` y `no_block` se comprueban a través de las llamadas | CUMPLE | `p05_no_alloc_transitivo` `p05_contrato_en_mapa` `p05_reserva_prometida` `p05_reserva_transitiva` `p05_escribe_prometido` `p05_bloqueo_al_soltar` `p05_fallo_no_cuenta` `p05_entregar_no_cierra` `p05_unrestricted` `p05_escribe_antes_de_fallar` `p05_cambiar_campo_que_cierra` |
| §6.1 y P05 | `no_block` prohíbe todo lo que puede esperar a algo de fuera, también escribir en la consola con `Print` y cerrar un archivo | CUMPLE | `p05_print_puede_esperar` `p05_print_puede_esperar_en_otra` `p05_print_puede_esperar_en_una_closure` `p05_print_puede_esperar_al_soltar` `p05_vaciar_la_consola_puede_esperar` `p05_cerrar_un_archivo_puede_esperar` `p05_escribir_no_reserva` |
| P05 | Una genérica que llama a otra promete con los tipos y las funciones que le da, también de una en otra, y no con lo que haría cualquiera | CUMPLE | `p05_generica_que_llama_a_otra` `p05_generica_que_cierra_al_llamar` |
| P05 y D10 | `no_suspend` incluye avanzar un generador | CUMPLE | `p05_generador_suspende` |
| P05 y T17 | Los contratos de traits, closures y cotas obligan | CUMPLE | `p05_closure_con_contrato` `p05_impl_incumple_trait` `p05_trait_sin_contrato` `p05_operador_que_reserva` `p05_closure_incumple_cota` `p05_closure_incumple_su_contrato` `p05_operador_sin_reserva` `p05_cota_mas_debil` `p05_format_propio_reserva` `p05_cerrar_lo_generico` `p05_recorrer_generador` `p05_igualdad_que_escribe` |
| P05, D13 y D15 | Lo público dice siempre qué promete, aunque sea nada; lo privado y los métodos de un trait pueden callarlo | CUMPLE | `p05_contratos_publicos` `p05_unrestricted_en_todo` `p05_publica_sin_contrato` `p05_metodo_publico_sin_contrato` `d12_async_publica_sin_contrato` `d12_async_publica_en_corto` |
| P05 y D11 | Una función recibida o guardada dice qué promete: `call`, y si es parte de algo público, las cuatro operaciones | CUMPLE | `p05_cota_sin_contrato` `p05_dyn_sin_contrato` `p05_cota_sin_call` `p05_cota_publica_a_medias` `p05_campo_publico_a_medias` |
| P05 y D11 | Crear, copiar y soltar una función recibida también se comprueban | CUMPLE | `p05_operaciones_de_una_funcion` `p05_crear_reserva` `p05_copiar_reserva` `p05_soltar_cierra` `p05_soltar_sin_promesa` `p05_closure_suelta_y_cierra` |
| P05 | Un contrato mal escrito se rechaza | CUMPLE | `p05_contrato_repetido` `p05_contrato_mezclado` `p05_operacion_inadmisible` `p05_cota_en_corto` `p05_contrato_vacio` |
| P05 y D07 | Optimizar no cambia lo que da un programa, ni dónde falla: números en los bordes, decimales en orden, textos, divisiones y bucles de varios en varios | CUMPLE | `p05_buscar_de_16_en_16` `p05_caminos_ya_sabidos` `p05_campos_que_no_cambian` `p05_distancias` `p05_dividir_extremos` `p05_dividir_lo_que_no_es_negativo` `p05_menor_de_tres` `p05_ordenar_textos` `p05_sumar_si` `p05_sumas_de_decimales_en_orden` `p05_textos_que_pasan_de_mano` `p05_en_un_solo_camino` `p05_mas_datos_que_registros` `p05_la_misma_pregunta` `p05_lo_que_se_junta` `p05_un_camino_corto` `p05_lo_raro_de_lo_raro` `p05_lo_mismo_en_dos_sitios` `p05_enum_sin_copiarlo` `p05_textos_iguales_y_trozos` |
| D02 y T08 | `Result` y `?`: el error se ve, no se convierte solo y no se pierde | CUMPLE | `d02_propagar_error` `d02_error_de_main` `d02_result_ignorado` `d02_propagar_otro_error` `d02_propagar_sin_result` `d02_resultado_en_match` `d02_option_con_pregunta` `d02_error_propio_de_main` |
| D03 | `comptime` calcula con funciones, bucles, listas y texto | CUMPLE | `d03_comptime_recursivo` `d03_comptime_bucle` `d03_constantes_en_ciclo` `d03_constante_struct` `d03_tabla_constante` `d03_constante_de_otra` `d03_constante_con_generador` |
| D03 | `comptime` es puro y tiene un límite de trabajo | CUMPLE | `d03_constante_con_io` `d03_constante_con_io_oculta` `d03_constante_con_recurso` `d03_constante_sin_fin` `d03_constante_profunda` `d03_constante_que_falla` `d03_constante_enorme` `d03_constante_de_tiempo` |
| D03 y T20 | `@derive`: Format, PartialEq, Eq, Order y Hash, solo donde valen | CUMPLE | `d03_derivar` `d03_derivar_generico` `d03_derivar_format_recurso` `d03_derivar_eq_decimal` `d03_derivar_eq_sin_partial` `d03_derivar_repetido` `d03_derivar_copy` `d03_derivar_en_funcion` `d03_derivar_orden_de_enum` `d08_derivado_sobre_propio` `d08_implementar_y_derivar` |
| D03 y T20 | `@derive(JsonEncode, JsonDecode)`: tipos anidados y genéricos, rangos, límites y el sitio del error | CUMPLE | `d03_json_leer` `d03_json_enum` `d03_json_generico` `d03_json_con_regla` `t20_json_limites` `d03_json_campo_sin_leer` `d03_json_recurso` `d03_json_tipo_sin_leer` `d03_json_dos_veces` `d03_json_sin_reservar` |
| D03 y T20 | `@json(name: "…")`: otro nombre para un campo en JSON, al escribir, al leer y en los errores. Dos iguales se rechazan | CUMPLE | `d03_json_dos_nombres_iguales` `d03_json_nombre_con_hueco` `d03_json_nombre_repetido` `d03_json_nombre_sin_texto` `d03_json_nombre_vacio` `d03_json_nombres` |
| D03 y T20 | `@json(skip)`: un campo fuera del JSON. Si se lee, tiene que ser `Option` y queda en `None` | CUMPLE | `d03_json_fuera` `d03_json_fuera_generico` `d03_json_nombre_y_fuera` `t20_json_fuera_parametro` `t20_json_fuera_sin_reconstruir` |
| D03 y T20 | `@json` solo va encima de un campo de un `struct` que deriva JSON, una vez y con esas dos opciones | CUMPLE | `d03_json_atributo_en_tipo` `d03_json_atributo_en_variante` `d03_json_atributo_repetido` `d03_json_atributo_sin_derivar` `d03_json_atributo_vacio` `d03_json_opcion_desconocida` `d03_json_opcion_repetida` `d03_json_otro_atributo` |
| T20 | `MapErr` cambia un error con una función y `core.Each` gasta una lista dando sus elementos: lo que no se llega a dar se cierra | CUMPLE | `t20_errores_y_listas` |
| D07 y T07 | Orden de evaluación, valor inicial obligatorio y sin nulos | CUMPLE | `d07_orden_de_evaluacion` `d07_sin_iniciar` `d07_sin_nulos` `p05_elegir_sin_saltar` `p05_comparar_byte_a_byte` `p05_muchas_preguntas` `p05_dos_limites` `p05_rama_rara_en_bucle` `p05_leer_entre_medias` `p05_tabla_y_pregunta` `p05_trozo_y_eleccion` `p05_copiar_lo_que_se_recorre` `p05_bits_de_un_decimal_escrito` `p06_llenar_de_varios_en_varios` `p06_varios_campos_a_la_vez` |
| D07 y T07 | Enteros comprobados, sin mezclas, y decimales según IEEE 754 | CUMPLE | `d07_limites` `d07_resto_entre_potencia` `d02_fallo_desborde` `d07_flotantes_especiales` `d07_literal_fuera` `d07_literal_fuera_de_i64` `d07_mezcla_de_enteros` `d07_desborde_en_un_bucle_largo` |
| D07 | Enteros que avisan, dan la vuelta o se quedan en el límite | CUMPLE | `d07_enteros_try` `d07_enteros_modulares` `d07_enteros_saturados` `d07_try_en_cadena` `d07_modular_sin_signo` `d07_saturado_en_los_limites` `d07_decimal_enorme` `t07_repetir_sin_memoria` |
| D07 | Convertir un entero a otro tipo: con error si no cabe, dando la vuelta o en el límite. Un decimal, con error | CUMPLE | `d07_convertir_si_cabe` `d07_conversion_sin_mirar` |
| D07 | Bits de los enteros sin signo; desplazar de más es un fallo, o un error con `Try` | CUMPLE | `d07_bits` `d07_desplazar_de_mas` `d07_bits_con_signo` `d07_bits_de_otro_tipo` |
| D08 y T17 | Traits con `impl` explícito, métodos por defecto y cotas | CUMPLE | `d08_trait_nominal` `d08_metodo_por_defecto` `d08_defecto_prometido` `d08_defecto_no_prometido` `d08_defecto_async_no_prometido` `d08_where` `d08_impl_condicional` `d08_instancias_por_tipo` `d08_sin_conformidad` `d08_falta_metodo` `d08_metodo_de_mas` `d08_firma_distinta` `d08_requisito_no_pedido` `d08_comparar_sin_cota` `d08_metodo_por_defecto_llama_a_otro` `d08_generico_con_tres_cotas` `d08_trait_generico` |
| D08 | Funciones de un trait que se llaman por el tipo: `T.Nuevo()` | CUMPLE | `d08_funcion_de_trait` `d08_funcion_de_trait_sin_cota` `d08_metodo_sin_valor` `d08_self_fuera_de_trait` |
| D08 | Una función genérica recursiva deduce sus tipos | CUMPLE | `d08_generico_recursivo` |
| D08 | Tipos asociados | CUMPLE | `d08_tipo_asociado` `d08_tipo_asociado_fijado` `d08_tipo_asociado_con_cota` `d08_falta_tipo_asociado` `d08_tipo_asociado_distinto` `d08_tipo_asociado_sin_cota` `d08_asociado_en_struct_generico` `d08_resultado_de_otro_tipo` `d08_asociado_desconocido` `d08_asociado_repetido` |
| D08 | Parámetros constantes | CUMPLE | `d08_parametro_constante` `d08_constante_distinta` `d08_constante_bool` `d08_constante_como_tipo` |
| D08 y T17 | Operadores de tipos propios: `+ - * / %`, signo, `+=`, `==`, `x[k]` y cómo se muestra | CUMPLE | `d08_sumar_propio` `d08_mas_igual_propio` `d08_suma_generica` `d08_igualdad_propia` `d08_format_propio` `d08_indice_propio` `d08_sumar_sin_cota` `d08_operador_ausente` `d08_mas_igual_sobre_let` `d08_todos_los_operadores` `d08_orden_propio` `d08_hash_propio` `d08_hash_de_lo_que_no_es_numero` `d08_indice_en_cadena` `d08_operando_equivocado` `d08_operador_de_la_cota` |
| D08 y T17 | Qué método se llama: el propio gana, y lo ambiguo se califica | CUMPLE | `d08_metodo_propio_gana` `d08_llamada_cualificada` `t17_traits_ambiguos` `d08_varios_para_el_mismo` `d08_metodo_de_la_cota` `d08_metodo_de_lo_derivable` |
| D08 y T17 | Una sola implementación por tipo, y solo de quien le toca | CUMPLE | `t17_disjuntos` `t17_solapados` `t17_solapados_por_cotas` `t17_repetido_por_alias` `t17_ajeno_para_ajeno` `t17_ajeno_para_lista_de_propio` `t17_coherencia_por_argumento` `t17_tipo_desmesurado` |
| D08 y T17 | Las extensiones se activan con `use extension` | CUMPLE | `d13_extension_activada` `d13_extension_sin_activar` `d13_extensiones_ambiguas` `d13_metodo_repetido` `d13_extension_en_su_modulo` `d13_extension_inexistente` |
| D08 | Copiar y otras propiedades de seguridad las decide el compilador | CUMPLE | `d08_implementar_copy` |
| D08 y T17 | El número de versiones de un genérico tiene límite | CUMPLE | `t17_crece_sin_fin` |
| D10 y T22 | El trait `Iterator`, para tipos propios y generadores | CUMPLE | `d10_iterator_propio` `d10_iterator_generico` `d10_iterator_next_cualificado` `d10_for_sin_iterator` `d10_lo_de_la_vuelta_anterior` `d08_adaptador_de_iterador` `d10_for_con_romper` `d10_for_edit` `d10_for_item_equivocado` |
| D10 y T22 | Generadores perezosos que se cierran una vez | CUMPLE | `d10_generador_perezoso` `d10_generador_retiene_prestado` `d10_generador_devuelve_valor` `d10_yield_fuera` `d10_generador_de_recursos` `t08_generador_recursivo` |
| D10 y T21 | Porciones de lista y de texto con límites comprobados | CUMPLE | `d10_porcion_de_lista` `d10_porcion_fuera` `d10_porcion_de_recursos` `d10_texto_unidades` `d10_indexar_texto` `d10_porcion_calculada` `d10_porcion_de_textos` `d10_porcion_con_texto` |
| D10 y T21 | Bytes, escalares y letras son recorridos distintos; las letras son los grafemas de Unicode 18 | CUMPLE | `d10_letras` `d10_recorrer_texto` |
| D10 y T21 | `Bytes` guarda datos cualesquiera, y pasarlos a texto da un `Result` | CUMPLE | `d10_bytes` `d10_byte_que_no_cabe` `d10_bytes_por_texto` |
| D10 | Una ruta que no es texto tiene su propio tipo, `fs.Path`: se lista, se abre, se mueve y llega como argumento sin perder nada; pasarla a texto puede no salir | CUMPLE | `d10_rutas_del_sistema` |
| D10 y T22 | Transformar, filtrar y ordenar una lista por una clave, de forma estable y sin copiar los elementos al ordenar | CUMPLE | `d10_transformar_listas` `d10_ordenar_por_lo_que_no_se_ordena` `d10_filtrar_recursos` `d10_transformar_y_cambiar` |
| D10 y T21 | Interpolación | CUMPLE | `d10_interpolacion` `d10_interpolar_muchas_partes` `d10_interpolar_sin_format` `d10_llave_suelta` `d10_hueco_vacio` |
| D10 y T21 | Argumentos con nombre y por defecto | CUMPLE | `d10_argumentos` `d10_defecto_independiente` `d10_posicional_tras_nombre` `d10_argumento_repetido` `d10_etiqueta_cambiada` `d10_defecto_con_io` `d10_defecto_recurso` `d10_defecto_calculado` `d10_orden_con_closure` `d10_fallo_en_su_orden` |
| T08 | Los recursos se cierran una vez, en orden inverso, también con errores | CUMPLE | `t08_cierre_inverso` `t08_inicio_a_medias` `t08_reemplazar_cierra` `t08_soltar_antes` `t08_recurso_en_rama` |
| P02 y T08 | Tipos propios con limpieza | CUMPLE | `t08_recurso_propio` `t08_recurso_propio_transferido` `t08_recurso_propio_con_error` `d08_copiar_recurso_propio` `d08_cerrar_a_mano` `d08_mover_con_limpieza` `t08_recurso_en_generico` `t08_recurso_en_closure` `t08_extraer_de_enum` `p02_parte_de_recurso_propio` `t08_limpieza_condicional` |
| D13 | `match` exhaustivo, sin brazos imposibles y con guardas que solo miran | CUMPLE | `d13_match_anidado` `d13_match_incompleto` `d13_match_incompleto_anidado` `d13_brazo_inalcanzable` `d13_guarda_con_efectos` `d13_guarda_pura` `d13_guardas_repetidas` `d13_match_de_texto` `d13_guarda_que_entrega` `d13_comodin_de_sobra` `d13_guarda_con_instrucciones` `d13_guarda_que_cierra` `d13_guarda_generica` `d13_muchas_columnas` |
| D13 | Varios casos con el mismo cuerpo, `A(x) or B(x) =>` (sintaxis aprobada por el propietario el 27 de diciembre): los mismos nombres en todos, con el mismo tipo y modo; cada uno cuenta para que no falte ni sobre ninguno | CUMPLE | `d13_alternativas` `d13_alternativas_que_se_cierran` `d13_alternativa_falta_un_nombre` `d13_alternativa_de_otro_tipo` `d13_alternativa_de_otro_modo` `d13_alternativa_incompletas` `d13_alternativa_repetida` `d13_alternativa_ya_cubierta` `d13_alternativa_dentro_repetida` `d13_alternativa_prestada` `d13_alternativa_sin_permiso` |
| D13 y D15 | Un nombre vale en su bloque, y tras la última declaración no sobra nada | CUMPLE | `d13_fuera_de_su_bloque` `d15_sobra_al_final` |
| D13 | Ramas, `return`, condiciones y `break` | CUMPLE | `d13_rama_sin_valor` `d13_falta_return` `d13_condicion_no_bool` `d13_break_fuera` `d13_if_con_valor` `d13_ramas_distintas` |
| D13 | Módulos en archivos | CUMPLE | `d13_modulos` `d13_modulo_ausente` `d13_modulo_dos_veces` `d13_importar_dos_veces` `d13_alias_choca` |
| D13 | Lo privado no sale de su módulo | CUMPLE | `d13_privado` `d13_campo_privado` `d13_reexportar_privado` `d13_tipo_no_exportado` `d13_reexportar` `d13_asociado_privado` `d13_cota_privada` `d13_trait_privado` `d13_argumento_privado` |
| D13 §10.1 | `pub(package)` se ve en todo el paquete y en ningún otro (decidido el 29 de diciembre por delegación del propietario) | CUMPLE | `d13_solo_el_paquete` `d13_solo_el_paquete_desde_otro` `d13_nombrar_algo_del_paquete` `d13_sacar_de_un_modulo_del_paquete` |
| D13 §9 | Lo que nombra algo público tiene una ruta pública | CUMPLE | `d13_publicar_tambien_el_tipo` `d13_tipo_sin_ruta_publica` `d13_requisito_sin_ruta_publica` |
| D13 | Paquetes locales: `nexo.toml` declara las dependencias directas, cada uno es uno solo y no hay círculos | CUMPLE | `d13_paquete_con_alias` `d13_paquetes_en_rombo` `d13_extension_de_paquete` `d13_dependencia_sin_declarar` `d13_dos_revisiones` `d13_version_que_no_es` `d13_paquetes_en_circulo` `d13_paquete_ausente` `d13_paquete_por_su_nombre` `d13_modulo_como_dependencia` `d13_privado_de_paquete` `d13_extensiones_de_dos_paquetes` `d13_extension_de_paquete_sin_activar` |
| D08 y T17 | Una sola implementación también entre paquetes, se importe o no | CUMPLE | `t17_envolver_lo_ajeno` `t17_implementado_sin_importar` `t17_ajeno_por_alias` `t17_ajeno_para_caja_de_propio` `t17_solapados_entre_paquetes` |
| D13 | `from`, `result_from` y `retains`: la firma dice de quién es lo prestado que sale o se guarda | CUMPLE | `d13_from_distinto_del_trait` `d13_from_dos_veces` `d13_from_elegir` `d13_from_en_trait` `d13_from_no_basta` `d13_from_nombre_que_no_existe` `d13_metodo_de_trait_sin_from` `d13_iterador_de_vistas` `d13_iterador_de_lo_suyo` `d13_publica_sin_from` `d13_result_from_sin_async` `d13_retains_en_view` `d13_retains_falta` `d13_retains_guardar` |
| D13 | `Option`, `Result`, structs, enums, listas y mapas llevan algo prestado | CUMPLE | `d13_closure_que_devuelve_closure` `d13_guardar_en_lo_capturado` `d13_prestamo_en_enum` `d13_prestamo_en_lista` `d13_prestamo_en_mapa` `d13_prestamo_en_option` `d13_prestamo_en_result` `d13_prestamo_en_struct` `d13_prestamo_por_ramas` |
| D13 | Nada prestado dura más que lo que mira, esté dentro de lo que esté | CUMPLE | `d13_prestamo_de_un_dyn` `d13_prestamo_de_un_elemento` `d13_prestamo_de_un_mutex` `d13_prestamo_de_un_temporal` `d13_prestamo_dentro_de_un_mutex` `d13_prestamo_en_dyn` `d13_prestamo_escapa_al_llamar` `d13_prestamo_escapa_en_campo` `d13_prestamo_escapa_en_enum` `d13_prestamo_escapa_en_lista` `d13_prestamo_escapa_en_mapa` `d13_prestamo_escapa_en_option` `d13_prestamo_escapa_en_result` `d13_prestamo_escapa_entre_capturas` `d13_prestamo_escapa_por_captura` `d13_prestamo_escapa_por_for` `d13_prestamo_escapa_por_metodo` `d13_prestamo_escapa_por_patron` `d13_prestamo_escapa_por_privada` `d13_prestamo_escapa_por_replace` `d13_prestamo_escapa_por_valor` `d13_recurso_mira_lo_soltado` |
| D13 | Y mientras alguien lo tenga, no se cambia ni se entrega | CUMPLE | `d13_cambiar_lo_prestado` `d13_dos_que_cambian` `d13_leer_lo_que_se_cambia` `d13_mover_lo_prestado` `d13_prestado_por_una_rama` `d13_prestamo_y_soltar` |
| D13 | Definiciones sin principio | CUMPLE | `d13_alias_en_ciclo` `d13_tamano_infinito` `d13_tipo_recursivo_en_mapa` |
| D16 | `List<T>` es la lista que crece y lo que da `[a, b]` sin otro tipo a la vista. No queda alias de los nombres de antes | CUMPLE | `d16_lista` `d16_lista_de_una_vez` `d16_lista_de_dos_tipos` `d16_nombre_de_antes` `d16_array_sin_longitud` `d16_lista_encoge_en_el_bucle` |
| D16 | `Array<T, length: N>` lleva N elementos dentro del propio valor, sin crecer ni reservar memoria | CUMPLE | `d16_array` `d16_array_crear` `d16_array_de_recursos` `d16_array_fuera` `d16_array_extension` `d16_array_no_crece` `d16_array_negativo` `d16_array_enorme` `d16_array_no_es_lista` `d16_array_copiar_recursos` `d16_array_sacar` |
| D16 | `Slice<T>` mira una lista, un `Array` o una parte sin copiarla, y nadie cambia lo que mira mientras exista | CUMPLE | `d16_slice` `d16_slice_async` `d16_slice_fuera` `d16_slice_cambiar_lo_que_mira` `d16_slice_de_temporal` `d16_slice_en_campo` `d16_slice_en_lista` `d16_slice_solo_lee` `d16_trozos_copiados` `d16_trozos_prestados` `d16_slice_dos_partes` `d16_slice_en_trabajo` |
| D16 R06 y D13 §6 | Una función devuelve una vista, y un struct, un enum, un `Option`, una lista, un mapa o una closure la guardan, sin que dure más que lo que mira | CUMPLE | `d16_vista_que_sale` `d16_vistas_como_claves` `d16_vistas_anadidas_a_otra` `d16_trozo_de_vistas` `d16_vista_de_lo_que_acaba` `d16_vista_publica_sin_from` `d16_vista_guardada_sin_retains` `d16_closure_que_mira_una_vista` `d16_clave_de_mapa_que_acaba` `d16_vista_de_copia` `d16_vista_por_ramas` `d16_vista_de_una_rama` `d16_vista_de_un_caso` `d16_vista_de_lo_que_da_una_rama` |
| D16 R06 y D13 §6 | Mientras alguien la tenga, lo que mira no se cambia; y por una vista guardada solo se lee | CUMPLE | `d16_vista_devuelta_y_cambiar` `d16_vista_de_vista_y_cambiar` `d16_vista_devuelta_de_edit` `d16_vista_copiada_y_cambiar` `d16_vista_guardada_solo_lee` `d16_vista_en_lista_solo_lee` `d16_vista_en_option_solo_lee` `d16_closure_que_da_su_vista` `d16_trabajo_que_da_vista` `d16_vista_y_entregar` `d16_vista_y_edit_a_la_vez` |
| D16 R06 y P03 | `var s: Slice<T> = edit xs[a..<b];` guarda en una variable una vista que cambia los elementos, sin copiar ni reservar, de una lista, un campo, un `Array`, un bloque u otra vista | CUMPLE | `d16_editable` `d16_editable_async` `d16_editable_fuera` `d16_editable_de_sitios` `d16_editable_con_let` `d16_editable_sin_tipo` `d16_editable_de_let` |
| D16 R06 y P03 | Mientras existe, lo que mira no se lee ni se cambia por otro lado: ni crece, ni se vacía, ni se entrega, ni se suelta, ni va a una tarea | CUMPLE | `d16_editable_leer_la_lista` `d16_editable_crecer` `d16_editable_vaciar` `d16_editable_quitar` `d16_editable_reasignar` `d16_editable_entregar` `d16_editable_soltar` `d16_editable_despues_de_leer` `d16_editable_de_un_campo` `d16_editable_de_un_elemento` `d16_editable_sacar_de_sitios` `d16_editable_en_closure` `d16_editable_a_una_tarea` |
| D16 R06 y P03 | Dos vistas de lo mismo no conviven si una cambia, estén o no separadas sus partes | CUMPLE | `d16_editable_solapadas` `d16_editable_dos_partes` `d16_editable_y_otra_que_lee` `d16_editable_otra_dentro` `d16_editable_otra_dentro_y_leer` `d16_editable_y_su_copia` `d16_editable_dos_argumentos` `d16_editable_dos_tareas` |
| D16 R06 y P03 | La biblioteca sí presta dos a la vez, tras mirar al ejecutar que son sitios distintos: `EditTwo`, dos elementos, y `EditParts`, dos partes. Solo mientras dura la llamada, y sin que nadie más use la lista | CUMPLE | `d16_dos_partes_a_la_vez` `d16_dos_partes_que_salen` `d16_dos_partes_y_la_lista` |
| D16 R06 y P03 | No se duplica ni se cambia por otra: copiada, entregada, guardada o devuelta, solo lee | CUMPLE | `d16_editable_copiada` `d16_editable_movida` `d16_editable_guardada_solo_lee` `d16_editable_en_struct` `d16_editable_en_option` `d16_editable_en_lista` `d16_editable_devuelta` `d16_editable_devuelta_y_cambiar` `d16_editable_closure_que_copia` `d16_editable_otra_de_leer` `d16_editable_mira_otra_cosa` `d16_editable_cambiada_por_otra` |
| D16 R06, D13 §6 y D12 §9 | No dura más que lo que mira, ni sigue abierta mientras se espera o se entrega un valor | CUMPLE | `d16_editable_sin_from` `d16_editable_de_lo_que_acaba` `d16_editable_de_un_bloque` `d16_editable_al_esperar` `d16_editable_en_generador` |
| D16 R06 y D13 §6 | No la guarda lo que puede durar más que ella: `Mutex`, `dyn`, un generador, un trabajo que la hace de algo suyo | CUMPLE | `d16_generador_de_vistas` `d16_vista_en_mutex` `d16_trabajo_que_da_vista_suya` `d16_vista_en_dyn` |

## F2: compilación, herramientas y Python

Medido el 24 de diciembre en Linux x86-64 y en el PC del propietario, con Windows. Aquí no hay programas de `contrato/`: la
columna de la derecha dice qué prueba lo sostiene o qué falta.

| Qué pide el roadmap | Cómo está | Con qué se sabe, o qué falta |
|---|---|---|
| Ejecutables, sin optimizar y optimizados | Hecho de otra forma | `nexo build` y `--debug`, por medio de C y no de LLVM (D04). El propietario lo aceptó el 27 de diciembre de 2026, como paso temporal hasta el generador de código propio: `docs/proposals/autoalojamiento-plan.md` |
| Intérprete y ejecutable dan lo mismo, con 10.000 programas al azar | Hecho | `pruebas/fuzz.n`: cada programa se interpreta, se compila sin optimizar (la mitad partido en muchos `.c`) y se compila optimizado, y los tres dan lo mismo |
| `run`, `check`, `build`, `repl`, `test`, `fmt`, `doc` | Hecho | Una batería por orden en `pruebas/`; `fmt` es idempotente y conserva el árbol en todo el repositorio |
| Errores en JSON | Hecho | `check`, `test`, `doc` y `build --python` con `--json` |
| `nexo.toml` y `nexo.lock` para paquetes locales | Hecho | `pruebas/paquetes.n` |
| Generadores (T22), consola y ejemplos de la documentación (T23) | Hecho | Filas D10 y T22 de arriba, `pruebas/consola.n` y `nexo test --doc` |
| EX01 y EX04 completos | Hecho | `pruebas/comparar.n`, en los dos motores |
| Puente mínimo con Python (T19) | Hecho | `pruebas/python.n`; el perfil está debajo |
| `nexo lsp` y servidor incremental | Aplazado por el propietario | El servidor está en la rama `lsp`, sin unir |
| Más puentes con otros lenguajes | Aplazado por el propietario | Python se queda en el mínimo de esta fase, y las librerías de C, como están |
| Leer y escribir JSON derivado para structs y colecciones (T20) | Hecho | Filas de T20 de arriba |
| Línea de órdenes con ayuda y argumentos | Hecho | Filas de `std.cli` en «Biblioteca esencial» |
| `std.test`: aserciones, fixtures, ejemplos, negativos de compilación, aislamiento y salida estructurada (§6.7) | Hecho | `pruebas/probar.n`: cada prueba en su proceso, con su tiempo y su memoria máximos, con su carpeta y sin red; parámetros con `test.Fixture`; archivos `// compile_fail`; `nexo test --doc` y `--json`; pruebas `async`, que lanzan tareas |
| Registro básico en la consola | Hecho | Filas de `std.log` en «Biblioteca esencial». Desde varias tareas, en F5 |
| Copiar solo al cambiar, con cuenta local (D09, T18 en un hilo) | Hecho, a petición | `Shared`, `PersistentList` y `PersistentMap`: filas D09 y T13. Los textos también. Una `List` tiene siempre un dueño, así que cambiarlo no reserva por sorpresa: es la salida que F3 prevé, colecciones cómodas y búferes únicos por separado |
| Comparar con una cuenta siempre atómica (D09) | Hecho | `medidas/contador.sh`: guardar una versión y cambiar un elemento, 2,9 µs con la local y 4,5 con la atómica; soltar mil versiones, 1,5 ms y 3,4; llenar un mapa, un 20 % más; leer, igual |
| La caché se invalida cuando debe (T09) | Hecho | Hace falta: sin ella, un cambio en 100.000 líneas tardaba 36 s en Linux, casi todo del compilador de C. `nexo build --debug` guarda cada parte con la huella de su C, del compilador y de sus opciones. `pruebas/escala.n` hace quince clases de cambio, de traits, efectos, valores por defecto, tipos, lo derivado y otro paquete, y compara cada vez con `nexo run`, que no usa caché; también otras opciones y un objeto roto |
| Compilación a escala (T26) | Hecho para F2 | `medidas/escala.md`: 10.000 y 100.000 líneas de un corpus sintético variado, con desglose, p95, memoria y ocho clases de cambio. Todas las puertas de §4.3 se pasan y, salvo compilar optimizado 100.000 líneas de golpe, también se llega a las metas. Queda para F6 el proyecto de verdad de ese tamaño |
| Backend rápido de prueba (D04) | No hace falta hoy | §4.3 lo activa si una puerta no se pasa, y se pasan todas. `nexo run` no genera código |
| Diagnósticos con causa y arreglo (T25) | Hecho, menos lo que miden personas | `pruebas/errores.n` |
| Explicación de cada código que se pueda consultar (P09) | Hecho | `nexo explain`, también con `--json`, con el texto de `ERRORES.md`. `pruebas/explicaciones.n` falla si el compilador puede dar un código sin explicar, y comprueba sus ejemplos |
| Plataformas de §4.2 | Hecho | Las cuatro pasan la batería entera en máquinas de verdad: «Plataformas» |

De F2 falta solo lo que el propietario ha aplazado.

### Plataformas

La batería entera es todo `pruebas/`, más las del compilador por dentro, en `nexo/`: los programas de `contrato/` en los dos motores, la recarga en caliente con hilos y
con cambios de tipo, las librerías de C, la red y el cifrado, Python, la caché, los programas al azar y la vigilancia de carreras. Pasada el 26 de
diciembre de 2026 con b64cd4c2, que lleva ya lo posterior a la 0.9:

| Plataforma | Dónde | Compilador de C | Qué no se aplica |
|---|---|---|---|
| Linux x86-64 | Contenedor con Ubuntu 24.04 | clang 18 y gcc 13 | Nada |
| Windows x86-64 | GitHub, `windows-2025` | clang 20 y Visual C++ | `pruebas/carreras.n`, porque en Windows no hay ThreadSanitizer, y cuatro pruebas de cosas de Unix: argumentos que no son UTF-8, guardar con `nexo fmt` cuando no se puede, `.so` ya compiladas y parar con una señal |
| Linux arm64 | GitHub, `ubuntu-24.04-arm` | clang 18 | Nada |
| macOS arm64 | GitHub, `macos-15` | El clang de Xcode | Abrir un archivo cuyo nombre no es UTF-8: el sistema no los admite, y se prueba que lo dice. Y escribir en una consola llena, que se prueba con `/dev/full`, de Linux |

- En ARM, `atomics` y cancelación (§4.2) se prueban con `pruebas/carreras.n`, `recarga.n`, `tipos.n` y los programas de tareas; la ABI, con
  `librerias_c.n` y `python.n`; el rendimiento, con los mismos topes frente a Rust que en x86-64, en `medidas/velocidad.md`.
- HTTPS en macOS necesita el OpenSSL de Homebrew: el sistema no ofrece uno a los programas en C. Usar el cifrado propio de Apple no está decidido.
- Fuera de la lista de §4.2, y sin probar: Windows en ARM, macOS en Intel y Linux con páginas de 64 KB, donde los trozos pequeños de memoria que
  se sueltan no se devuelven al sistema hasta acabar.
- En el PC del propietario, con Windows, la última batería entera es la de c2f04dc4. Falta repetirla allí con lo posterior, y medir otra vez la
  velocidad: la de leer líneas solo está medida en Linux.
- Se lanza a mano desde Actions, `ci.yml`, eligiendo los equipos y, si se quiere, el compilador de C.

### Versiones mínimas

§4.2 pide fijarlas. Aquí están las más viejas en que ha pasado la batería entera, el 30 de diciembre de 2026, en máquinas de GitHub. Puede que valgan otras
anteriores, pero no se han probado:

| Plataforma | Sistema | Compilador de C | Cifrado |
|---|---|---|---|
| Linux x86-64 | Ubuntu 22.04, con glibc 2.35 | clang 14 o gcc 11 | OpenSSL 3.0.2 |
| Linux arm64 | Ubuntu 22.04, con glibc 2.35 | clang 14 | OpenSSL 3.0.2 |
| Windows x86-64 | Windows Server 2022, versión 10.0.20348 | clang 20, con las bibliotecas de Visual Studio 2022 | El del sistema |
| macOS arm64 | macOS 15 | El clang de Xcode | OpenSSL 3, de Homebrew |

- Con clang 14, el programa `listas` de `medidas/velocidad.md` roza el tope y lo pasó una vez de dos: la velocidad se vigila con los compiladores de arriba.
- En Windows, si hay clang se usa clang. Con Visual C++ 2022 (`--cc cl`) pasa todo, en Windows Server 2025, menos el tope de velocidad de `STENCIL`: tarda 2,1 veces lo
  que Rust, y el tope es 1,9.
- Los ejecutables no usan ninguna instrucción que no tenga cualquier procesador x86-64 o ARMv8 de 64 bits, salvo si se pide con `--cpu`.
- Uno de Linux necesita la glibc del equipo en que se construyó, o una posterior.
- Los módulos de Python necesitan CPython 3.11 o posterior. En Ubuntu 22.04, que trae el 3.10, no se han probado.

### El mismo ejecutable en dos equipos

F6 pide reconstruir lo mismo en dos entornos limpios. Comprobado el 30 de diciembre de 2026 en las cuatro plataformas: dos máquinas distintas de GitHub recién
puestas, con la misma versión de todo y el código en carpetas distintas, sacan byte a byte el mismo compilador, el mismo C y los mismos ejecutables de siete
programas de `ejemplos/`. Se repite con `ci.yml` y `iguales`, y `pruebas/ordenes.n` lo mira en cada batería con dos carpetas.

- Vale con `--no-hot`, y con rutas relativas o `--map-path`. Un ejecutable que se puede cambiar en marcha apunta dónde está su código, que es de cada equipo.
- Con `--debug` también, menos en macOS, donde los símbolos apuntan la hora y la carpeta de paso.
- Donde se usa un compilador de C, otra versión da otro ejecutable.

### Perfil de Python

§6.6 manda fijar en F0 las versiones de CPython, y `F0_ACUERDOS.md` no llegó a hacerlo. Se decide aquí: **CPython 3.11 y
siguientes, de 64 bits, con GIL y en el intérprete principal**. 3.11 es la primera con el protocolo de búferes en la ABI
estable, así que un solo archivo vale para todas. La variante sin GIL y los subintérpretes se rechazan al importar, con `ImportError`.

| T19 | Qué pasa |
|---|---|
| Entero fuera de rango | `OverflowError`, con el parámetro y el rango |
| `bool` donde va un entero o un decimal | `TypeError` |
| NaN, infinito, -0 | Pasan como son. Un `int` llega a un decimal solo si cabe exacto |
| Texto con un sustituto suelto | `UnicodeEncodeError` |
| Búfer vacío o no contiguo | Se copia, en su orden |
| Exportador que puede cambiar, también detrás de una vista de solo lectura | `TypeError`, y dice cómo copiarlo |
| Error a mitad de la conversión | Se suelta lo ya convertido y el búfer, una vez |
| `Err` de Nexo | La excepción `NexoError` del módulo |
| Fallo de Nexo (índice fuera, desbordamiento) | Acaba con el proceso, como manda la política de `panic`, y dice qué línea de Python llamó |

Todo se copia: ningún puntero sobrevive a la llamada. Se añadieron a lo pedido listas y `None`, también por copia: sin ellas no se
podía pasar una serie de números.

## Biblioteca esencial: §6.7 y T24

Los módulos que el roadmap promete en la distribución, escritos en Nexo. Como en las tablas de arriba, el estado sale de
ejecutar los programas de `contrato/` en los dos motores; `pruebas/cli.n` llama además a programas de verdad con sus
argumentos.

| Regla | Qué exige | Estado | Programas |
|---|---|---|---|
| T24 | `std.cli`: opciones largas y cortas, juntas, con `=`, repetidas, con valor por defecto, y argumentos por orden | CUMPLE | `t24_cli_leer` `t24_cli_ordenes` |
| T24 | `std.cli`: cada argumento que no vale se explica, con cómo se usa, y termina con código 2 | CUMPLE | `t24_cli_errores` `t24_cli_uso_que_no_vale` `t24_cli_rutas` |
| T24 | `std.cli`: la ayuda sale sola de lo declarado y termina con código 0; `cli.Exit` da el código que se pida, sin saltarse la limpieza | CUMPLE | `t24_cli_ayuda` `t24_cli_ayuda_sale` `t24_cli_codigo_de_salida` |
| T21 y T24 | `std.cli` con acentos, eñes y otros alfabetos en nombres, letras y valores | CUMPLE | `t24_cli_unicode` |
| T21 | Una prueba ve qué memoria retiene un texto, y cuándo la suelta el último que la tenía | CUMPLE | `t21_donde_esta_un_texto` `t21_un_texto_que_crece` |
| T24 | `std.cli`: declarar o pedir mal es un fallo del programa, señalado donde se escribió | CUMPLE | `t24_cli_mal_declarado` `t24_cli_valor_sin_declarar` |
| T24 | `std.log`: niveles, campos con su tipo y una línea por registro, en texto o en JSON | CUMPLE | `t24_log_niveles` `t24_log_campos` `t24_log_json` `t24_log_consola` |
| T24 y §6.7 | `std.log`: los secretos marcados y los campos de `hide` no se escriben, tampoco con una derivación general | CUMPLE | `t24_log_secretos` `t24_log_secreto_a_json` |
| T24 y §6.7 | `std.log`: un destino que falla o se llena lo dice como se declaró (error, descarte contado, reserva o parar), nunca en silencio | CUMPLE | `t24_log_memoria_llena` `t24_log_destino_fallido` `t24_log_parar` |
| §6.7 y P05 | Registrar no cuenta como `no_alloc` ni `no_block` por su nombre | CUMPLE | `t24_log_no_alloc` `t24_log_no_block` |

## F3: control de la memoria

Lo que el roadmap pide a esta fase y ya se ha hecho. Lo que falta está detrás.

| Regla | Qué exige | Estado | Programas |
|---|---|---|---|
| EX03 | El programa oficial completo, por filas y por columnas, sin cambiar el algoritmo | CUMPLE | `ex03_por_columnas` `ex03_por_filas` |
| T12 | Las dos disposiciones dan lo mismo: vacías, filas enteras, campos sueltos, salidas a medias y filas que no son struct | CUMPLE | `t12_tabla_vacia` `t12_fila_fuera` `t12_fila_entera` `t12_filas_y_salidas` `t12_tipos_en_filas` |
| T12 | SIMD admitido: juntar elementos no cambia ningún resultado, con vacías, restos, valores especiales y desbordamientos | CUMPLE | `t12_simd` |
| T12 | Las filas solo se cambian teniendo la tabla entera, y los errores lo explican | CUMPLE | `t12_cambiar_sin_vista` `t12_cambiar_por_row` `t12_prestar_row_con_edit` `t12_crecer_al_recorrer` `t12_disposiciones_distintas` `t12_indexar_tabla` `t12_disposicion_inventada` `t12_tabla_de_recursos` |
| T11 | Una vista exclusiva: nadie más mira la tabla, y la vista no sale de su bloque | CUMPLE | `t11_copia_independiente` `t11_leer_durante_la_vista` `t11_dos_vistas` `t11_crecer_durante_la_vista` `t11_vista_que_escapa` `t11_entregar_la_vista` `t11_closure_que_guarda_la_vista` `t11_vista_de_let` `t11_vista_sin_with` `t11_with_de_otra_cosa` |
| T04 y T11 | Preparar la vista y cambiar por ella no reserva; crecer sí, y `no_alloc` lo rechaza | CUMPLE | `t11_vista_sin_reserva` `t04_tabla_que_crece_sin_reservar` |
| T11 y D10 | Un valor de un mapa se mira y se cambia en su sitio, sin copiarlo, y mientras tanto nadie más toca el mapa | CUMPLE | `t11_mapa_en_su_sitio` `t11_mapa_mientras_se_cambia` `t11_mapa_solo_para_leer` |
| D10 y D08 | Un mapa al que llegan claves elegidas para chocar no se hace lento, y sigue en su orden | CUMPLE | `d08_claves_que_chocan` |
| T10 | Regiones por bloque: se leen como una lista, se devuelven enteras y la capacidad agotada se ve | CUMPLE | `t10_region` `t10_region_con_textos` `t10_region_llena` `t10_region_negativa` `t10_regiones_anidadas` |
| T10 | Nada de una región sale de ella: directo, en un campo, un error, una closure, un `value:`, un generador u otra región | CUMPLE | `t10_escape_directo` `t10_escape_a_region_ajena` `t10_escape_en_campo` `t10_escape_en_error` `t10_escape_en_closure` `t10_closure_que_presta` `t10_escape_en_valor` `t10_generador_con_region` `t10_mezclar_regiones` `t10_guardar_la_region` `t10_soltar_la_region` `t10_lista_que_no_es_array` `t10_dos_veces_la_misma` `t10_region_inventada` |
| T10 y P05 | `no_alloc` cuenta las regiones y `no_heap_alloc` no | CUMPLE | `t10_region_sin_monton` `t10_no_alloc_en_region` `t10_abrir_sin_reservar` |
| T03 | Arenas: un identificador viejo o de otra arena no llega a ningún nodo, tampoco al agotar las generaciones | CUMPLE | `t03_arena` `t03_generaciones_agotadas` `t03_fabricar_identificador` `t03_identificador_de_otro_tipo` `t03_copiar_arena` `t03_cambiar_dentro_de_edit` |
| T03 | Clonar una escena: otros identificadores, enlaces rehechos y la correspondencia entre unos y otros | CUMPLE | `t03_clonar_escena` `t03_clonar_con_otra_correspondencia` `t03_clonar_recursos` |
| D09 y T01 | `Shared`: un valor compartido por varias copias que se separa al cambiarlo, siempre a la vista | CUMPLE | `d09_compartir` `d09_cambiar_lo_compartido` `d09_sacar_lo_compartido` `d09_compartir_recurso` `d09_compartir_sin_abrir` |
| T04 y T11 | Preparar algo compartido puede copiar y `no_alloc` lo rechaza; la alternativa sin reserva da la vista o dice que no | CUMPLE | `t04_preparar_en_no_alloc` `t11_editar_si_es_unico` `t11_copiar_durante_la_vista` |
| D09 y T13 | Lista y mapa persistentes, e historial con deshacer, rehacer, ramas y límite de versiones | CUMPLE | `d09_lista_y_mapa_persistentes` `t13_historial` `t13_versiones_al_azar` `t13_historial_de_recursos` `t13_fuera_de_rango` |
| D08 | `dyn Trait` y `dyn (A and B)`: valores y funciones de tipos distintos juntos, sin copiar al prestar y cerrando cada uno lo suyo | CUMPLE | `d08_dyn_capacidades` `d08_dyn_cierre` `d08_dyn_combinado` `d08_dyn_en_genericos` `d08_dyn_funciones` `d08_dyn_iterador` `d08_dyn_lista` `d08_dyn_prestado` `d08_dyn_recursivo` `d08_dyn_resultado` `d08_dyn_trait_generico` |
| D08 | Un `dyn` se pide, no aparece solo, y de él se ve lo que promete el trait y nada más | CUMPLE | `d08_dyn_ampliar` `d08_dyn_campo` `d08_dyn_edit_concreto` `d08_dyn_falta_dyn` `d08_dyn_igualdad` `d08_dyn_mostrar` `d08_dyn_sin_conformidad` `d08_dyn_sin_decirlo` `d08_dyn_volver` |
| D08 | A un `dyn` solo va un trait que se puede usar sin saber el tipo; si no, se dice qué método lo impide | CUMPLE | `d08_dyn_metodo_generico` `d08_dyn_otro_self` `d08_dyn_devuelve_self` `d08_dyn_sin_valor` `d08_dyn_asociado_libre` `d08_dyn_asociado_no_vale` `d08_dyn_comparar` |
| D08 y P02 | Lo guardado en un `dyn` no presta variables ni vive en una región, no se copia sin `Copy` y tiene un tamaño | CUMPLE | `d08_dyn_closure_prestada` `d08_dyn_region` `d08_dyn_infinito` `d08_dyn_copiar` `d08_dyn_entregado` |
| D08, T17 y P05 | Una llamada dinámica hace lo que su trait no promete no hacer, sin mirar qué tipos hay hoy | CUMPLE | `t17_dyn_promesa` `t17_dyn_al_cerrar` `t17_dyn_funcion_incumple` `t17_dyn_sin_promesa` |

Rayos X de costes (P06 y T14): `nexo check --costs` dice dónde puede reservar cada función, por qué camino y con qué
certeza. `pruebas/costes.n` ejecuta los programas del repositorio contando las reservas y comprueba, instrucción a
instrucción, que no hay ninguna donde se dijo que no, que la hay donde se dijo que siempre y que no pasan del máximo dicho.

En JSON, una variante de un enum se llama siempre como en el programa: `@json` cambia solo nombres de campo, que es lo que pide
D03. Para otra forma, el `impl` se escribe a mano, y `nexo check --expand` da el código del que partir.

El SIMD lo pone el compilador de C, que en `Soa` junta varias filas por instrucción cuando el resultado es el mismo. No hay
instrucciones escritas a mano: el contrato pide que se admita, no una forma de escribirlo.

De D09, una `List` tiene siempre un solo dueño: copiarlo lo copia, y cambiarlo nunca reserva por sorpresa. Quien quiere
compartir lo dice con `Shared`, que lleva la cuenta sin atómicos salvo en los programas con varios hilos.

## La capa baja: D16

[F0-D16](../docs/adr/F0-D16-capas-y-bibliotecas.md) pide dos capas: arriba se programa sin pensar en memoria, y abajo, en módulos
marcados con `unsafe mod`, se escriben las colecciones y los asignadores con unas pocas operaciones comprobadas. Todas miran
siempre, también en un ejecutable optimizado, si el sitio existe y si tiene valor.

| Regla | Qué exige | Estado | Programas |
|---|---|---|---|
| D16 R20 y R21 | Un bloque con sitios vacíos: se mete, se lee, se presta, se cambia y se saca de cualquiera; lo que queda se cierra una vez | CUMPLE | `d16_bloque` `d16_bloque_al_azar` `d16_bloque_por_dentro` |
| D16 R20 | Leer un sitio vacío, llenarlo dos veces, salirse o devolver un bloque con valores para el programa y dice dónde | CUMPLE | `d16_fallo_vacio` `d16_fallo_fuera` `d16_fallo_dos_veces` `d16_fallo_sacar_vacio` `d16_fallo_devolver_lleno` `d16_fallo_encoger` `d16_fallo_negativo` `d16_fallo_alineacion` |
| D16 R20 | Un bloque tiene un dueño: no se copia, no se devuelve dos veces, no se fabrica y no se muestra | CUMPLE | `d16_soltar_dos_veces` `d16_copiar_bloque` `d16_fabricar_bloque` `d16_mostrar_bloque` `d16_bloque_constante` `d16_sacar_con_move` `d16_recorrer_bloque` |
| D16 R21 y P03 | Mientras se mira lo que guarda un sitio, nadie saca, cambia ni muda el bloque | CUMPLE | `d16_sacar_lo_prestado` `d16_crecer_lo_recorrido` `d16_dos_sitios_prestados` |
| D16 R08 | La memoria sin iniciar solo se maneja en un `unsafe mod` | CUMPLE | `d16_pedir_sin_unsafe` `d16_mirar_sin_unsafe` `d16_asignador_sin_unsafe` `d16_funcion_como_valor` |
| D16 C03 | Tamaño y alineación de cualquier tipo, y dónde empieza cada campo de un struct | CUMPLE | `d16_tamano_y_alineacion` `d16_donde_empieza_un_campo` `d16_campo_que_no_hay` |
| D16 R21 y D13 §6 | Un bloque, y la colección hecha con él, tienen prestado lo que miran sus valores, igual que `List` | CUMPLE | `d16_bloque_que_presta` `d16_bloque_y_lo_que_mira` `d16_lista_propia_sobrevive` `d16_lista_propia_cambiar` `d16_lista_propia_sacar` `d16_asignador_que_guarda` |
| D16 M09 | Asignadores: el del sistema, uno con tope, uno compartido y los que escriba el programa. Un bloque vuelve a quien lo dio | CUMPLE | `d16_asignador_propio` `d16_tope_compartido` `d16_fallo_otro_asignador` |
| D16 C04 y P05 | Quedarse sin memoria es un error que se puede tratar, y pedirla cuenta para `no_alloc` | CUMPLE | `d16_fallo_sin_memoria` `d16_reservar_en_no_alloc` |
| D16 C05 y R06 | Varios sitios seguidos se miran y se cambian como un `Slice`, sin copiar. Si uno está vacío, el programa para | CUMPLE | `d16_vista_de_sitios` `d16_fallo_vista_con_hueco` `d16_bloque_como_vista` `d16_sacar_de_la_vista` |
| D16 C05 | Un bloque con varios dueños: lo miran varios a la vez, lo cambia uno solo, y usarlo cuando ya no está para el programa | CUMPLE | `d16_varios_duenos` `d16_fallo_dos_duenos` `d16_fallo_cambiar_lo_mirado` `d16_adoptar_sin_unsafe` `d16_bloque_a_otro_hilo` |
| D16 C07 | Enteros atómicos de 32 y 64 bits, sueltos o en un bloque: entre varios hilos no se pierde ningún cambio, y desbordarse para el programa | CUMPLE | `d16_atomicos` `d16_fallo_atomico_desborda` `d16_atomico_de_texto` `d16_mutex_constante` |
| D16 R06 | Una lista que crece escrita solo en Nexo, también de recursos | CUMPLE | `d16_lista_propia` |
| D16 R09 | Los datos de una variante pueden llevar nombre, todos o ninguno: se dan por su sitio o con etiquetas. El de `Some`, `Ok` y `Err` es `v`. En un patrón van por su sitio | CUMPLE | `d16_variante_con_nombres` `d16_variante_a_medias` `d16_variante_nombre_tarde` `d16_variante_nombre_repetido` `d16_variante_sin_nombre_con_etiqueta` `d16_variante_etiqueta_desconocida` `d16_variante_dato_dos_veces` `d16_variante_falta_un_dato` `d16_variante_patron_con_nombre` `d16_some_con_otra_etiqueta` |
| D16 R09 y R12 | `@storage`: una colección propia dice cómo se copia y se suelta. Solo en un `unsafe mod`, y solo con elementos de un tipo y números | CUMPLE | `d16_copia_propia` `d16_storage_sin_unsafe` `d16_storage_a_medias` `d16_storage_en_enum` `d16_storage_con_otra_cosa` `d16_storage_y_resource` `d16_storage_constante` `d16_storage_copia_presta` `d16_storage_copia_que_mira` |
| D16 R12 y R14 | Se copia si se copia lo que guarda, también dentro de otros tipos, en un `dyn`, en una closure y entre hilos; una copia puede compartir la memoria hasta que alguien la cambia | CUMPLE | `d16_copia_entre_hilos` `d16_copiar_coleccion_de_recursos` |
| D16 R13 y P05 | Las funciones que copian y sueltan tienen justo su firma y no hacen nada que no se vea; lo que reserva una copia se cuenta donde se copia | CUMPLE | `d16_storage_firma` `d16_storage_pide_de_mas` `d16_storage_copia_que_escribe` `d16_storage_soltar_que_escribe` `d16_storage_se_copia_a_si_mismo` `d16_storage_en_no_alloc` |

El catálogo cerrado de D16 §4, medido el 24 de diciembre. «Antes» es la 0.7:

| Hoja | Qué es | Antes | Ahora |
|---|---|---|---|
| C01 | Enteros que avisan, dan la vuelta o topan; bits y desplazamientos | Estaba | Igual: `a.TryAdd(b)`, `a.BitAnd(b)`… |
| C02 | Decimales y conversiones | Estaba | Igual |
| C03 `LayoutOf` | Tamaño, alineación y dónde empieza cada campo | Nada | `mem.SizeOf<T>()`, `mem.AlignOf<T>()` y `mem.OffsetOf<T>("campo")` |
| C04 `Alloc` `Free` | Pedir y devolver memoria alineada | Nada | `mem.Allocate`, `TryAllocate`, `TryResize` y `Free`, con `malloc` |
| C05 `RawCapacity` `RawInit` `RawTake` `RawIsLive` | Un bloque sitio a sitio | Nada | `mem.Capacity`, `Init`, `Take` e `IsLive` |
| C05 `RawBorrow` `RawOffset` | Prestar un sitio, o varios seguidos | Nada | `bloque[i]`, `edit bloque[i]`, y un `Slice` con `bloque[a..<b]` |
| C05 `RawDisown` `RawAdopt` | Un bloque con varios dueños | Nada | `mem.Disown` y `mem.Adopt`; mientras, `View` y `Edit` |
| C06 | Sin operaciones en D16 | | |
| C07 | Enteros atómicos | Nada | `atomic.New(0)`, con `Load`, `Store`, `Cas`, `FetchAdd` y `FetchSub`; en un sitio de un bloque, `mem.AtomicLoad` y las demás, y `mem.AtomicFence` |
| C08 `ForeignCall` | Llamar a C | Estaba, con `unsafe mod` y `@extern` | Igual |
| C09 `SystemCall` | Llamar al sistema: archivos, reloj, red | Funciones en C | Igual |
| C10 `Abort` | Acabar el programa | `Fail` | Igual |

La lista del ejemplo frente a `List`, en milésimas de segundo, la vuelta más rápida de unas cincuenta. En Linux con clang y en el PC del
propietario con Visual Studio (`ejemplos/lista/medir.n`):

| | Linux, `List` | Linux, propia | PC, `List` | PC, propia |
|---|---|---|---|---|
| Añadir 5 millones de enteros | 11,0 | 12,8 | 16,0 | 20,8 |
| Sumarlos en orden, diez veces | 41,4 | 41,1 | 37,4 | 37,4 |
| Sumarlos salteado | 56,6 | 59,7 | 66,3 | 69,6 |
| Cambiarlos todos | 4,9 | 3,4 | 4,5 | 5,0 |
| Copiar la lista entera, dos veces | 25,4 | 47,8 | 13,2 | 20,9 |
| Quitarlos del final | 3,7 | 4,0 | 3,4 | 7,5 |
| Un millón de textos: añadir, mirar y cerrar | 8,5 | 8,1 | 10,1 | 11,6 |
| Un millón de recursos: añadir y cerrar | 4,3 | 3,7 | 9,1 | 12,1 |

Leer cuesta lo mismo. Copiar, entre un 60 y un 90 % más, porque `List` copia los números de un golpe y la propia, uno a uno. En el PC,
además, añadir cuesta un 30 % más y quitar del final, el doble. Y en `nexo run`, añadir tarda cinco veces más, copiar diez y quitar tres,
porque allí la de siempre la hace el runtime y la propia se interpreta. Eso se midió con la 0.9 y el `nexo run` de Rust. Con el compilador ya en Nexo
toca volver a medirlo: es la pieza siguiente del plan.

D16 pide que `Alloc` tome la memoria directamente del sistema, con páginas de guarda alrededor. Se queda en `malloc` a propósito: cada
acceso ya se comprueba, así que las guardas no atraparían nada que no se vea antes, y pedir páginas enteras haría más lento y más
grande cada bloque pequeño. Tendrá sentido el día que un ejecutable no lleve la biblioteca de C.

Sobran respecto a D16, y se añadieron por velocidad: `mem.Filled` (cuántos sitios llenos hay seguidos), `TryResize` (crecer sin
mudar los valores uno a uno) y `Mark`/`Source` (de quién es un bloque).

No están `unsafe fn` ni los bloques `unsafe { }` de R08: el propietario decidió el 23 de diciembre que baste con `unsafe mod`. Por eso
las funciones de `@storage`, que él aprobó el 24, son funciones normales de ese módulo. En lo demás son como en D16, con tres
diferencias, las tres más estrictas:

- La que copia tampoco puede bloquear (R13 lo admite). Una función genérica que promete `no_block` y copia un `T` no sabría que lo hace.
- La que suelta, si `T` se copia, solo puede soltar: ni reservar, ni leer, ni escribir. El lenguaje cuenta con que cerrar algo que
  se copia no hace nada.
- Lo que hacen las dos se mira cada vez que se usan con un tipo, no al escribirlas.

### Qué textos comparten memoria

P04 y P06: dónde vive un texto no cambia lo que hace el programa. Solo lo dice `test.StorageOf`, para las pruebas: qué búfer tiene, cuánto ocupa y si alguien lo
retiene aún (`t21_donde_esta_un_texto`). Un programa que no la usa no lleva nada de eso. Lo que se promete, para poder guardar trozos sin guardar lo grande, está en la guía («Memoria», en los textos) y lo comprueba por dentro `TestLosTextosCompartenLoQueDiceLaGuia`, en
`pruebas/ordenes.n`:

- Un trozo de más de 23 bytes, de `SliceBytes`, `Trim`, `Split`, `Lines`, `Words` y demás, mantiene viva la memoria del texto entero.
- Uno de 23 o menos va dentro de su valor y no mantiene nada.
- `Compact()` da un texto cuya memoria no pasa del doble de sus bytes y 64. Si ya era así, es la misma.
- `Replace` acaba con `Compact`, y `Repeat` y un cambio de mayúsculas tienen la suya.

Desde la 0.10 vale también para `nexo run`, que guarda los textos igual que un ejecutable.

## F5: concurrencia

Tareas, canales, actores, servidor y reparto entre hilos.

| Regla | Qué exige | Estado | Programas |
|---|---|---|---|
| D12 | Una función `async` se prepara sin empezar, se espera una vez y conserva sus variables al parar | CUMPLE | `d12_sin_empezar` `d12_await_en_cadena` `d12_copiar_futuro` `d12_esperar_dos_veces` `d12_esperar_sin_entregar` `d12_trabajo_olvidado` |
| D11 y D12 | Una closure `async` se entrega al llamarla y lo que capturó pasa a su trabajo: sin llamar, sin empezar, con error o cancelada, se cierra una vez | CUMPLE | `d11_closure_async` `d11_closure_async_en_tareas` `d11_llamar_dos_veces` `d11_llamar_sin_move` `d12_closure_async_contrato` |
| D11 | `CallOnce`: una closure que entrega lo suyo vale para una llamada, y no donde se piden más | CUMPLE | `d11_closure_de_un_uso` `d11_una_sola_vez_en_generico` `d11_un_uso_donde_se_pide_mas` `d11_async_donde_se_pide_mas` |
| D11 | De una función recibida cuenta lo que promete su cota; de una closure escrita al llamar a otra genérica, lo que hace | CUMPLE | `d11_closure_en_una_generica` `d11_closure_que_reserva` `d11_closure_que_escribe` `d11_una_de_dos_closures` `d11_closure_y_una_recibida` `d11_copiar_lo_que_lleva` |
| D11 | Una función recibida también dice de quién es lo que da o guarda | CUMPLE | `d11_closure_dice_menos` `d11_cota_no_lo_dice` `d11_cota_que_guarda` `d11_from_en_cota` `d11_retains_en_cota` `d11_retains_no_se_publica` |
| D12 y P03 | Lo que un trabajo tiene prestado sigue prestado aunque cambie de variable, venga de una closure o de una función guardada | CUMPLE | `d12_closure_async_presta` `d12_closure_async_escapa` `d12_closure_async_en_region` `d12_trabajo_de_otro_nombre` `d12_closure_entregada_a_tarea` `d12_async_como_valor` |
| D08 y D12 | Métodos `async` en un `dyn`: hacen lo que promete su trait, y el trabajo lo tiene prestado | CUMPLE | `d12_dyn_async` `d12_dyn_async_sin_promesa` `d12_dyn_async_presta` `d12_dyn_async_de_paso` |
| D12 | `await` y `yield`, solo donde toca | CUMPLE | `d12_await_fuera` `d12_generador_async` `d12_yield_en_async` `d12_yield_en_closure` |
| D12 | Un trabajo no dura más que lo que usa, tampoco escondido en un error | CUMPLE | `d12_futuro_que_escapa` `d12_futuro_que_escapa_en_error` `d12_futuro_de_temporal` |
| D12 | Un trabajo se devuelve, se guarda y da algo prestado, y no dura más que lo que usa | CUMPLE | `d12_devolver_trabajo_de_otro` `d12_devolver_trabajo_local` `d12_devolver_trabajo_sin_from` `d12_esperar_con_uno_abierto` `d12_from_devolver_trabajo` `d12_from_incompleto` `d12_publica_sin_result_from` `d12_result_from` `d12_resultado_escapa` `d12_tarea_usa_lo_del_bloque` `d12_trabajo_escapa_en_option` `d12_trabajo_guarda` `d12_trabajos_guardados` |
| D12 y P05 | Contrato por operación: `create`, `resume`, `cancel` y `drop`, y `no_suspend` | CUMPLE | `d12_contrato_async` `d12_await_sin_suspender` `d12_lanzar_sin_suspender` `d12_falta_resume` `d12_impl_suspendsafe` |
| D12 §4, D11 §5.3 y D15 §3.5 | `(Future<T> with { … })`: un trabajo que se recibe, se guarda o lo da una función recibida dice qué promete en sus cuatro operaciones, y quien lo usa promete contando con eso | CUMPLE | `d12_trabajo_con_contrato` `d12_trabajo_de_funcion_recibida` `d12_trabajo_no_lo_pide` |
| D12 §4 y D11 §5.3 | Solo vale el trabajo que lo cumple, en cada operación: uno conocido, el de un trait, el de una función que se entrega u otro con contrato. De uno sin contrato no se supone nada | CUMPLE | `d12_trabajo_que_escribe` `d12_trabajo_que_cierra` `d12_trabajo_promete_menos` `d12_trabajo_sin_contrato_a_otro` `d12_trabajo_que_reserva_su_marco` `d12_funcion_que_da_otro_trabajo` `d12_trabajo_de_trait_sin_promesa` |
| D12 §4 y D15 §3.5 | Sin contrato, `Future<T>` solo vale en lo privado. En algo público, guardado, o en lo que da una función recibida, falta el contrato, y siempre con las cuatro operaciones | CUMPLE | `d12_futuro_sin_contrato` `d12_futuro_publico_sin_contrato` `d12_futuro_de_funcion_sin_contrato` `d12_futuro_a_medias` `d12_futuro_en_corto` `d12_futuro_con_call` |
| D12 §5, A37 y EX06 | Preparar una función `async` no reserva: su marco va dentro de quien la espera o la suelta. Reserva quien se lo lleva a otro sitio, y `create(no_alloc)` o `no_alloc` lo rechazan | CUMPLE | `ex06_descartar` `d12_create_no_alloc` `d12_marco_fuera` `d12_create_devuelve` `d12_create_se_guarda` `d12_create_recursiva` `d12_create_en_bucle` `d12_create_grande` `d12_create_dyn` `d12_create_sin_promesa_del_trait` |
| D12 §9 y A10 | Lo que un cuerpo abre para cambiarlo (una vista, un `with`, un `Mutex`, una closure con `edit`) se cierra antes de un `await`. Lo que un trabajo recibe con `edit` es solo suyo hasta que acaba, se cancela o se suelta, y si es una tarea, hasta el final de su región | CUMPLE | `d12_edit_entre_esperas` `d12_edit_mientras_espera` `d12_edit_leer_mientras` `d12_edit_dos_trabajos` `d12_closure_abierta_al_esperar` `t18_edit_a_dos_hilos` `t18_edit_tras_esperar_la_tarea` |
| D12 y T10 | Las tareas de una región avanzan por turnos y se reúnen al salir, por cualquier camino; ninguna escapa | CUMPLE | `d12_tareas_a_la_vez` `d12_salir_cancela` `d12_soltar_tarea` `t10_tarea_que_escapa` `t10_tarea_de_temporal` `t10_tarea_de_lo_que_acaba_antes` |
| D12 y T08 | Cancelar se atiende al parar, cierra una vez y en orden inverso, y no se confunde con un error | CUMPLE | `d12_cancelar` `d12_tiempo_limite` `d12_cancelar_en_otra_region` `d12_pregunta_sobre_tarea` |
| T16 | Cancelar en cada parada posible, una por una, y cuatro mil tareas con canales y cancelaciones al azar: todo se cierra una vez y las cuentas cuadran | CUMPLE | `t16_cancelar_en_cada_parada` |
| T06 | El mismo estado mutable no llega a dos tareas, tampoco por una captura indirecta | CUMPLE | `t06_prestar_a_tareas` `t06_dos_tareas_cambian_lo_mismo` `t06_dos_capturas_cambian_lo_mismo` `t06_captura_indirecta` |
| T06 | Compartir es explícito: `Mutex`, que no queda abierto al esperar | CUMPLE | `t06_mutex` `t06_mutex_abierto_dos_veces` `t06_guarda_abierta_al_esperar` `d12_guarda_abierta_al_entregar` |
| D09 y T18 | Datos publicados entre hilos: grafos con partes compartidas, versiones y textos que varios leen, copian, cambian y sueltan a la vez | CUMPLE | `t18_publicar` `d09_compartir_en_generador` |
| T13 | Quien lee una versión ve un estado entero mientras otros hilos escriben, y las versiones viejas no cambian | CUMPLE | `t13_instantaneas_entre_hilos` |
| T06 y T18 | Canales, `Mutex`, cancelación y regiones anidadas entre hilos; si nadie puede seguir o algo falla en otro hilo, se dice | CUMPLE | `t18_entre_hilos` `t18_texto_a_la_vez` `t18_nadie_despierta` `t18_fallo_en_otro_hilo` `t18_red_y_calculo` |
| T18 y D12 §9 | Tareas de varios hilos cambian lo que les prestan, también canceladas a medias, y listas distintas de una misma región crecen a la vez sin pisarse | CUMPLE | `t18_edit_y_cancelar` `t18_listas_de_una_region` |
| D09 y T18 | A otro hilo no va lo que es de este: librerías de C, tareas, un `Future` o un `dyn` que no se sabe qué lleva; tampoco dentro de otro valor | CUMPLE | `t18_libreria_de_c_a_otro_hilo` `t18_tarea_de_otra_region` `t18_futuro_a_otro_hilo` `t18_dyn_a_otro_hilo` `t18_generico_a_otro_hilo` `t18_capturar_para_otro_hilo` |
| F5 y T24 | Un registro que usan muchas tareas, en uno o en varios hilos: ninguna línea se pierde sin contarla ni se mezcla | CUMPLE | `t18_registro` |
| F5 | Canales con sitio limitado: esperar si están llenos, cerrar y cancelar a quien espera | CUMPLE | `d12_canal` `d12_canal_y_cancelacion` |
| F5 | Actores | CUMPLE | `d12_actor` |
| F5 | El reparto dice si nadie puede seguir, y se puede abrir otro dentro | CUMPLE | `d12_nadie_despierta` `d12_run_dentro` |
| EX02 | El servidor de salud, con cierre pedido por el programa | CUMPLE | `ex02_servidor_de_salud` |
| T24 | HTTP mal formado y tamaños que no cuadran | CUMPLE | `t24_http_mal_escrito` |
| T24 | Límites de cabecera, cuerpo, conexiones y tiempo; varias peticiones por conexión, enteras o partidas | CUMPLE | `t24_http_tiempos` `t24_http_conexion` |
| §6.7 y T24 | Cuerpos por partes en los dos lados, con espera a quien va despacio, y respuesta parcial que se nota | CUMPLE | `t24_http_por_partes` `t24_http_partes_mal` |
| §6.7 y T24 | El cliente usa la misma conexión para lo siguiente, con límites de cuántas guarda y cuánto tiempo; nunca una que traiga algo de otra petición, y solo repite lo que se puede repetir | CUMPLE | `t24_http_cliente` |
| §6.7 | Rutas con huecos | CUMPLE | `t24_http_rutas` |
| §6.7 y T24 | HTTPS en los dos lados, con el cifrado del sistema: enteras, por partes y seguidas, con cadena de certificados y claves en cada formato | CUMPLE | `t24_https` |
| §6.7 y T24 | El certificado y el nombre se comprueban siempre: caducado, de otro equipo, de autoridad desconocida o firmado por él mismo; y se nota si cortan, no cifran o no contestan | CUMPLE | `t24_https_rechazos` |
| §6.7 y T24 | Un certificado o una clave que no valen se dicen al preparar el servidor | CUMPLE | `t24_certificados` |
| F5 y T24 | Varias peticiones a la vez y cierre ordenado con peticiones en curso | CUMPLE | `t24_http_a_la_vez` `t24_http_cierre` |

El programa oficial de EX02 tal cual, con su puerto fijo, lo prueba `pruebas/red.n` cambiando solo el número, y también que se
cierre con Ctrl+C y con la señal de terminar.

Medido en Linux con `medidas/http_servidor.n` y su cliente en la misma máquina, unas 80.000 peticiones por
segundo con 50 conexiones y 30.000 con 1.500, y 12 MB de memoria.

Los programas de tareas se han pasado además con todas sus regiones en varios hilos y con ThreadSanitizer y AddressSanitizer:
ni una carrera ni una fuga. Contar primos con 4 procesadores tarda 3,3 veces menos que con uno.

De D09 se toma el camino más simple de los que admite: en un programa que reparte entre hilos todas las cuentas son atómicas, y
en los demás, ninguna. Así una cuenta nunca se toca de las dos formas, y publicar no copia nada. Lo que cuesta está medido arriba, en F2.
Una `List` se copia al dárselo a una tarea, o se presta, o se entrega con `move`, que no copia.

Donde esto se aparta de D12:

- Una función `async` admite parámetros `edit`. La regla inicial de D12 §9 no dejaba pasar por un `await` ningún préstamo para cambiar, y
  **el propietario la enmendó el 24 de diciembre** para este caso. Lo que pide esa regla es que nadie más pueda tocar lo prestado mientras
  el trabajo está parado, y eso se comprueba: el préstamo es del trabajo, no del cuerpo que lo lanza, y hasta que acaba o se suelta no se
  puede leer, cambiar, mover ni prestar otra vez lo que tiene. Si es una tarea, tampoco después de esperarla: hasta el final de la región,
  que no se deja sin que todas hayan soltado lo suyo, en el hilo que sea. Lo prestado tampoco se mueve de sitio, porque el marco de quien
  lanza se queda donde empezó. Cumplirla a la letra sería pasar cada conexión con `move` y recibirla de vuelta en cada lectura, en
  `std.net`, `std.http` y cualquier método `async` que cambie lo suyo. Lo que abre el propio cuerpo sí se rechaza, como dice D12.
- `Drop` y soltar un `TaskHandle` se cumplen sin esperar: la tarea acaba en su siguiente turno o al salir de la región.

### Las tres aplicaciones con que se cierra F5 (§7.3)

Son programas enteros, no reglas sueltas, y por eso no están en la tabla. Cada una tiene en `ejemplos/validacion` la versión
sencilla y la del cambio que pide el plan. `pruebas/aplicaciones.n` las corre en los dos motores, y las tres llevan sus `nexo test`.

| Aplicación | Éxito, error, sobrecarga y cierre | Cuerpo lógico único |
|---|---|---|
| `envios`, una orden | Informe; líneas malas contadas por motivo; líneas enormes; disco lleno | Las reglas, con los campos en una lista o en una región |
| `almacen`, un servidor | Venta; rechazo; «vuelve luego»; cierre con ventas en curso sin dejar nada apartado | Las reglas, con un mapa normal o uno persistente |
| `tela`, una simulación | Cuadros; datos imposibles; quien dibuja va despacio; quien dibuja falla | El paso, por filas o por columnas, `no_alloc` |

El error de coordinación sembrado se repite veinte de veinte. Tiempos, memoria retenida y latencia de soltar, en
[medidas/aplicaciones.md](medidas/aplicaciones.md). Los estudios con personas del §7 no se han hecho.

Lo cifrado se ha probado además entre los dos motores y con OpenSSL y curl al otro lado, con TLS 1.2 y 1.3 y con cambio de claves a
mitad, y con AddressSanitizer. TLS 1.1 se rechaza. §6.7 pide un proveedor mantenido y sin criptografía propia: es el del
sistema. [F0-D16](../docs/adr/F0-D16-capas-y-bibliotecas.md) §12 propone, sin aprobar, que esté escrito en Nexo; no existe ninguno, y
escribirlo ahora sería justo la criptografía improvisada que los dos documentos prohíben. No se mira si un certificado está
revocado.

## En qué se confía sin comprobarlo

[F0 §9.3](../docs/F0_ACUERDOS.md) pide bibliotecas íntegramente en Nexo, y [D16](../docs/adr/F0-D16-capas-y-bibliotecas.md) (R03, M10 y M11) deja fuera
solo las hojas del procesador y las llamadas al sistema. Lo que no es Nexo se cree, y R15 pide tenerlo contado. Lo cuenta el compilador, con lo que
ya ha comprobado y no buscando `unsafe` en el texto:

- `nexo check --trust programa.n` dice en qué confía un programa: sus módulos `unsafe mod` y los de sus paquetes, función por función, con quién las
  llama y a cuáles llegan ellas; sus librerías de C, con el contrato que se les cree; y qué usa de la biblioteca que no es Nexo.
- Con `--json`, lo mismo para otro programa: de cada función, su sitio, su firma, sus efectos, sus promesas, `reaches` y `used_by`; de cada paquete,
  su versión y la suma de su contenido.
- Las tablas de aquí abajo son las de la biblioteca entera. Las escribe el compilador, y `pruebas/confianza.n` falla si no coinciden. Se
  vuelven a escribir con `nexo interno inventario`.

De lo que pide R15 no salen la evidencia ni el responsable de cada una: eso lo dice una persona. Y la base de todas, que es el compilador, el runtime y
el compilador de C, no se cuenta función por función.

El cifrado no se escribe en Nexo: el roadmap (§6.7) prohíbe la criptografía improvisada, y D16 §12, que lo propone, está sin aprobar y
pide algo mantenido y auditado que no existe. La 0.7 tenía 127 funciones externas distintas, en 158 declaraciones.

<!-- inventario: lo escribe el compilador -->
Hay 290 funciones externas distintas, en 317 declaraciones.

| Clase | Cuántas | Qué son |
|---|---|---|
| Memoria | 176 | Tocan por dentro un valor o una tarea. No hacen cuentas |
| Estado | 37 | Guardan algo que dura más que quien lo apunta |
| Sistema | 74 | Una llamada al sistema, y se quedan |
| Cifrado | 3 | Las del sistema |

| Función | Módulos | Clase | Qué puede hacer | Por qué |
|---|---|---|---|---|
| `arena_tag` | alloc, arena | Memoria | nada más | Suma uno a un número que comparten todos los hilos |
| `atomic_add` | atomic, mem | Memoria | nada más | Suma a un entero que comparten varios hilos: hoja C07 |
| `atomic_cas` | atomic, mem | Memoria | nada más | Cambia un entero que comparten varios hilos, si no ha cambiado: hoja C07 |
| `atomic_fence` | mem | Memoria | nada más | Ordena lo escrito antes y después: hoja C07 |
| `atomic_load` | atomic, mem | Memoria | nada más | Lee un entero que comparten varios hilos: hoja C07 de D16 |
| `atomic_store` | atomic, mem | Memoria | nada más | Escribe un entero que comparten varios hilos: hoja C07 |
| `atomic_sub` | atomic, mem | Memoria | nada más | Resta a un entero que comparten varios hilos: hoja C07 |
| `bytes_append` | prelude | Memoria | reserva memoria | Copia de una vez un trozo de un texto al final de una lista de bytes, que crece si hace falta |
| `f32_bits` | math | Memoria | nada más | Los bits de un F32: hoja `ScalarBits` de D16 |
| `f32_of_bits` | math | Memoria | nada más | El F32 que tiene esos bits: hoja `ScalarBits` de D16 |
| `f64_bits` | prelude | Memoria | nada más | Los bits de un decimal: hoja `ScalarBits` de D16 |
| `f64_of_bits` | prelude | Memoria | nada más | El decimal que tiene esos bits: hoja `ScalarBits` de D16 |
| `float_unsign` | math | Memoria | nada más | Apaga el bit del signo de un F64 o un F32 |
| `hash_veil` | prelude | Memoria | nada más | El hash de una clave, empezando por un número que solo conoce este proceso |
| `hash_veils` | prelude | Memoria | nada más | ¿Se puede esconder el hash de las claves? Al compilar, no |
| `int_is` | prelude | Memoria | nada más | ¿Es un tipo entero que cabe en I64? Se sabe al compilar |
| `int_put` | prelude | Memoria | nada más | Pone un I64 en un sitio de un tipo entero: es una conversión |
| `int_rank` | prelude | Memoria | nada más | Lee como I64 un valor de un tipo entero: es una conversión |
| `list_append` | prelude | Memoria | reserva memoria | Copia de una vez al final de una lista lo que mira una vista, con el sitio justo |
| `list_room` | prelude, table | Memoria | reserva memoria | Guarda sitio de una vez para lo que se vaya a añadir a una lista |
| `math_sqrt` | math | Memoria | nada más | Una instrucción del procesador: hoja `FloatOp` de D16. Las demás de `std.math` ya son Nexo |
| `mem_adopt` | mem | Memoria | nada más | Vuelve a dar un solo dueño a un bloque que tenía varios |
| `mem_age` | mem | Memoria | nada más | La edad de la entrada de un bloque de varios dueños, para notar un nombre caducado |
| `mem_align` | mem | Memoria | nada más | La alineación de un tipo: hoja C03 |
| `mem_capacity` | mem, prelude | Memoria | nada más | Lee para cuántos valores tiene sitio un bloque o una lista |
| `mem_disown` | mem | Memoria | reserva memoria | Pasa un bloque a tener varios dueños: guarda su entrada en una tabla |
| `mem_filled` | mem | Memoria | nada más | Cuántos sitios seguidos del bloque tienen valor |
| `mem_free` | mem | Memoria | nada más | Devuelve la memoria: hoja C04 |
| `mem_init` | mem | Memoria | nada más | Mete un valor en un sitio: hoja C05 |
| `mem_is_live` | mem | Memoria | nada más | Lee si un sitio tiene valor: hoja C05 |
| `mem_look` | mem | Memoria | nada más | Presta para mirar un bloque de varios dueños |
| `mem_looked` | mem | Memoria | nada más | Devuelve el bloque que se prestó para mirar |
| `mem_mark` | mem | Memoria | nada más | Apunta en el bloque quién lo dio |
| `mem_none` | mem | Memoria | nada más | Un bloque de memoria sin sitios |
| `mem_offset` | mem | Memoria | nada más | Dónde empieza un campo: hoja C03 |
| `mem_open` | mem | Memoria | nada más | Presta para cambiarlo un bloque de varios dueños |
| `mem_opened` | mem | Memoria | nada más | Devuelve el bloque que se prestó para cambiarlo |
| `mem_reserve` | mem | Memoria | reserva memoria | Pide memoria: hoja C04 de D16 |
| `mem_resize` | mem | Memoria | reserva memoria | Amplía o reduce un bloque: hoja C04 |
| `mem_size` | mem | Memoria | nada más | Lo que ocupa un tipo: hoja C03 |
| `mem_source` | mem | Memoria | nada más | Lee quién dio el bloque |
| `mem_span` | prelude | Memoria | nada más | Mira que unos sitios seguidos de un bloque tengan valor, antes de prestarlos como un `Slice` |
| `mem_take` | mem | Memoria | nada más | Saca el valor de un sitio: hoja C05 |
| `mem_try_room` | prelude, table | Memoria | reserva memoria | Amplía el sitio de una lista, o la deja como estaba y lo dice si no queda memoria |
| `region_array` | memory | Memoria | ocupa sitio en una región | Una lista dentro de una región |
| `region_left` | memory | Memoria | nada más | Lee los bytes libres de la región |
| `region_room` | memory | Memoria | ocupa sitio en una región | Reserva dentro de la región |
| `shared_alone` | shared | Memoria | nada más | Lee cuántos tienen el valor compartido |
| `spot_add` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_add_text` | raw | Memoria | nada más | Texto por su dirección, para el runtime |
| `spot_alone` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_args` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_at` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_call` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_carried` | raw | Memoria | reserva memoria | Da un archivo de los que el compilador lleva dentro |
| `spot_coming` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_commit` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_compare` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_copy` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_cut` | raw | Memoria | nada más | Atiende a Ctrl+C en la consola interactiva, para el compilador |
| `spot_cut_short` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_deal` | raw | Memoria | nada más | Dónde está el reparto de tareas de este hilo |
| `spot_down` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_drop_text` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_drop_work` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_enter` | raw | Memoria | nada más | Cambia la carpeta en que corre el compilador |
| `spot_exits` | raw | Memoria | nada más | Los errores de `cli.Exit` (`rt/exits.n`) |
| `spot_fail` | raw | Memoria | nada más | Para el programa, desde el runtime |
| `spot_fallen` | raw | Memoria | reserva memoria | Para los hilos de una entrada de la consola que ha fallado, para el compilador |
| `spot_fell` | raw | Memoria | nada más | Para los hilos de una entrada de la consola que ha fallado, para el compilador |
| `spot_find` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_flush` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_free` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_free_cards` | raw | Memoria | nada más | Las fichas de los bloques sin dueño (`rt/blocks.n`) |
| `spot_get_f32` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_f64` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_i16` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_i32` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_i64` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_i8` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_u16` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_u32` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_u64` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_get_u8` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_give_note` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_go` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_grow` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_halt` | raw | Memoria | nada más | Para los hilos de una entrada de la consola que ha fallado, para el compilador |
| `spot_heap_mine` | raw | Memoria | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_heap_slab` | raw | Memoria | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_heap_span` | raw | Memoria | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_held` | raw | Memoria | nada más | La memoria que ocupa un proceso, para el compilador |
| `spot_hold` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_hold_text` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_homes` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`): dónde está lo de todos los hilos |
| `spot_host` | raw | Memoria | nada más | En qué sistema y procesador corre el compilador |
| `spot_input` | raw | Memoria | nada más | Lo leído de la consola (`rt/input.n`) |
| `spot_lasting` | raw | Memoria | nada más | Memoria que se queda, para el runtime |
| `spot_late` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_leave` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_left` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_mark` | raw | Memoria | nada más | La fecha de un archivo, los permisos de una carpeta, o si es de solo lectura o un enlace, para el compilador |
| `spot_move_on` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_nap` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_new` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_offline` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_out` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_out_lost` | raw | Memoria | nada más | Lo leído de la consola (`rt/input.n`) |
| `spot_part` | raw | Memoria | nada más | Cuenta lo que tarda cada parte de una compilación, para el compilador |
| `spot_place` | raw | Memoria | nada más | Pone un archivo en el sitio de otro, para el compilador |
| `spot_put_f32` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_f64` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_i16` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_i32` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_i64` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_i8` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_text` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_u16` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_u32` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_u64` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_put_u8` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_quit` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_read` | raw | Memoria | reserva memoria | Memoria por su dirección |
| `spot_reserve` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_ring` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_said` | raw | Memoria | reserva memoria | Lo de fuera por su número, para el intérprete |
| `spot_same_text` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_seat` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_see` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_seek` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_share` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_show` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_shut` | raw | Memoria | nada más | Cierra lo que dejó abierto una entrada de la consola que falló, para el compilador |
| `spot_sit` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_spare` | raw | Memoria | nada más | Apunta un recurso que sigue abierto al fallar una entrada de la consola, para el compilador |
| `spot_speak` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_spent` | raw | Memoria | nada más | Cuenta lo que tarda cada parte de una compilación, para el compilador |
| `spot_stand_still` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_stop` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_stopping` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_swap` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_take_note` | raw | Memoria | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_text` | raw | Memoria | reserva memoria | Memoria por su dirección, para el intérprete |
| `spot_text_data` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_text_len` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `spot_try` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_try_grow` | raw | Memoria | nada más | Amplía un trozo de memoria, o da 0 si no hay más |
| `spot_try_new` | raw | Memoria | nada más | Pide memoria, o da 0 si no hay |
| `spot_try_zero` | raw | Memoria | nada más | Pide memoria puesta a cero, o da 0 si no hay |
| `spot_unlast` | raw | Memoria | nada más | Memoria que se queda, para el runtime |
| `spot_unreserve` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_unshare` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_unused` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_up` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_veil` | raw | Memoria | nada más | Memoria por su dirección |
| `spot_work` | raw | Memoria | nada más | Lo de fuera por su número, para el intérprete |
| `spot_zero` | raw | Memoria | nada más | Memoria por su dirección, para el intérprete |
| `task_advance` | task | Memoria | reserva memoria, entra o sale del programa, puede esperar, se para a mitad | Avanza una función `async`: es del lenguaje |
| `task_fetch` | task | Memoria | nada más | Saca el trabajo que guardó una tarea |
| `task_finish` | task | Memoria | nada más | Saca el resultado de un trabajo que acabó: es del lenguaje |
| `task_keep` | raw, task | Memoria | nada más | Guarda un trabajo sin saber de qué tipo es |
| `task_pause` | http, net, task | Memoria | se para a mitad | Donde se para: es del lenguaje |
| `text_add_bytes` | prelude | Memoria | reserva memoria | Copia un trozo de una lista al final de un texto, y mira que sea UTF-8 mientras lee |
| `text_append` | prelude | Memoria | reserva memoria | Escribe detrás del texto. En un ejecutable de un solo hilo, en el sitio que le sobra a su memoria, aunque la comparta con otros textos: ellos siguen viendo lo suyo. Con varios hilos o en `nexo run`, solo si no la comparte. Si no cabe, lo pasa a otra con el doble. A un texto vacío le basta con compartir la memoria del otro, si no le sobra mucha |
| `text_byte_at` | prelude | Memoria | nada más | Lee un byte del texto |
| `text_byte_len` | prelude | Memoria | nada más | Lee un campo del valor |
| `text_find_byte` | prelude | Memoria | nada más | Buscar un byte. En Nexo se puede, pero byte a byte es bastante más lento que `memchr`, y todo lo que busca texto pasa por aquí |
| `text_held` | prelude, test | Memoria | nada más | Lee cuánta memoria mantiene ocupada un texto |
| `text_is_utf8` | text | Memoria | nada más | Mira si unos bytes son UTF-8, de 32 en 32 mientras son ASCII |
| `text_room` | prelude | Memoria | reserva memoria | Amplía el sitio que le sobra a un texto |
| `text_slice` | prelude | Memoria | reserva memoria | Un trozo del texto. Uno de más de 23 bytes comparte la memoria del texto entero y la mantiene ocupada mientras exista (`Compact` da un texto cuya memoria no pasa del doble de lo suyo y 64 bytes, y puede ser la misma si ya era así); uno más corto se copia dentro de su valor |
| `text_to_bytes` | prelude | Memoria | reserva memoria | Copia de un texto a una lista |
| `text_word_at` | prelude | Memoria | nada más | Lee ocho bytes del texto de una vez: con ella se buscan y se leen números y JSON en Nexo |
| `u64_high` | math, prelude | Memoria | nada más | La mitad alta de un producto de 64 bits por 64: una instrucción del procesador |
| `u64_leading` | math, prelude | Memoria | nada más | Cuántos ceros tiene delante: una instrucción del procesador |
| `u64_trailing` | math, prelude | Memoria | nada más | Cuántos tiene detrás: una instrucción del procesador |
| `app_detail` | prelude | Estado | reserva memoria, entra o sale del programa | Lee el mensaje del último fallo de este hilo |
| `app_exit` | cli | Estado | entra o sale del programa | Hace el error que lleva el código con que acaba el programa, y guarda su mensaje |
| `app_exit_status` | cli, prelude | Estado | entra o sale del programa | Lee ese código de un error, o -1 si no es de esos |
| `app_exit_text` | prelude | Estado | reserva memoria, entra o sale del programa | Lee el mensaje de ese error |
| `app_last` | prelude | Estado | entra o sale del programa | Lee el código del último fallo de este hilo |
| `app_note` | prelude | Estado | entra o sale del programa | Apunta el último fallo de este hilo: `Main` lo devuelve cuando el que lo apuntó ya acabó |
| `console_find` | console | Estado | entra o sale del programa | Busca un byte en lo que se ha leído de la consola y nadie ha pedido todavía |
| `console_take` | console | Estado | reserva memoria, entra o sale del programa | Pasa a un texto unos bytes de los que se han leído de la consola, y mira que sean UTF-8 |
| `console_take_bytes` | console | Estado | reserva memoria, entra o sale del programa | Se lleva los siguientes bytes de lo leído, tal como están |
| `mock_blocking_open` | prelude | Estado | entra o sale del programa, puede esperar | Abre un recurso de mentira que tarda: `MockBlockingOpen`, de las pruebas del lenguaje |
| `mock_id` | prelude | Estado | entra o sale del programa | Numera los recursos de mentira de las pruebas del lenguaje |
| `mock_inspect` | prelude | Estado | entra o sale del programa | Mira un recurso de mentira: `MockInspect`, de las pruebas del lenguaje |
| `mock_log` | prelude | Estado | entra o sale del programa | Apunta lo que hacen los recursos de mentira de las pruebas del lenguaje |
| `mock_next` | prelude | Estado | entra o sale del programa | Recursos de mentira para las pruebas del lenguaje |
| `mock_open` | prelude | Estado | entra o sale del programa | Abre un recurso de mentira: `MockOpen`, de las pruebas del lenguaje |
| `mock_print` | prelude | Estado | entra o sale del programa | Escribe el número de una petición de mentira |
| `task_alarm` | http, task | Estado | reserva memoria | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_close` | raw, task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_current` | http, task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_end` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_enter` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_free` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_hire` | raw, task | Estado | reserva memoria | El reparto de tareas entre hilos, escrito en Nexo: `rt/tasks.n` |
| `task_new` | raw, task | Estado | reserva memoria | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_next` | task | Estado | puede esperar | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_open` | raw, task | Estado | reserva memoria | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_send` | task | Estado | reserva memoria, puede esperar | El reparto de tareas entre hilos, escrito en Nexo: `rt/tasks.n` |
| `task_settle` | task | Estado | puede esperar | El reparto de tareas entre hilos, escrito en Nexo: `rt/tasks.n` |
| `task_short` | task | Estado | nada más | El reparto de tareas entre hilos, escrito en Nexo: `rt/tasks.n` |
| `task_state` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_stop` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_stopped` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_stopping` | prelude | Estado | nada más | Si han parado la tarea en marcha: lo mira cada `await`. Escrito en Nexo: `rt/tasks.n` |
| `task_wake` | http, task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `task_watch` | task | Estado | nada más | El reparto de tareas de un hilo, escrito en Nexo: `rt/tasks.n` |
| `text_alive` | test | Estado | nada más | Mira si sigue ocupado un búfer de texto que se está siguiendo |
| `text_origin` | test | Estado | nada más | Apunta el búfer de un texto, para saber cuándo se suelta: solo lo usa `test.StorageOf` |
| `app_interrupt` | http | Sistema | entra o sale del programa | Ctrl+C y la señal de terminar |
| `cli_arg` | cli | Sistema | reserva memoria, entra o sale del programa | Un argumento de los que se dieron al programa, en bytes |
| `console_fill` | console | Sistema | entra o sale del programa, puede esperar | Lee un trozo de la consola |
| `console_flush` | console | Sistema | entra o sale del programa, puede esperar | Vaciar ese búfer |
| `console_terminal` | console | Sistema | entra o sale del programa | Si lo que se escribe o se lee es una terminal |
| `console_write` | console | Sistema | entra o sale del programa, puede esperar | Escribir, con el mismo búfer que `Print` |
| `console_write_bytes` | console | Sistema | entra o sale del programa, puede esperar | Escribir bytes, con el mismo búfer |
| `console_write_error` | prelude | Sistema | entra o sale del programa, puede esperar | Escribir en la salida de errores |
| `dir_next` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | El siguiente nombre de una carpeta abierta |
| `dir_open` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Abre una carpeta para leer sus nombres |
| `env_folder` | env | Sistema | reserva memoria, entra o sale del programa | La carpeta en que corre el programa |
| `env_get` | env | Sistema | reserva memoria, entra o sale del programa | Una variable del entorno, en bytes |
| `env_program` | env | Sistema | reserva memoria, entra o sale del programa | El archivo de este programa |
| `file_finish` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Cierra un archivo y dice si eso ha fallado |
| `file_open` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Abre un archivo |
| `file_read` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Lee un trozo |
| `file_write` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Escribe un trozo de una lista |
| `file_write_text` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Escribe un trozo de un texto, sin copiarlo antes a una lista |
| `fs_kind` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Si una ruta es archivo o carpeta, y lo que ocupa |
| `fs_lock` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Pone o quita el «solo lectura»: en Windows hay que quitarlo antes de borrar |
| `fs_make_dir` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Crea una carpeta |
| `fs_move` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Cambia un nombre, si el nuevo está libre |
| `fs_real` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | La ruta entera de algo que existe, sin enlaces |
| `fs_remove` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Borra un archivo |
| `fs_remove_dir` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Quita una carpeta vacía |
| `fs_rights` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Da a un archivo los permisos de otro |
| `fs_time` | fs | Sistema | reserva memoria, entra o sale del programa, puede esperar | Cuándo cambió un archivo |
| `mock_env` | prelude | Sistema | reserva memoria, entra o sale del programa | Lee una variable del entorno, para esas pruebas |
| `net_accept` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Recoge una conexión que ha llegado, y desde dónde |
| `net_any` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Espera a que se pueda leer o escribir en una de varias conexiones |
| `net_find` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Las direcciones de un equipo por su nombre |
| `net_handle` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | El número con que el sistema conoce una conexión, para `net_any` |
| `net_listen` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Abre un puerto en una dirección |
| `net_open` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Empieza a conectar con una dirección |
| `net_opened` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Si ya conectó con una dirección, o por qué no |
| `net_port` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Pregunta el puerto que tocó al abrirlo |
| `net_receive` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Lo que haya llegado. Si va cifrada, ya descifrado |
| `net_send` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Envía lo que quepa de una lista. Si va cifrada, lo cifra antes |
| `net_send_text` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Envía lo que quepa de un texto, sin copiarlo antes a una lista |
| `net_shut_write` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Avisa de que no se escribe más |
| `net_wait` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Espera a que se pueda leer o escribir en una conexión |
| `net_watch` | net | Sistema | reserva memoria, entra o sale del programa, puede esperar | Apunta qué conexión espera una tarea, y las mira todas a la vez |
| `process_id` | process | Sistema | entra o sale del programa | El número que da el sistema a un programa |
| `process_own` | process | Sistema | entra o sale del programa | El número que da el sistema a este programa |
| `process_read` | process | Sistema | reserva memoria, entra o sale del programa, puede esperar | Espera un tiempo a que un programa escriba algo, y lo lee |
| `process_start` | process | Sistema | reserva memoria, entra o sale del programa, puede esperar | Lanza un programa |
| `process_stop` | process | Sistema | reserva memoria, entra o sale del programa, puede esperar | Corta un programa |
| `process_wait` | process | Sistema | reserva memoria, entra o sale del programa, puede esperar | Espera a que un programa acabe |
| `process_write` | process | Sistema | reserva memoria, entra o sale del programa, puede esperar | Deja algo en la entrada de un programa |
| `spot_close_gate` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_close_input` | raw | Sistema | nada más | Lo leído de la consola (`rt/input.n`) |
| `spot_doze` | raw | Sistema | nada más | Espera a que alguna conexión de las que miran las tareas pueda seguir |
| `spot_heap_big` | raw | Sistema | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_heap_map` | raw | Sistema | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_heap_ready` | raw | Sistema | reserva memoria | Para la memoria de los programas (`rt/heap.n`) |
| `spot_heap_return` | raw | Sistema | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_heap_rewarm` | raw | Sistema | nada más | Para la memoria de los programas (`rt/heap.n`) |
| `spot_join` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`): espera a que acabe un hilo |
| `spot_make_bell` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_open_gate` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_open_input` | raw | Sistema | nada más | Lo leído de la consola (`rt/input.n`) |
| `spot_processors` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`): cuántos procesadores hay |
| `spot_read_input` | raw | Sistema | reserva memoria | Lo leído de la consola (`rt/input.n`) |
| `spot_ring_bell` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_shake` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_snooze` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `spot_start` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`): crea un hilo |
| `spot_wait_bell` | raw | Sistema | nada más | Para el reparto de tareas (`rt/tasks.n`) |
| `system_windows` | prelude | Sistema | nada más | En qué sistema está. Lo usan las rutas |
| `task_clock` | http, raw, task | Sistema | nada más | El mismo reloj que usa la espera de tareas |
| `test_dir` | test | Sistema | reserva memoria | La carpeta que `nexo test` da a cada prueba |
| `time_cpu_ticks` | time | Sistema | entra o sale del programa | Cuánto procesador ha gastado el programa |
| `time_ticks` | net, time | Sistema | entra o sale del programa | El reloj que no retrocede |
| `time_unix_millis` | time | Sistema | entra o sale del programa | La hora |
| `net_agree` | net | Cifrado | reserva memoria, entra o sale del programa, puede esperar | El saludo de una conexión cifrada: Schannel en Windows y OpenSSL en Linux y macOS |
| `net_identity` | net | Cifrado | reserva memoria, entra o sale del programa, puede esperar | Prepara el certificado de un servidor. Leer los archivos de certificados ya es Nexo |
| `net_secure` | net | Cifrado | reserva memoria, entra o sale del programa, puede esperar | Schannel en Windows y OpenSSL en Linux y macOS |

Estas otras son Nexo, y usan bloques de `std.mem`: se comprueban como todo lo demás, y se confía en que los usan bien.

| Módulo | Funciones | Operaciones de `std.mem` |
|---|---|---|
| `std.alloc` | `Allocator.Resize`, `Heap.Allocate`, `Heap.Resize`, `Heap.Free`, `Budget.Check`, `Budget.Allocate`, `Budget.Resize`, `Budget.Free` | `Capacity`, `Free`, `Init`, `IsLive`, `Mark`, `SizeOf`, `Source`, `Take`, `TryAllocate`, `TryResize` |
| `std.mem` | `Empty`, `TryAllocate`, `Allocate`, `TryResize`, `Disown`, `Adopt`, `RawHandle<T>.View`, `RawHandle<T>.Edit`, `AtomicCas` | `Free`, `RawAdopt`, `RawAge`, `RawCas`, `RawDisown`, `RawLook`, `RawLooked`, `RawNone`, `RawOpen`, `RawOpened`, `RawReserve`, `RawResize`, `SizeOf`, `TryAllocate` |
<!-- fin del inventario -->

## Lo que no se mide aquí

| Qué | Por qué |
|---|---|
| `add_proven` (D07) | No existe. Si se añade, tendrá que exigir una prueba, no una afirmación |
| Dos revisores del corpus de F0, comprensión de los mensajes y aprobar F1 | Lo hacen personas. Pendiente |

### Procedencia en las firmas (D13 §6)

`from`, `result_from` y `retains` están en las firmas, las cotas y las closures, y un `Option`, un `Result`, un struct, un enum, una lista o un
mapa pueden llevar algo prestado. Los programas E25, E25b, E26, E26b, C46, C47 y C47b están arriba. Dónde D13 dejaba sitio:

- Una función privada puede callar `from`: se supone lo de todos sus parámetros. `retains` se pide siempre, como en E25.
- Un trabajo `async` guarda todo lo que recibe, y no hace falta escribir `from`. Si se escribe, tiene que nombrarlos a todos.
- Una vista se copia, se muestra, se compara y se resume, así que un `T` necesita cláusulas aunque tenga esas cotas. Con
  `T: SuspendSafe`, no.
- Un método de un trait que da un `T` o un tipo asociado puede dar, sin escribirlo, lo que ya tenían prestado los que recibe: un
  iterador da trozos de la lista que él mira. Si presta lo de dentro de uno de ellos, lo tiene que decir el trait. Un bloque de
  `std.mem` es la excepción: se da vacío.
- Por una vista solo cambia los elementos quien la recibe con `edit`, o la variable que la hizo con `edit xs[a..<b]`. Guardada en otro
  sitio, solo lee, porque se puede copiar.

Sigue fuera, con su error: guardar algo prestado en un `Mutex`, un canal, un `dyn`, un generador, el resultado de una tarea o una librería de C,
porque duran lo que quieran; y recibir como `Future<T>` a secas un trabajo que presta: se recibe con un `T` cualquiera.

### Una vista para cambiar, en una variable

`var s: Slice<T> = edit xs[a..<b];` lo aprobó el propietario el 24 de diciembre. Es un puntero y un tamaño: hacerla no copia ni reserva, y
`no_alloc` lo comprueba. Poder cambiar es de la variable y no del tipo, porque un `Slice<T>` cualquiera se copia. De ahí sale lo demás:

- **Dos partes de la misma lista** no se tienen a la vez para cambiarlas, aunque los límites sean números fijos y estén separadas. Los
  límites se calculan al ejecutar, y aceptar solo los que se ven haría que un programa dejase de compilar al cambiar un número por una
  variable. Se usa una sola vista y sus índices, o una después de la otra.
- **Dentro de un struct, un `Option`, una lista o el valor de un `if`** no cabe `edit xs[a..<b]`: su tipo no diría que cambia, y al copiarlo
  habría dos. Sin `edit` se guarda igual, y solo lee.
- **Devuelta con `from(x)`** solo lee, y mientras exista `x` sigue prestado. Quien quiera cambiar hace la suya con `edit`.
- **Otra vista de `s`** se hace con `edit s[c..<d]`, y `s` no se usa mientras exista. Sin `edit` solo lee, y mientras exista por `s` se lee
  pero no se cambia.
- **Copiarla o entregarla** con `move` da una que solo lee. No hay forma de tener dos con las que cambiar.
- **Mira siempre lo mismo**: no se le asigna otra, ni con `Replace`. Si no, una que solo lee acabaría cambiando.
- **Entre `await` y `yield`** no sigue abierta, como un `with` o una closure con `edit` (D12 §9). Un parámetro `edit` de una `async` sí,
  porque el préstamo es del trabajo que lo recibe, y nadie más llega a lo prestado hasta que ese trabajo acaba (arriba, en F5).
- Lleva el tipo escrito y un rango. Sin tipo, `xs[a..<b]` es una lista nueva, y `edit xs` a secas sería otro nombre para la lista.

## Lo que falta de D15, D16 y D17

A 26 de diciembre, con la 0.9. Lo que el propietario ha descartado o aplazado se dice.

**D15, la sintaxis.** De los programas de EX01 a EX07, copiados tal cual, se aceptan todos. De la forma completa (§3.5) faltan:

- Un patrón de varios valores, `(a, b)`. D15 deja las tuplas de valores para otro documento, y sin ellas no sirve.

**D16, las dos capas.**

Cerradas el 30 de diciembre de 2026 por delegación del propietario. Lo que se hace con un valor de cada tipo, que escribía el generador de C, está en la IR
(`glue.n`), con una sola definición para `nexo run` y los ejecutables: era la puerta de entrada del generador propio. Pieza a pieza:

| Pieza | En Nexo | Instrucciones sueltas, que pone cada generador |
|---|---|---|
| `Map`, `Option`, `Result`, `Mutex`, tablas | todo lo suyo | |
| `String` | guardarlo, copiar, trocear, juntar, comparar, su hash y construirlo (`rt/texts.n`) | |
| Decimales y enteros a texto | todo (`rt/floats.n`, `rt/texts.n`) | |
| Bloques de `std.mem` | todo, también los que se quedan sin dueño (`rt/blocks.n`) | |
| Tareas | el reparto entero, con uno o varios hilos (`rt/tasks.n`) | |
| Regiones | abrir y repartir (`rt/regions.n`) | |
| `List` | crecer y guardar sitio (`rt/lists.n`); copiarla, soltarla y copiar varios elementos seguidos (`glue.n`) | añadir cuando hay sitio, y sacar el último |
| `Shared` | copiarlo, soltarlo y separarlo de los demás (`glue.n`) | crearlo, y mirar si lo tiene solo uno |
| Closures | son un registro y una función en la IR (M10); el registro se copia y se suelta como cualquier otro (`glue.n`) | llamar a la función, como a otra cualquiera |
| Cualquier tipo | copiar, soltar, comparar, ordenar, resumir (hash) y mostrar un valor (`glue.n`) | |

`List` y `Shared` siguen siendo tipos del compilador, y no de `std/`: un tipo de la biblioteca no puede decir qué hacer al copiarse sin perder que copiarlo no
reserva ni falla (M13a queda abierto en eso).

- Los operadores de los números los hace el compilador, sin pasar por un trait escrito en Nexo (M09a).
- El planificador de tareas ya es Nexo (`rt/tasks.n`), con una sola definición para `nexo run` y los ejecutables. Lo que está ya pasado a C no se interpreta, y
  un turno no tarda más que antes. La biblioteca llega a él por funciones externas, porque necesita un estado propio de cada hilo, que el lenguaje no tiene.
  Lo que sigue en C, y por qué, está en `ARQUITECTURA.md`, en «El runtime en Nexo».
- `const length: I64` se escribe `length: I64`: es una diferencia elegida, en «Decisiones».
- `unsafe fn` y los bloques `unsafe { }`: descartados por el propietario. HTTP con TLS escrito en Nexo: propuesto en §12, sin aprobar.

**D17, el compilador en Nexo.** Desde la 0.10 está escrito en Nexo y se construye a sí mismo; Rust ya no hace falta para nada.

- Recarga en caliente (§7): está, con sus tres niveles; lo que se aparta, en «Recarga en caliente». El diseño de H3, cambiar tipos con datos
  vivos, aprobado: `docs/proposals/recarga-h3-datos-vivos.md`.
- El generador de código propio, sin LLVM (§6), escribe los ejecutables en Linux, en Windows y en los Mac con Apple Silicon. Falta quitar el C del todo: construir
  `nexo` aún lo pide, por lo que queda en `rt/`, y por él van las librerías de C, los módulos de Python, `--cpu` y los Mac con Intel. El plan: `docs/proposals/backend-plan.md`.

## Recarga en caliente

**Directiva del propietario (25 de diciembre de 2026, UTC):** la recarga es una propiedad de Nexo y no algo que se enciende al lanzar el programa.
Viene puesta; quitarla es lo que se pide, y al compilador. Está en `F0_ACUERDOS.md` §9.8.

D17 §7 (R42 a R47) en `nexo run` y en los ejecutables. Las causas, los campos y su orden son los de R47. Se aparta en esto:

- **Los métodos se recargan** (R47 los rechaza con `method_reload_unsupported`). Allí no tenían un nombre fijo entre dos ediciones; aquí sí.
- **Los efectos que una función acaba teniendo no cuentan; los que promete, sí** (R43). Añadir un `Print` a una función sin `with` cambia sus
  efectos, y es el cambio más corriente. No se pierde nada: se compila el programa entero, y si alguien prometía otra cosa no compila.
- **No se espera a que nada esté quieto** (R44). El cambio entra al momento: lo que está a medias acaba con su código, que se conserva, y toda llamada
  posterior es a lo nuevo. Por eso no hay un millón de pasos ni salen `unsafe_boundary`, `live_dependency` o `quiescence_budget_exhausted`.
- **Con varios hilos, cada uno pasa al programa nuevo en su siguiente llamada o vuelta de bucle**, y siempre antes de tocar algo que le llegue de otro
  que ya haya pasado. En cada hilo el cambio es de una vez.
- **Un bucle que no acaba** (H1b, regla 3 de §9.8): la función pasa al mismo bucle de la nueva al empezar una vuelta. Es el mismo si está en el
  mismo orden entre sus hermanos y hay los mismos. Cada variable que lee tiene que tener ya un valor de su tipo, y ninguna que haya que cerrar puede
  quedarse sin dueño. Las variables no se mueven: las nuevas son otro nombre de las de antes, y lo que las tenía prestadas sigue valiendo. Si algo
  no se sabe, la función sigue como estaba y se dice. El estado es el que hay: lo de antes del bucle no se repite.
- **Un `gen` empezado acaba con su código.** Uno que no acaba nunca no cambia.
- **Una closure que ya existe** toma el cuerpo nuevo si la función que la crea sigue creando las mismas, en el mismo orden y con las mismas
  capturas. Si no, sigue con el que tenía.
- **Un ejecutable** (H2). D17 lo pensaba con LLVM y un cargador propio. Hoy sale por C, así que un cambio es una biblioteca que carga el sistema:
  - Al empezar una función o una vuelta de bucle mira si hay otra versión, y solo donde el programa ya espera, escribe o lee: un cálculo no lleva nada
    y sigue siendo del compilador de C. Por eso un bucle que solo calcula acaba con su código.
  - El cambio lleva todo el código que necesita y usa el estado del programa. Lo cargado no se quita hasta el final, porque algo a medias
    puede volver a ello; las páginas de código que nadie usa se devuelven al sistema en Linux. Son unos 25 KB por cambio en un servidor pequeño.
  - Una función sin efectos puede ir copiada en quien la llama: cambia con la siguiente vuelta o llamada de esa, y no antes, como en `nexo run`.
  - Lo que necesite una parte del runtime o de una librería de C que el ejecutable no lleve pide reiniciar.
  - Lo prepara `nexo`, no el programa, que solo carga lo que ese `nexo` le da. Lo encuentra por la carpeta que dejó `nexo build` en la caché, que tiene
    que ser de quien lo ejecuta y de nadie más. Sin ella no hay recarga, ni hilo, ni puerto. Entregar cambios a otro equipo no está, y pediría decidir
    quién los firma.
  - `create(no_alloc)`, los marcos dentro de otros y los hilos siguen igual: un cambio reserva lo suyo aparte.
- **`nexo run` de un programa con librerías de C** lo compila, y se recarga como un ejecutable.
- **Cambiar un tipo con valores vivos** (H3), en `nexo run` y en los ejecutables. Aprobado por el propietario el 25 de diciembre de 2026 (UTC), con estas condiciones: sin
  indirección ni coste fijo, transaccional, sin cerrar nada antes de tiempo, y respetando préstamos, concurrencia y `no_alloc`.
  - Lo hace el hilo que mira los archivos, con los del programa parados en una llamada, una vuelta de bucle o algo que espera. Primero comprueba y calcula
    aparte; solo si todo va bien cambia los valores y pasa cada función a la nueva. `Upgrade` se ejecuta con el valor de antes prestado para leer.
  - Un tipo es el mismo si se llama igual en el mismo módulo. Sin valores vivos suyos, cualquier cambio cabe.
  - Una función en marcha que lo usa sigue donde estaba: en el mismo bucle, en la misma llamada, o en la misma instrucción si solo han cambiado los tipos. Si no
    se puede, o alguien mira dentro de un valor que se hace de nuevo, el cambio espera (`waiting`), en vez de pedir reiniciar como decía el diseño.
  - Un préstamo a un campo que solo cambia de sitio lo sigue.
  - En un ejecutable un tipo más grande no cabe en el sitio del de antes, y los marcos no se mueven. Los valores que cambian pasan a un sitio nuevo, y la
    función sigue en una copia de la nueva, escrita para ese cambio, que los usa desde ahí hasta que acaba la llamada. Así vale también para lo que
    `Main` tiene en una variable y presta con `edit`, que el diseño daba por imposible. Lo que no cambia de tipo se queda donde está.
  - Lo que hace falta para eso va en la biblioteca del cambio. En el programa, quien llama a algo que puede tardar apunta en la pila qué tiene a medias.
  - En un ejecutable no se convierte lo que está en una región, en un bloque de `std.mem` o en un `gen` empezado, porque su sitio está contado, ni lo que
    esté usando una función de C o una espera de fuera. Mientras lo haya, el cambio espera. También si la cuenta de un valor compartido no cuadra
    con los que se han visto.
  - Una tabla de `hash` escrita en el programa, y no con `Map`, no se rehace: quien la escribe tiene que contarlo en su `Upgrade`.

Lo que cuesta sin cambiar nada, medido en Linux: en `nexo run`, entre 0 y 4 % en los programas de cálculo de `ejemplos/`, y nada en lo que tarda en
arrancar. En un ejecutable, entre nada y un 5 %, con la misma memoria y 13 KB más de archivo como poco (`medidas/velocidad.md`).

## Decisiones

Del 24 de diciembre, al separar `List`, `Array` y `Slice`. F0-D16 (R06) fija los tres tipos y no todo lo que hay alrededor:

- `core.FillArray`, `core.MakeArray` y `core.CopyArray` crean un `Array` sin escribir sus elementos uno a uno. D16 pide que nazca
  entero y no dice con qué función.
- Donde se espera un `Slice<T>` vale una lista, un `Array`, una lista de región u otra vista, enteros o en parte, `xs[a..<b]`. Sin
  un `Slice` a la vista, `xs[a..<b]` sigue siendo una lista nueva.
- Los métodos que no cambian cuántos elementos hay son de `Slice`, y así los tienen también las listas y los `Array`.
- Se pasa por valor, como un número: es un puntero y un tamaño.
- El parámetro de un tipo se escribe `length: I64`, como el de cualquier otro tipo de aquí, y no `const length: I64` (D16 R09).

Del 24 de diciembre, al hacer los enteros. F0-D16 (R18) nombra las operaciones y no fija cómo se llaman desde un programa:

- Son métodos, `a.BitAnd(b)`, porque D16 no añade operadores. Solo de enteros sin signo, como allí.
- `ShiftLeft` y `ShiftRight` paran el programa si se desplaza de más, como `+` al desbordarse. El `Result` que pide D16 lo dan
  `TryShiftLeft` y `TryShiftRight`, como `TryAdd`.
- `std.core.U8(n)` y las demás son las de D16; `x.TryU8()` hace lo mismo desde cualquier número. D16 escribe `Err(1)` y aquí es
  `Err(30)`, el «no cabe» de `TryAdd`: el 1 ya es el final de la entrada, y un bucle que lee números se pararía sin avisar.
- `Bytes` es otro nombre de `List<U8>`, y no un tipo aparte: así tiene ya todo lo de una lista, y es lo que Python recibe como `bytes`.

Tomada por el propietario el 24 de diciembre: no se dedica más tiempo a que otros lenguajes usen Nexo ni al revés, ni a editores.

Tomada el 23 de diciembre: lo que el contrato prohíbe se rechaza ya, desde la 0.2.

Del 24 de diciembre: **`with` es obligatorio** en cada función pública y en cada función recibida, sin fase de avisos, como piden D13 §9,
D11 §5.2 y D15 §3.3. Antes, el 23, se había aplazado. Lo que esos documentos no dicen y se decidió:

- **Qué es público** lo dice el texto: lo que lleva `pub`, sea o no alcanzable desde fuera, y en un trait, un struct, un enum o un `type`
  públicos, los tipos que se ven. Un `impl` no lo es: su trait ya dice lo suyo.
- **Los métodos de un trait** no llevan `pub`, y D13 no los nombra. Sin `with` no prometen nada, y quien los usa en genérico tampoco puede.
- **El error dice lo que la función cumple hoy**, y no lo escribe por nadie: puede ser más de lo que se quiera mantener.
- **En la biblioteca**, `unrestricted` queda para lo que ejecuta código de quien llama. `no_alloc` se promete en lo que solo mira o calcula, y no
  al crear cosas: ahí puede cambiar. Una prueba comprueba que todo lo prometido es verdad, también en lo escrito en C.
- **Una función de C** hace lo que diga su contrato. En un `unsafe mod` el compilador ya se fiaba de lo escrito.
- **Un `Future<T>` escrito en una cota** no lleva todavía su propio contrato, `(Future<T> with { … })`: el analizador no tiene esa forma. Esperarlo
  cuenta como si pudiera hacer de todo, así que no se cree nada falso.
- **Quien llama sigue viendo el cuerpo**: `no_alloc` en una función se comprueba con lo que hacen de verdad las que llama, no solo con lo que
  prometen. Así `xs.Map(f)` vale en `no_io` si `f` no escribe. Fiarse solo del contrato perdería eso, porque no hay forma de decir «lo que haga `f`».
