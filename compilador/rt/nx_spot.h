#include <stdbool.h>
/* ---- Memoria por su dirección (std/raw.n) ---- */
#define NX_AT(at, o) ((char*)(intptr_t)((uint64_t)(at) + (uint64_t)(int64_t)(o)))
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
static inline int64_t nx_spot_at(int64_t at, int64_t off) { return (int64_t)((uint64_t)at + (uint64_t)off); }
static inline void nx_spot_copy(int64_t to, int64_t source, int64_t n) { memmove(NX_AT(to, 0), NX_AT(source, 0), (size_t)n); }
static inline void nx_spot_zero(int64_t at, int64_t n) { memset(NX_AT(at, 0), 0, (size_t)n); }
static inline int64_t nx_spot_new(int64_t n) { return (int64_t)(intptr_t)nx_alloc((size_t)n); }
static inline int64_t nx_spot_grow(int64_t at, int64_t n) { return (int64_t)(intptr_t)nx_realloc(NX_AT(at, 0), (size_t)n); }
/* Las tres que pueden no dar nada: entonces dan 0. */
static inline int64_t nx_spot_given(void* p) { if (p) NX_COUNT(); return (int64_t)(intptr_t)p; }
static inline int64_t nx_spot_try_new(int64_t n) { return nx_spot_given(nx_get((size_t)n)); }
static inline int64_t nx_spot_try_zero(int64_t n) { return nx_spot_given(nx_get_zero((size_t)n)); }
static inline int64_t nx_spot_try_grow(int64_t at, int64_t n) { return nx_spot_given(nx_get_more(NX_AT(at, 0), (size_t)n)); }
static inline void nx_spot_fail(uint64_t at, const nx_str* s) { nx_fail_str(at, s); }
static inline void nx_spot_free(int64_t at) { nx_free(NX_AT(at, 0)); }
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
