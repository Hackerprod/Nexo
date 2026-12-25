#!/usr/bin/env python3
"""Escribe en una carpeta datos inventados, siempre los mismos, para los programas de aquí: python3 datos.py CARPETA [PARTE]

PARTE es qué parte del tamaño de verdad se quiere (1 si no se dice). No toca lo que ya esté: con los archivos oficiales en la carpeta
(canada.json, twitter.json, citm_catalog.json y gsoc-2018.json, de simdjson-data), se mide con ellos."""
import json, os, random, struct, sys

folder, part = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
os.makedirs(folder, exist_ok=True)
words = "ship order alpha user cache night green paper stone river market signal window garden señal niño 東京 🚀".split()

def save(name, make):
    path = os.path.join(folder, name)
    if os.path.exists(path): return
    random.seed(name)
    text = make()
    with open(path, "w", encoding="utf-8", newline="") as f: f.write(text)
    print(name, os.path.getsize(path))

def phrase(n): return " ".join(random.choice(words) for _ in range(n))
def any_float():
    while True:
        x = struct.unpack("<d", struct.pack("<Q", random.getrandbits(64)))[0]
        if x == x and abs(x) != float("inf") and abs(x) > 2.3e-308: return repr(x)
def lines(size, one):
    out, left = [], size
    while left > 0: s = one(); out.append(s); left -= len(s.encode()) + 1
    return "\n".join(out) + "\n"
def tweet(i): return {"id": random.getrandbits(60), "text": phrase(12) + "\n\"" + phrase(3) + '"', "user": {"name": phrase(2), "followers": random.randrange(10**6), "verified": i % 7 == 0, "url": None}, "tags": [phrase(1) for _ in range(i % 4)], "lang": "es"}
def seat(i): return {"areaId": 205705993 + i, "blockIds": [], "price": random.randrange(10**5), "seat": {"row": i % 40, "categories": [{"id": 338937295 + k, "n": k} for k in range(4)]}}
def row(i): return {"id": i, "status": random.choice([200, 200, 200, 404, 500, 503]), "path": "/" + phrase(1), "ms": round(random.random() * 900, 3), "agent": phrase(4)}
def cell(quoted, escapes):
    s = phrase(1 if random.random() < 0.7 else 3)
    if escapes: s = s.replace("e", '""')
    return f'"{s}, {s}"' if random.random() < quoted else s
def table(columns, quoted, escapes, size=50e6): return lines(size * part, lambda: ",".join(cell(quoted, escapes) for _ in range(columns)))
def url():
    host = ".".join(random.choice(["www", "api", "cdn", "docs", "example", "nexo"]) for _ in range(2)) + random.choice([".com", ".org", ".dev"])
    who = random.choice(["", "", "", "ana:clave@"])
    return random.choice(["http://", "https://", "HTTPS://", "ftp://"]) + who + host + random.choice(["", "", ":443", ":8080"]) + "/" + "/".join(random.choice(["src", "main", "caf%C3%A9", "2026"]) for _ in range(random.randrange(5))) + random.choice(["", "?limit=10&sort=desc", "#ref"])

plain = lambda x: json.dumps(x, ensure_ascii=False, separators=(",", ":"))
save("canada.json", lambda: plain({"type": "FeatureCollection", "coordinates": [[[round(random.uniform(-141, -52), 15), round(random.uniform(41, 83), 15)] for _ in range(1000)] for _ in range(56)]}))
save("twitter.json", lambda: json.dumps([tweet(i) for i in range(1600)], ensure_ascii=False, indent=2))
save("citm_catalog.json", lambda: json.dumps([seat(i) for i in range(3000)], indent=4))
save("gsoc-2018.json", lambda: json.dumps({str(i): {"name": phrase(3), "description": phrase(400)} for i in range(1200)}, ensure_ascii=False, indent=2))
save("array15m.json", lambda: plain([row(i) for i in range(int(160000 * part))]))
save("canada.txt", lambda: "".join(f"{random.uniform(-141, 83):.15f}\n" for _ in range(111000)))
save("mesh.txt", lambda: "".join(f"{random.uniform(-1, 1):.6f}\n" for _ in range(73000)))
save("floats.txt", lambda: "".join(any_float() + "\n" for _ in range(int(1500000 * part))))
save("urls.txt", lambda: lines(35e6 * part, url))
save("plain_ascii.csv", lambda: lines(50e6 * part, lambda: ",".join("%x" % random.getrandbits(18) for _ in range(10))))
save("mixed_quotes.csv", lambda: table(10, 0.3, False))
save("heavy_escapes.csv", lambda: table(10, 0.9, True))
save("wide_50col.csv", lambda: lines(50e6 * part, lambda: ",".join("%x" % random.getrandbits(18) for _ in range(50))))
save("unicode_utf8.csv", lambda: table(10, 0.1, False))
