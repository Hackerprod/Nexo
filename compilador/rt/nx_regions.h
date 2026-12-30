/* De rt/regions.n: lo escribe `nexo interno runtime` */
#if defined(NX_USE_regions_open) || defined(NX_USE_regions_left) || defined(NX_USE_regions_room) || defined(NX_USE_regions_full)
static inline nx_i64 nx_regions_even(nx_i64 l0);
static inline nx_i64 nx_regions_open(nx_u64 l0,nx_i64 l1);
static inline nx_i64 nx_regions_left(nx_i64 l0);
static NX_COLD nx_bool nx_regions_room(nx_i64 l0,nx_i64 l1,nx_i64 l2,nx_i64 l3);
static inline nx_unit nx_regions_full(nx_u64 l0,nx_i64 l1);
static const nx_str nx_regions_s91={"una regi\303\263n no puede tener ",27,0};
static const nx_str nx_regions_s92={(const char*)UINT64_C(126879583003168),(nx_i64)UINT64_C(0),(nx_strbuf*)UINT64_C(9655717601082343424)};
static const nx_str nx_regions_s93={"la regi\303\263n est\303\241 llena: quedan ",31,0};
static const nx_str nx_regions_s94={(const char*)UINT64_C(7791354234933961248),(nx_i64)UINT64_C(495623234153),(nx_strbuf*)UINT64_C(10160120759347838976)};
static inline nx_i64 nx_regions_even(nx_i64 l0){
 nx_i64 l1; nx_i64 l2; nx_i64 l3; nx_i64 l4;
 l1=l0%INT64_C(16);
 if(NX_UNLIKELY(nx_sub_I64(INT64_C(16),l1,&l2)))nx_fail(NX_NO_SITE,"desbordamiento al restar");
 l3=l2%INT64_C(16);
 if(NX_UNLIKELY(nx_add_I64(l0,l3,&l4)))nx_fail(NX_NO_SITE,"desbordamiento al sumar");
 return l4;
 NX_UNREACHABLE();
}
static inline nx_i64 nx_regions_open(nx_u64 l0,nx_i64 l1){
 nx_bool l2; nx_str l3; nx_str l4; nx_str l5; nx_str l6; nx_unit l7; nx_bool l8; nx_i64 l9; nx_i64 l10; nx_i64 l11; nx_unit l12; nx_unit l13;
 l2=l1<INT64_C(0);
 if(!l2)goto B11;
B2:;
 l3=nx_regions_s91;
 l4=nx_str_i64(l1);
 l5=nx_regions_s92;
 {const nx_str* a[3];a[0]=&l3;a[1]=&l4;a[2]=&l5;l6=nx_str_concat(3,a);}
 nx_spot_fail(l0,&l6);l7=0;
 nx_str_drop(&l6);l6.b=0;
 nx_str_drop(&l5);l5.b=0;
 nx_str_drop(&l4);l4.b=0;
 nx_str_drop(&l3);l3.b=0;
B11:;
 l8=l1>INT64_C(9223372036854775791);
 if(!l8)goto B15;
B13:;
 l9=INT64_C(9223372036854775807);
 goto B18;
B15:;
 if(NX_UNLIKELY(nx_add_I64(l1,INT64_C(16),&l10)))nx_fail(NX_NO_SITE,"desbordamiento al sumar");
 l9=l10;
 
B18:;
 l11=nx_spot_new(l9);
 nx_spot_put_i64(l11,INT64_C(0),l1);l12=0;
 nx_spot_put_i64(l11,INT64_C(8),INT64_C(0));l13=0;
 return l11;
 NX_UNREACHABLE();
}
static inline nx_i64 nx_regions_left(nx_i64 l0){
 nx_i64 l1; nx_i64 l2; nx_i64 l3; nx_i64 l4; nx_bool l5; nx_i64 l6;
 l1=nx_spot_get_i64(l0,INT64_C(0));
 l2=nx_spot_at(l0,INT64_C(8));
 l3=nx_spot_read(l2);
 if(NX_UNLIKELY(nx_sub_I64(l1,l3,&l4)))nx_fail(NX_NO_SITE,"desbordamiento al restar");
 l5=l4>INT64_C(0);
 l6=NX_EITHER(l5)?l4:INT64_C(0);
B10:;
 return l6;
 NX_UNREACHABLE();
}
static NX_COLD nx_bool nx_regions_room(nx_i64 l0,nx_i64 l1,nx_i64 l2,nx_i64 l3){
 nx_i64 l4; nx_i64 l5; nx_i64 l6; nx_i64 l7; nx_bool l8; nx_i64 l9; nx_i64 l10; nx_bool l11; nx_i64 l12; nx_i64 l13; nx_bool l14; nx_i64 l15; nx_i64 l16; nx_bool l17; nx_bool l18; nx_bool l19; nx_i64 l20; nx_bool l21; nx_i64 l22; nx_i64 l23; nx_i64 l24; nx_i64 l25; nx_i64 l26; nx_i64 l27; nx_bool l28; nx_bool l29; nx_i64 l30; nx_i64 l31; nx_i64 l32; nx_bool l33; nx_i64 l34; nx_i64 l35; nx_i64 l36; nx_bool l37; nx_i64 l38; nx_i64 l39; nx_bool l40; nx_i64 l41; nx_i64 l42; nx_bool l43; nx_i64 l44; nx_bool l45; nx_i64 l46; nx_i64 l47; nx_i64 l48; nx_i64 l49; nx_bool l50; nx_i64 l51; nx_i64 l52; nx_bool l53; nx_bool l54; nx_bool l55; nx_i64 l56; nx_unit l57; nx_unit l58; nx_unit l59;
 l4=nx_spot_get_i64(l1,INT64_C(0));
 l5=nx_spot_get_i64(l1,INT64_C(8));
 l6=nx_spot_get_i64(l1,INT64_C(16));
 if(NX_UNLIKELY(nx_sub_I64(l6,l5,&l7)))nx_fail(NX_NO_SITE,"desbordamiento al restar");
 l8=l7>=l2;
 if(!l8)goto B7;
B6:;
 return 1;
B7:;
 if(NX_UNLIKELY(l3==0))nx_fail(NX_NO_SITE,"división por cero");if(NX_UNLIKELY(l3==-1&&INT64_C(9223372036854775791)==INT64_MIN))nx_fail(NX_NO_SITE,"desbordamiento al dividir");l9=INT64_C(9223372036854775791)/l3;
 if(NX_UNLIKELY(nx_sub_I64(l9,l5,&l10)))nx_fail(NX_NO_SITE,"desbordamiento al restar");
 l11=l2>l10;
 if(!l11)goto B12;
B11:;
 return 0;
B12:;
 if(NX_UNLIKELY(nx_add_I64(l5,l2,&l12)))nx_fail(NX_NO_SITE,"desbordamiento al sumar");
 l13=l9/INT64_C(2);
 l14=l6>l13;
 if(!l14)goto B18;
B16:;
 l15=l9;
 goto B21;
B18:;
 if(NX_UNLIKELY(nx_mul_I64(l6,INT64_C(2),&l16)))nx_fail(NX_NO_SITE,"desbordamiento al multiplicar");
 l15=l16;
 
B21:;
 l18=l12<INT64_C(4);
 l17=l18;
 if(!l17)goto B26;
B24:;
 l19=l9>=INT64_C(4);
 l17=l19;
B26:;
 l20=NX_EITHER(l17)?INT64_C(4):l12;
B31:;
 l21=l20>l15;
 l22=NX_EITHER(l21)?l20:l15;
B37:;
 if(NX_UNLIKELY(nx_mul_I64(l6,l3,&l23)))nx_fail(NX_NO_SITE,"desbordamiento al multiplicar");
 l24=nx_regions_even(l23);
 l25=nx_spot_get_i64(l0,INT64_C(0));
B40:;
 l26=nx_spot_at(l0,INT64_C(8));
 l27=nx_spot_read(l26);
 l29=l24>INT64_C(0);
 l28=l29;
 if(!l28)goto B50;
B45:;
 l30=nx_spot_at(l4,l24);
 if(NX_UNLIKELY(nx_add_I64(INT64_C(16),l27,&l31)))nx_fail(NX_NO_SITE,"desbordamiento al sumar");
 l32=nx_spot_at(l0,l31);
 l33=l30==l32;
 l28=l33;
B50:;
 if(!l28)goto B54;
B51:;
 if(NX_UNLIKELY(nx_sub_I64(l27,l24,&l34)))nx_fail(NX_NO_SITE,"desbordamiento al restar");
 l35=l34;
 goto B56;
B54:;
 l35=l27;
 
B56:;
 if(NX_UNLIKELY(nx_sub_I64(l25,l35,&l36)))nx_fail(NX_NO_SITE,"desbordamiento al restar");
 l37=l36<INT64_C(0);
 if(!l37)goto B61;
B59:;
 l38=INT64_C(-1);
 goto B77;
B61:;
 if(NX_UNLIKELY(l3==0))nx_fail(NX_NO_SITE,"división por cero");if(NX_UNLIKELY(l3==-1&&l36==INT64_MIN))nx_fail(NX_NO_SITE,"desbordamiento al dividir");l39=l36/l3;
 l40=l22<=l39;
 if(!l40)goto B66;
B64:;
 l41=l22;
 goto B75;
B66:;
 if(NX_UNLIKELY(l3==0))nx_fail(NX_NO_SITE,"división por cero");if(NX_UNLIKELY(l3==-1&&l36==INT64_MIN))nx_fail(NX_NO_SITE,"desbordamiento al dividir");l42=l36/l3;
 l43=l12<=l42;
 l44=NX_EITHER(l43)?l12:INT64_C(-1);
B73:;
 l41=l44;
 
B75:;
 l38=l41;
 
B77:;
 l45=l38<INT64_C(0);
 if(!l45)goto B80;
B79:;
 return 0;
B80:;
 l46=nx_spot_at(l0,INT64_C(8));
 if(NX_UNLIKELY(nx_mul_I64(l38,l3,&l47)))nx_fail(NX_NO_SITE,"desbordamiento al multiplicar");
 l48=nx_regions_even(l47);
 if(NX_UNLIKELY(nx_add_I64(l35,l48,&l49)))nx_fail(NX_NO_SITE,"desbordamiento al sumar");
 l50=nx_spot_swap(l46,l27,l49);
 if(!l50)goto B99;
B86:;
 if(NX_UNLIKELY(nx_add_I64(INT64_C(16),l35,&l51)))nx_fail(NX_NO_SITE,"desbordamiento al sumar");
 l52=nx_spot_at(l0,l51);
 l54=!l28;
 l53=l54;
 if(!l53)goto B93;
B91:;
 l55=l5>INT64_C(0);
 l53=l55;
B93:;
 if(!l53)goto B96;
B94:;
 if(NX_UNLIKELY(nx_mul_I64(l5,l3,&l56)))nx_fail(NX_NO_SITE,"desbordamiento al multiplicar");
 nx_spot_copy(l52,l4,l56);l57=0;
B96:;
 nx_spot_put_i64(l1,INT64_C(0),l52);l58=0;
 nx_spot_put_i64(l1,INT64_C(16),l38);l59=0;
 return 1;
B99:;
 goto B40;
 NX_UNREACHABLE();
}
static inline nx_unit nx_regions_full(nx_u64 l0,nx_i64 l1){
 nx_str l2; nx_i64 l3; nx_str l4; nx_str l5; nx_str l6; nx_unit l7;
 l2=nx_regions_s93;
 l3=nx_regions_left(l1);
 l4=nx_str_i64(l3);
 l5=nx_regions_s94;
 {const nx_str* a[3];a[0]=&l2;a[1]=&l4;a[2]=&l5;l6=nx_str_concat(3,a);}
 nx_spot_fail(l0,&l6);l7=0;
 nx_str_drop(&l6);l6.b=0;
 nx_str_drop(&l5);l5.b=0;
 nx_str_drop(&l4);l4.b=0;
 nx_str_drop(&l2);l2.b=0;
 return 0;
 NX_UNREACHABLE();
}
#endif
