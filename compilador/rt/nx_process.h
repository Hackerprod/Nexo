/* Otros programas, para el ejecutable nativo: lanzarlos, esperar a que acaben y leer lo que escriben. Lo demás, en std/process.n.
 * src/process.rs hace lo mismo en Rust. Va detrás de nx_std.h y solo entra en los programas que usan std.process. */
#if (defined(NX_USE_drop_RawProcess) || defined(NX_USE_process_own)) && !defined(NX_PROCESS_H)
#define NX_PROCESS_H

/* Cómo empieza cada una: la hereda, vacía, o (las dos de salida) la lee quien lo lanzó. */
enum { NX_KEEP = 0, NX_EMPTY = 1, NX_CATCH = 2 };
enum { NX_STILL = 1, NX_QUIET = 3 };
#define NX_PROCESS_CHUNK 65536

/* Trozos seguidos que acaban en NUL: cuántos hay. */
static inline int64_t nx_words(const nx_u8s *s) { int64_t n = 0; for (int64_t i = 0; i < s->n; i++) n += !s->p[i]; return n; }

/* Hasta cuándo se espera, y los milisegundos que quedan. Negativo: sin límite. */
static inline int64_t nx_until(int64_t ms) { return ms < 0 ? -1 : nx_clock() + (ms < 1000000000 ? ms : 1000000000) * 1000000; }
static inline int64_t nx_left(int64_t until) { int64_t n = until < 0 ? 0 : (until - nx_clock() + 999999) / 1000000; return until < 0 ? -1 : n > 0 ? n : 0; }

#ifdef _WIN32
#include <wchar.h>
typedef struct { HANDLE h; OVERLAPPED ov; bool asked; uint8_t got[NX_PROCESS_CHUNK]; } NxPipe;
typedef struct { HANDLE h; DWORD id; NxPipe *from[2]; } NxProcess;

