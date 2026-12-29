/* Un teclado de verdad para el programa que lance este: lo que él lee de la consola es lo que se teclea aquí. */
#include <stdbool.h>
#include <stdint.h>
#ifdef _WIN32
#include <windows.h>
/* Ctrl+C se pulsa para toda la consola, y esta es solo nuestra. */
bool teclado_abrir(void) {
    SECURITY_ATTRIBUTES pass = { sizeof pass, NULL, TRUE };
    FreeConsole();
    if (!AllocConsole()) return false;
    HANDLE in = CreateFileW(L"CONIN$", GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, &pass, OPEN_EXISTING, 0, NULL);
    return in != INVALID_HANDLE_VALUE && SetStdHandle(STD_INPUT_HANDLE, in);
}
bool teclado_teclear(const char *text) {
    HANDLE in = GetStdHandle(STD_INPUT_HANDLE);
    for (; *text; text++) for (int down = 1; down >= 0; down--) {
        INPUT_RECORD key = { .EventType = KEY_EVENT };
        DWORD done = 0;
        key.Event.KeyEvent.bKeyDown = down;
        key.Event.KeyEvent.wRepeatCount = 1;
        key.Event.KeyEvent.wVirtualKeyCode = *text == '\n' ? 13 : 0;
        key.Event.KeyEvent.uChar.UnicodeChar = *text == '\n' ? 13 : (unsigned char)*text;
        if (!WriteConsoleInputW(in, &key, 1, &done) || done != 1) return false;
    }
    return true;
}
/* Que no se atienda se hereda: se atiende mientras se lanza el otro, y luego no, para no acabar con él. */
bool teclado_atender(bool yes) { return SetConsoleCtrlHandler(NULL, !yes); }
bool teclado_cortar(int64_t id) { (void)id; return GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0); }
#else
#define _XOPEN_SOURCE 600
#include <fcntl.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
int grantpt(int); int unlockpt(int); int posix_openpt(int); char *ptsname(int);
static int hand = -1;
bool teclado_abrir(void) {
    hand = posix_openpt(O_RDWR | O_NOCTTY);
    if (hand < 0 || grantpt(hand) || unlockpt(hand)) return false;
    fcntl(hand, F_SETFD, FD_CLOEXEC);
    int screen = open(ptsname(hand), O_RDWR | O_NOCTTY);
    return screen >= 0 && dup2(screen, 0) == 0 && close(screen) == 0;
}
bool teclado_teclear(const char *text) { size_t n = strlen(text); return write(hand, text, n) == (ssize_t)n; }
bool teclado_atender(bool yes) { (void)yes; return true; }
bool teclado_cortar(int64_t id) { return kill((pid_t)id, SIGINT) == 0; }
#endif
