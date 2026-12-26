/* Cifrado TLS para las conexiones de nx_net.h. src/tls.rs hace lo mismo en Rust.
 * Lo pone el sistema: OpenSSL en Linux y Schannel en Windows. Se carga la primera vez que hace falta: un programa que
 * no abre conexiones cifradas no lo toca, y al construirlo no hace falta tener nada instalado.
 * Aquí no se envía ni se recibe. Lo cifrado que llega entra con `nx_tls_feed` y lo que hay que enviar queda en `out`. */
#if (defined(NX_USE_net_secure) || defined(NX_USE_net_identity)) && !defined(NX_TLS)
#define NX_TLS

enum {
    NX_TLS_ADDRESS = -9501, /* como NX_BAD_ADDRESS */
    NX_NO_TLS = -9520,
    NX_CERT_DATE = -9521,
    NX_CERT_NAME = -9522,
    NX_CERT_UNKNOWN = -9523,
    NX_CERT_BAD = -9524,
    NX_TLS_REFUSED = -9525,
    NX_BAD_IDENTITY = -9526,
    NX_BAD_ROOTS = -9527
};
#define NX_TLS_MOST 16384 /* lo más que cabe en un registro, según el protocolo */

typedef struct NxKeys NxKeys; /* el certificado de un puerto y su clave: los comparten sus conexiones */
typedef struct {
    bool ready;     /* ya se han puesto de acuerdo */
    bool closed;    /* el otro lado se ha despedido */
    bool bye;       /* nosotros también */
    bool writing;   /* lo último que faltó fue poder enviar */
    int64_t failed; /* con qué error se quedó: ya no sirve */
    char *out;      /* por enviar: out[out_at..out_n] */
    int64_t out_at, out_n, out_room;
#ifdef _WIN32
    NxKeys *keys;
    void *roots;
    wchar_t *host;
    const void *seen;
    char *in;
    int64_t in_n, in_room;
    ULONG_PTR cred[2], ctx[2];
    bool begun, has_cred;
    unsigned long head, tail;
#else
    void *ssl, *rbio, *wbio;
#endif
} NxTls;

/* Sitio para `n` bytes más. */
static char *nx_tls_room(char **p, int64_t used, int64_t *room, int64_t n) {
    if (*room - used < n) {
        *room = used + n > *room * 2 ? used + n : *room * 2;
        *p = (char *)nx_realloc(*p, (size_t)*room);
    }
    return *p + used;
}
static char *nx_tls_out(NxTls *t, int64_t n) {
    if (t->out_at == t->out_n) t->out_at = t->out_n = 0;
    return nx_tls_room(&t->out, t->out_n, &t->out_room, n);
}
/* Lo que ocupa el primer certificado, o la clave, de `p`; 0 si no hay ninguno entero. */
static int64_t nx_tls_der(const uint8_t *p, int64_t n) {
    int64_t size = 0, k, i;
    if (n < 2 || p[0] != 0x30) return 0;
    if (p[1] < 0x80) return p[1] + 2 <= n ? p[1] + 2 : 0;
    k = p[1] & 0x7f;
    if (k < 1 || k > 4 || n < 2 + k) return 0;
    for (i = 0; i < k; i++) size = size << 8 | p[2 + i];
    size += 2 + k;
    return size <= n ? size : 0;
}
static bool nx_tls_load(void);
static NxTls *nx_tls_made(void) { return (NxTls *)nx_zalloc(sizeof(NxTls)); }

#ifndef _WIN32
#include <dlfcn.h>
#define NX_SSL_LIST(X) \
    X(void *, TLS_client_method, (void)) \
    X(void *, TLS_server_method, (void)) \
    X(void *, SSL_CTX_new, (const void *)) \
    X(void, SSL_CTX_free, (void *)) \
    X(long, SSL_CTX_ctrl, (void *, int, long, void *)) \
    X(unsigned long, SSL_CTX_set_options, (void *, unsigned long)) \
    X(int, SSL_CTX_set_default_verify_paths, (void *)) \
    X(void, SSL_CTX_set_verify, (void *, int, void *)) \
    X(void *, SSL_CTX_get_cert_store, (void *)) \
    X(int, SSL_CTX_use_certificate, (void *, void *)) \
    X(int, SSL_CTX_use_PrivateKey, (void *, void *)) \
    X(int, SSL_CTX_check_private_key, (void *)) \
    X(void *, SSL_new, (void *)) \
    X(void, SSL_free, (void *)) \
    X(long, SSL_ctrl, (void *, int, long, void *)) \
    X(void *, SSL_get0_param, (void *)) \
    X(void, SSL_set_bio, (void *, void *, void *)) \
    X(void, SSL_set_connect_state, (void *)) \
    X(void, SSL_set_accept_state, (void *)) \
    X(int, SSL_do_handshake, (void *)) \
    X(int, SSL_read, (void *, void *, int)) \
    X(int, SSL_write, (void *, const void *, int)) \
    X(int, SSL_shutdown, (void *)) \
    X(int, SSL_get_error, (const void *, int)) \
    X(long, SSL_get_verify_result, (const void *)) \
    X(void *, BIO_new, (const void *)) \
    X(void *, BIO_s_mem, (void)) \
    X(int, BIO_read, (void *, void *, int)) \
    X(int, BIO_write, (void *, const void *, int)) \
    X(long, BIO_ctrl, (void *, int, long, void *)) \
    X(void *, d2i_X509, (void *, const uint8_t **, long)) \
    X(void, X509_free, (void *)) \
    X(int, X509_STORE_add_cert, (void *, void *)) \
    X(int, X509_VERIFY_PARAM_set1_host, (void *, const char *, size_t)) \
    X(int, X509_VERIFY_PARAM_set1_ip_asc, (void *, const char *)) \
    X(void, X509_VERIFY_PARAM_set_hostflags, (void *, unsigned)) \
    X(void *, d2i_AutoPrivateKey, (void *, const uint8_t **, long)) \
    X(void, EVP_PKEY_free, (void *)) \
    X(void, ERR_clear_error, (void))
