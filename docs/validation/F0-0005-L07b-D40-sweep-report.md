# Barrido diferencial F5

```json
{
 "apis": null,
 "binaries": {
  "base-debug": {
   "path": "D:/nexo-work/sweep-bin-l07b-d40/base-debug.exe",
   "sha256": "5bf6b80271d2c704520038bc4ff510f51d0c688bbe42589c71d055f1fed276cd"
  },
  "base-release": {
   "path": "D:/nexo-work/sweep-bin-l07b-d40/base-release.exe",
   "sha256": "67b9963c933e1935040382d770371eaad48399069a0e563d23442805386bf6a0"
  },
  "cand-debug": {
   "path": "D:/nexo-work/sweep-bin-l07b-d40-final3/cand-debug.exe",
   "sha256": "128615b5231de6ff3185f6c51b0f20ea05411e11c6ad083da7de81eb2f6b7711"
  },
  "cand-release": {
   "path": "D:/nexo-work/sweep-bin-l07b-d40-final3/cand-release.exe",
   "sha256": "d3f7e782cf847a390d7ea525c73c0fcb2936f9b0f5129a9b3d08f128656c3031"
  }
 },
 "corpus_sha256": "6b1ef191edae6d6bbe3195efe2d2de734c072c1480d6a3a8a731328a10a5a2e0",
 "count": 20000,
 "exprs": null,
 "limit": 20000,
 "profile": "f0-0005-b-v1",
 "roles": null,
 "seed": 44
}
```

Programas: 20000

| Categoria | n |
|---|---|
| internal_error nuevo | 0 |
| perdida NETA (bloqueante) | 0 |
| perdida de diagnostico de base | 0 |
| correcto->distinto no explicado | 0 |
| transicion esperada | 28308 |
| mejora | 0 |
| divergencia debug/release | 0 |
| divergencia check/run | 0 |
| igual | 12923 |

## Grupos (rol x categoria) con programa minimo

### transicion esperada / array_elem :: regla L07b-barrera (n=820)

```
fn Main(){let t=true;var a=[true];let y=[7];Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / assign :: regla L07b-barrera (n=812)

```
fn Main(){let t=true;var a=[0];var z=0;z=true;Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / call_arg :: regla L07b-barrera (n=808)

```
fn Main(){let t=true;var a=[0];AssertEq(2*3-1,1);Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / closure_bool :: regla L07b-barrera (n=876)

```
fn Main(){let t=true;var a=[0];let f=fn ()->Bool{return 1+t;};Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / closure_ret :: regla L07b-barrera (n=940)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);let f=fn ()->I64{return (7);};}
```
debug/check: regla L07b-barrera

### transicion esperada / compound :: regla L07b-barrera (n=928)

```
fn Main(){let t=true;var a=[0];var z=0;z+=(1+2);Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / err :: regla L07b-barrera (n=888)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);let y:Result<I64,I64>=Err(true);}
```
debug/check: regla L07b-barrera

### transicion esperada / for_iter :: regla L07b-barrera (n=880)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);for i in (7)..<3{let z=1+t;}}
```
debug/check: regla L07b-barrera

### transicion esperada / if_cond :: regla L07b-barrera (n=860)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);if (-3){}}
```
debug/check: regla L07b-barrera

### transicion esperada / index_assign :: regla H1B-selector-logico (n=80)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);a[(not t)]=1;}
```
debug/check: regla H1B-selector-logico

### transicion esperada / index_assign :: regla L07b-barrera (n=796)

```
fn Main(){let t=true;var a=[0];a[true]=1;Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / index_nested :: regla H1B-selector-logico (n=72)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);let x=a[a[(not t)]];}
```
debug/check: regla H1B-selector-logico

### transicion esperada / index_nested :: regla L07b-barrera (n=800)

