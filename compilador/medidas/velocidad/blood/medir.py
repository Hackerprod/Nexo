#!/usr/bin/env python3
"""Mide los programas de aquí con dos Nexo: python3 medir.py DATOS NEXO_ANTES NEXO_AHORA [VUELTAS] [TROZO DEL NOMBRE]

Los compila los dos sin opciones, comprueba que escriben lo mismo y da la mediana, en milisegundos. Los datos los hace `datos.py`."""
import os, statistics, subprocess, sys, tempfile, time

here, data = os.path.dirname(os.path.abspath(__file__)), os.path.abspath(sys.argv[1])
rounds, only = int(sys.argv[4]) if len(sys.argv) > 4 else 5, sys.argv[5] if len(sys.argv) > 5 else ""
cases = [("nbody", ["5000000"]), ("spectral-norm", ["2500"]), ("fannkuch-redux", ["10"]), ("mandelbrot", ["4000"]), ("binary-trees", ["16"])]
cases += [("json", ["parse", n + ".json", turns]) for n, turns in [("twitter", "80"), ("citm_catalog", "30"), ("canada", "20"), ("gsoc-2018", "20")]]
cases += [("filter", ["-c", ".", "array15m.json"])]
cases += [("float", [n + ".txt"]) for n in ["canada", "mesh", "floats"]] + [("url", ["urls.txt"])]
cases += [("csv", [n + ".csv", mode]) for n, mode in [("plain_ascii", "parse"), ("plain_ascii", "fnv"), ("plain_ascii", "sum"), ("mixed_quotes", "parse"), ("heavy_escapes", "parse"), ("wide_50col", "parse"), ("unicode_utf8", "parse")]]
if hasattr(os, "sched_setaffinity"): os.sched_setaffinity(0, {min(2, os.cpu_count() - 1)})
with tempfile.TemporaryDirectory() as folder:
    built = {}
    for program, args in cases:
        name = " ".join([program] + [a for a in args if not a.isdigit()])
        if only not in name: continue
        exes = [os.path.join(folder, f"{program}-{i}.exe") for i in range(2)]
        for nexo, exe in zip(sys.argv[2:4], exes):
            if exe not in built: built[exe] = subprocess.run([nexo, "build", os.path.join(here, program + ".n"), "-o", exe], check=True)
        times = [[], []]
        for turn in range(rounds + 1):
            said = []
            for i in (0, 1) if turn % 2 else (1, 0):
                start = time.perf_counter()
                said.append(subprocess.run([exes[i]] + args, cwd=data, check=True, stdout=subprocess.PIPE).stdout)
                if turn: times[i].append((time.perf_counter() - start) * 1000)
            assert said[0] == said[1], name + ": no escriben lo mismo"
        before, now = map(statistics.median, times)
        print(f"{name:34} {before:8.1f} {now:8.1f}  x{now / before:.2f}", flush=True)