#define X(result, name, args) result(*name) args;
static struct { NX_SSL_LIST(X) void *system; int state; } nx_ssl; /* `system`: para confiar en quien confíe el sistema */
#undef X

static void *nx_tls_side(void *method) {
    void *ctx = nx_ssl.SSL_CTX_new(method);
    if (!ctx) nx_panic("OpenSSL no puede preparar el cifrado");
    nx_ssl.SSL_CTX_ctrl(ctx, 123, 0x0303, NULL);     /* SSL_CTX_set_min_proto_version: TLS 1.2 */
    nx_ssl.SSL_CTX_set_options(ctx, 0x40000000UL);   /* SSL_OP_NO_RENEGOTIATION */
    return ctx;
}
static bool nx_tls_load(void) {
    nx_gate_close();
    if (!nx_ssl.state) {
#ifdef __APPLE__
        /* macOS no trae uno que se pueda usar: el de Homebrew, enlazado o no, o el de MacPorts */
        const char *names[] = { "libssl.3.dylib", "/opt/homebrew/opt/openssl@3/lib/libssl.3.dylib", "/usr/local/opt/openssl@3/lib/libssl.3.dylib", "/opt/homebrew/lib/libssl.3.dylib", "/usr/local/lib/libssl.3.dylib", "/opt/local/lib/libssl.3.dylib", 0 };
#else
        const char *names[] = { "libssl.so.3", "libssl.so.1.1", "libssl.so", 0 };
#endif
        void *lib = NULL;
        for (int i = 0; names[i] && !lib; i++) lib = dlopen(names[i], RTLD_NOW | RTLD_LOCAL);
        bool all = lib != NULL;
#define X(result, name, args) if (all) { *(void **)&nx_ssl.name = dlsym(lib, #name); all = nx_ssl.name != NULL; }
        NX_SSL_LIST(X)
#undef X
        if (all) {
            nx_ssl.system = nx_tls_side(nx_ssl.TLS_client_method());
            nx_ssl.SSL_CTX_set_verify(nx_ssl.system, 1, NULL);
            nx_ssl.SSL_CTX_set_default_verify_paths(nx_ssl.system);
        }
        nx_ssl.state = all ? 1 : 2;
    }
    nx_gate_open();
    return nx_ssl.state == 1;
}

