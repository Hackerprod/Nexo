/* Conexiones TCP para el ejecutable nativo: lo que solo sabe hacer el sistema, y el cifrado. Nada de esto espera, salvo buscar un
 * nombre y las dos esperas. Los plazos, las líneas y lo demás, en std/net.n.
 * Va detrás de nx_std.h y solo entra en los programas que usan std.net o std.http. */
#if defined(NX_USE_drop_RawSocket) && !defined(NX_NET_H)
#define NX_NET_H

#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#ifdef _MSC_VER
#pragma comment(lib, "ws2_32")
#endif
typedef SOCKET NxSocket;
#define NX_NO_SOCKET INVALID_SOCKET
#define nx_net_errno() WSAGetLastError()
#define NX_E(name) WSA##name
#define nx_net_shut(s) closesocket(s)
#define NX_SHUT_WRITE SD_SEND
/* Llamadas que el sistema guarda hasta que se cojan. Con pocas, una avalancha espera un segundo en Linux y se rechaza en
 * Windows. Allí se pide en negativo, que es `SOMAXCONN_HINT`: sin eso no guarda más de 200. */
#define NX_WAITING (-4096)
#define NX_SEND_FLAGS 0
#else
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <arpa/inet.h>
#include <poll.h>
#include <sys/socket.h>
typedef int NxSocket;
#define NX_NO_SOCKET (-1)
#define nx_net_errno() errno
#define NX_E(name) name
#define nx_net_shut(s) close(s)
#define NX_SHUT_WRITE SHUT_WR
#define NX_WAITING 4096
#if defined(MSG_NOSIGNAL) && !defined(__APPLE__) /* en macOS se dice al abrir la conexión: `nx_net_made` */
#define NX_SEND_FLAGS MSG_NOSIGNAL
#else
#define NX_SEND_FLAGS 0
#endif
#endif

enum {
    NX_LATER = -9500, /* nadie espera aquí: se vuelve a llamar igual cuando se pueda */
    NX_BAD_ADDRESS = -9501,
    NX_NO_HOST = -9502,
    NX_REFUSED = -9503,
    NX_TIMEOUT = -9504,
    NX_CUT = -9505,
    NX_PORT_IN_USE = -9506,
    NX_TOO_LONG = -9507,
    NX_PORT_DENIED = -9508,
    NX_NOT_LOCAL = -9509,
    NX_UNREACHABLE = -9510,
    NX_NO_NET = -9511,
    NX_OTHER_NET = -9599
};

#define NX_NET_CHUNK 16384
typedef struct {
    NxSocket s;
    bool listener;
    bool cut;            /* un texto a medio enviar: al cerrar, el otro lado tiene que notarlo */
#ifdef NX_TLS
    NxTls *tls;          /* si va cifrada */
    NxKeys *keys;        /* en un puerto: con qué se cifran las que lleguen */
#endif
} NxNet;

static inline NxNet *nx_net_of(const nx_res *r) { return (NxNet *)(intptr_t)r->id; }

/* Milisegundos de un reloj que no retrocede; nunca 0. */
static inline int64_t nx_net_now(void) {
#ifdef _WIN32
    return (int64_t)GetTickCount64() + 1;
#else
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000 + t.tv_nsec / 1000000 + 1;
#endif
}
static inline int64_t nx_net_failure(int e) {
    if (getenv("CORTE")) { fprintf(stderr, "[errno %d]\n", e); }
    switch (e) {
    case NX_E(ECONNREFUSED): return NX_REFUSED;
    case NX_E(ETIMEDOUT): return NX_TIMEOUT;
    case NX_E(ECONNRESET): case NX_E(ECONNABORTED): case NX_E(ENOTCONN): return NX_CUT;
#ifdef _WIN32
    case WSAESHUTDOWN: return NX_CUT;
#else
    case EPIPE: return NX_CUT;
    case EPERM: return NX_PORT_DENIED;
#endif
    case NX_E(EADDRINUSE): return NX_PORT_IN_USE;
    case NX_E(EACCES): return NX_PORT_DENIED;
    case NX_E(EADDRNOTAVAIL): return NX_NOT_LOCAL;
    case NX_E(EHOSTUNREACH): case NX_E(ENETUNREACH): return NX_UNREACHABLE;
    default: return NX_OTHER_NET;
    }
}
static inline bool nx_net_again(int e) {
#ifdef _WIN32
    return e == WSAEWOULDBLOCK || e == WSAEINTR;
#else
    return e == EAGAIN || e == EWOULDBLOCK || e == EINTR || e == EINPROGRESS;
#endif
}

