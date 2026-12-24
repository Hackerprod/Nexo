/* Conexiones TCP para el ejecutable nativo. src/net.rs hace lo mismo en Rust.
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
#ifdef MSG_NOSIGNAL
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
#define NX_MAX_WAIT ((int64_t)1 << 40)
typedef struct {
    NxSocket s;
    bool listener;
    char *p;             /* recibido y sin entregar: p[at..n] */
    int64_t at, n, room;
    nx_sb body;          /* lo que junta nx_net_take */
    int64_t timeout;     /* máximo de cada operación en ms; 0 = sin máximo */
    int64_t limit;       /* momento en que tiene que haber acabado todo; 0 = nunca */
    bool later;          /* para tareas: en vez de esperar, se contesta NX_LATER */
    int64_t due;         /* cuándo acaba el tiempo de la operación que quedó a medias */
    int64_t mid;         /* lo que lleva hecho */
    struct addrinfo *all, *next; /* direcciones que quedan por probar al conectar */
    struct NxQuiet { NxSocket s; int64_t since; struct sockaddr_storage peer; } *quiet;
    int64_t quiet_n;     /* en un puerto: conexiones que aún no han enviado nada */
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
static inline int64_t nx_net_until(int64_t ms) { return ms > 0 ? nx_net_now() + (ms < NX_MAX_WAIT ? ms : NX_MAX_WAIT) : 0; }
static inline int64_t nx_net_end(const NxNet *c) {
    if (c->due) return c->due;
    int64_t own = nx_net_until(c->timeout);
    return !own || (c->limit && c->limit < own) ? c->limit : own;
}