/* Una pareja: la de aquí se puede esperar junto con otra, y eso solo lo hacen las que tienen nombre. */
static inline bool nx_pipe_make(NxPipe **mine, HANDLE *theirs) {
    static int64_t made;
    wchar_t name[96];
    swprintf(name, 96, L"\\\\.\\pipe\\nexo-%lu-%lld", (unsigned long)GetCurrentProcessId(), (long long)NX_ADD(&made, 1));
    NxPipe *p = (NxPipe *)nx_get_zero(sizeof *p);
    if (!p) nx_oom();
    SECURITY_ATTRIBUTES open = { sizeof open, NULL, TRUE };
    p->h = CreateNamedPipeW(name, PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_WAIT, 1, NX_PROCESS_CHUNK, NX_PROCESS_CHUNK, 0, NULL);
    p->ov.hEvent = CreateEventW(NULL, TRUE, FALSE, NULL);
    *theirs = p->h == INVALID_HANDLE_VALUE || !p->ov.hEvent ? INVALID_HANDLE_VALUE : CreateFileW(name, GENERIC_WRITE, 0, &open, OPEN_EXISTING, 0, NULL);
    *mine = p;
    return *theirs != INVALID_HANDLE_VALUE;
}
static inline void nx_pipe_shut(NxPipe **at) {
    NxPipe *p = *at;
    if (!p) return;
    DWORD failed = GetLastError(), got;
    if (p->asked && CancelIo(p->h)) GetOverlappedResult(p->h, &p->ov, &got, TRUE);
    if (p->h != INVALID_HANDLE_VALUE) CloseHandle(p->h);
    if (p->ov.hEvent) CloseHandle(p->ov.hEvent);
    nx_free(p);
    *at = NULL;
    SetLastError(failed);
}
/* Los argumentos, en la línea que cada programa vuelve a partir: comillas alrededor, y las barras que van delante de una, dobles. */
static inline wchar_t *nx_command_line(const nx_u8s *words) {
    wchar_t *out = (wchar_t *)nx_alloc((size_t)(words->n * 2 + nx_words(words) * 3 + 1) * sizeof *out);
    int64_t w = 0;
    for (int64_t at = 0; at < words->n;) {
        int64_t n = (int64_t)strlen((const char *)words->p + at);
        wchar_t *word = nx_wide((const char *)words->p + at, n, 0);
        if (at) out[w++] = L' '; else for (wchar_t *c = word; *c; c++) if (*c == L'/') *c = L'\\';
        bool bare = *word && !wcspbrk(word, L" \t\n\v\"");
        if (at && bare) { for (wchar_t *c = word; *c; c++) out[w++] = *c; }
        else {
            out[w++] = L'"';
            int64_t bars = 0;
            for (wchar_t *c = word; *c; c++) {
                if (*c == L'\\') { bars++; continue; }
                for (bars = *c == L'"' ? bars * 2 + 1 : bars; bars; bars--) out[w++] = L'\\';
                out[w++] = *c;
            }
            for (bars *= 2; bars; bars--) out[w++] = L'\\';
            out[w++] = L'"';
        }
        nx_free(word);
        at += n + 1;
    }
    out[w] = 0;
    return out;
}
/* Las variables de este programa con las de `vars` en su sitio, o NULL si no cambia ninguna. */
static inline wchar_t *nx_block(const nx_u8s *vars) {
    if (!vars->n) return NULL;
    wchar_t *now = GetEnvironmentStringsW();
    if (!now) return NULL;
    size_t size = 1;
    for (wchar_t *v = now; *v; v += wcslen(v) + 1) size += wcslen(v) + 1;
    wchar_t *out = (wchar_t *)nx_alloc((size + (size_t)vars->n + 1) * sizeof *out), *to = out;
    int64_t count = nx_words(vars), k = 0;
    wchar_t **own = (wchar_t **)nx_alloc((size_t)count * sizeof *own);
    for (int64_t at = 0; at < vars->n; k++) { int64_t n = (int64_t)strlen((const char *)vars->p + at); own[k] = nx_wide((const char *)vars->p + at, n, 0); at += n + 1; }
    for (wchar_t *v = now; *v; v += wcslen(v) + 1) {
        bool gone = false;
        for (k = 0; k < count; k++) { size_t n = (size_t)(wcschr(own[k] + 1, L'=') - own[k]) + 1; gone |= _wcsnicmp(v, own[k], n) == 0; }
        if (!gone) { size_t n = wcslen(v) + 1; memcpy(to, v, n * sizeof *to); to += n; }
    }
    for (k = 0; k < count; k++) { size_t n = wcslen(own[k]) + 1; memcpy(to, own[k], n * sizeof *to); to += n; nx_free(own[k]); }
    *to = 0;
    nx_free(own);
    FreeEnvironmentStringsW(now);
    return out;
}
static inline HANDLE nx_nothing(DWORD access) {
    SECURITY_ATTRIBUTES open = { sizeof open, NULL, TRUE };
    return CreateFileW(L"NUL", access, FILE_SHARE_READ | FILE_SHARE_WRITE, &open, OPEN_EXISTING, 0, NULL);
}
/* La de este programa, que el otro pueda usar. Si no tiene, vacía. */
static inline HANDLE nx_shared_std(DWORD which) {
    HANDLE h = GetStdHandle(which), out;
    if (h && h != INVALID_HANDLE_VALUE && DuplicateHandle(GetCurrentProcess(), h, GetCurrentProcess(), &out, 0, TRUE, DUPLICATE_SAME_ACCESS)) return out;
    return nx_nothing(which == STD_INPUT_HANDLE ? GENERIC_READ : GENERIC_WRITE);
}
static inline int64_t nx_process_begin(NxProcess *p, const nx_u8s *words, const nx_u8s *vars, const nx_u8s *dir, const int64_t how[3]) {
    HANDLE give[3] = { INVALID_HANDLE_VALUE, INVALID_HANDLE_VALUE, INVALID_HANDLE_VALUE };
    static const DWORD std[3] = { (DWORD)-10, (DWORD)-11, (DWORD)-12 };
    bool good = true;
    for (int i = 0; i < 3 && good; i++) {
        if (how[i] == NX_CATCH && i) good = nx_pipe_make(&p->from[i - 1], &give[i]);
        else { give[i] = how[i] == NX_KEEP ? nx_shared_std(std[i]) : nx_nothing(i ? GENERIC_WRITE : GENERIC_READ); good = give[i] != INVALID_HANDLE_VALUE; }
    }
    int64_t failed = good ? 0 : nx_os_error();
    if (good) {
        /* Solo hereda esas tres, aunque otro hilo esté lanzando algo a la vez. */
        SIZE_T size = 0;
        InitializeProcThreadAttributeList(NULL, 1, 0, &size);
        STARTUPINFOEXW info;
        PROCESS_INFORMATION made;
        memset(&info, 0, sizeof info);
        info.StartupInfo.cb = sizeof info;
        info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        info.StartupInfo.hStdInput = give[0];
        info.StartupInfo.hStdOutput = give[1];
        info.StartupInfo.hStdError = give[2];
        info.lpAttributeList = (LPPROC_THREAD_ATTRIBUTE_LIST)nx_alloc(size);
        wchar_t *line = nx_command_line(words), *block = nx_block(vars), *folder = dir->n ? nx_wide((const char *)dir->p, dir->n, 0) : NULL;
        bool list = InitializeProcThreadAttributeList(info.lpAttributeList, 1, 0, &size);
        good = list && UpdateProcThreadAttribute(info.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, give, sizeof give, NULL, NULL)
            && CreateProcessW(NULL, line, NULL, NULL, TRUE, CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT, block, folder, &info.StartupInfo, &made);
        failed = good ? 0 : nx_os_error();
        if (good) { CloseHandle(made.hThread); p->h = made.hProcess; p->id = made.dwProcessId; }
        if (list) DeleteProcThreadAttributeList(info.lpAttributeList);
        nx_free(info.lpAttributeList);
        nx_free(line);
        nx_free(block);
        nx_free(folder);
    }
    for (int i = 0; i < 3; i++) if (give[i] != INVALID_HANDLE_VALUE) CloseHandle(give[i]);
    return failed;
}
static inline void nx_process_leave(NxProcess *p) { for (int i = 0; i < 2; i++) nx_pipe_shut(&p->from[i]); if (p->h) CloseHandle(p->h); nx_free(p); }
static inline int64_t nx_process_number(const NxProcess *p) { return (int64_t)p->id; }
static inline int64_t nx_process_ended(NxProcess *p, int64_t ms, int64_t *status) {
    DWORD code = 0;
    /* 0xFFFFFFFF es «sin límite». */
    DWORD r = WaitForSingleObject(p->h, ms < 0 ? INFINITE : ms < 0x7FFFFFFF ? (DWORD)ms : 0x7FFFFFFF);
    if (r == WAIT_TIMEOUT) return NX_STILL;
    if (r != WAIT_OBJECT_0 || !GetExitCodeProcess(p->h, &code)) return NX_OTHER_FILE;
    *status = (int64_t)code;
    return 0;
}
static inline int64_t nx_process_cut(NxProcess *p) {
    if (TerminateProcess(p->h, 1) || WaitForSingleObject(p->h, 0) == WAIT_OBJECT_0) return 0;
    return nx_os_error();
}
static inline int64_t nx_process_take(NxProcess *p, int64_t ms, nx_u8s *out) {
    int64_t until = nx_until(ms);
    for (;;) {
        HANDLE wait[2];
        int who[2], n = 0;
        for (int i = 0; i < 2; i++) {
            NxPipe *x = p->from[i];
            if (!x) continue;
            if (!x->asked) {
                ResetEvent(x->ov.hEvent);
                if (!ReadFile(x->h, x->got, NX_PROCESS_CHUNK, NULL, &x->ov) && GetLastError() != ERROR_IO_PENDING) { nx_pipe_shut(&p->from[i]); continue; }
                x->asked = true;
            }
            wait[n] = x->ov.hEvent;
            who[n++] = i;
        }
        if (!n) return 0;
        int64_t left = nx_left(until);
        DWORD r = WaitForMultipleObjects((DWORD)n, wait, FALSE, left < 0 ? INFINITE : (DWORD)left), got = 0;
        if (r == WAIT_TIMEOUT) return NX_QUIET;
        if (r >= WAIT_OBJECT_0 + (DWORD)n) return NX_OTHER_FILE;
        int i = who[r - WAIT_OBJECT_0];
        NxPipe *x = p->from[i];
        bool good = GetOverlappedResult(x->h, &x->ov, &got, TRUE);
        x->asked = false;
        if (!good) { nx_pipe_shut(&p->from[i]); continue; }
        if (!got) continue;
        nx_u8s_fit(out, got);
        memcpy(out->p, x->got, got);
        out->n = got;
        return i + 1;
    }
}
static inline int64_t nx_process_own(void) { return (int64_t)GetCurrentProcessId(); }
#else
#include <poll.h>
#include <signal.h>
#include <sys/wait.h>
#ifdef __APPLE__
#include <crt_externs.h>
#define NX_ENVIRON (*_NSGetEnviron())
#else
extern char **environ;
#define NX_ENVIRON environ
#endif
typedef struct { pid_t id; int from[2]; bool ended; int64_t status; } NxProcess;