/* Lo que hay que esperar en una conexión: para leer algo cifrado puede hacer falta enviar, y al revés. */
static inline bool nx_net_writes(const NxNet *c, bool write) {
#ifdef NX_TLS
    if (c->tls && !c->tls->bye) return c->tls->writing;
#endif
    (void)c;
    return write;
}
/* 0 si se puede leer o escribir, o NX_LATER si pasan `ms` sin poderse. */
static inline int64_t nx_net_wait(const nx_res *r, nx_bool write, int64_t ms) {
    NxNet *c = nx_net_of(r);
    if (!c) return NX_OTHER_NET;
    write = nx_net_writes(c, write);
    nx_out_flush(); /* lo escrito se ve antes de esperar */
#ifdef _WIN32
    /* WSAPoll no avisa en algunos Windows de una conexión rechazada; select sí. */
    fd_set ready, bad;
    struct timeval t = { (long)(ms / 1000), (long)(ms % 1000 * 1000) };
    FD_ZERO(&ready); FD_SET(c->s, &ready);
    FD_ZERO(&bad); FD_SET(c->s, &bad);
    nx_hot_rest();
    int got = select(0, write ? NULL : &ready, write ? &ready : NULL, &bad, &t);
#else
    struct pollfd ready = { c->s, write ? POLLOUT : POLLIN, 0 };
    nx_hot_rest();
    int got = poll(&ready, 1, (int)ms);
#endif
    int bad_end = got < 0 ? nx_net_errno() : 0;
    nx_hot_back();
    if (got < 0 && !nx_net_again(bad_end)) return nx_net_failure(bad_end);
    return got > 0 ? 0 : NX_LATER;
}
/* El número con que el sistema conoce una conexión, para `nx_net_any`. */
static inline int64_t nx_net_handle(const nx_res *r) { NxNet *c = nx_net_of(r); return c ? (int64_t)c->s : -1; }
/* Cuál es la primera de la lista en la que hay algo que leer: su sitio, o NX_LATER si pasan `ms`; -1 es sin máximo. */
static inline int64_t nx_net_any(const nx_i64s *list, int64_t ms) {
#ifdef _WIN32
    WSAPOLLFD *all = (WSAPOLLFD *)nx_zalloc((size_t)(list->n + 1) * sizeof *all);
#else
    struct pollfd *all = (struct pollfd *)nx_zalloc((size_t)(list->n + 1) * sizeof *all);
#endif
    for (int64_t i = 0; i < list->n; i++) { all[i].fd = (NxSocket)list->p[i]; all[i].events = POLLIN; }
    nx_out_flush();
    nx_hot_rest();
#ifdef _WIN32
    int got = WSAPoll(all, (ULONG)list->n, (int)ms);
#else
    int got = poll(all, (nfds_t)list->n, (int)ms);
#endif
    int bad = got < 0 ? nx_net_errno() : 0;
    nx_hot_back();
    int64_t code = got < 0 && !nx_net_again(bad) ? nx_net_failure(bad) : NX_LATER;
    for (int64_t i = 0; got > 0 && i < list->n; i++) if (all[i].revents) { code = i; break; }
    nx_free(all);
    return code;
}

static inline void nx_net_start(void) {
#ifdef _WIN32
    static NX_LOCAL bool started;
    WSADATA data;
    if (!started) { started = true; (void)WSAStartup(MAKEWORD(2, 2), &data); }
#endif
}
static inline void nx_net_free_wait(NxSocket s) {
#ifdef _WIN32
    u_long on = 1;
    ioctlsocket(s, FIONBIO, &on);
#else
    fcntl(s, F_SETFL, fcntl(s, F_GETFL, 0) | O_NONBLOCK);
    fcntl(s, F_SETFD, FD_CLOEXEC);
#endif
}