static inline int64_t nx_net_failure(int e) {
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

/* Espera a poder leer o escribir. `end` 0 es sin máximo. */
static inline int64_t nx_net_wait(NxSocket s, bool write, int64_t end) {
    for (;;) {
        int64_t left = end ? end - nx_net_now() : 1000;
        if (end && left <= 0) return NX_TIMEOUT;
        if (left > 1000) left = 1000;
#ifdef _WIN32
        /* WSAPoll no avisa en algunos Windows de una conexión rechazada; select sí. */
        fd_set ready, bad;
        struct timeval t = { (long)(left / 1000), (long)(left % 1000 * 1000) };
        FD_ZERO(&ready); FD_SET(s, &ready);
        FD_ZERO(&bad); FD_SET(s, &bad);
        int got = select(0, write ? NULL : &ready, write ? &ready : NULL, &bad, &t);
#else
        struct pollfd ready = { s, write ? POLLOUT : POLLIN, 0 };
        int got = poll(&ready, 1, (int)left);
#endif
        if (got > 0) return 0;
        if (got < 0 && !nx_net_again(nx_net_errno())) return nx_net_failure(nx_net_errno());
    }
}

/* Lo mismo para una conexión: si es de una tarea, no se espera aquí. */
static inline int64_t nx_net_ready(NxNet *c, bool write, int64_t end) {
    if (!c->later) return nx_net_wait(c->s, write, end);
    if (end && nx_net_now() >= end) return NX_TIMEOUT;
    c->due = end;
    return NX_LATER;
}
static inline int64_t nx_net_settle(NxNet *c, int64_t code) {
    if (code != NX_LATER) c->due = c->mid = 0;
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

/* Una dirección escrita con números no se pregunta: en Windows, `getaddrinfo` tarda en contestar lo que abrir la conexión. */
static char nx_net_own[1];
static inline struct addrinfo *nx_net_numeric(const char *name, int64_t port) {
    struct sockaddr_in four;
    struct sockaddr_in6 six;
    memset(&four, 0, sizeof four);
    memset(&six, 0, sizeof six);
    bool is4 = inet_pton(AF_INET, name, &four.sin_addr) == 1;
    if (!is4 && inet_pton(AF_INET6, name, &six.sin6_addr) != 1) return NULL;
    four.sin_family = AF_INET; four.sin_port = htons((uint16_t)port);
    six.sin6_family = AF_INET6; six.sin6_port = htons((uint16_t)port);
    struct addrinfo *a = (struct addrinfo *)nx_zalloc(sizeof *a + sizeof six);
    a->ai_canonname = nx_net_own;
    a->ai_addr = (struct sockaddr *)(void *)(a + 1);
    a->ai_family = is4 ? AF_INET : AF_INET6;
    a->ai_addrlen = is4 ? sizeof four : sizeof six;
    memcpy(a->ai_addr, is4 ? (void *)&four : (void *)&six, (size_t)a->ai_addrlen);
    return a;
}
static inline void nx_net_forget(struct addrinfo *a) { if (a && a->ai_canonname == nx_net_own) nx_free(a); else if (a) freeaddrinfo(a); }

static inline int64_t nx_net_resolve(const nx_str *host, int64_t port, struct addrinfo **out) {
    char service[8];
    struct addrinfo hints;
#ifdef NX_OFFLINE
    return NX_NO_NET;
#endif
    if (port < 0 || port > 65535) return NX_BAD_ADDRESS;
    if (memchr(host->p, 0, (size_t)host->n)) return NX_NO_HOST;
    char *name = (char *)nx_alloc((size_t)host->n + 1);
    memcpy(name, host->p, (size_t)host->n);
    name[host->n] = 0;
    snprintf(service, sizeof service, "%d", (int)port);
    memset(&hints, 0, sizeof hints);
    hints.ai_socktype = SOCK_STREAM;
    nx_net_start();
    if ((*out = nx_net_numeric(name, port)) != NULL) { nx_free(name); return 0; }
    int failed = getaddrinfo(name, service, &hints, out);
    nx_free(name);
    return failed || !*out ? NX_NO_HOST : 0;
}

#ifdef NX_TLS
/* Se despide, sin esperar. No si algo quedó a medio enviar: el otro lado tiene que notar que falta. */
static void nx_net_bye(NxNet *c) {
    NxTls *t = c->tls;
    if (!t || t->bye || c->s == NX_NO_SOCKET) return;
    bool whole = t->out_at == t->out_n && !c->mid;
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
    while (c->quiet_n) nx_net_shut(c->quiet[--c->quiet_n].s);
    nx_free(c->quiet);
    nx_net_forget(c->all);
    nx_free(c->p);
    nx_free(c->body.b);
    nx_free(c);
}
static inline nx_res nx_net_made(NxSocket s, bool listener, int64_t timeout) {
    int on = 1;
    NxNet *c = (NxNet *)nx_zalloc(sizeof *c);
    c->s = s;
    c->listener = listener;
    c->timeout = timeout < 0 ? 0 : timeout;
    if (!listener) (void)setsockopt(s, IPPROTO_TCP, TCP_NODELAY, (const char *)&on, sizeof on);
    nx_res r = { (int64_t)(intptr_t)c, 0 };
    nx_track(r, nx_drop_RawSocket);
    return r;
}

static inline nx_res nx_net_listen(const nx_str *host, int64_t port, int64_t *code) {
    nx_res none = { 0, 0 };
    struct addrinfo *all = NULL;
    *code = nx_net_resolve(host, port, &all);
    if (*code) return none;
    NxSocket s = NX_NO_SOCKET;
    for (struct addrinfo *a = all; a; a = a->ai_next) {
        s = socket(a->ai_family, SOCK_STREAM, IPPROTO_TCP);
        if (s != NX_NO_SOCKET) {
#ifndef _WIN32
            int on = 1; /* reabrir un puerto recién cerrado; en Windows no hace falta y sería peligroso */
            (void)setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
#endif
            if (bind(s, a->ai_addr, (int)a->ai_addrlen) == 0 && listen(s, NX_WAITING) == 0) break;
        }
        *code = nx_net_failure(nx_net_errno());
        if (s != NX_NO_SOCKET) nx_net_shut(s);
        s = NX_NO_SOCKET;
    }
    nx_net_forget(all);
    if (s == NX_NO_SOCKET) return none;
    *code = 0;
    nx_net_free_wait(s);
    return nx_net_made(s, true, 0);
}

static inline nx_res nx_net_connect(const nx_str *host, int64_t port, int64_t timeout, int64_t *code) {
    nx_res none = { 0, 0 };
    struct addrinfo *all = NULL;
    int64_t end = nx_net_until(timeout);
    *code = nx_net_resolve(host, port, &all);
    if (*code) return none;
    NxSocket s = NX_NO_SOCKET;
    for (struct addrinfo *a = all; a; a = a->ai_next) {
        s = socket(a->ai_family, SOCK_STREAM, IPPROTO_TCP);
        if (s == NX_NO_SOCKET) { *code = nx_net_failure(nx_net_errno()); continue; }
        nx_net_free_wait(s);
        *code = 0;
        if (connect(s, a->ai_addr, (int)a->ai_addrlen) != 0) {
            int e = nx_net_errno();
            *code = nx_net_again(e) ? nx_net_wait(s, true, end) : nx_net_failure(e);
            if (!*code) {
                int inner = 0;
                socklen_t size = sizeof inner;
                getsockopt(s, SOL_SOCKET, SO_ERROR, (char *)&inner, &size);
                if (inner) *code = nx_net_failure(inner);
            }
        }
        if (!*code) break;
        nx_net_shut(s);
        s = NX_NO_SOCKET;
        if (*code == NX_TIMEOUT && end && nx_net_now() >= end) break;
    }
    nx_net_forget(all);
    return s == NX_NO_SOCKET ? none : nx_net_made(s, false, timeout);
}

/* Una conexión que ha llegado a un puerto. */
static inline nx_res nx_net_taken_in(NxNet *l, NxSocket s, int64_t timeout) {
    nx_res made = nx_net_made(s, false, timeout);
#ifdef NX_TLS
    if (l->keys) nx_net_of(&made)->tls = nx_tls_called(l->keys);
#endif
    (void)l;
    return made;
}

static inline void nx_net_name(const struct sockaddr_storage *peer, nx_str *out) {
    char name[INET6_ADDRSTRLEN] = "";
    const void *ip = peer->ss_family == AF_INET6 ? (const void *)&((const struct sockaddr_in6 *)peer)->sin6_addr
                                                 : (const void *)&((const struct sockaddr_in *)peer)->sin_addr;
    inet_ntop(peer->ss_family, (void *)ip, name, sizeof name);
    nx_put_str(out, nx_str_new(name, (int64_t)strlen(name)));
}

static inline nx_res nx_net_accept(const nx_res *r, int64_t timeout, nx_str *from, int64_t *code) {
    nx_res none = { 0, 0 };
    NxNet *l = nx_net_of(r);
    nx_out_flush(); /* lo escrito se ve antes de esperar */
    if (!l || !l->listener) { *code = NX_OTHER_NET; return none; }
    for (;;) {
        struct sockaddr_storage peer;
        socklen_t size = sizeof peer;
        *code = nx_net_wait(l->s, false, 0);
        if (*code) return none;
        NxSocket s = accept(l->s, (struct sockaddr *)&peer, &size);
        if (s == NX_NO_SOCKET) {
            int e = nx_net_errno();
            if (nx_net_again(e) || e == NX_E(ECONNABORTED) || e == NX_E(ECONNRESET)) continue;
            *code = nx_net_failure(e);
            return none;
        }
        nx_net_free_wait(s);
        nx_net_name(&peer, from);
        return nx_net_taken_in(l, s, timeout);
    }
}

/* Como nx_net_accept, pero espera a que la conexión ya haya enviado algo. Mantiene hasta
 * `most` conexiones calladas y cierra las que pasan de `idle` ms: una sola no para a las demás. */
static inline nx_res nx_net_next(const nx_res *r, int64_t timeout, int64_t most, int64_t idle, nx_str *from, int64_t *code) {
    nx_res none = { 0, 0 };
    NxNet *l = nx_net_of(r);
    nx_out_flush();
    if (!l || !l->listener) { *code = NX_OTHER_NET; return none; }
    if (most < 1) most = 1;
    if (most > 1024) most = 1024;
#ifdef _WIN32
    static NX_LOCAL WSAPOLLFD all[1025];
#else
    static NX_LOCAL struct pollfd all[1025];
#endif
    for (;;) {
        int64_t n = l->quiet_n, now = nx_net_now(), wait = -1;
        for (int64_t i = 0; i < n; i++) {
            all[i].fd = l->quiet[i].s; all[i].events = POLLIN; all[i].revents = 0;
            if (idle > 0) {
                int64_t left = l->quiet[i].since + idle - now;
                if (left < 0) left = 0;
                if (wait < 0 || left < wait) wait = left;
            }
        }
        if (n < most) { all[n].fd = l->s; all[n].events = POLLIN; all[n].revents = 0; }
        if (wait > 60000) wait = 60000;
#ifdef _WIN32
        int got = WSAPoll(all, (ULONG)(n + (n < most)), (int)wait);
#else
        int got = poll(all, (nfds_t)(n + (n < most)), (int)wait);
#endif
        if (got < 0) {
            int e = nx_net_errno();
            if (nx_net_again(e)) continue;
            *code = nx_net_failure(e);
            return none;
        }
        for (int64_t i = 0; i < n; i++) if (all[i].revents) {
            struct NxQuiet q = l->quiet[i];
            memmove(l->quiet + i, l->quiet + i + 1, (size_t)(--l->quiet_n - i) * sizeof q);
            nx_net_name(&q.peer, from);
            *code = 0;
            return nx_net_taken_in(l, q.s, timeout);
        }
        if (n < most && all[n].revents) {
            struct NxQuiet q;
            socklen_t size = sizeof q.peer;
            q.s = accept(l->s, (struct sockaddr *)&q.peer, &size);
            if (q.s == NX_NO_SOCKET) {
                int e = nx_net_errno();
                if (nx_net_again(e) || e == NX_E(ECONNABORTED) || e == NX_E(ECONNRESET)) continue;
                *code = nx_net_failure(e);
                return none;
            }
            nx_net_free_wait(q.s);
            q.since = nx_net_now();
            l->quiet = (struct NxQuiet *)nx_realloc(l->quiet, (size_t)(n + 1) * sizeof q);
            l->quiet[l->quiet_n++] = q;
        }
        now = nx_net_now();
        for (int64_t i = l->quiet_n; idle > 0 && i-- > 0;) if (now - l->quiet[i].since >= idle) {
            nx_net_shut(l->quiet[i].s);
            memmove(l->quiet + i, l->quiet + i + 1, (size_t)(--l->quiet_n - i) * sizeof *l->quiet);
        }
    }
}

static inline int64_t nx_net_port(const nx_res *r) {
    struct sockaddr_storage a;
    socklen_t size = sizeof a;
    NxNet *c = nx_net_of(r);
    if (!c || getsockname(c->s, (struct sockaddr *)&a, &size) != 0) return 0;
    return ntohs(a.ss_family == AF_INET6 ? ((struct sockaddr_in6 *)&a)->sin6_port : ((struct sockaddr_in *)&a)->sin_port);
}
static inline void nx_net_times(const nx_res *r, int64_t timeout, int64_t limit) {
    NxNet *c = nx_net_of(r);
    if (!c) return;
    c->timeout = timeout < 0 ? 0 : timeout;
    c->limit = nx_net_until(limit);
}

/* Lo que llegue, en `p`, donde caben NX_NET_CHUNK bytes: cuántos, 0 si el otro lado ya terminó, o el fallo. */
static inline int64_t nx_net_fetch(NxNet *c, char *p, int64_t end) {
    for (;;) {
        int64_t failed = c->later ? 0 : nx_net_wait(c->s, false, end);
        if (failed) return failed;
        int64_t got = recv(c->s, p, NX_NET_CHUNK, 0);
        if (got >= 0) return got;
        int e = nx_net_errno();
        if (!nx_net_again(e)) return nx_net_failure(e);
        if (c->later) return nx_net_ready(c, false, end);
    }
}
/* Envía p[*at..n]. */
static inline int64_t nx_net_send(NxNet *c, const char *p, int64_t *at, int64_t n, int64_t end) {
    while (*at < n) {
        int64_t failed = c->later ? 0 : nx_net_wait(c->s, true, end);
        if (failed) return failed;
        int64_t left = n - *at;
        int64_t sent = send(c->s, p + *at, (int)(left > 1 << 30 ? 1 << 30 : left), NX_SEND_FLAGS);
        if (sent >= 0) { *at += sent; continue; }
        int e = nx_net_errno();
        if (!nx_net_again(e)) return nx_net_failure(e);
        if (c->later) return nx_net_ready(c, true, end);
    }
    return 0;
}

#ifdef NX_TLS
static int64_t nx_net_flush(NxNet *c, int64_t end) {
    NxTls *t = c->tls;
    int64_t code = nx_net_send(c, t->out, &t->out_at, t->out_n, end);
    t->writing = code == NX_LATER;
    return code;
}
/* Trae algo cifrado. Que corten sin despedirse no es un final: puede faltar algo. */
static int64_t nx_net_pull(NxNet *c, int64_t end) {
    static NX_LOCAL char chunk[NX_NET_CHUNK];
    int64_t got = nx_net_fetch(c, chunk, end);
    if (got > 0) { nx_tls_feed(c->tls, chunk, got); return 0; }
    return got ? got : NX_CUT;
}
/* Se ponen de acuerdo en el cifrado, si aún no lo están. */
static int64_t nx_net_agreed(NxNet *c, int64_t end) {
    NxTls *t = c->tls;
    while (!t->ready && !t->failed) {
        int64_t done = nx_tls_shake(t), code = nx_net_flush(c, end);
        if (done < 0) return done;
        if (code) return code;
        if (!done && (code = nx_net_pull(c, end)) != 0) return code;
    }
    return t->failed;
}
/* Descifra algo en `p`: cuántos bytes, 0 si el otro lado acabó. */
static int64_t nx_net_open(NxNet *c, char *p, int64_t end) {
    NxTls *t = c->tls;
    for (;;) {
        int64_t code = nx_net_agreed(c, end);
        if (code) return code;
        int64_t got = nx_tls_open(t, p);
        if (got) return got;
        if (t->closed) return 0;
        if (t->ready && ((code = nx_net_flush(c, end)) != 0 || (code = nx_net_pull(c, end)) != 0)) return code;
    }
}
#endif

/* Recibe más. 1 si llegó algo, 0 si el otro lado ya terminó, negativo si falla. */
static inline int64_t nx_net_more(NxNet *c, int64_t end) {
    if (c->at == c->n) c->at = c->n = 0;
    if (c->room - c->n < NX_NET_CHUNK) {
        int64_t room = c->n + NX_NET_CHUNK > c->room * 2 ? c->n + NX_NET_CHUNK : c->room * 2;
        char *p = (char *)nx_alloc((size_t)room);
        if (c->n) memcpy(p, c->p, (size_t)c->n);
        nx_free(c->p);
        c->p = p;
        c->room = room;
    }
#ifdef NX_TLS
    /* Tras despedirse solo se descarta lo que llegue. */
    int64_t got = c->tls && !c->tls->bye ? nx_net_open(c, c->p + c->n, end) : nx_net_fetch(c, c->p + c->n, end);
#else
    int64_t got = nx_net_fetch(c, c->p + c->n, end);
#endif
    if (got > 0) c->n += got;
    return got > 0 ? 1 : got;
}

static inline int64_t nx_net_line(const nx_res *r, int64_t max, nx_str *out) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    if (max < 0) max = 0;
    int64_t end = nx_net_end(c), seen = c->mid, line, next; /* `mid`: lo ya mirado, sin salto */
    for (;;) {
        int64_t have = c->n - c->at;
        const char *hit = have > seen ? (const char *)memchr(c->p + c->at + seen, '\n', (size_t)(have - seen)) : NULL;
        if (hit) { line = hit - (c->p + c->at); next = line + 1; break; }
        seen = have;
        /* Con un byte de margen para el CR. */
        if (seen - 1 > max) return NX_TOO_LONG;
        int64_t got = nx_net_more(c, end);
        if (got == NX_LATER) c->mid = seen;
        if (got < 0) return got;
        if (!got) {
            if (!seen) return NX_END;
            line = next = seen;
            break;
        }
    }
    const char *p = c->p + c->at;
    if (next > line && line && p[line - 1] == '\r') line--;
    if (line > max) return NX_TOO_LONG;
    c->at += next;
    if (!nx_utf8_valid(p, line)) return NX_NOT_UTF8;
    nx_put_str(out, nx_str_new(p, line));
    return 0;
}

static inline int64_t nx_net_read_line(const nx_res *r, int64_t max, nx_str *out) {
    int64_t code = nx_net_line(r, max, out);
    return nx_net_of(r) ? nx_net_settle(nx_net_of(r), code) : code;
}

static inline int64_t nx_net_gather(const nx_res *r, int64_t want, int64_t max) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    int64_t room = (max < 0 ? 0 : max) - (c->body.b ? (int64_t)c->body.b->used : 0);
    if (room < 0) room = 0;
    if (want >= 0) want -= c->mid; /* `mid`: lo ya juntado de estos bytes */
    if (want > room) return NX_TOO_LONG;
    int64_t end = nx_net_end(c);
    for (;;) {
        int64_t have = c->n - c->at, now = want >= 0 && want < have ? want : have;
        if (now > room) return NX_TOO_LONG;
        if (now) nx_sb_put(&c->body, c->p + c->at, now);
        c->at += now;
        c->mid += now;
        room -= now;
        if (want >= 0 && (want -= now) == 0) return 0;
        int64_t got = nx_net_more(c, end);
        if (got < 0) return got;
        if (!got) return want < 0 ? 0 : NX_CUT;
    }
}
static inline int64_t nx_net_take(const nx_res *r, int64_t want, int64_t max) {
    int64_t code = nx_net_gather(r, want, max);
    return nx_net_of(r) ? nx_net_settle(nx_net_of(r), code) : code;
}
static inline int64_t nx_net_taken(const nx_res *r, nx_str *out) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    nx_str all = nx_sb_done(&c->body);
    memset(&c->body, 0, sizeof c->body);
    if (!nx_utf8_valid(all.p, all.n)) { nx_str_drop(&all); return NX_NOT_UTF8; }
    nx_put_str(out, all);
    return 0;
}

