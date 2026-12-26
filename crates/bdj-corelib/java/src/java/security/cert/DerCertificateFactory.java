package java.security.cert;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.security.Der;
import java.util.ArrayList;
import java.util.Collection;

/** X.509 certificates in DER, alone or in a PKCS #7 signature block, plain or as PEM text. */
final class DerCertificateFactory extends CertificateFactorySpi {
    private static final String SIGNED_DATA = "1.2.840.113549.1.7.2";
    private static final String BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    public Certificate engineGenerateCertificate(InputStream in) throws CertificateException {
        try {
            byte[] encoded = read(in);
            if (encoded == null) {
                throw new CertificateException("Could not parse certificate: Empty input");
            }
            return new DerCertificate(encoded);
        } catch (CertificateParsingException e) {
            throw new CertificateException("Could not parse certificate", e);
        } catch (IOException e) {
            throw new CertificateException("Could not parse certificate: " + e, e);
        }
    }

    public Collection engineGenerateCertificates(InputStream in) throws CertificateException {
        ArrayList found = new ArrayList();
        try {
            for (byte[] encoded = read(in); encoded != null; encoded = read(in)) {
                Der value = Der.of(encoded);
                if (value.nextTag() == Der.OID) {
                    addSigners(value, found);
                } else {
                    found.add(new DerCertificate(encoded));
                }
            }
        } catch (IOException e) {
            throw new CertificateException("Could not parse certificate: " + e, e);
        }
        return found;
    }

    private static void addSigners(Der info, ArrayList out) throws IOException, CertificateException {
        if (!info.next().oid().equals(SIGNED_DATA)) {
            throw new IOException("not PKCS #7 signed data");
        }
        Der signed = info.next(0xa0).next(Der.SEQUENCE);
        signed.next(Der.INTEGER);
        signed.next(Der.SET);
        signed.next(Der.SEQUENCE);
        if (signed.nextTag() == 0xa0) {
            for (Der certificates = signed.next(); certificates.more();) {
                out.add(new DerCertificate(certificates.next().encoded()));
            }
        }
    }

    public CRL engineGenerateCRL(InputStream in) throws CRLException {
        throw new CRLException("revocation lists are not supported");
    }

    public Collection engineGenerateCRLs(InputStream in) throws CRLException {
        throw new CRLException("revocation lists are not supported");
    }

    /** The next DER value, leaving the stream right after it; null at the end. */
    private static byte[] read(InputStream in) throws IOException {
        int c = in.read();
        while (c == ' ' || c == '\r' || c == '\n' || c == '\t') {
            c = in.read();
        }
        if (c < 0) {
            return null;
        }
        return c == Der.SEQUENCE ? readDer(in) : readPem(in, c);
    }

    private static int required(InputStream in) throws IOException {
        int c = in.read();
        if (c < 0) {
            throw new IOException("input ends early");
        }
        return c;
    }

    private static byte[] readDer(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int length = required(in);
        out.write(Der.SEQUENCE);
        out.write(length);
        if (length > 127) {
            int count = length & 127;
            if (count == 0 || count > 3) {
                throw new IOException("unsupported DER length");
            }
            length = 0;
            while (count-- > 0) {
                int b = required(in);
                out.write(b);
                length = length << 8 | b;
            }
        }
        byte[] block = new byte[Math.min(length, 4096)];
        while (length > 0) {
            int n = in.read(block, 0, Math.min(length, block.length));
            if (n <= 0) {
                throw new IOException("input ends early");
            }
            out.write(block, 0, n);
            length -= n;
        }
        return out.toByteArray();
    }

    /** Decodes from after the BEGIN line to the END line; {@code first} was read already. */
    private static byte[] readPem(InputStream in, int first) throws IOException {
        String line = readLine(in, (char) first);
        while (line != null && !line.startsWith("-----BEGIN")) {
            line = readLine(in, (char) required(in));
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int pending = 0;
        int bits = 0;
        for (line = readLine(in, (char) required(in)); !line.startsWith("-----END");
                line = readLine(in, (char) required(in))) {
            for (int i = 0; i < line.length(); i++) {
                int digit = BASE64.indexOf(line.charAt(i));
                if (digit >= 0) {
                    pending = pending << 6 | digit;
                    bits += 6;
                }
                if (bits >= 8) {
                    bits -= 8;
                    out.write(pending >> bits);
                }
            }
        }
        return out.toByteArray();
    }

    private static String readLine(InputStream in, char first) throws IOException {
        StringBuffer line = new StringBuffer();
        for (int c = first; c >= 0 && c != '\n'; c = in.read()) {
            if (c != '\r') {
                line.append((char) c);
            }
        }
        return line.toString();
    }
}