typedef struct { struct sockaddr_storage a; socklen_t n; } NxAddress;
/* Con `scope`, también la interfaz: `fe80::1%eth0`. */
static inline void nx_net_name(const struct sockaddr *a, socklen_t n, bool scope, const char *end, nx_str *out) {
    char name[NI_MAXHOST] = "";
    (void)getnameinfo(a, n, name, sizeof name, NULL, 0, NI_NUMERICHOST);
    nx_str part = nx_str_new(name, (int64_t)(scope ? strlen(name) : strcspn(name, "%")));
    nx_text_append(out, &part);
    nx_str_drop(&part);
    part = nx_str_new(end, (int64_t)strlen(end));
    nx_text_append(out, &part);
    nx_str_drop(&part);
}
/* Una dirección escrita con números. */
static inline bool nx_net_numeric(const nx_str *ip, int64_t port, NxAddress *out) {
    char name[NI_MAXHOST];
    int64_t size = nx_str_n(ip);
    if (size >= (int64_t)sizeof name || memchr(nx_str_p(ip), 0, (size_t)size)) return false;
    memcpy(name, nx_str_p(ip), (size_t)size);
    name[size] = 0;
    memset(out, 0, sizeof *out);
    struct sockaddr_in *four = (struct sockaddr_in *)&out->a;
    struct sockaddr_in6 *six = (struct sockaddr_in6 *)&out->a;
    if (inet_pton(AF_INET, name, &four->sin_addr) == 1) {
        four->sin_family = AF_INET; four->sin_port = htons((uint16_t)port);
        out->n = sizeof *four;
        return true;
    }
    memset(out, 0, sizeof *out);
    if (inet_pton(AF_INET6, name, &six->sin6_addr) == 1) {
        six->sin6_family = AF_INET6; six->sin6_port = htons((uint16_t)port);
        out->n = sizeof *six;
        return true;
    }
    if (!strchr(name, '%')) return false;
    /* `fe80::1%eth0`: el número de la interfaz lo sabe el sistema. */
    struct addrinfo hints, *all = NULL;
    memset(&hints, 0, sizeof hints);
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_flags = AI_NUMERICHOST;
    if (getaddrinfo(name, NULL, &hints, &all) != 0 || !all) return false;
    bool good = all->ai_family == AF_INET6;
    if (good) { memcpy(six, all->ai_addr, sizeof *six); six->sin6_port = htons((uint16_t)port); out->n = sizeof *six; }
    freeaddrinfo(all);
    return good;
}
#ifdef NX_USE_spot_find
static nx_bool nx_vm_offline; /* `nexo test`, sin `net: true` */
#endif
/* Las direcciones de un equipo, con números y una por línea. Sí espera: el sistema no ofrece otra cosa. */
static inline int64_t nx_net_find(const nx_str *host, nx_str *out) {
#ifdef NX_OFFLINE
    (void)host; (void)out;
    return NX_NO_NET;
#else
    NxAddress own;
    struct addrinfo hints, *all = NULL;
#ifdef NX_USE_spot_find
    if (nx_vm_offline) return NX_NO_NET;
#endif
    nx_net_start();
    /* Con números no se pregunta: en Windows, `getaddrinfo` tarda en contestar lo que abrir la conexión. */
    if (nx_net_numeric(host, 0, &own)) { nx_text_append(out, host); return 0; }
    if (memchr(nx_str_p(host), 0, (size_t)nx_str_n(host))) return NX_NO_HOST;
    char *name = nx_str_cz(host);
    memset(&hints, 0, sizeof hints);
    hints.ai_socktype = SOCK_STREAM;
    nx_hot_rest();
    int failed = getaddrinfo(name, NULL, &hints, &all);
    nx_hot_back();
    nx_free(name);
    if (failed || !all) return NX_NO_HOST;
    for (struct addrinfo *a = all; a; a = a->ai_next) nx_net_name(a->ai_addr, (socklen_t)a->ai_addrlen, true, "\n", out);
    freeaddrinfo(all);
    return 0;
#endif
}

