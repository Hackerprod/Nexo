"""Lo que se le pide al puente mínimo (T19): lo ejecuta pruebas/python.n con cada Python que hay."""
import contextlib, inspect, io, math, sys, threading

import cruce as c

sys.stdout.reconfigure(encoding="utf-8")


def falla(tipo, texto, f, *a, **k):
    try:
        r = f(*a, **k)
    except BaseException as e:
        assert type(e) is tipo and texto in str(e), f"{type(e).__name__}: {e}"
    else:
        raise AssertionError(f"no falla: {r!r}")


# Llamar: por sitio, por nombre y con valores por defecto.
assert c.Sumar(2) == 12 and c.Sumar(b=1, a=4) == 5 and c.Nada() is None
assert c.Saludo("Ana", 2, from_=True) == "hola Ana hola Ana !"
falla(TypeError, "a Sumar() le falta `a`", c.Sumar)
falla(TypeError, "lleva 2 argumentos y hay 3", c.Sumar, 1, 2, 3)
falla(TypeError, "`a` se da dos veces", c.Sumar, 1, a=2)
falla(TypeError, "no lleva ningún `z`", c.Sumar, 1, z=2)
assert str(inspect.signature(c.Saludo)) == "(nombre, veces=1, from_=False)"
assert "Falla si se desborda." in c.Sumar.__doc__ and c.__doc__.startswith("Un módulo con todo")

# Enteros: su rango, y un bool no es un entero.
assert c.U(2**64 - 1) == 2**64 - 1 and c.U(0, -128, 255) == 0 and c.Sumar(-(2**31), 0) == -(2**31)
for malo in (-1, 2**64, 2**70, -(2**70)):
    falla(OverflowError, "no cabe en U64", c.U, malo)
falla(OverflowError, "`y` no cabe en I8, que va de -128 a 127", c.U, 1, 128)
falla(OverflowError, "`z` no cabe en U8", c.U, 1, z=-1)
falla(OverflowError, "`a` no cabe en I32", c.Sumar, 2**31)
falla(TypeError, "espera int y hay bool", c.Sumar, True)
falla(TypeError, "espera int y hay float", c.Sumar, 1.0)


class Indice:
    def __init__(self, x): self.x = x
    def __index__(self): return self.x if self.x else 1 // 0


assert c.U(Indice(7)) == 7
falla(ZeroDivisionError, "", c.U, Indice(0))

# Decimales: los especiales pasan como son, y de un entero no se pierde nada sin decirlo.
assert math.isnan(c.G(math.nan)) and c.G(math.inf) == math.inf and math.copysign(1, c.G(-0.0)) == -1
assert c.G() == 0.5 and c.G(5e-324) == 5e-324 and c.G(2**53) == 2.0**53 and c.D(0.1) == 0.10000000149011612 and math.isnan(c.D(math.nan))
falla(OverflowError, "F64 no puede guardar exacto", c.G, 2**53 + 1)
falla(OverflowError, "F64 no puede guardar exacto", c.G, 10**400)
falla(OverflowError, "F32 no puede guardar exacto", c.D, 2**24 + 1)
falla(OverflowError, "no cabe en F32", c.D, 1e39)
falla(TypeError, "espera float y hay bool", c.G, True)
falla(TypeError, "espera float y hay str", c.G, "1")

# Texto.
assert c.Saludo("ñ\0€😀") == "hola ñ\0€😀 " and c.Saludo("", 0) == ""
falla(UnicodeEncodeError, "surrogates not allowed", c.Saludo, "\ud800")
falla(TypeError, "espera str y hay bytes; conviértelo con .decode()", c.Saludo, b"x")

# Datos: solo los que nadie puede cambiar, y el búfer se suelta una vez, también con un error.
datos = bytes(range(256))
assert c.Bytes(datos) == datos and c.Bytes(b"") == b"" and c.Bytes(memoryview(b"")) == b""
vista = memoryview(datos)[::-3]
antes = sys.getrefcount(vista), sys.getrefcount(datos)
for _ in range(100):
    assert c.Bytes(vista) == datos[::-3]
    falla(TypeError, "falta", c.Bytes)
    falla(TypeError, "lleva 1 argumentos", c.Bytes, vista, vista)
