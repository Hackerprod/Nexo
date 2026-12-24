#!/bin/sh
# Hace los certificados de prueba. Las claves son públicas: no valen para nada más. Hace falta OpenSSL 3.
set -e
cd "$(dirname "$0")"
t=$(mktemp -d)
clave() { openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out "$1" 2>/dev/null; }
# firmado NOMBRE ASUNTO AUTORIDAD "EXTENSIONES" DESDE HASTA
firmado() {
    [ -f "$1.clave.pem" ] || clave "$1.clave.pem"
    printf '%b' "$4" > "$t/ext"
    openssl req -new -key "$1.clave.pem" -subj "$2" -out "$t/p"
    openssl x509 -req -in "$t/p" -CA "$3.pem" -CAkey "$3.clave.pem" -CAcreateserial -CAserial "$t/n" -sha256 -extfile "$t/ext" \
        -not_before "$5" -not_after "$6" -out "$1.pem" 2>/dev/null || \
    openssl ca -batch -notext -config "$t/ca" -in "$t/p" -cert "$3.pem" -keyfile "$3.clave.pem" -extfile "$t/ext" -startdate "$5" -enddate "$6" -out "$1.pem" 2>/dev/null
}
: > "$t/base"; echo 1000 > "$t/serie"
cat > "$t/ca" <<F
[ca]
default_ca=x
[x]
database=$t/base
new_certs_dir=$t
serial=$t/serie
default_md=sha256
policy=y
unique_subject=no
[y]
commonName=supplied
F
rm -f ./*.pem
for a in autoridad desconocida; do
    clave $a.clave.pem
    openssl req -x509 -new -key $a.clave.pem -subj "/CN=Pruebas de Nexo: $a" -days 36500 -sha256 -addext "keyUsage=critical,keyCertSign,cRLSign" -out $a.pem
done
uso='basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n'
local='subjectAltName=DNS:localhost,IP:127.0.0.1\n'
firmado servidor /CN=localhost autoridad "$uso$local" 20200101000000Z 21200101000000Z
firmado caducado /CN=localhost autoridad "$uso$local" 20200101000000Z 20210101000000Z
firmado otro_nombre /CN=otro.ejemplo autoridad "${uso}subjectAltName=DNS:otro.ejemplo\n" 20200101000000Z 21200101000000Z
firmado de_desconocida /CN=localhost desconocida "$uso$local" 20200101000000Z 21200101000000Z
# Con una autoridad en medio, y la clave en RSA y a la antigua. El archivo lleva los dos certificados.
firmado intermedia "/CN=Pruebas de Nexo: intermedia" autoridad 'basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign\n' 20200101000000Z 21200101000000Z
openssl genrsa -traditional -out cadena.clave.pem 2048 2>/dev/null
firmado cadena /CN=localhost intermedia "$uso$local" 20200101000000Z 21200101000000Z
cat intermedia.pem >> cadena.pem
# Un servidor que se firma a sí mismo, con la clave de curva a la antigua.
openssl ecparam -name prime256v1 -genkey -out propio.clave.pem
openssl req -x509 -new -key propio.clave.pem -subj /CN=localhost -days 36500 -sha256 -addext "$(printf "$local")" -out propio.pem
rm -f autoridad.clave.pem desconocida.clave.pem intermedia.clave.pem intermedia.pem
rm -r "$t"