#ifdef NX_TLS
/* Se despide, sin esperar. No si algo quedó a medio enviar: el otro lado tiene que notar que falta. */
static void nx_net_bye(NxNet *c) {
    NxTls *t = c->tls;
    if (!t || t->bye || c->s == NX_NO_SOCKET) return;
    bool whole = t->out_at == t->out_n && !c->cut;
    if (whole) nx_tls_bye(t);
    if (t->out_n > t->out_at && (whole || t->failed)) (void)send(c->s, t->out + t->out_at, (int)(t->out_n - t->out_at), NX_SEND_FLAGS);
    t->bye = true;
    t->out_at = t->out_n;
}
#endif
static inline void nx_drop_RawSocket(nx_res r) {
    NxNet *c = nx_net_of(&r);
    if (!c) return;
    nx_untrack(r.id, nx_drop_RawSocket);
#ifdef NX_TLS
    nx_net_bye(c);
    if (c->tls) nx_tls_drop(c->tls);
    nx_tls_keys_drop(c->keys);
#endif
    if (c->s != NX_NO_SOCKET) nx_net_shut(c->s);
    nx_free(c);
}
static inline nx_res nx_net_made(NxSocket s, bool listener) {
    int on = 1;
    NxNet *c = (NxNet *)nx_zalloc(sizeof *c);
    c->s = s;
    c->listener = listener;
    nx_net_free_wait(s);
    if (!listener) (void)setsockopt(s, IPPROTO_TCP, TCP_NODELAY, (const char *)&on, sizeof on);
#ifdef __APPLE__ /* enviar a quien ya se ha ido es un error, y no una señal que acaba el programa */
    (void)setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on);
#endif
    nx_res r = { (int64_t)(intptr_t)c, 0 };
    nx_track(r, nx_drop_RawSocket);
    return r;
}

/* `ip` es una de las que da `nx_net_find`. */
static inline nx_res nx_net_listen(const nx_str *ip, int64_t port, int64_t *code) {
    nx_res none = { 0, 0 };
    NxAddress to;
    *code = NX_BAD_ADDRESS;
    if (!nx_net_numeric(ip, port, &to)) return none;
    NxSocket s = socket(to.a.ss_family, SOCK_STREAM, IPPROTO_TCP);
    if (s != NX_NO_SOCKET) {
#ifndef _WIN32
        int on = 1; /* reabrir un puerto recién cerrado; en Windows no hace falta y sería peligroso */
        (void)setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
#endif
        if (bind(s, (struct sockaddr *)&to.a, to.n) == 0 && listen(s, NX_WAITING) == 0) { *code = 0; return nx_net_made(s, true); }
    }
    *code = nx_net_failure(nx_net_errno());
    if (s != NX_NO_SOCKET) nx_net_shut(s);
    return none;
}
/* Empieza a conectar. Con NX_LATER, `nx_net_opened` dice cómo acabó. `ms` es para el intérprete, que sí espera. */
static inline nx_res nx_net_open(const nx_str *ip, int64_t port, int64_t ms, int64_t *code) {
    nx_res none = { 0, 0 };
    NxAddress to;
    (void)ms;
    *code = NX_BAD_ADDRESS;
    if (!nx_net_numeric(ip, port, &to)) return none;
    NxSocket s = socket(to.a.ss_family, SOCK_STREAM, IPPROTO_TCP);
    if (s != NX_NO_SOCKET) {
        nx_net_free_wait(s);
        *code = connect(s, (struct sockaddr *)&to.a, to.n) == 0 ? 0 : nx_net_again(nx_net_errno()) ? NX_LATER : nx_net_failure(nx_net_errno());
        if (!*code || *code == NX_LATER) return nx_net_made(s, false);
        nx_net_shut(s);
        return none;
    }
    *code = nx_net_failure(nx_net_errno());
    return none;
}
static inline int64_t nx_net_opened(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    int64_t code = nx_net_wait(r, true, 0);
    int inner = 0;
    socklen_t size = sizeof inner;
    if (code) return code;
    getsockopt(c->s, SOL_SOCKET, SO_ERROR, (char *)&inner, &size);
    return inner ? nx_net_failure(inner) : 0;
}

/* Una conexión que ya ha llegado a un puerto, y desde dónde. */
static inline nx_res nx_net_accept(const nx_res *r, nx_str *from, int64_t *code) {
    nx_res none = { 0, 0 };
    NxNet *l = nx_net_of(r);
    struct sockaddr_storage peer;
    socklen_t size = sizeof peer;
    *code = NX_OTHER_NET;
    if (!l || !l->listener) return none;
    NxSocket s = accept(l->s, (struct sockaddr *)&peer, &size);
    if (s == NX_NO_SOCKET) {
        int e = nx_net_errno();
        *code = nx_net_again(e) || e == NX_E(ECONNABORTED) || e == NX_E(ECONNRESET) ? NX_LATER : nx_net_failure(e);
        return none;
    }
    nx_str name = nx_str_lit("");
    nx_net_name((struct sockaddr *)&peer, size, false, "", &name);
    nx_put_str(from, name);
    *code = 0;
    nx_res made = nx_net_made(s, false);
#ifdef NX_TLS
    if (l->keys) nx_net_of(&made)->tls = nx_tls_called(l->keys);
#endif
    return made;
}