assert antes == (sys.getrefcount(vista), sys.getrefcount(datos))
vista.release()
falla(ValueError, "released", c.Bytes, vista)
falla(TypeError, "hay bytearray; pásale una copia, con bytes(x)", c.Bytes, bytearray(b"x"))
falla(TypeError, "datos que pueden cambiar", c.Bytes, memoryview(bytearray(b"x")).toreadonly())
falla(TypeError, 'usa x.cast("B")', c.Bytes, memoryview(bytes(8)).cast("i"))
falla(TypeError, "espera bytes y hay str", c.Bytes, "x")

# Listas y valores que pueden faltar.
assert c.Buscar(("a", "b"), "b") == 1 and c.Buscar([], "b") is None and c.Media([1, 2, 6.0]) == 3.0
ys = [[1.0, 2.5], []]
assert c.Lista([]) == [[1.5]] and c.Lista([], ys) == ys and c.Lista([], ys)[0] is not ys[0]
falla(TypeError, "`datos[1]` espera float y hay str", c.Media, [1.0, "x"])
falla(TypeError, "`ys[1][0]` espera float y hay None", c.Lista, [], [[1.0], [None]])
falla(TypeError, "`datos` espera list y hay str", c.Media, "ab")

# Un `Err` es una excepción del módulo.
assert c.NexoError.__module__ == "cruce" and issubclass(c.NexoError, Exception)
falla(c.NexoError, "Fallo.Vacia", c.Media, [])
falla(c.NexoError, "Fallo.Negativo(-2.5)", c.Media, [1.0, -2.5])
falla(c.NexoError, "roto por 3", c.Rompe, 3)
falla(c.NexoError, "mal 3 ñ", c.Texto, 3)
falla(c.NexoError, "no existe el archivo o la carpeta: /no/existe", c.Leer, "/no/existe")
assert c.Rompe(0) is None and c.Texto(0) == 0

# Librerías de C.
assert c.DobleC(21) == 42 and c.SumaC(5) == 10


# Lo que escribe Nexo sale por `sys.stdout`, y si eso falla el error es de la llamada.
def salida(f, *a):
    with contextlib.redirect_stdout(io.StringIO()) as s:
        f(*a)
    return s.getvalue()


assert salida(c.Avisa, 2) == "línea 0\nlínea 1\n" and salida(c.Decir) == "nada\n"
assert len(salida(c.Avisa, 20000).splitlines()) == 20000


class Rota:
    def write(self, texto): raise KeyError("rota")


class Vuelve:
    veces = 0
    def write(self, texto):
        self.veces += 1
        if self.veces < 5: c.Avisa(1)


normal = sys.stdout
sys.stdout = Rota()
try: falla(KeyError, "rota", c.Avisa, 20000)
finally: sys.stdout = normal
sys.stdout = v = Vuelve()
try: c.Avisa(20000)
finally: sys.stdout = normal
assert v.veces > 5
sys.stdout = None
try: c.Avisa(1)
finally: sys.stdout = normal

# Hilos de Python: cada uno con su pila.
hechos = []
def tarea(): hechos.append((len(salida_propia(3000)), c.Bajar(2000)))
def salida_propia(n): c.Avisa(n); return "x"
with contextlib.redirect_stdout(io.StringIO()) as s:
    hilos = [threading.Thread(target=tarea) for _ in range(8)]
    for h in hilos: h.start()
    for h in hilos: h.join()
assert hechos == [(1, 2000)] * 8 and s.getvalue().count("\n") == 24000

# Volver a importarlo no cambia la excepción.
primera = c.NexoError
del sys.modules["cruce"]
import cruce
assert cruce.NexoError is primera

# Un subintérprete lo rechaza.
try: import _interpreters
except ImportError: _interpreters = None
if _interpreters:
    for clase in ("legacy", "isolated"):
        i = _interpreters.create(clase)
        r = _interpreters.exec(i, f"import sys; sys.path[:] = {sys.path!r}\ntry: import cruce\nexcept ImportError as e: pass\nelse: raise SystemError('entra')")
        assert r is None, r
        _interpreters.destroy(i)

# La memoria no crece.
if sys.platform == "linux":
    def memoria(): return int(open("/proc/self/statm").read().split()[1]) * 4
    def vuelta(n):
        for _ in range(n):
            c.Bytes(datos); c.Lista([None, "b" * 2000], ys)
            for f, a in ((c.Media, [1.0] * 50 + ["x"]), (c.Media, [1.0, -1.0]), (c.Buscar, 5), (c.Texto, 5)):
                try: f(a)
                except (TypeError, c.NexoError): pass
    with contextlib.redirect_stdout(None):
        vuelta(2000); a = memoria(); vuelta(20000)
    assert memoria() - a < 2000, memoria() - a

print("todo bien")