static NxTls *nx_tls_begin(void *ctx) {
    NxTls *t = nx_tls_made();
    t->ssl = nx_ssl.SSL_new(ctx);
    t->rbio = nx_ssl.BIO_new(nx_ssl.BIO_s_mem());
    t->wbio = nx_ssl.BIO_new(nx_ssl.BIO_s_mem());
    if (!t->ssl || !t->rbio || !t->wbio) nx_panic("OpenSSL no puede preparar el cifrado");
    nx_ssl.SSL_set_bio(t->ssl, t->rbio, t->wbio);
    return t;
}
/* Para llamar a `host`. Con `only`, solo valen las autoridades de `roots`. */
static NxTls *nx_tls_calling(const char *host, const uint8_t *roots, int64_t n, bool only, int64_t *code) {
    if (!nx_tls_load()) { *code = NX_NO_TLS; return NULL; }
    nx_ssl.ERR_clear_error();
    void *ctx = nx_ssl.system;
    if (only) {
        ctx = nx_tls_side(nx_ssl.TLS_client_method());
        nx_ssl.SSL_CTX_set_verify(ctx, 1, NULL);
        do {
            int64_t size = nx_tls_der(roots, n);
            const uint8_t *p = roots;
            void *x = size ? nx_ssl.d2i_X509(NULL, &p, (long)size) : NULL;
            if (!x) { nx_ssl.SSL_CTX_free(ctx); *code = NX_BAD_ROOTS; return NULL; }
            nx_ssl.X509_STORE_add_cert(nx_ssl.SSL_CTX_get_cert_store(ctx), x);
            nx_ssl.X509_free(x);
            roots += size;
            n -= size;
        } while (n);
    }
    NxTls *t = nx_tls_begin(ctx);
    if (only) nx_ssl.SSL_CTX_free(ctx);
    void *param = nx_ssl.SSL_get0_param(t->ssl);
    nx_ssl.X509_VERIFY_PARAM_set_hostflags(param, 4); /* X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS */
    if (!nx_ssl.X509_VERIFY_PARAM_set1_ip_asc(param, host)) {
        nx_ssl.ERR_clear_error();
        /* SSL_set_tlsext_host_name. Sin nombre que comprobar no se sigue. */
        if (!nx_ssl.X509_VERIFY_PARAM_set1_host(param, host, 0) || !nx_ssl.SSL_ctrl(t->ssl, 55, 0, (void *)host)) t->failed = NX_TLS_ADDRESS;
    }
    nx_ssl.SSL_set_connect_state(t->ssl);
    return t;
}
static NxKeys *nx_tls_keys(const uint8_t *certs, int64_t n, const uint8_t *key, int64_t key_n, int64_t *code) {
    if (!nx_tls_load()) { *code = NX_NO_TLS; return NULL; }
    nx_ssl.ERR_clear_error();
    void *ctx = nx_tls_side(nx_ssl.TLS_server_method());
    void *pkey = nx_ssl.d2i_AutoPrivateKey(NULL, &key, (long)key_n);
    bool good = pkey && n, first = true;
    while (good && n) {
        int64_t size = nx_tls_der(certs, n);
        const uint8_t *p = certs;
        void *x = size ? nx_ssl.d2i_X509(NULL, &p, (long)size) : NULL;
        if (!x) { good = false; break; }
        if (first) { good = nx_ssl.SSL_CTX_use_certificate(ctx, x) == 1; nx_ssl.X509_free(x); }
        else if (!nx_ssl.SSL_CTX_ctrl(ctx, 89, 0, x)) { good = false; nx_ssl.X509_free(x); } /* SSL_CTX_add0_chain_cert */
        first = false;
        certs += size;
        n -= size;
    }
    good = good && nx_ssl.SSL_CTX_use_PrivateKey(ctx, pkey) == 1 && nx_ssl.SSL_CTX_check_private_key(ctx) == 1;
    if (pkey) nx_ssl.EVP_PKEY_free(pkey);
    if (good) return (NxKeys *)ctx;
    nx_ssl.SSL_CTX_free(ctx);
    *code = NX_BAD_IDENTITY;
    return NULL;
}
static void nx_tls_keys_drop(NxKeys *k) { if (k) nx_ssl.SSL_CTX_free(k); }
/* Para contestar a quien llama a un puerto. */
static NxTls *nx_tls_called(NxKeys *k) {
    NxTls *t = nx_tls_begin(k);
    nx_ssl.SSL_set_accept_state(t->ssl);
    return t;
}
static void nx_tls_drain(NxTls *t) {
    long n = nx_ssl.BIO_ctrl(t->wbio, 10, 0, NULL); /* BIO_pending */
    if (n <= 0) return;
    int got = nx_ssl.BIO_read(t->wbio, nx_tls_out(t, n), (int)n);
    if (got > 0) t->out_n += got;
}
static void nx_tls_feed(NxTls *t, const char *p, int64_t n) { nx_ssl.BIO_write(t->rbio, p, (int)n); }
static int64_t nx_tls_why(NxTls *t) {
    switch (nx_ssl.SSL_get_verify_result(t->ssl)) {
    case 0: return NX_TLS_REFUSED;
    case 9: case 10: return NX_CERT_DATE;
    case 62: case 63: case 64: return NX_CERT_NAME;
    case 2: case 18: case 19: case 20: case 21: return NX_CERT_UNKNOWN;
    default: return NX_CERT_BAD;
    }
}
/* Avanza el acuerdo: 1 si está, 0 si falta que llegue algo. */
static int64_t nx_tls_shake(NxTls *t) {
    nx_ssl.ERR_clear_error();
    int r = nx_ssl.SSL_do_handshake(t->ssl);
    nx_tls_drain(t);
    if (r == 1) { t->ready = true; return 1; }
    int e = nx_ssl.SSL_get_error(t->ssl, r);
    return e == 2 || e == 3 ? 0 : (t->failed = nx_tls_why(t)); /* SSL_ERROR_WANT_READ, SSL_ERROR_WANT_WRITE */
}
/* Descifra lo que haya entero, en `p`, donde caben NX_TLS_MOST bytes. 0 si no hay nada todavía o el otro lado acabó (`closed`). */
static int64_t nx_tls_open(NxTls *t, char *p) {
    nx_ssl.ERR_clear_error();
    int r = nx_ssl.SSL_read(t->ssl, p, NX_TLS_MOST);
    nx_tls_drain(t);
    if (r > 0) return r;
    int e = nx_ssl.SSL_get_error(t->ssl, r);
    if (e == 6) { t->closed = true; return 0; } /* SSL_ERROR_ZERO_RETURN */
    return e == 2 || e == 3 ? 0 : (t->failed = NX_TLS_REFUSED);
}
/* Cifra NX_TLS_MOST bytes como mucho. */
static int64_t nx_tls_seal(NxTls *t, const char *p, int64_t n) {
    nx_ssl.ERR_clear_error();
    int r = nx_ssl.SSL_write(t->ssl, p, (int)n);
    nx_tls_drain(t);
    return r == n ? 0 : (t->failed = NX_TLS_REFUSED);
}
static void nx_tls_goodbye(NxTls *t) {
    nx_ssl.ERR_clear_error();
    nx_ssl.SSL_shutdown(t->ssl);
    nx_tls_drain(t);
}
static void nx_tls_end(NxTls *t) { nx_ssl.SSL_free(t->ssl); }