static inline int64_t nx_net_port(const nx_res *r) {
    struct sockaddr_storage a;
    socklen_t size = sizeof a;
    NxNet *c = nx_net_of(r);
    if (!c || getsockname(c->s, (struct sockaddr *)&a, &size) != 0) return 0;
    return ntohs(a.ss_family == AF_INET6 ? ((struct sockaddr_in6 *)&a)->sin6_port : ((struct sockaddr_in *)&a)->sin_port);
}
/* Lo que haya llegado, en `p`, donde caben NX_NET_CHUNK bytes: cuántos, 0 si el otro lado ya terminó, o el fallo. */
static inline int64_t nx_net_fetch(NxNet *c, char *p) {
    int64_t got = recv(c->s, p, NX_NET_CHUNK, 0);
    if (got >= 0) return got;
    int e = nx_net_errno();
    return nx_net_again(e) ? NX_LATER : nx_net_failure(e);
}
/* Envía lo que quepa: cuántos bytes, o el fallo. */
static inline int64_t nx_net_give(NxNet *c, const char *p, int64_t n) {
    int64_t sent = send(c->s, p, (int)(n > 1 << 30 ? 1 << 30 : n), NX_SEND_FLAGS);
    if (sent >= 0) return sent;
    int e = nx_net_errno();
    return nx_net_again(e) ? NX_LATER : nx_net_failure(e);
}

#ifdef NX_TLS
static int64_t nx_net_flush(NxNet *c) {
    NxTls *t = c->tls;
    int64_t code = 0;
    while (t->out_at < t->out_n && (code = nx_net_give(c, t->out + t->out_at, t->out_n - t->out_at)) >= 0) t->out_at += code;
    t->writing = code == NX_LATER;
    return code < 0 ? code : 0;
}
/* Trae algo cifrado. Que corten sin despedirse no es un final: puede faltar algo. */
static int64_t nx_net_pull(NxNet *c) {
    static NX_LOCAL char chunk[NX_NET_CHUNK];
    int64_t got = nx_net_fetch(c, chunk);
    if (got > 0) { nx_tls_feed(c->tls, chunk, got); return 0; }
    return got ? got : NX_CUT;
}
/* Se ponen de acuerdo en el cifrado, si aún no lo están. */
static int64_t nx_net_agreed(NxNet *c) {
    NxTls *t = c->tls;
    while (!t->ready && !t->failed) {
        int64_t done = nx_tls_shake(t), code = nx_net_flush(c);
        if (done < 0) return done;
        if (code) return code;
        if (!done && (code = nx_net_pull(c)) != 0) return code;
    }
    return t->failed;
}
/* Descifra algo en `p`: cuántos bytes, 0 si el otro lado acabó. */
static int64_t nx_net_decipher(NxNet *c, char *p) {
    NxTls *t = c->tls;
    for (;;) {
        int64_t code = nx_net_agreed(c);
        if (code) return code;
        int64_t got = nx_tls_open(t, p);
        if (got) return got;
        if (t->closed) return 0;
        if (t->ready && ((code = nx_net_flush(c)) != 0 || (code = nx_net_pull(c)) != 0)) return code;
    }
}
#endif

/* Pone detrás de los `keep` primeros bytes de `out` lo que haya llegado. 0 si el otro lado ya terminó. */
static inline int64_t nx_net_receive(const nx_res *r, int64_t keep, nx_u8s *out) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    if (keep < 0) keep = 0;
    if (keep < out->n) out->n = keep;
    if (out->c - out->n < NX_NET_CHUNK) {
        nx_u8s more = {0};
        nx_u8s_fit(&more, out->n + NX_NET_CHUNK > out->c * 2 ? out->n + NX_NET_CHUNK : out->c * 2);
        if (out->n) memcpy(more.p, out->p, (size_t)out->n);
        more.n = out->n;
        nx_free(out->p);
        *out = more;
    }
    char *p = (char *)out->p + out->n;
