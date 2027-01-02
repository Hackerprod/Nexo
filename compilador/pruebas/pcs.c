// Dónde está el programa cada milisegundo, para los Mac, que no tienen `perf`.
#include <signal.h>
#include <sys/time.h>
#include <sys/mman.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdlib.h>
#include <mach-o/dyld.h>
#include <sys/ucontext.h>
static unsigned long *a; static const unsigned long n = 1 << 17;
static void h(int s, siginfo_t *i, void *u) { unsigned long k = __atomic_fetch_add(&a[0], 1, __ATOMIC_RELAXED); if (k < n - 2) a[k + 2] = ((ucontext_t *)u)->uc_mcontext->__ss.__pc & 0xffffffffffful; }
__attribute__((constructor)) static void go(void) {
  char *f = getenv("PCS"); if (!f) return;
  int d = open(f, O_RDWR | O_CREAT | O_TRUNC, 0644); ftruncate(d, n * 8); a = mmap(0, n * 8, 3, MAP_SHARED, d, 0);
  for (int i = 0; i < _dyld_image_count(); i++) if (_dyld_get_image_header(i)->filetype == 2) a[1] = (unsigned long)_dyld_get_image_header(i);
  struct sigaction x = {0}; x.sa_sigaction = h; x.sa_flags = SA_SIGINFO | SA_RESTART | SA_ONSTACK; sigaction(SIGPROF, &x, 0);
  struct itimerval t = {{0, 500}, {0, 500}}; setitimer(ITIMER_PROF, &t, 0);
}
