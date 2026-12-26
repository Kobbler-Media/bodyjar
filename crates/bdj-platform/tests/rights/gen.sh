#!/bin/sh
# Rebuilds the signed test archives. Needs a JDK, openssl and python3. The keys are random and a signature
# carries the time, so every run makes different files: commit them together.
#
#   jars/valid.jar      signed with key 1, which the trust list has
#   jars/tampered.jar   valid.jar with one digest character in the manifest changed
#   jars/tampered2.jar  valid.jar with one byte of the signature changed
#   jars/unknown.jar    signed with key 2, which the trust list lacks
#   jars/unsigned.jar   no signature
#   jars/malformed.jar  valid.jar with a garbage .SF file
#   trust/key1.der      the certificate of key 1: the trust list
set -eu
cd "$(dirname "$0")"

rm -rf scratch
mkdir -p scratch jars trust

# 1. The applications.
sh ../compile.sh "$PWD"

# 2. The two key pairs, for tests only.
for n in 1 2; do
    openssl req -x509 -newkey rsa:2048 -keyout "scratch/key$n.pem" \
        -out "scratch/cert$n.pem" -days 3650 -nodes \
        -subj "/CN=bodyjar test key $n" 2>/dev/null
    openssl pkcs12 -export -in "scratch/cert$n.pem" -inkey "scratch/key$n.pem" \
        -out "scratch/ks$n.p12" -name "test-key-$n" -passout pass:testpass
done

# 3. The trust list.
openssl x509 -in scratch/cert1.pem -outform DER -out trust/key1.der

sign() { # sign <keystore> <alias> <out.jar>
    jarsigner -keystore "$1" -storetype PKCS12 -storepass testpass \
        -keypass testpass -sigalg SHA256withRSA -digestalg SHA-256 \
        "$3" "$2" >/dev/null 2>&1
}

# 4. The unsigned archive.
jar --create --file scratch/unsigned.jar -C classes rights

# 5. The valid archive.
jar --create --file scratch/to-sign.jar -C classes rights
sign scratch/ks1.p12 test-key-1 scratch/to-sign.jar
cp scratch/to-sign.jar jars/valid.jar

# 6. The archive with an unknown signer.
jar --create --file scratch/to-sign2.jar -C classes rights
sign scratch/ks2.p12 test-key-2 scratch/to-sign2.jar
cp scratch/to-sign2.jar jars/unknown.jar

# 7. The damaged archives. Other entries are only compressed again, so their digests still match.
python3 - <<'EOF'
import zipfile

def rewrite(src, dst, flip):
    """Rebuild `src` as `dst`, applying `flip(name, data) -> data`."""
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(
        dst, "w", zipfile.ZIP_DEFLATED
    ) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            zout.writestr(item, flip(item.filename, data))

# (a) another base64 character in the digest of a signed entry.
def flip_manifest_byte(name, data):
    if name != "META-INF/MANIFEST.MF":
        return data
    marker = b"SHA-256-Digest: "
    at = data.find(marker)
    assert at >= 0, "manifest without a SHA-256-Digest line"
    i = at + len(marker)
    old = data[i]
    new = ord("B") if old != ord("B") else ord("A")
    return data[:i] + bytes([new]) + data[i + 1 :]

# (b) one byte near the end, which is inside the encrypted digest.
def flip_block_byte(name, data):
    if name != "META-INF/TEST-KEY.RSA":
        return data
    i = len(data) - 8
    return data[:i] + bytes([data[i] ^ 0xFF]) + data[i + 1 :]

rewrite("jars/valid.jar", "scratch/tampered.jar", flip_manifest_byte)
rewrite("jars/valid.jar", "scratch/tampered2.jar", flip_block_byte)

# (c) a .SF file without a single "Key: Value" line.
def garbage_sf(name, data):
    if name != "META-INF/TEST-KEY.SF":
        return data
    return b"\x00\xff not a signature file \xfe\x01\r\n"

rewrite("jars/valid.jar", "scratch/malformed.jar", garbage_sf)
EOF
cp scratch/tampered.jar jars/tampered.jar
cp scratch/tampered2.jar jars/tampered2.jar
cp scratch/malformed.jar jars/malformed.jar
cp scratch/unsigned.jar jars/unsigned.jar

# 8. The certificate inside valid.jar must equal trust/key1.der. "openssl pkcs7 -print_certs"
#    encodes it again and may change bytes, so python reads the DER directly.
unzip -p jars/valid.jar META-INF/TEST-KEY.RSA > scratch/block.der
python3 - <<'EOF'
data = open("scratch/block.der", "rb").read()

def tlv(buf, off):
    """Return (tag, content_off, content_len) of the TLV at `off`."""
    tag = buf[off]
    i = off + 1
    lb = buf[i]
    i += 1
    if lb & 0x80:
        n = lb & 0x7F
        length = int.from_bytes(buf[i:i + n], "big")
        i += n
    else:
        length = lb
    return tag, i, length

# ContentInfo ::= SEQUENCE { OID, [0] EXPLICIT SignedData }
tag, c, _ = tlv(data, 0)
assert tag == 0x30, "block is not a SEQUENCE"
tag, oid_c, oid_l = tlv(data, c)
assert tag == 0x06, "ContentInfo has no OID"
tag, c, _ = tlv(data, oid_c + oid_l)
assert tag == 0xA0, "ContentInfo has no [0] wrapper"
# SignedData ::= SEQUENCE { version, digestAlgorithms, contentInfo,
#                           [0] attributes?, certificates?, ... }
tag, sd_c, sd_l = tlv(data, c)
assert tag == 0x30, "no SignedData SEQUENCE"
off, end = sd_c, sd_c + sd_l
while off < end:
    tag, cc, ll = tlv(data, off)
    if tag == 0xA0:
        # the certificates container: the first child is the first cert.
        t2, cc2, ll2 = tlv(data, cc)
        assert t2 == 0x30, "first certificate is not a SEQUENCE"
        open("scratch/cert-from-block.der", "wb").write(data[cc:cc2 + ll2])
        break
    off = cc + ll
else:
    raise SystemExit("no certificates container in the block")
EOF
cmp scratch/cert-from-block.der trust/key1.der

rm -rf scratch
echo "generated:"
ls -l jars trust
sha256sum jars/*.jar trust/key1.der