#ifdef NX_TLS
    /* Tras despedirse solo se descarta lo que llegue. */
    int64_t got = c->tls && !c->tls->bye ? nx_net_decipher(c, p) : nx_net_fetch(c, p);
#else
    int64_t got = nx_net_fetch(c, p);
#endif
    if (got > 0) out->n += got;
    return got;
}

/* Envía lo que admita el sistema de p[from..n], y dice cuánto. 0 es que ya ha salido todo; NX_LATER, que hay que esperar. */
static inline int64_t nx_net_push(const nx_res *r, const char *p, int64_t from, int64_t n) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener || from < 0 || from > n) return NX_OTHER_NET;
#ifdef NX_TLS
    if (c->tls) {
        int64_t code, part = n - from < NX_TLS_MOST ? n - from : NX_TLS_MOST;
        if ((code = nx_net_agreed(c)) != 0 || (code = nx_net_flush(c)) != 0) return code;
        if (part && (code = nx_tls_seal(c->tls, p + from, part)) != 0) return code;
        c->cut = from + part < n;
        return part;
    }
#endif
    return n == from ? 0 : nx_net_give(c, p + from, n - from);
}
static inline int64_t nx_net_send(const nx_res *r, nx_part bytes) { return nx_net_push(r, (const char *)bytes.p, 0, bytes.n); }
static inline int64_t nx_net_send_text(const nx_res *r, const nx_str *text, int64_t from) { return nx_net_push(r, nx_str_p(text), from, nx_str_n(text)); }

/* Avisa de que no se escribe más. */
static inline int64_t nx_net_shut_write(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_CUT;
#ifdef NX_TLS
    nx_net_bye(c);
#endif
    return shutdown(c->s, NX_SHUT_WRITE) != 0 ? NX_CUT : 0;
}

#ifdef NX_TLS
/* Cifra una conexión que se ha abierto: nadie más que `host` puede contestar. Lo acordado lo dice `nx_net_agree`. */
static inline int64_t nx_net_secure(const nx_res *r, const nx_str *host, const nx_u8s *roots, nx_bool only) {
    NxNet *c = nx_net_of(r);
    int64_t code = 0;
    if (!c || c->listener || c->tls) return NX_TLS_REFUSED;
    if (!nx_str_n(host) || memchr(nx_str_p(host), 0, (size_t)nx_str_n(host))) return NX_BAD_ADDRESS;
    char *name = nx_str_cz(host);
    c->tls = nx_tls_calling(name, roots->p, roots->n, only, &code);
    nx_free(name);
    return code;
}
static inline int64_t nx_net_agree(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    return c && c->tls ? nx_net_agreed(c) : NX_TLS_REFUSED;
}
static inline int64_t nx_net_identity(const nx_res *r, const nx_u8s *certs, const nx_u8s *key) {
    NxNet *l = nx_net_of(r);
    int64_t code = 0;
    if (!l || !l->listener) return NX_OTHER_NET;
    NxKeys *keys = nx_tls_keys(certs->p, certs->n, key->p, key->n, &code);
    if (!keys) return code;
    nx_tls_keys_drop(l->keys);
    l->keys = keys;
    return 0;
}
#endif