static inline int64_t nx_net_push(const nx_res *r, const char *p, int64_t n) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    int64_t end = nx_net_end(c), code;
#ifdef NX_TLS
    if (c->tls) {
        /* `mid`: lo ya cifrado. */
        for (;;) {
            if ((code = nx_net_agreed(c, end)) != 0 || (code = nx_net_flush(c, end)) != 0 || c->mid >= n) return nx_net_settle(c, code);
            int64_t part = n - c->mid < NX_TLS_MOST ? n - c->mid : NX_TLS_MOST;
            if ((code = nx_tls_seal(c->tls, p + c->mid, part)) != 0) return nx_net_settle(c, code);
            c->mid += part;
        }
    }
#endif
    code = nx_net_send(c, p, &c->mid, n, end);
    return nx_net_settle(c, code);
}
static inline int64_t nx_net_write(const nx_res *r, const nx_str *text) { return nx_net_push(r, text->p, text->n); }
static inline int64_t nx_net_write_bytes(const nx_res *r, const nx_u8s *bytes) { return nx_net_push(r, (const char *)bytes->p, bytes->n); }

static inline void nx_net_part(NxNet *c) {
#ifdef NX_TLS
    nx_net_bye(c);
#endif
    (void)c;
}
/* Avisa de que no se escribe más y descarta un rato lo que quede por llegar, para que
 * el otro lado reciba la respuesta aunque siguiera enviando. */