```
fn Main(){let t=true;var a=[0];let x=a[a[1<2]];Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / index_read :: regla H1B-selector-logico (n=128)

```
fn Main(){let t=true;var a=[0];let x=a[(not t)];Push(edit a,1);}
```
debug/check: regla H1B-selector-logico

### transicion esperada / index_read :: regla L07b-barrera (n=816)

```
fn Main(){let t=true;var a=[true];let x=a[7];Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / let_init :: regla L07b-barrera (n=848)

```
fn Main(){let t=true;var a=[true];let x=-3;Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / let_typed_bool :: regla L07b-barrera (n=752)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);let x:Bool=1+2;}
```
debug/check: regla L07b-barrera

### transicion esperada / let_typed_i64 :: regla L07b-barrera (n=968)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);let x:I64=((7));}
```
debug/check: regla L07b-barrera

### transicion esperada / match_scrut1 :: regla L07b-barrera (n=844)

```
fn Main(){let t=true;var a=[0];match (1<2){_=>{let z=1+t;}}Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / match_scrut2 :: regla L07b-barrera (n=1004)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);match ((1+t)){0=>{let z=1+t;},_=>{let z=2+t;}}}
```
debug/check: regla L07b-barrera

### transicion esperada / neg_paren :: regla L07b-barrera (n=776)

```
fn Main(){let t=true;var a=[true];Push(edit a,1);let x=-(-3);}
```
debug/check: regla L07b-barrera

### transicion esperada / not_paren :: regla L07b-barrera (n=792)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);let x=not (7);}
```
debug/check: regla L07b-barrera

### transicion esperada / ok :: regla L07b-barrera (n=920)

```
fn Main(){let t=true;var a=[[0]];Push(edit a[0],1);let y:Result<I64,I64>=Ok(1<2);}
```
debug/check: regla L07b-barrera

### transicion esperada / print_arg :: regla L07b-barrera (n=800)

```
fn Main(){let t=true;var a=[0];Print((not 1));Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / push_arg :: regla L07b-barrera (n=1188)

```
fn Main(){let t=true;var a=[0];Push(edit a,not t);}
```
debug/check: regla L07b-barrera

### transicion esperada / ret_fn :: regla L07b-barrera (n=800)

```
fn G()->I64{let t=true;let b=false;return not 1;}fn Main(){let t=true;var a=[0];let y=G();Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_2d_first :: regla L07b-barrera (n=144)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);let x=a[-3][0];}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_2d_outer :: regla L07b-barrera (n=144)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);let x=a[0][1<2];}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_outer_2d0 :: regla L07b-barrera (n=180)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);let x=a[(-3)][0];}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_outer_len :: regla L07b-barrera (n=180)

```
fn Main(){let t=true;var a=[[0]];let p=Pop(edit a);let x=Len(a[1<2]);}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_outer_neg :: regla L07b-barrera (n=132)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);let x=-a[((1<2))];}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_outer_not :: regla L07b-barrera (n=128)

```
fn Main(){let t=true;var a=[true];Push(edit a,1);let x=not a[7];}
```
debug/check: regla L07b-barrera

### transicion esperada / ridx_outer_not_par :: regla L07b-barrera (n=124)

```
fn Main(){let t=true;var a=[true];Push(edit a,1);let x=not (a[1<2] and t);}
```
debug/check: regla L07b-barrera

### transicion esperada / some :: regla L07b-barrera (n=952)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);let y:Option<I64>=Some((1<2));}
```
debug/check: regla L07b-barrera

### transicion esperada / while_cond :: regla L07b-barrera (n=724)

```
fn Main(){let t=true;var a=[0];while ((7)){break;}Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_2d_first :: regla L07b-barrera (n=648)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);a[7][0]=1;}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_2d_outer :: regla L07b-barrera (n=684)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);a[0][7]=true;}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_assign :: regla L07b-barrera (n=1168)

```
fn Main(){let t=true;var a=[0];a[1 and t]=1;Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_compound :: regla L07b-barrera (n=1092)

```
fn Main(){let t=true;var a=[0];a[true]+=1;Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_nested_sel :: regla L07b-barrera (n=1144)

```
fn Main(){let t=true;var a=[0];a[a[1+t]]=1;Push(edit a,1);}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_outer_comp_1d :: regla L07b-barrera (n=356)

```
fn Main(){let t=true;var a=[0];Push(edit a,1);a[t or t]+=a[0];}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_outer_comp_arr :: regla L07b-barrera (n=156)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);a[1+t][0]+=a[0];}
```
debug/check: regla L07b-barrera

### transicion esperada / widx_outer_comp_elem :: regla L07b-barrera (n=156)

```
fn Main(){let t=true;var a=[[0]];Push(edit a,1);a[1+t][0]+=a[0][0];}
```
debug/check: regla L07b-barrera