#ifdef NX_USE_net_watch
#ifdef _WIN32
typedef WSAPOLLFD nx_pollfd;
#define nx_poll(p, n, ms) WSAPoll(p, (ULONG)(n), ms)
#else
typedef struct pollfd nx_pollfd;
#define nx_poll(p, n, ms) poll(p, (nfds_t)(n), ms)
#endif
static int nx_net_poll(nx_pollfd *all, nx_i64 n, int ms) { int got; nx_hot_rest(); got = nx_poll(all, n, ms); nx_hot_back(); return got; }
static NX_LOCAL nx_pollfd *nx_polled; /* lo prepara nx_net_watch */
static NX_LOCAL nx_i64 nx_polled_room;
#ifdef NX_THREADS
/* Mientras un hilo mira conexiones, un recado de otro lo despierta por una más: un UDP que se escribe a sí mismo. */
static NX_LOCAL NxSocket nx_shaker = NX_NO_SOCKET;
static void nx_net_shake(struct nx_home *h) { char b = 0; (void)send((NxSocket)h->fd, &b, 1, NX_SEND_FLAGS); }
static void nx_net_shaker(void) {
    struct sockaddr_in a;
    socklen_t size = sizeof a;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    nx_shaker = socket(AF_INET, SOCK_DGRAM, 0);
    if (nx_shaker == NX_NO_SOCKET || bind(nx_shaker, (struct sockaddr *)&a, sizeof a) != 0
        || getsockname(nx_shaker, (struct sockaddr *)&a, &size) != 0 || connect(nx_shaker, (struct sockaddr *)&a, size) != 0)
        nx_panic("el sistema no da más conexiones");
    nx_net_free_wait(nx_shaker);
}
#endif
/* Espera a que alguna conexión de las que miran las tareas pueda seguir, `ms` como mucho; -1 es sin máximo. */
static void nx_net_doze(nx_i64 ms) {
    nx_pollfd *all = nx_polled;
    nx_i64 i, n = 0, now = nx_net_now();
    nx_level *v = nx_tk.top;
    for (i = 0; i < v->wn; i++) {
        nx_task *t = nx_task_slot(v->watched[i]);
        if (!t || !t->looking) { if (t) t->listed = 0; continue; }
        memset(all + n, 0, sizeof *all);
        all[n].fd = (NxSocket)t->fd;
        all[n].events = t->looking == 2 ? POLLOUT : POLLIN;
        if (t->due && (ms < 0 || t->due - now < ms)) ms = t->due > now ? t->due - now : 0;
        v->watched[n++] = v->watched[i];
    }
    v->wn = n;
    if (!n && ms < 0) return;
    if (ms > 60000) ms = 60000;
#ifdef _WIN32
    if (!n) { nx_hot_rest(); Sleep((DWORD)ms); nx_hot_back(); return; }
#endif
#ifdef NX_THREADS
    struct nx_home *me = nx_homes + nx_tk.home;
    bool shared = nx_tk.split;
    if (shared) {
        if (nx_shaker == NX_NO_SOCKET) nx_net_shaker();
        nx_gate_close();
        if (me->first) ms = 0; else { me->fd = (nx_i64)nx_shaker; me->shake = nx_net_shake; me->polling = 1; }
        nx_gate_open();
        memset(all + n, 0, sizeof *all);
        all[n].fd = nx_shaker;
        all[n].events = POLLIN;
    }
    if (nx_net_poll(all, n + shared, (int)ms) < 0) for (i = 0; i < n; i++) all[i].revents = 0;
    if (shared) {
        char b[64];
        nx_gate_close(); me->polling = 0; nx_gate_open();
        while (recv(nx_shaker, b, sizeof b, 0) > 0) {}
    }
#else
    if (nx_net_poll(all, n, (int)ms) < 0) for (i = 0; i < n; i++) all[i].revents = 0;
#endif
    now = nx_net_now();
    for (i = 0; i < n; i++) {
        nx_task *t = nx_task_slot(v->watched[i]);
        if (all[i].revents || (t->due && t->due <= now)) nx_task_wake(v->watched[i]);
    }
}
#ifdef NX_THREADS
static void nx_net_leave(void) { if (nx_shaker != NX_NO_SOCKET) nx_net_shut(nx_shaker); nx_free(nx_polled); nx_shaker = NX_NO_SOCKET; nx_polled = 0; nx_polled_room = 0; }
#endif
/* La tarea que avanza ahora sigue cuando se pueda leer, o escribir, en esta conexión, o pasados `ms`; -1 es sin máximo. */
static inline void nx_net_watch(const nx_res *r, nx_bool write, int64_t ms) {
    NxNet *c = nx_net_of(r);
    if (!c) { nx_task_wake(nx_task_current()); return; }
    nx_tk.doze = nx_net_doze;
#ifdef NX_THREADS
    nx_tk.leave = nx_net_leave;
#endif
    nx_task_look((nx_i64)c->s, nx_net_writes(c, write) ? 2 : 1, ms < 0 ? 0 : nx_net_now() + ms);
    if (nx_tk.top->wn >= nx_polled_room) {
        nx_polled_room = nx_tk.top->wn < 32 ? 64 : nx_tk.top->wn * 2;
        nx_polled = (nx_pollfd *)nx_realloc(nx_polled, (size_t)nx_polled_room * sizeof *nx_polled);
    }
}
#endif

#endif