static inline void nx_net_finish(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return;
    nx_net_part(c);
    if (shutdown(c->s, NX_SHUT_WRITE) != 0) return;
    int64_t end = nx_net_until(500);
    for (int left = 64; left > 0 && nx_net_more(c, end) == 1; left--) c->at = c->n;
}

/* ---- Para tareas: nada de esto espera ---- */

/* Una conexión que ya ha llegado, o NX_LATER. */
static inline nx_res nx_net_admit(const nx_res *r, int64_t timeout, nx_str *from, int64_t *code) {
    nx_res none = { 0, 0 };
    NxNet *l = nx_net_of(r);
    if (!l || !l->listener) { *code = NX_OTHER_NET; return none; }
    for (;;) {
        struct sockaddr_storage peer;
        socklen_t size = sizeof peer;
        NxSocket s = accept(l->s, (struct sockaddr *)&peer, &size);
        if (s == NX_NO_SOCKET) {
            int e = nx_net_errno();
            if (e == NX_E(ECONNABORTED) || e == NX_E(ECONNRESET) || e == NX_E(EINTR)) continue;
            *code = nx_net_again(e) ? NX_LATER : nx_net_failure(e);
            return none;
        }
        nx_net_free_wait(s);
        nx_net_name(&peer, from);
        nx_res made = nx_net_taken_in(l, s, timeout);
        nx_net_of(&made)->later = true;
        *code = 0;
        return made;
    }
}

