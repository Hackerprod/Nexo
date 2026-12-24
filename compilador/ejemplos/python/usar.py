import zlib

import parecidos

ciudades = ["Bogotá", "Lima", "Quito", "Santiago", "Montevideo"]

print(parecidos.Distancia("Bogota", "Bogotá"))
print(parecidos.MasParecida("Montevidio", ciudades))
print(parecidos.MasParecida("Tokio", ciudades, tope=1))

datos = "algo de texto".encode()
print(parecidos.Adler32(datos) == zlib.adler32(datos))

try:
    parecidos.MasParecida("Lima", ciudades, tope=-1)
except parecidos.NexoError as error:
    print("error:", error)

try:
    parecidos.Adler32(bytearray(datos))
except TypeError as error:
    print("error:", error)
