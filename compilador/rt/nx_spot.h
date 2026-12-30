#include <stdbool.h>
/* ---- Memoria por su dirección (std/raw.n) ---- */
#define NX_AT(at, o) NX_LAY(at, o)
#define NX_TO(at) ((void*)(intptr_t)(at)) /* también vale 0 */
static inline int8_t nx_spot_get_i8(int64_t at, int64_t off) { int8_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i8(int64_t at, int64_t off, int8_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint8_t nx_spot_get_u8(int64_t at, int64_t off) { uint8_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u8(int64_t at, int64_t off, uint8_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int16_t nx_spot_get_i16(int64_t at, int64_t off) { int16_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i16(int64_t at, int64_t off, int16_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint16_t nx_spot_get_u16(int64_t at, int64_t off) { uint16_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u16(int64_t at, int64_t off, uint16_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int32_t nx_spot_get_i32(int64_t at, int64_t off) { int32_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i32(int64_t at, int64_t off, int32_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint32_t nx_spot_get_u32(int64_t at, int64_t off) { uint32_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u32(int64_t at, int64_t off, uint32_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int64_t nx_spot_get_i64(int64_t at, int64_t off) { int64_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i64(int64_t at, int64_t off, int64_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint64_t nx_spot_get_u64(int64_t at, int64_t off) { uint64_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u64(int64_t at, int64_t off, uint64_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline float nx_spot_get_f32(int64_t at, int64_t off) { float v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_f32(int64_t at, int64_t off, float v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline double nx_spot_get_f64(int64_t at, int64_t off) { double v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_f64(int64_t at, int64_t off, double v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int64_t nx_spot_at(int64_t at, int64_t off) { return nx_lay_at(at, off); }
static inline void nx_spot_copy(int64_t to, int64_t source, int64_t n) { memmove(NX_AT(to, 0), NX_AT(source, 0), (size_t)n); }
static inline void nx_spot_zero(int64_t at, int64_t n) { memset(NX_AT(at, 0), 0, (size_t)n); }
static inline void nx_spot_share(int64_t at) { NX_HOLD(*(nx_i64*)(void*)NX_AT(at, 0)); }
static inline bool nx_spot_unshare(int64_t at) { return NX_LEAVE(*(nx_i64*)(void*)NX_AT(at, 0)); }
static inline bool nx_spot_only(int64_t at) { return NX_ALONE(*(nx_i64*)(void*)NX_AT(at, 0)); }
static inline int64_t nx_spot_unused(int64_t at) { nx_strbuf* b = (nx_strbuf*)(void*)NX_AT(at, 0); return NX_SPARE(b); }
static inline int64_t nx_spot_read(int64_t at) { return NX_READ((nx_i64*)(void*)NX_AT(at, 0)); }
static inline int64_t nx_spot_add(int64_t at, int64_t n) { return NX_ADD((nx_i64*)(void*)NX_AT(at, 0), n); }
static inline bool nx_spot_swap(int64_t at, int64_t old, int64_t now) { return NX_SWAP_IF((nx_i64*)(void*)NX_AT(at, 0), old, now); }
static inline uint64_t nx_spot_up(uint64_t x, int64_t n) { return x << (n & 63); }
static inline uint64_t nx_spot_down(uint64_t x, int64_t n) { return x >> (n & 63); }
static inline int64_t nx_spot_compare(int64_t a, int64_t b, int64_t n) { return memcmp(NX_AT(a, 0), NX_AT(b, 0), (size_t)n); }
static inline int64_t nx_spot_seek(int64_t at, uint8_t byte, int64_t n) { const char* hit = (const char*)memchr(NX_AT(at, 0), byte, (size_t)n); return hit ? hit - NX_AT(at, 0) : -1; }
static inline void nx_spot_out(int64_t at, int64_t n) { nx_out_bytes(NX_AT(at, 0), n); }
static inline void nx_spot_close_gate(void) { nx_gate_close(); }
static inline void nx_spot_open_gate(void) { nx_gate_open(); }
static inline void nx_spot_flush(void) { nx_out_flush(); }
/* Esperar deja que mientras se cambie un tipo. */
static inline void nx_spot_stand_still(void) { nx_hot_rest(); }
static inline void nx_spot_move_on(void) { nx_hot_back(); }
/* Memoria que se queda para siempre, o hasta `unlast`: no cuenta como reserva del programa. */
static inline int64_t nx_spot_lasting(int64_t at, int64_t n) { void* p = realloc(NX_TO(at), (size_t)n); if (!p) nx_oom(); return NX_ADDR(p); }
static inline void nx_spot_unlast(int64_t at) { free(NX_TO(at)); }
static inline int64_t nx_spot_free_cards(void) { return NX_ADDR(&nx_raw_spare); }
static inline bool nx_spot_add_text(int64_t to, int64_t at, int64_t n) { return nx_texts_add_bytes(to, at, n); }
static inline int64_t nx_spot_new(int64_t n) { return (int64_t)(intptr_t)nx_alloc((size_t)n); }
static inline int64_t nx_spot_twin(int64_t from, int64_t n) { void* p = nx_alloc((size_t)n); memcpy(p, NX_AT(from, 0), (size_t)n); return NX_ADDR(p); }
static inline int64_t nx_spot_grow(int64_t at, int64_t n) { return (int64_t)(intptr_t)nx_realloc(NX_TO(at), (size_t)n); }
/* Las tres que pueden no dar nada: entonces dan 0. */
static inline int64_t nx_spot_given(void* p) { if (p) NX_COUNT(); return (int64_t)(intptr_t)p; }
static inline int64_t nx_spot_try_new(int64_t n) { return nx_spot_given(nx_get((size_t)n)); }
static inline int64_t nx_spot_try_zero(int64_t n) { return nx_spot_given(nx_get_zero((size_t)n)); }
static inline int64_t nx_spot_try_grow(int64_t at, int64_t n) { return nx_spot_given(nx_get_more(NX_TO(at), (size_t)n)); }
static inline void nx_spot_unlock(int64_t at) { nx_unlock((nx_busy*)(void*)NX_AT(at, 0)); }
static inline uint64_t nx_spot_hash_bytes(uint64_t h, int64_t at, int64_t n) { return nx_texts_hash_bytes(h, at, n); }
static inline void nx_spot_fail(uint64_t at, const nx_str* s) { nx_fail_str(at, s); }
static inline void nx_spot_free(int64_t at) { nx_free(NX_TO(at)); }
static inline nx_str nx_spot_text(int64_t at) { return nx_str_copy((const nx_str*)(const void*)NX_AT(at, 0)); }
static inline void nx_spot_put_text(int64_t at, const nx_str* s) { *(nx_str*)(void*)NX_AT(at, 0) = nx_str_copy(s); }
static inline void nx_spot_drop_text(int64_t at) { nx_str_drop((nx_str*)(void*)NX_AT(at, 0)); }
static inline void nx_spot_hold_text(int64_t at) { (void)nx_str_copy((const nx_str*)(const void*)NX_AT(at, 0)); }
static inline bool nx_spot_same_text(int64_t a, int64_t b) { return nx_str_eq((const nx_str*)(const void*)NX_AT(a, 0), (const nx_str*)(const void*)NX_AT(b, 0)); }
static inline int64_t nx_spot_text_len(int64_t at) { return nx_str_n((const nx_str*)(const void*)NX_AT(at, 0)); }
static inline int64_t nx_spot_text_data(int64_t at) { return (int64_t)(intptr_t)nx_str_p((const nx_str*)(const void*)NX_AT(at, 0)); }
/* Los 64 bits de arriba de un producto, y cuántos ceros tiene un número por arriba y por abajo: 64 si es cero. */
#if defined(_MSC_VER) && !defined(__clang__)
static inline uint64_t nx_u64_high(uint64_t a, uint64_t b) { return __umulh(a, b); }
static inline int64_t nx_u64_leading(uint64_t x) { unsigned long i; return _BitScanReverse64(&i, x) ? 63 - (int64_t)i : 64; }
static inline int64_t nx_u64_trailing(uint64_t x) { unsigned long i; return _BitScanForward64(&i, x) ? (int64_t)i : 64; }
#else
static inline uint64_t nx_u64_high(uint64_t a, uint64_t b) { return (uint64_t)((unsigned __int128)a * b >> 64); }
static inline int64_t nx_u64_leading(uint64_t x) { return x ? __builtin_clzll(x) : 64; }
static inline int64_t nx_u64_trailing(uint64_t x) { return x ? __builtin_ctzll(x) : 64; }
#endif

/* ---- Números ---- */

static inline uint64_t nx_f64_bits(double x) { uint64_t bits; memcpy(&bits, &x, 8); return bits; }
static inline double nx_f64_of_bits(uint64_t bits) { double x; memcpy(&x, &bits, 8); return x; }
/* Un NaN sale siempre silencioso: al pasar de un tipo a otro, el procesador le enciende ese bit. */
static inline uint32_t nx_f32_quiet(uint32_t bits) { return (bits & 0x7fffffffu) > 0x7f800000u ? bits | 0x400000u : bits; }
static inline uint32_t nx_f32_bits(float x) { uint32_t bits; memcpy(&bits, &x, 4); return nx_f32_quiet(bits); }
static inline float nx_f32_of_bits(uint32_t bits) { float x; bits = nx_f32_quiet(bits); memcpy(&x, &bits, 4); return x; }
static inline void nx_float_unsign(double *x) { *x = nx_f64_of_bits(nx_f64_bits(*x) & ~(1ull << 63)); }
static inline double nx_math_sqrt(double x) { return sqrt(x); }