#else /* Windows */
#define SECURITY_WIN32
#include <wincrypt.h>
#include <security.h>
#include <schannel.h>
#include <ncrypt.h>
/* Lo que falta en algunas cabeceras. */
typedef struct { DWORD cAlpnIds; void *rgstrAlpnIds; DWORD grbitDisabledProtocols, cDisabledCrypto; void *pDisabledCrypto; DWORD dwFlags; } NxTlsParameters;
typedef struct {
    DWORD dwVersion, dwCredFormat, cCreds; PCCERT_CONTEXT *paCred; HCERTSTORE hRootStore; DWORD cMappers; void **aphMappers;
    DWORD dwSessionLifespan, dwFlags, cTlsParameters; NxTlsParameters *pTlsParameters;
} NxTlsCred;
#define NX_SEC_LIST(X) \
    X(sec, SECURITY_STATUS, AcquireCredentialsHandleW, (LPWSTR, LPWSTR, ULONG, void *, void *, SEC_GET_KEY_FN, void *, PCredHandle, PTimeStamp)) \
    X(sec, SECURITY_STATUS, FreeCredentialsHandle, (PCredHandle)) \
    X(sec, SECURITY_STATUS, InitializeSecurityContextW, (PCredHandle, PCtxtHandle, LPWSTR, ULONG, ULONG, ULONG, PSecBufferDesc, ULONG, PCtxtHandle, PSecBufferDesc, ULONG *, PTimeStamp)) \
    X(sec, SECURITY_STATUS, AcceptSecurityContext, (PCredHandle, PCtxtHandle, PSecBufferDesc, ULONG, ULONG, PCtxtHandle, PSecBufferDesc, ULONG *, PTimeStamp)) \
    X(sec, SECURITY_STATUS, DeleteSecurityContext, (PCtxtHandle)) \
    X(sec, SECURITY_STATUS, FreeContextBuffer, (void *)) \
    X(sec, SECURITY_STATUS, QueryContextAttributesW, (PCtxtHandle, ULONG, void *)) \
    X(sec, SECURITY_STATUS, ApplyControlToken, (PCtxtHandle, PSecBufferDesc)) \
    X(sec, SECURITY_STATUS, EncryptMessage, (PCtxtHandle, ULONG, PSecBufferDesc, ULONG)) \
    X(sec, SECURITY_STATUS, DecryptMessage, (PCtxtHandle, PSecBufferDesc, ULONG, ULONG *)) \
    X(crypt, HCERTSTORE, CertOpenStore, (LPCSTR, DWORD, HCRYPTPROV_LEGACY, DWORD, const void *)) \
    X(crypt, BOOL, CertCloseStore, (HCERTSTORE, DWORD)) \
    X(crypt, BOOL, CertAddEncodedCertificateToStore, (HCERTSTORE, DWORD, const BYTE *, DWORD, DWORD, PCCERT_CONTEXT *)) \
    X(crypt, BOOL, CertFreeCertificateContext, (PCCERT_CONTEXT)) \
    X(crypt, BOOL, CertSetCertificateContextProperty, (PCCERT_CONTEXT, DWORD, DWORD, const void *)) \
    X(crypt, BOOL, CertCreateCertificateChainEngine, (PCERT_CHAIN_ENGINE_CONFIG, HCERTCHAINENGINE *)) \
    X(crypt, void, CertFreeCertificateChainEngine, (HCERTCHAINENGINE)) \
    X(crypt, BOOL, CertGetCertificateChain, (HCERTCHAINENGINE, PCCERT_CONTEXT, LPFILETIME, HCERTSTORE, PCERT_CHAIN_PARA, DWORD, LPVOID, PCCERT_CHAIN_CONTEXT *)) \
    X(crypt, void, CertFreeCertificateChain, (PCCERT_CHAIN_CONTEXT)) \
    X(crypt, BOOL, CertVerifyCertificateChainPolicy, (LPCSTR, PCCERT_CHAIN_CONTEXT, PCERT_CHAIN_POLICY_PARA, PCERT_CHAIN_POLICY_STATUS)) \
    X(crypt, BOOL, CryptAcquireCertificatePrivateKey, (PCCERT_CONTEXT, DWORD, void *, ULONG_PTR *, DWORD *, BOOL *)) \
    X(keys, SECURITY_STATUS, NCryptOpenStorageProvider, (ULONG_PTR *, LPCWSTR, DWORD)) \
    X(keys, SECURITY_STATUS, NCryptImportKey, (ULONG_PTR, ULONG_PTR, LPCWSTR, void *, ULONG_PTR *, PBYTE, DWORD, DWORD)) \
    X(keys, SECURITY_STATUS, NCryptOpenKey, (ULONG_PTR, ULONG_PTR *, LPCWSTR, DWORD, DWORD)) \
    X(keys, SECURITY_STATUS, NCryptEnumKeys, (ULONG_PTR, LPCWSTR, void **, void **, DWORD)) \
    X(keys, SECURITY_STATUS, NCryptDeleteKey, (ULONG_PTR, DWORD)) \
    X(keys, SECURITY_STATUS, NCryptFreeBuffer, (void *)) \
    X(keys, SECURITY_STATUS, NCryptFreeObject, (ULONG_PTR))
