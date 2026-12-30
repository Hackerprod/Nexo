/* De rt/lists.n: lo escribe `nexo interno runtime` */
#if defined(NX_USE_task_new) || defined(NX_VM) || defined(NX_USE_lists_grow) || defined(NX_USE_lists_room) || defined(NX_USE_lists_ahead) || defined(NX_USE_lists_try) || defined(NX_USE_lists_zeros)
static inline nx_i64 nx_lists_bytes(nx_i64 l0,nx_i64 l1);
static inline nx_i64 nx_lists_wide(nx_i64 l0,nx_i64 l1);
static inline nx_unit nx_lists_have(nx_i64 l0,nx_i64 l1,nx_i64 l2);
static inline nx_unit nx_lists_grow(nx_i64 l0,nx_i64 l1);
static inline nx_unit nx_lists_room(nx_i64 l0,nx_i64 l1,nx_i64 l2);
static inline nx_bool nx_lists_asked(nx_i64 l0,nx_i64 l1,nx_i64 l2);
static inline nx_bool nx_lists_ahead(nx_i64 l0,nx_i64 l1,nx_i64 l2);
static inline nx_bool nx_lists_try(nx_i64 l0,nx_i64 l1,nx_i64 l2);
static inline nx_bool nx_lists_zeros(nx_i64 l0,nx_i64 l1,nx_i64 l2);
static inline nx_i64 nx_lists_bytes(nx_i64 l0,nx_i64 l1){
 nx_i64 l2; nx_bool l3; nx_i64 l4; nx_i64 l5;
 if(NX_UNLIKELY(l1==0))nx_fail(NX_NOWHERE,"división por cero");if(NX_UNLIKELY(l1==-1&&INT64_C(9223372036854775807)==INT64_MIN))nx_fail(NX_NOWHERE,"desbordamiento al dividir");l2=INT64_C(9223372036854775807)/l1;
 l3=l0>l2;
 if(!l3)goto B5;
B3:;
 l4=INT64_C(9223372036854775807);
 goto B8;
B5:;
 if(NX_UNLIKELY(nx_mul_I64(l0,l1,&l5)))nx_fail(NX_NOWHERE,"desbordamiento al multiplicar");
 l4=l5;
 
B8:;
 return l4;
 NX_UNREACHABLE();
}
static inline nx_i64 nx_lists_wide(nx_i64 l0,nx_i64 l1){
 nx_i64 l2; nx_i64 l3; nx_bool l4; nx_i64 l5; nx_i64 l6; nx_bool l7; nx_bool l8; nx_bool l9; nx_bool l10; nx_i64 l11;
 l2=nx_spot_get_i64(l0,INT64_C(8));
 l3=(nx_i64)((nx_u64)(l2)+(nx_u64)(l1));
 {nx_i64 r;l4=nx_add_I64(l2,l1,&r);}
 if(!l4)goto B9;
B4:;
 l4=l1<INT64_C(0);
 l3=NX_EITHER(l4)?INT64_MIN:INT64_C(9223372036854775807);
B9:;
 l5=nx_spot_get_i64(l0,INT64_C(16));
 l6=(nx_i64)((nx_u64)(l5)*(nx_u64)(INT64_C(2)));
 {nx_i64 r;l7=nx_mul_I64(l5,INT64_C(2),&r);}
 if(!l7)goto B20;
B13:;
 l8=l5<INT64_C(0);
 l9=INT64_C(2)<INT64_C(0);
 l7=l8!=l9;
 l6=NX_EITHER(l7)?INT64_MIN:INT64_C(9223372036854775807);
B20:;
 l10=l3>l6;
 l11=NX_EITHER(l10)?l3:l6;
B26:;
 return l11;
 NX_UNREACHABLE();
}
static inline nx_unit nx_lists_have(nx_i64 l0,nx_i64 l1,nx_i64 l2){
 nx_unit l3; nx_unit l4;
 nx_spot_put_i64(l0,INT64_C(0),l1);l3=0;
 nx_spot_put_i64(l0,INT64_C(16),l2);l4=0;
 return 0;
 NX_UNREACHABLE();
}
static inline nx_unit nx_lists_grow(nx_i64 l0,nx_i64 l1){
 nx_i64 l2; nx_bool l3; nx_i64 l4; nx_bool l5; nx_bool l6; nx_bool l7; nx_i64 l8; nx_bool l9; nx_i64 l10; nx_i64 l11; nx_i64 l12; nx_i64 l13; nx_i64 l14; nx_unit l15;
 if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail(NX_NOWHERE,"se agotó la pila de llamadas");
 l2=nx_spot_get_i64(l0,INT64_C(16));
 l3=l2>=INT64_C(4);
 if(!l3)goto B15;
B3:;
 l4=(nx_i64)((nx_u64)(l2)*(nx_u64)(INT64_C(2)));
 {nx_i64 r;l5=nx_mul_I64(l2,INT64_C(2),&r);}
 if(!l5)goto B13;
B6:;
 l6=l2<INT64_C(0);
 l7=INT64_C(2)<INT64_C(0);
 l5=l6!=l7;
 l4=NX_EITHER(l5)?INT64_MIN:INT64_C(9223372036854775807);
B13:;
 l8=l4;
 goto B24;
B15:;
 l9=l1<INT64_C(8);
 if(!l9)goto B20;
B17:;
 if(NX_UNLIKELY(l1==0))nx_fail(NX_NOWHERE,"división por cero");if(NX_UNLIKELY(l1==-1&&INT64_C(32)==INT64_MIN))nx_fail(NX_NOWHERE,"desbordamiento al dividir");l10=INT64_C(32)/l1;
 l11=l10;
 goto B22;
B20:;
 l11=INT64_C(4);
 
B22:;
 l8=l11;
 
B24:;
 l12=nx_spot_get_i64(l0,INT64_C(0));
 l13=nx_lists_bytes(l8,l1);
 l14=nx_spot_grow(l12,l13);
 l15=nx_lists_have(l0,l14,l8);
 return 0;
 NX_UNREACHABLE();
}
static inline nx_unit nx_lists_room(nx_i64 l0,nx_i64 l1,nx_i64 l2){
 nx_i64 l3; nx_i64 l4; nx_i64 l5; nx_i64 l6; nx_unit l7;
 if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail(NX_NOWHERE,"se agotó la pila de llamadas");
 l3=nx_lists_wide(l0,l2);
 l4=nx_spot_get_i64(l0,INT64_C(0));
 l5=nx_lists_bytes(l3,l1);
 l6=nx_spot_grow(l4,l5);
 l7=nx_lists_have(l0,l6,l3);
 return 0;
 NX_UNREACHABLE();
}
static inline nx_bool nx_lists_asked(nx_i64 l0,nx_i64 l1,nx_i64 l2){
 nx_i64 l3; nx_i64 l4; nx_i64 l5; nx_bool l6; nx_unit l7;
 if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail(NX_NOWHERE,"se agotó la pila de llamadas");
 l3=nx_spot_get_i64(l0,INT64_C(0));
 l4=nx_lists_bytes(l2,l1);
 l5=nx_spot_try_grow(l3,l4);
 l6=l5==INT64_C(0);
 if(!l6)goto B6;
B5:;
 return 0;
B6:;
 l7=nx_lists_have(l0,l5,l2);
 return 1;
 NX_UNREACHABLE();
}
static inline nx_bool nx_lists_ahead(nx_i64 l0,nx_i64 l1,nx_i64 l2){
 nx_i64 l3; nx_bool l4;
 if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail(NX_NOWHERE,"se agotó la pila de llamadas");
 l3=nx_lists_wide(l0,l2);
 l4=nx_lists_asked(l0,l1,l3);
 return l4;
 NX_UNREACHABLE();
}
static inline nx_bool nx_lists_try(nx_i64 l0,nx_i64 l1,nx_i64 l2){
 nx_bool l3; nx_i64 l4; nx_bool l5; nx_i64 l6; nx_i64 l7; nx_bool l8; nx_bool l9;
 if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail(NX_NOWHERE,"se agotó la pila de llamadas");
 l4=nx_lists_wide(l0,l2);
 l5=nx_lists_asked(l0,l1,l4);
 l3=l5;
 if(l3)goto B15;
B4:;
 l6=nx_spot_get_i64(l0,INT64_C(8));
 l7=(nx_i64)((nx_u64)(l6)+(nx_u64)(l2));
 {nx_i64 r;l8=nx_add_I64(l6,l2,&r);}
 if(!l8)goto B13;
B8:;
 l8=l2<INT64_C(0);
 l7=NX_EITHER(l8)?INT64_MIN:INT64_C(9223372036854775807);
B13:;
 l9=nx_lists_asked(l0,l1,l7);
 l3=l9;
B15:;
 return l3;
 NX_UNREACHABLE();
}
static inline nx_bool nx_lists_zeros(nx_i64 l0,nx_i64 l1,nx_i64 l2){
 nx_i64 l3; nx_bool l4; nx_i64 l5; nx_bool l6; nx_bool l7; nx_i64 l8; nx_i64 l9; nx_bool l10; nx_unit l11; nx_unit l12; nx_bool l13; nx_i64 l14; nx_i64 l15; nx_bool l16; nx_i64 l17; nx_bool l18; nx_bool l19; nx_i64 l20; nx_i64 l21; nx_i64 l22; nx_i64 l23; nx_unit l24; nx_i64 l25; nx_unit l26;
 if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail(NX_NOWHERE,"se agotó la pila de llamadas");
 l3=nx_spot_get_i64(l0,INT64_C(8));
 l5=nx_spot_get_i64(l0,INT64_C(16));
 l6=l5==INT64_C(0);
 l4=l6;
 if(!l4)goto B7;
B5:;
 l7=l2>INT64_C(0);
 l4=l7;
B7:;
 if(!l4)goto B16;
B8:;
 l8=nx_lists_bytes(l2,l1);
 l9=nx_spot_try_zero(l8);
 l10=l9==INT64_C(0);
 if(!l10)goto B13;
B12:;
 return 0;
B13:;
 l11=nx_lists_have(l0,l9,l2);
 nx_spot_put_i64(l0,INT64_C(8),l2);l12=0;
 return 1;
B16:;
 l14=nx_spot_get_i64(l0,INT64_C(16));
 if(NX_UNLIKELY(nx_sub_I64(l14,l3,&l15)))nx_fail(NX_NOWHERE,"desbordamiento al restar");
 l16=l2>l15;
 l13=l16;
 if(!l13)goto B25;
B21:;
 l17=nx_lists_wide(l0,l2);
 l18=nx_lists_asked(l0,l1,l17);
 l19=!l18;
 l13=l19;
B25:;
 if(!l13)goto B27;
B26:;
 return 0;
B27:;
 l20=nx_spot_get_i64(l0,INT64_C(0));
 if(NX_UNLIKELY(nx_mul_I64(l3,l1,&l21)))nx_fail(NX_NOWHERE,"desbordamiento al multiplicar");
 l22=nx_spot_at(l20,l21);
 if(NX_UNLIKELY(nx_mul_I64(l2,l1,&l23)))nx_fail(NX_NOWHERE,"desbordamiento al multiplicar");
 nx_spot_zero(l22,l23);l24=0;
 if(NX_UNLIKELY(nx_add_I64(l3,l2,&l25)))nx_fail(NX_NOWHERE,"desbordamiento al sumar");
 nx_spot_put_i64(l0,INT64_C(8),l25);l26=0;
 return 1;
 NX_UNREACHABLE();
}
#endif