/* `NOMBRE=`: cuánto ocupa el nombre con su igual. */
static inline size_t nx_named(const char *v) { const char *e = strchr(v + (*v != 0), '='); return e ? (size_t)(e - v) + 1 : strlen(v); }
static inline bool nx_pipe_make(int two[2]) {
    if (pipe(two) != 0) { two[0] = two[1] = -1; return false; }
    fcntl(two[0], F_SETFD, FD_CLOEXEC);
    fcntl(two[1], F_SETFD, FD_CLOEXEC);
    return true;
}
static inline void nx_shut(int *h) { if (*h >= 0) { int e = errno; close(*h); errno = e; } *h = -1; }
/* En el hijo, hasta `execvp`: solo lo que se puede hacer con los demás hilos parados a medias. */
static void nx_process_become(char **words, char **vars, const char *dir, const int64_t how[3], const int give[3], int tell) {
    for (int i = 0; i < 3; i++) {
        int from = how[i] == NX_CATCH ? give[i] : how[i] == NX_EMPTY ? open("/dev/null", i ? O_WRONLY : O_RDONLY) : i;
        if (from < 0 || (from != i && dup2(from, i) < 0)) goto failed;
        if (from == i && how[i] != NX_KEEP) fcntl(i, F_SETFD, 0);
    }
    if (dir && chdir(dir) != 0) goto failed;
    /* Las señales, como las espera un programa recién lanzado. */
    sigset_t none;
    sigemptyset(&none);
    sigprocmask(SIG_SETMASK, &none, NULL);
    signal(SIGPIPE, SIG_DFL);
    NX_ENVIRON = vars;
    execvp(words[0], words);
failed:;
    int e = errno;
    while (write(tell, &e, sizeof e) < 0 && errno == EINTR) {}
    _exit(127);
}
static inline int64_t nx_process_begin(NxProcess *p, const nx_u8s *words, const nx_u8s *vars, const nx_u8s *dir, const int64_t how[3]) {
    int give[3] = { -1, -1, -1 }, tell[2], e = 0;
    p->from[0] = p->from[1] = -1;
    if (!nx_pipe_make(tell)) return nx_os_error();
    bool good = true;
    for (int i = 1; i < 3 && good; i++) if (how[i] == NX_CATCH) { int two[2]; good = nx_pipe_make(two); p->from[i - 1] = two[0]; give[i] = two[1]; }
    int64_t count = nx_words(words), own = nx_words(vars), n = 0, was = 0;
    while (NX_ENVIRON && NX_ENVIRON[was]) was++;
    char **list = (char **)nx_alloc((size_t)(count + own + was + 2) * sizeof *list), **all = list + count + 1;
    for (int64_t at = 0; at < words->n; at += (int64_t)strlen(list[n - 1]) + 1) list[n++] = (char *)words->p + at;
    list[n] = NULL;
    n = 0;
    for (int64_t at = 0; at < vars->n; at += (int64_t)strlen(all[n - 1]) + 1) all[n++] = (char *)vars->p + at;
    for (int64_t i = 0; i < was; i++) {
        char *v = NX_ENVIRON[i];
        bool gone = false;
        for (int64_t k = 0; k < own; k++) gone |= strncmp(v, all[k], nx_named(all[k])) == 0;
        if (!gone) all[n++] = v;
    }
    all[n] = NULL;
    char *folder = dir->n ? nx_os_path((const char *)dir->p, dir->n) : NULL;
    p->id = good ? fork() : -1;
    if (p->id == 0) nx_process_become(list, all, folder, how, give, tell[1]);
    int64_t failed = p->id < 0 ? nx_os_error() : 0;
    nx_free(list);
    nx_free(folder);
    nx_shut(&tell[1]);
    nx_shut(&give[1]);
    nx_shut(&give[2]);
    if (!failed) {
        ssize_t got;
        do got = read(tell[0], &e, sizeof e); while (got < 0 && errno == EINTR);
        if (got == (ssize_t)sizeof e) {
            /* No llegó a empezar. */
            while (waitpid(p->id, NULL, 0) < 0 && errno == EINTR) {}
            errno = e;
            failed = nx_os_error();
        }
    }
    nx_shut(&tell[0]);
    return failed;
}
static inline int64_t nx_process_ended(NxProcess *p, int64_t ms, int64_t *status) {
    int64_t until = ms < 0 ? 0 : nx_clock() + (ms < INT64_MAX / 2000000 ? ms : INT64_MAX / 2000000) * 1000000;
    while (!p->ended) {
        int s = 0;
        pid_t r = waitpid(p->id, &s, ms < 0 ? 0 : WNOHANG);
        if (r < 0 && errno == EINTR) continue;
        if (r < 0) return NX_OTHER_FILE;
        if (r == p->id) { p->ended = true; p->status = WIFEXITED(s) ? WEXITSTATUS(s) : -(int64_t)WTERMSIG(s); break; }
        if (nx_clock() >= until) return NX_STILL;
        struct timespec nap = { 0, 1000000 };
        nanosleep(&nap, NULL);
    }
    *status = p->status;
    return 0;
}
static inline void nx_process_leave(NxProcess *p) {
    int64_t s;
    nx_shut(&p->from[0]);
    nx_shut(&p->from[1]);
    if (p->id > 0) nx_process_ended(p, 0, &s);
    nx_free(p);
}
static inline int64_t nx_process_number(const NxProcess *p) { return (int64_t)p->id; }
static inline int64_t nx_process_cut(NxProcess *p) { return p->ended || kill(p->id, SIGKILL) == 0 ? 0 : nx_os_error(); }
static inline int64_t nx_process_take(NxProcess *p, int64_t ms, nx_u8s *out) {
    int64_t until = nx_until(ms);
    while (p->from[0] >= 0 || p->from[1] >= 0) {
        /* Una que ya se cerró lleva -1, y no se mira. */
        struct pollfd all[2] = { { p->from[0], POLLIN, 0 }, { p->from[1], POLLIN, 0 } };
        int some = poll(all, 2, (int)nx_left(until));
        if (some < 0) { if (errno == EINTR) continue; return nx_os_error(); }
        if (!some && nx_left(until) == 0) return NX_QUIET;
        for (int i = 0; i < 2; i++) {
            if (p->from[i] < 0 || !all[i].revents) continue;
            nx_u8s_fit(out, NX_PROCESS_CHUNK);
            int64_t got = nx_os_read(p->from[i], (char *)out->p, NX_PROCESS_CHUNK);
            if (got > 0) { out->n = got; return i + 1; }
            nx_shut(&p->from[i]);
        }
    }
    return 0;
}
static inline int64_t nx_process_own(void) { return (int64_t)getpid(); }
#endif

