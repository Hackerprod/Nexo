"""Un módulo que reparte su trabajo entre hilos, llamado desde uno y desde varios hilos de Python."""
import io, sys, threading, time, hilos

if len(sys.argv) > 1:
    hilos.Falla()

assert hilos.Primos(100000) == 9592 == hilos.Primos(100000, 1)


class Lenta(io.StringIO):
    """Escribir da paso a otro hilo de Python, que puede llamar también al módulo."""

    def write(self, text):
        time.sleep(0)
        return super().write(text)


done = []
threads = [threading.Thread(target=lambda: [done.append(hilos.Primos(5000, 6, True)) for _ in range(10)]) for _ in range(6)]
real, sys.stdout = sys.stdout, Lenta()
for t in threads:
    t.start()
for t in threads:
    t.join()
text, sys.stdout = sys.stdout.getvalue(), real
lines = text.splitlines()
assert done == [669] * 60, done
# Cada línea entera, y ninguna de más ni de menos.
assert len(lines) == 360 and sorted(set(lines)) == sorted(lines)[::60], text[:2000]


class Vuelve(io.StringIO):
    """Al escribir vuelve a entrar en el módulo desde el mismo hilo."""

    inside = False

    def write(self, text):
        if not self.inside:
            self.inside = True
            assert hilos.Primos(3000, 4) == 430
            self.inside = False
        return super().write(text)


sys.stdout = Vuelve()
assert hilos.Primos(5000, 6, True) == 669
sys.stdout = real
print("todo bien")