/* Empieza a conectar con la siguiente dirección que lo admita. `why` es por qué falló la anterior. */
static inline int64_t nx_net_try(NxNet *c, int64_t why) {
    while (c->next) {
        struct addrinfo *a = c->next;
        int on = 1;
        c->next = a->ai_next;
        if (c->s != NX_NO_SOCKET) nx_net_shut(c->s);
        c->s = socket(a->ai_family, SOCK_STREAM, IPPROTO_TCP);
        if (c->s == NX_NO_SOCKET) { why = nx_net_failure(nx_net_errno()); continue; }
        nx_net_free_wait(c->s);
        (void)setsockopt(c->s, IPPROTO_TCP, TCP_NODELAY, (const char *)&on, sizeof on);
        if (connect(c->s, a->ai_addr, (int)a->ai_addrlen) == 0) return 0;
        if (nx_net_again(nx_net_errno())) return NX_LATER;
        why = nx_net_failure(nx_net_errno());
    }
    return why;
}
/* Buscar el nombre del equipo sí espera: el sistema no ofrece otra cosa. */
static inline nx_res nx_net_dial(const nx_str *host, int64_t port, int64_t timeout, int64_t *code) {
    nx_res none = { 0, 0 };
    struct addrinfo *all = NULL;
    *code = nx_net_resolve(host, port, &all);
    if (*code) return none;
    nx_res made = nx_net_made(NX_NO_SOCKET, true, timeout);
    NxNet *c = nx_net_of(&made);
    c->listener = false;
    c->later = true;
    c->all = c->next = all;
    *code = nx_net_try(c, NX_OTHER_NET);
    if (!*code || *code == NX_LATER) { c->due = *code ? nx_net_end(c) : 0; return made; }
    nx_drop_RawSocket(made);
    return none;
}
/* 0 si ya está conectada. */
static inline int64_t nx_net_dialed(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c) return NX_OTHER_NET;
#ifdef _WIN32
    /* select avisa también de una conexión rechazada. */
    fd_set can, bad;
    struct timeval zero = { 0, 0 };
    FD_ZERO(&can); FD_SET(c->s, &can);
    FD_ZERO(&bad); FD_SET(c->s, &bad);
    if (select(0, NULL, &can, &bad, &zero) <= 0)