static inline void nx_drop_RawProcess(nx_res r) {
    if (!r.id) return;
    nx_untrack(r.id, nx_drop_RawProcess);
    nx_process_leave((NxProcess *)(intptr_t)r.id);
}
/* `words`: el programa y sus argumentos; `vars`: `NOMBRE=valor`, las que cambian. Cada uno acaba en NUL. `io`: entrada, salida y errores, con dos
   bits cada una. */
static inline nx_res nx_process_start(const nx_u8s *words, const nx_u8s *vars, const nx_u8s *dir, int64_t io, int64_t *code) {
    nx_res r = {0};
    const int64_t how[3] = { io & 3, io >> 2 & 3, io >> 4 & 3 };
    NxProcess *p = (NxProcess *)nx_get_zero(sizeof *p);
    if (!p) nx_oom();
    nx_out_flush();
    *code = nx_words(words) ? nx_process_begin(p, words, vars, dir, how) : NX_BAD_PATH;
    if (*code) {
#ifndef _WIN32
        p->id = 0;
#endif
        nx_process_leave(p);
        return r;
    }
    r.id = (int64_t)(intptr_t)p;
    nx_track(r, nx_drop_RawProcess);
    return r;
}
static inline int64_t nx_process_id(const nx_res *r) { return r->id ? nx_process_number((const NxProcess *)(intptr_t)r->id) : NX_CLOSED; }
/* 0: acabó, y deja su código. 1: todavía no. Con `ms` negativo espera lo que haga falta. */
static inline int64_t nx_process_wait(const nx_res *r, int64_t ms, int64_t *status) {
    if (!r->id) return NX_CLOSED;
    nx_out_flush();
    nx_hot_rest();
    int64_t code = nx_process_ended((NxProcess *)(intptr_t)r->id, ms, status);
    nx_hot_back();
    return code;
}
/* Espera a que escriba algo y lo deja en `out`: 1 si es de la salida, 2 si es de errores, 0 si ya no va a escribir más, 3 si pasan `ms` antes. */
static inline int64_t nx_process_read(const nx_res *r, int64_t ms, nx_u8s *out) {
    if (!r->id) return NX_CLOSED;
    nx_hot_rest();
    int64_t which = nx_process_take((NxProcess *)(intptr_t)r->id, ms, out);
    nx_hot_back();
    return which;
}
static inline int64_t nx_process_stop(const nx_res *r) { return r->id ? nx_process_cut((NxProcess *)(intptr_t)r->id) : NX_CLOSED; }

#endif