#define X(lib, result, name, args) result(WINAPI *name) args;
static struct { NX_SEC_LIST(X) int state; } nx_ssl;
#undef X
#define NX_PROVIDER L"Microsoft Software Key Storage Provider"

static bool nx_tls_load(void) {
    nx_gate_close();
    if (!nx_ssl.state) {
        HMODULE sec = LoadLibraryExA("secur32.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32), crypt = LoadLibraryExA("crypt32.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32),
                keys = LoadLibraryExA("ncrypt.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
        bool all = sec && crypt && keys;
#define X(lib, result, name, args) if (all) { *(FARPROC *)&nx_ssl.name = GetProcAddress(lib, #name); all = nx_ssl.name != NULL; }
        NX_SEC_LIST(X)
#undef X
        nx_ssl.state = all ? 1 : 2;
    }
    nx_gate_open();
    return nx_ssl.state == 1;
}

/* Con TLS 1.2 y 1.3; en un Windows que no conoce el 1.3, con 1.2. */
static bool nx_tls_cred(PCCERT_CONTEXT cert, ULONG_PTR out[2]) {
    DWORD server = cert != NULL, flags = 0x00400000 | (server ? 0x2 | 0x10000 : 0x8 | 0x10); /* fuerte; sin cuentas del sistema y con lo que hay entre él y la raíz; el certificado se mira aquí */
    LPWSTR name = (LPWSTR)L"Microsoft Unified Security Protocol Provider";
    NxTlsParameters parameters = { 0 };
    parameters.grbitDisabledProtocols = ~(DWORD)(server ? 0x400 | 0x1000 : 0x800 | 0x2000);
    NxTlsCred now = { 0 };
    now.dwVersion = 5;
    now.cCreds = server;
    now.paCred = server ? &cert : NULL;
    now.dwFlags = flags;
    now.cTlsParameters = 1;
    now.pTlsParameters = &parameters;
    if (nx_ssl.AcquireCredentialsHandleW(NULL, name, server ? 1 : 2, NULL, &now, NULL, NULL, (PCredHandle)out, NULL) == 0) return true;
    SCHANNEL_CRED old;
    memset(&old, 0, sizeof old);
    old.dwVersion = 4;
    old.cCreds = server;
    old.paCred = server ? &cert : NULL;
    old.grbitEnabledProtocols = server ? 0x400 : 0x800;
    old.dwFlags = flags;
    return nx_ssl.AcquireCredentialsHandleW(NULL, name, server ? 1 : 2, NULL, &old, NULL, NULL, (PCredHandle)out, NULL) == 0;
}
/* Los certificados de `p`, en un almacén de la memoria. El primero, en `*first`. */
static HCERTSTORE nx_tls_store(const uint8_t *p, int64_t n, PCCERT_CONTEXT *first) {
    HCERTSTORE store = nx_ssl.CertOpenStore((LPCSTR)2, 0, 0, 0, NULL); /* CERT_STORE_PROV_MEMORY */
    bool good = store && n;
    while (good && n) {
        int64_t size = nx_tls_der(p, n);
        good = size && nx_ssl.CertAddEncodedCertificateToStore(store, X509_ASN_ENCODING, p, (DWORD)size, CERT_STORE_ADD_ALWAYS, first && !*first ? first : NULL);
        p += size;
        n -= size;
    }
    if (good) return store;
    if (first && *first) { nx_ssl.CertFreeCertificateContext(*first); *first = NULL; }
    if (store) nx_ssl.CertCloseStore(store, 0);
    return NULL;
}
static NxTls *nx_tls_calling(const char *host, const uint8_t *roots, int64_t n, bool only, int64_t *code) {
    if (!nx_tls_load()) { *code = NX_NO_TLS; return NULL; }
    HCERTSTORE store = NULL;
    if (only && !(store = nx_tls_store(roots, n, NULL))) { *code = NX_BAD_ROOTS; return NULL; }
    NxTls *t = nx_tls_made();
    int wide = MultiByteToWideChar(CP_UTF8, 0, host, -1, NULL, 0);
    t->host = (wchar_t *)nx_alloc((size_t)(wide < 1 ? 1 : wide) * sizeof(wchar_t));
    t->host[0] = 0;
    MultiByteToWideChar(CP_UTF8, 0, host, -1, t->host, wide);
    t->roots = store;
    t->has_cred = nx_tls_cred(NULL, t->cred);
    if (!t->has_cred) t->failed = NX_NO_TLS;
    else if (!t->host[0]) t->failed = NX_TLS_ADDRESS;
    return t;
}

struct NxKeys { volatile LONG users; PCCERT_CONTEXT cert; HCERTSTORE store; ULONG_PTR provider, key, cred[2]; bool has_cred; };
static void nx_tls_keys_drop(NxKeys *k) {
    if (!k || InterlockedDecrement(&k->users)) return;
    if (k->has_cred) nx_ssl.FreeCredentialsHandle((PCredHandle)k->cred);
    if (k->cert) nx_ssl.CertFreeCertificateContext(k->cert);
    if (k->store) nx_ssl.CertCloseStore(k->store, 0);
    if (k->key && nx_ssl.NCryptDeleteKey(k->key, 0) != 0) nx_ssl.NCryptFreeObject(k->key);
    if (k->provider) nx_ssl.NCryptFreeObject(k->provider);
    nx_free(k);
}
/* Schannel no usa claves que solo estén en la memoria: hay que guardarla en el almacén de claves del usuario, cifrada por
 * Windows, y se borra al cerrar el puerto. Las de un programa que se cortó sin cerrar las borra el siguiente. */
static void nx_tls_sweep(ULONG_PTR provider) {
    struct { LPWSTR name, algorithm; DWORD spec, flags; } *one = NULL;
    void *state = NULL;
    while (nx_ssl.NCryptEnumKeys(provider, NULL, (void **)&one, &state, 0x40) == 0) {
        if (wcsncmp(one->name, L"nexo-tls-", 9) == 0) {
            HANDLE owner = OpenProcess(0x1000, FALSE, wcstoul(one->name + 9, NULL, 10)); /* PROCESS_QUERY_LIMITED_INFORMATION */
            DWORD end = STILL_ACTIVE;
            bool gone = owner ? GetExitCodeProcess(owner, &end) && end != STILL_ACTIVE : GetLastError() == ERROR_INVALID_PARAMETER;
            ULONG_PTR key = 0;
            if (owner) CloseHandle(owner);
            if (gone && nx_ssl.NCryptOpenKey(provider, &key, one->name, 0, 0x40) == 0 && nx_ssl.NCryptDeleteKey(key, 0) != 0) nx_ssl.NCryptFreeObject(key);
        }
        nx_ssl.NCryptFreeBuffer(one);
    }
    if (state) nx_ssl.NCryptFreeBuffer(state);
}
static NxKeys *nx_tls_keys(const uint8_t *certs, int64_t n, const uint8_t *key, int64_t key_n, int64_t *code) {
    static volatile LONG made;
    if (!nx_tls_load()) { *code = NX_NO_TLS; return NULL; }
    NxKeys *k = (NxKeys *)nx_zalloc(sizeof *k);
    wchar_t name[64];
    swprintf(name, 64, L"nexo-tls-%lu-%ld", GetCurrentProcessId(), InterlockedIncrement(&made));
    struct { ULONG size, kind; void *p; } named = { (ULONG)((wcslen(name) + 1) * sizeof *name), 45, name }; /* NCRYPTBUFFER_PKCS_KEY_NAME */
    struct { ULONG version, count; void *all; } list = { 0, 1, &named };
    CRYPT_KEY_PROV_INFO info = { 0 };
    ULONG_PTR found = 0;
    DWORD spec = 0;
    BOOL ours = FALSE;
    info.pwszContainerName = name;
    info.pwszProvName = (LPWSTR)NX_PROVIDER;
    k->users = 1;
    k->store = nx_tls_store(certs, n, &k->cert);
    bool good = k->store && nx_ssl.NCryptOpenStorageProvider(&k->provider, NX_PROVIDER, 0) == 0;
    if (good) nx_tls_sweep(k->provider);
    good = good && nx_ssl.NCryptImportKey(k->provider, 0, L"PKCS8_PRIVATEKEY", &list, &k->key, (PBYTE)key, (DWORD)key_n, 0x40 | 0x80) == 0 /* callada y encima de otra */
        && nx_ssl.CertSetCertificateContextProperty(k->cert, 2, 0, &info)                                          /* CERT_KEY_PROV_INFO_PROP_ID */
        && nx_ssl.CryptAcquireCertificatePrivateKey(k->cert, 0x4 | 0x40 | 0x40000, NULL, &found, &spec, &ours);    /* ¿va con el certificado? */
    if (ours && found) nx_ssl.NCryptFreeObject(found);
    k->has_cred = good && nx_tls_cred(k->cert, k->cred);
    if (k->has_cred) return k;
    nx_tls_keys_drop(k);
    *code = NX_BAD_IDENTITY;
    return NULL;
}
static NxTls *nx_tls_called(NxKeys *k) {
    NxTls *t = nx_tls_made();
    InterlockedIncrement(&k->users);
    t->keys = k;
    return t;
}
static void nx_tls_feed(NxTls *t, const char *p, int64_t n) {
    memcpy(nx_tls_room(&t->in, t->in_n, &t->in_room, n), p, (size_t)n);
    t->in_n += n;
}
/* Quita lo ya usado: queda lo que diga `extra`, que está al final. */
static void nx_tls_used(NxTls *t, int64_t extra) {
    if (extra) memmove(t->in, t->in + t->in_n - extra, (size_t)extra);
    t->in_n = extra;
}
/* ¿Es de fiar el certificado, y es del equipo al que se llama? */
static int64_t nx_tls_verify(NxTls *t) {
    PCCERT_CONTEXT cert = NULL, before = (PCCERT_CONTEXT)t->seen;
    if (nx_ssl.QueryContextAttributesW((PCtxtHandle)t->ctx, SECPKG_ATTR_REMOTE_CERT_CONTEXT, &cert) != 0 || !cert) return NX_CERT_BAD;
    if (before && before->cbCertEncoded == cert->cbCertEncoded && memcmp(before->pbCertEncoded, cert->pbCertEncoded, cert->cbCertEncoded) == 0) {
        nx_ssl.CertFreeCertificateContext(cert);
        return 0;
    }
    HCERTCHAINENGINE engine = NULL;
    PCCERT_CHAIN_CONTEXT chain = NULL;
    LPSTR use = (LPSTR)"1.3.6.1.5.5.7.3.1";
    CERT_CHAIN_PARA para;
    HTTPSPolicyCallbackData https;
    CERT_CHAIN_POLICY_PARA policy;
    CERT_CHAIN_POLICY_STATUS status;
    memset(&para, 0, sizeof para);
    memset(&https, 0, sizeof https);
    memset(&policy, 0, sizeof policy);
    memset(&status, 0, sizeof status);
    para.cbSize = sizeof para;
    para.RequestedUsage.dwType = USAGE_MATCH_TYPE_OR;
    para.RequestedUsage.Usage.cUsageIdentifier = 1;
    para.RequestedUsage.Usage.rgpszUsageIdentifier = &use;
    https.cbStruct = sizeof https;
    https.dwAuthType = 2; /* AUTHTYPE_SERVER */
    https.pwszServerName = t->host;
    policy.cbSize = sizeof policy;
    policy.pvExtraPolicyPara = &https;
    status.cbSize = sizeof status;
    int64_t code = NX_CERT_BAD;
    bool good = true;
    if (t->roots) {
        CERT_CHAIN_ENGINE_CONFIG config;
        memset(&config, 0, sizeof config);
        config.cbSize = sizeof config;
        config.hExclusiveRoot = (HCERTSTORE)t->roots;
        good = nx_ssl.CertCreateCertificateChainEngine(&config, &engine);
    }
    /* Con autoridades propias no se busca nada en la red. */
    if (good && nx_ssl.CertGetCertificateChain(engine, cert, NULL, cert->hCertStore, &para, t->roots ? CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL : 0, NULL, &chain)
        && nx_ssl.CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, chain, &policy, &status)) {
        switch ((DWORD)status.dwError) {
        case 0: code = 0; break;
        case 0x800B0101: case 0x800B0102: code = NX_CERT_DATE; break;
        case 0x800B010F: code = NX_CERT_NAME; break;
        case 0x800B0109: case 0x800B010A: case 0x800B0112: code = NX_CERT_UNKNOWN; break;
        }
    }
    if (chain) nx_ssl.CertFreeCertificateChain(chain);
    if (engine) nx_ssl.CertFreeCertificateChainEngine(engine);
    if (before) nx_ssl.CertFreeCertificateContext(before);
    t->seen = cert;
    return code;
}
/* Una vuelta del acuerdo, o la despedida, que va igual. */
static SECURITY_STATUS nx_tls_turn(NxTls *t, PSecBufferDesc in) {
    SecBuffer made[2] = { { 0, SECBUFFER_TOKEN, NULL }, { 0, SECBUFFER_ALERT, NULL } };
    SecBufferDesc out = { SECBUFFER_VERSION, 2, made };
    ULONG got = 0;
    PCtxtHandle now = t->begun ? (PCtxtHandle)t->ctx : NULL;
    SECURITY_STATUS s = t->keys
        ? nx_ssl.AcceptSecurityContext((PCredHandle)t->keys->cred, now, in, 0x4 | 0x8 | 0x10 | 0x100 | 0x8000 | 0x10000, 0, (PCtxtHandle)t->ctx, &out, &got, NULL)
        : nx_ssl.InitializeSecurityContextW((PCredHandle)t->cred, now, t->host, 0x4 | 0x8 | 0x10 | 0x80 | 0x100 | 0x4000 | 0x8000 | 0x80000, 0, 0, in, 0, (PCtxtHandle)t->ctx, &out, &got, NULL);
    if (s >= 0) t->begun = true;
    for (int i = 0; i < 2; i++) {
        if (made[i].pvBuffer && made[i].cbBuffer) {
            memcpy(nx_tls_out(t, made[i].cbBuffer), made[i].pvBuffer, made[i].cbBuffer);
            t->out_n += made[i].cbBuffer;
        }
        if (made[i].pvBuffer) nx_ssl.FreeContextBuffer(made[i].pvBuffer);
    }
    return s;
}
static int64_t nx_tls_shake(NxTls *t) {
    for (int asked = 0;;) {
        if (!t->in_n && (t->keys || t->begun)) return 0;
        SecBuffer have[2] = { { (ULONG)t->in_n, SECBUFFER_TOKEN, t->in }, { 0, SECBUFFER_EMPTY, NULL } };
        SecBufferDesc in = { SECBUFFER_VERSION, 2, have };
        SECURITY_STATUS s = nx_tls_turn(t, t->keys || t->begun ? &in : NULL);
        if (s == SEC_E_INCOMPLETE_MESSAGE) return 0;
        /* Piden un certificado a quien llama: se sigue sin él. */
        if (s == SEC_I_INCOMPLETE_CREDENTIALS && !asked++) continue;
        if (s != SEC_E_OK && s != SEC_I_CONTINUE_NEEDED) return t->failed = NX_TLS_REFUSED;
        nx_tls_used(t, have[1].BufferType == SECBUFFER_EXTRA ? have[1].cbBuffer : 0);
        if (s == SEC_I_CONTINUE_NEEDED) continue;
        SecPkgContext_StreamSizes sizes;
        if (nx_ssl.QueryContextAttributesW((PCtxtHandle)t->ctx, SECPKG_ATTR_STREAM_SIZES, &sizes) != 0) return t->failed = NX_TLS_REFUSED;
        t->head = sizes.cbHeader;
        t->tail = sizes.cbTrailer;
        if (!t->keys && (t->failed = nx_tls_verify(t)) != 0) return t->failed;
        t->ready = true;
        return 1;
    }
}
static int64_t nx_tls_open(NxTls *t, char *p) {
    while (t->in_n && !t->closed) {
        SecBuffer b[4] = { { (ULONG)t->in_n, SECBUFFER_DATA, t->in }, { 0, SECBUFFER_EMPTY, NULL }, { 0, SECBUFFER_EMPTY, NULL }, { 0, SECBUFFER_EMPTY, NULL } };
        SecBufferDesc all = { SECBUFFER_VERSION, 4, b };
        int64_t got = 0, extra = 0;
        SECURITY_STATUS s = nx_ssl.DecryptMessage((PCtxtHandle)t->ctx, &all, 0, NULL);
        if (s == SEC_E_INCOMPLETE_MESSAGE) return 0;
        if (s != SEC_E_OK && s != SEC_I_RENEGOTIATE && s != SEC_I_CONTEXT_EXPIRED) return t->failed = NX_TLS_REFUSED;
        for (int i = 1; i < 4; i++) {
            if (b[i].BufferType == SECBUFFER_DATA) got = b[i].cbBuffer;
            if (b[i].BufferType == SECBUFFER_DATA && got) memcpy(p, b[i].pvBuffer, (size_t)got);
            if (b[i].BufferType == SECBUFFER_EXTRA) extra = b[i].cbBuffer;
        }
        nx_tls_used(t, extra);
        t->closed = s == SEC_I_CONTEXT_EXPIRED;
        /* Un mensaje del acuerdo a mitad de la conexión, como los que el TLS 1.3 manda al empezar: lo lee `nx_tls_shake`. */
        if (s == SEC_I_RENEGOTIATE) t->ready = false;
        if (got || !t->ready) return got;
    }
    return 0;
}
static int64_t nx_tls_seal(NxTls *t, const char *p, int64_t n) {
    char *to = nx_tls_out(t, t->head + n + t->tail);
    memcpy(to + t->head, p, (size_t)n);
    SecBuffer b[4] = { { t->head, SECBUFFER_STREAM_HEADER, to }, { (ULONG)n, SECBUFFER_DATA, to + t->head }, { t->tail, SECBUFFER_STREAM_TRAILER, to + t->head + n }, { 0, SECBUFFER_EMPTY, NULL } };
    SecBufferDesc all = { SECBUFFER_VERSION, 4, b };
    if (nx_ssl.EncryptMessage((PCtxtHandle)t->ctx, 0, &all, 0) != 0) return t->failed = NX_TLS_REFUSED;
    t->out_n += (int64_t)b[0].cbBuffer + b[1].cbBuffer + b[2].cbBuffer;
    return 0;
}
static void nx_tls_goodbye(NxTls *t) {
    DWORD kind = SCHANNEL_SHUTDOWN;
    SecBuffer b = { sizeof kind, SECBUFFER_TOKEN, &kind };
    SecBufferDesc all = { SECBUFFER_VERSION, 1, &b };
    if (nx_ssl.ApplyControlToken((PCtxtHandle)t->ctx, &all) == 0) (void)nx_tls_turn(t, NULL);
}
static void nx_tls_end(NxTls *t) {
    if (t->begun) nx_ssl.DeleteSecurityContext((PCtxtHandle)t->ctx);
    if (t->has_cred) nx_ssl.FreeCredentialsHandle((PCredHandle)t->cred);
    if (t->seen) nx_ssl.CertFreeCertificateContext((PCCERT_CONTEXT)t->seen);
    if (t->roots) nx_ssl.CertCloseStore((HCERTSTORE)t->roots, 0);
    nx_tls_keys_drop(t->keys);
    nx_free(t->host);
    nx_free(t->in);
}
#endif

static void nx_tls_bye(NxTls *t) {
    if (t->bye) return;
    t->bye = true;
    if (t->ready && !t->failed) nx_tls_goodbye(t);
}
static void nx_tls_drop(NxTls *t) {
    nx_tls_end(t);
    nx_free(t->out);
    nx_free(t);
}
#endif