#else
    struct pollfd one = { c->s, POLLOUT, 0 };
    if (poll(&one, 1, 0) <= 0)
#endif
        return c->due && nx_net_now() >= c->due ? nx_net_settle(c, NX_TIMEOUT) : NX_LATER;
    int64_t code;
    int inner = 0;
    socklen_t size = sizeof inner;
    getsockopt(c->s, SOL_SOCKET, SO_ERROR, (char *)&inner, &size);
    code = inner ? nx_net_try(c, nx_net_failure(inner)) : 0;
    return nx_net_settle(c, code);
}

static inline int64_t nx_net_calm(const nx_res *r) { NxNet *c = nx_net_of(r); if (!c) return NX_OTHER_NET; c->later = true; return 0; }
static inline int64_t nx_net_shut_write(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_CUT;
    nx_net_part(c);
    return shutdown(c->s, NX_SHUT_WRITE) != 0 ? NX_CUT : 0;
}
/* Descarta lo que haya llegado: 1 si había algo, 0 si el otro lado terminó. */
static inline int64_t nx_net_drain(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    int64_t got = nx_net_more(c, nx_net_end(c));
    c->at = c->n;
    return nx_net_settle(c, got);
}
/* 0 si ya hay algo que leer, 1 si el otro lado terminó. */
static inline int64_t nx_net_peek(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c || c->listener) return NX_OTHER_NET;
    if (c->at < c->n) return nx_net_settle(c, 0);
    int64_t got = nx_net_more(c, nx_net_end(c));
    return nx_net_settle(c, got < 0 ? got : got ? 0 : NX_END);
}
/* Lo que haya llegado, como mucho `max` bytes. */
static inline int64_t nx_net_some(const nx_res *r, int64_t max, nx_u8s *out) {
    int64_t code = nx_net_peek(r);
    if (code) return code;
    NxNet *c = nx_net_of(r);
    nx_u8s b = {0};
    b.n = b.c = max < 1 ? 1 : max < c->n - c->at ? max : c->n - c->at;
    b.p = (uint8_t *)nx_alloc((size_t)b.n);
    memcpy(b.p, c->p + c->at, (size_t)b.n);
    c->at += b.n;
    nx_free(out->p);
    *out = b;
    return 0;
}

#ifdef NX_TLS
/* Cifra una conexión que se ha abierto: nadie más que `host` puede contestar. Lo acordado lo dice `nx_net_agree`. */
static inline int64_t nx_net_secure(const nx_res *r, const nx_str *host, const nx_u8s *roots, nx_bool only) {
    NxNet *c = nx_net_of(r);
    int64_t code = 0;
    /* Lo que ya hubiera llegado sin cifrar no puede pasar por cifrado. */
    if (!c || c->listener || c->tls || c->n > c->at) return NX_TLS_REFUSED;
    if (!host->n || memchr(host->p, 0, (size_t)host->n)) return NX_BAD_ADDRESS;
    char *name = (char *)nx_alloc((size_t)host->n + 1);
    memcpy(name, host->p, (size_t)host->n);
    name[host->n] = 0;
    c->tls = nx_tls_calling(name, roots->p, roots->n, only, &code);
    nx_free(name);
    return code;
}
static inline int64_t nx_net_agree(const nx_res *r) {
    NxNet *c = nx_net_of(r);
    if (!c || !c->tls) return NX_TLS_REFUSED;
    int64_t code = nx_net_agreed(c, nx_net_end(c));
    return nx_net_settle(c, code);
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
    if (!n) { Sleep((DWORD)ms); return; }
#endif
#ifdef NX_THREADS
    struct nx_home *me = nx_homes + nx_tk.home;
    bool shared = NX_READ(&nx_home_n) != 0;
    if (shared) {
        if (nx_shaker == NX_NO_SOCKET) nx_net_shaker();
        nx_gate_close();
        if (me->first) ms = 0; else { me->fd = (nx_i64)nx_shaker; me->shake = nx_net_shake; me->polling = 1; }
        nx_gate_open();
        memset(all + n, 0, sizeof *all);
        all[n].fd = nx_shaker;
        all[n].events = POLLIN;
    }
    if (nx_poll(all, n + shared, (int)ms) < 0) for (i = 0; i < n; i++) all[i].revents = 0;
    if (shared) {
        char b[64];
        nx_gate_close(); me->polling = 0; nx_gate_open();
        while (recv(nx_shaker, b, sizeof b, 0) > 0) {}
    }
#else
    if (nx_poll(all, n, (int)ms) < 0) for (i = 0; i < n; i++) all[i].revents = 0;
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
/* La tarea que avanza ahora sigue cuando se pueda leer, o escribir, en esta conexión. */
static inline void nx_net_watch(const nx_res *r, nx_bool write) {
    NxNet *c = nx_net_of(r);
    if (!c) { nx_task_wake(nx_task_current()); return; }
    nx_tk.doze = nx_net_doze;
#ifdef NX_THREADS
    nx_tk.leave = nx_net_leave;
#endif
#ifdef NX_TLS
    /* Para leer algo cifrado puede hacer falta enviar, y al revés. */
    if (c->tls && !c->tls->bye) write = c->tls->writing;
#endif
    nx_task_look((nx_i64)c->s, write ? 2 : 1, c->due);
    if (nx_tk.top->wn >= nx_polled_room) {
        nx_polled_room = nx_tk.top->wn < 32 ? 64 : nx_tk.top->wn * 2;
        nx_polled = (nx_pollfd *)nx_realloc(nx_polled, (size_t)nx_polled_room * sizeof *nx_polled);
    }
}
#endif

#endif
