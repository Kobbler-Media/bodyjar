//! Parses the PKCS#7 blocks of JAR signatures. Manifests and `.SF` files are in [`crate::manifest`].
//!
//! This is structure only. Digests, RSA checks and trust decisions are in `bdj-platform`.

use der::{
    asn1::ObjectIdentifier, Decode, ErrorKind, Header, Reader as _, SliceReader, Tag, TagNumber,
};

use crate::{Error, Result};

const OID_SIGNED_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2");
const OID_RSA_ENCRYPTION: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
const OID_MESSAGE_DIGEST: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.4");

/// One certificate from the PKCS#7 block, reduced to what verification needs.
#[derive(Debug, Clone)]
pub struct ParsedCertificate {
    /// The full DER encoding. The trust list matches certificates by these bytes.
    pub der: Vec<u8>,
    /// The serial number without leading zero bytes, to match against [`ParsedSigner::serial`].
    pub serial: Vec<u8>,
    /// Content bytes of the public key algorithm OID.
    pub spki_alg: Vec<u8>,
    /// The RSA modulus without leading zero bytes.
    pub rsa_n: Option<Vec<u8>>,
    /// The RSA public exponent without leading zero bytes.
    pub rsa_e: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct ParsedSigner {
    /// Content bytes of the digest algorithm OID.
    pub digest_alg: Vec<u8>,
    /// The contents of the `authenticatedAttributes` `[0]` wrapper. The signature covers them
    /// re-encoded as a DER `SET OF`, not with the `[0]` tag.
    pub auth_attrs: Option<Vec<u8>>,
    pub message_digest: Option<Vec<u8>>,
    /// Content bytes of the signature algorithm OID.
    pub sig_alg: Vec<u8>,
    pub signature: Vec<u8>,
    /// The serial number of the signer's certificate, without leading zero bytes.
    pub serial: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ParsedPkcs7 {
    /// The embedded content. `None` for a detached signature, which signs the `.SF` file's bytes.
    pub encap_content: Option<Vec<u8>>,
    /// In stored order.
    pub certificates: Vec<ParsedCertificate>,
    /// In stored order.
    pub signers: Vec<ParsedSigner>,
}

/// Parses a PKCS#7 signature block. Fails unless every certificate holds an RSA public key.
pub fn parse_pkcs7(bytes: &[u8]) -> Result<ParsedPkcs7> {
    pkcs7(bytes).map_err(|e| Error::format(format!("PKCS#7 block: {e}")))
}

fn pkcs7(bytes: &[u8]) -> der::Result<ParsedPkcs7> {
    let mut top = SliceReader::new(bytes)?;

    // ContentInfo ::= SEQUENCE { contentType OID, content [0] EXPLICIT ANY }
    let parsed = enter(&mut top, Tag::Sequence, |r| {
        let content_type = read_oid(r)?;
        if content_type.as_slice() != OID_SIGNED_DATA.as_bytes() {
            return Err(r.error(ErrorKind::Value {
                tag: Tag::ObjectIdentifier,
            }));
        }
        let header = Header::decode(r)?;
        header.tag().assert_eq(context_tag(0))?;
        r.read_nested(header.length(), |nested| {
            enter(nested, Tag::Sequence, signed_data)
        })
    })?;
    top.finish()?;

    Ok(ParsedPkcs7 {
        encap_content: parsed.0,
        certificates: parsed.1,
        signers: parsed.2,
    })
}

/// Embedded content, certificates and signers.
type SignedDataOut = (
    Option<Vec<u8>>,
    Vec<ParsedCertificate>,
    Vec<ParsedSigner>,
);

/// The fields come in the order of RFC 2315 section 9.1.
fn signed_data(sd: &mut SliceReader) -> der::Result<SignedDataOut> {
    let mut out: SignedDataOut = (None, Vec::new(), Vec::new());

    // version
    skip(sd)?;

    // digestAlgorithms
    let header = Header::decode(sd)?;
    header.tag().assert_eq(Tag::Set)?;
    sd.read_nested(header.length(), |da| -> der::Result<()> {
        while !da.is_finished() {
            skip(da)?;
        }
        Ok(())
    })?;

    // encapContentInfo SEQUENCE { contentType OID, content [0] OPTIONAL }
    let header = Header::decode(sd)?;
    header.tag().assert_eq(Tag::Sequence)?;
    sd.read_nested(header.length(), |eci| -> der::Result<()> {
        let _content_oid = read_oid(eci)?;
        if let Ok(peeked) = Header::peek(eci) {
            if peeked.tag() == context_tag(0) {
                let header = Header::decode(eci)?;
                out.0 = Some(eci.read_slice(header.length())?.to_vec());
            }
        }
        Ok(())
    })?;

    // certificates [0] IMPLICIT OPTIONAL: the certificates follow each other without a SET header.
    if let Ok(peeked) = Header::peek(sd) {
        if peeked.tag() == context_tag(0) {
            let header = Header::decode(sd)?;
            let inner = sd.read_slice(header.length())?.to_vec();
            let mut cr = SliceReader::new(&inner)?;
            while !cr.is_finished() {
                let der = cr.tlv_bytes()?.to_vec();
                out.1.push(parse_certificate(&der)?);
            }
        }
    }

    // signerInfos
    let header = Header::decode(sd)?;
    header.tag().assert_eq(Tag::Set)?;
    sd.read_nested(header.length(), |si| -> der::Result<()> {
        while !si.is_finished() {
            let der = si.tlv_bytes()?.to_vec();
            out.2.push(parse_signer_info(&der)?);
        }
        Ok(())
    })?;

    Ok(out)
}

/// Runs `f` on the contents of a constructed value with the tag `expect`.
fn enter<'r, T, F>(r: &mut SliceReader<'r>, expect: Tag, f: F) -> der::Result<T>
where
    F: FnOnce(&mut SliceReader<'r>) -> der::Result<T>,
{
    let header = Header::decode(r)?;
    header.tag().assert_eq(expect)?;
    r.read_nested(header.length(), f)
}

fn skip(r: &mut SliceReader) -> der::Result<()> {
    r.tlv_bytes()?;
    Ok(())
}

fn read_oid(r: &mut SliceReader) -> der::Result<Vec<u8>> {
    let header = Header::decode(r)?;
    header.tag().assert_eq(Tag::ObjectIdentifier)?;
    Ok(r.read_slice(header.length())?.to_vec())
}

fn read_integer(r: &mut SliceReader) -> der::Result<Vec<u8>> {
    let header = Header::decode(r)?;
    header.tag().assert_eq(Tag::Integer)?;
    Ok(r.read_slice(header.length())?.to_vec())
}

fn context_tag(n: u32) -> Tag {
    Tag::ContextSpecific {
        constructed: true,
        number: TagNumber(n),
    }
}

/// Strips the leading zeros that DER adds to keep an INTEGER positive.
fn normalise_int(bytes: &[u8]) -> Vec<u8> {
    let start = bytes
        .iter()
        .position(|&b| b != 0)
        .unwrap_or(bytes.len().saturating_sub(1));
    bytes[start..].to_vec()
}

fn parse_certificate(der_bytes: &[u8]) -> der::Result<ParsedCertificate> {
    let mut r = SliceReader::new(der_bytes)?;
    let mut serial = Vec::new();
    let mut spki_alg = Vec::new();
    let mut rsa_n = None;
    let mut rsa_e = None;

    enter(&mut r, Tag::Sequence, |cert| {
        enter(cert, Tag::Sequence, |tbs| {
            // version [0], optional
            if let Ok(peeked) = Header::peek(tbs) {
                if peeked.tag() == context_tag(0) {
                    skip(tbs)?;
                }
            }
            serial = normalise_int(&read_integer(tbs)?);
            // signature algorithm, issuer, validity, subject
            skip(tbs)?;
            skip(tbs)?;
            skip(tbs)?;
            skip(tbs)?;
            // subjectPublicKeyInfo SEQUENCE { AlgorithmIdentifier, BIT STRING }
            enter(tbs, Tag::Sequence, |spki| {
                enter(spki, Tag::Sequence, |alg| {
                    spki_alg = read_oid(alg)?;
                    if !alg.is_finished() {
                        skip(alg)?;
                    }
                    Ok(())
                })?;
                if spki_alg.as_slice() != OID_RSA_ENCRYPTION.as_bytes() {
                    return skip(spki);
                }
                // The first byte of a BIT STRING counts its unused bits; the RSAPublicKey DER
                // follows.
                let header = Header::decode(spki)?;
                header.tag().assert_eq(Tag::BitString)?;
                let bits = spki.read_slice(header.length())?;
                let (unused, inner) = bits
                    .split_first()
                    .ok_or_else(|| spki.error(ErrorKind::Value { tag: Tag::BitString }))?;
                if *unused != 0 {
                    return Err(spki.error(ErrorKind::Value {
                        tag: Tag::BitString,
                    }));
                }
                let mut kr = SliceReader::new(inner)?;
                let (n, e) = enter(&mut kr, Tag::Sequence, |key| {
                    let n = read_integer(key)?;
                    let e = read_integer(key)?;
                    Ok((n, e))
                })?;
                kr.finish()?;
                rsa_n = Some(normalise_int(&n));
                rsa_e = Some(normalise_int(&e));
                Ok(())
            })?;
            // Extensions and other optional fields.
            while !tbs.is_finished() {
                skip(tbs)?;
            }
            Ok(())
        })?;
        // signatureAlgorithm and signatureValue.
        while !cert.is_finished() {
            skip(cert)?;
        }
        Ok(())
    })?;
    r.clone().finish()?;

    Ok(ParsedCertificate {
        der: der_bytes.to_vec(),
        serial,
        spki_alg,
        rsa_n,
        rsa_e,
    })
}

fn parse_signer_info(der_bytes: &[u8]) -> der::Result<ParsedSigner> {
    let mut r = SliceReader::new(der_bytes)?;
    let mut out = ParsedSigner {
        digest_alg: Vec::new(),
        auth_attrs: None,
        message_digest: None,
        sig_alg: Vec::new(),
        signature: Vec::new(),
        serial: Vec::new(),
    };
    let inner = &mut out;

    enter(&mut r, Tag::Sequence, |si| {
        // version
        skip(si)?;
        // issuerAndSerialNumber SEQUENCE { issuer Name, serial INTEGER }
        enter(si, Tag::Sequence, |ias| {
            skip(ias)?; // issuer
            inner.serial = normalise_int(&read_integer(ias)?);
            Ok(())
        })?;
        // digestAlgorithm SEQUENCE { OID, parameters OPTIONAL }
        enter(si, Tag::Sequence, |da| {
            inner.digest_alg = read_oid(da)?;
            if !da.is_finished() {
                skip(da)?;
            }
            Ok(())
        })?;
        // authenticatedAttributes [0] IMPLICIT OPTIONAL
        if let Ok(peeked) = Header::peek(si) {
            if peeked.tag() == context_tag(0) {
                let header = Header::decode(si)?;
                let authed = si.read_slice(header.length())?.to_vec();
                inner.auth_attrs = Some(authed.clone());
                let mut ar = SliceReader::new(&authed)?;
                while !ar.is_finished() {
                    // Attribute ::= SEQUENCE { type OID, values SET OF }
                    enter(&mut ar, Tag::Sequence, |attr| {
                        let oid = read_oid(attr)?;
                        if oid.as_slice() == OID_MESSAGE_DIGEST.as_bytes() {
                            enter(attr, Tag::Set, |set| {
                                let header = Header::decode(set)?;
                                header.tag().assert_eq(Tag::OctetString)?;
                                inner.message_digest =
                                    Some(set.read_slice(header.length())?.to_vec());
                                Ok(())
                            })?;
                        } else {
                            skip(attr)?;
                        }
                        Ok(())
                    })?;
                }
            }
        }
        // digestEncryptionAlgorithm SEQUENCE { OID, parameters OPTIONAL }
        enter(si, Tag::Sequence, |da| {
            inner.sig_alg = read_oid(da)?;
            if !da.is_finished() {
                skip(da)?;
            }
            Ok(())
        })?;
        // encryptedDigest OCTET STRING
        let header = Header::decode(si)?;
        header.tag().assert_eq(Tag::OctetString)?;
        inner.signature = si.read_slice(header.length())?.to_vec();
        Ok(())
    })?;
    r.clone().finish()?;

    Ok(out)
}

/// Decodes base64 like Java's MIME decoder, skipping every byte outside the alphabet and dropping
/// an incomplete last group. Fails when no byte is in the alphabet.
pub fn base64_decode(input: &[u8]) -> Result<Vec<u8>> {
    let mut table = [0xFFu8; 256];
    for (i, b) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[*b as usize] = i as u8;
    }

    let mut out = Vec::with_capacity(input.len() / 4 * 3 + 3);
    let mut acc: u32 = 0;
    let mut nbits: u32 = 0;
    let mut seen = 0usize;
    for &byte in input {
        let value = table[byte as usize];
        if value == 0xFF {
            continue;
        }
        seen += 1;
        acc = (acc << 6) | u32::from(value);
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
            acc &= (1 << nbits) - 1;
        }
    }
    if seen == 0 {
        return Err(Error::format("base64: no alphabet characters"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_known_vectors_and_mime_leniency() {
        assert_eq!(base64_decode(b"MAs=").unwrap(), vec![0x30, 0x0B]);
        assert_eq!(base64_decode(b"MQ==").unwrap(), vec![0x31]);
        assert_eq!(base64_decode(b"MDE=").unwrap(), vec![0x30, 0x31]);
        assert_eq!(base64_decode(b"MA s\n=").unwrap(), vec![0x30, 0x0B]);
        assert_eq!(base64_decode(b"\r\nMAs=\r\n").unwrap(), vec![0x30, 0x0B]);
        assert!(base64_decode(b"").is_err());
        assert!(base64_decode(b"!!!").is_err());
    }

    #[test]
    fn a_chain_may_hold_certificates_without_an_rsa_key() {
        let block = parse_pkcs7(include_bytes!("../tests/fixtures/ec_and_rsa.p7b")).unwrap();
        let keys: Vec<_> = block.certificates.iter().map(|c| (c.rsa_n.is_some(), c.rsa_e.is_some())).collect();
        assert_eq!(keys, [(false, false), (true, true)]);
    }

    #[test]
    fn pkcs7_garbage_is_a_clean_err() {
        assert!(parse_pkcs7(b"").is_err());
        assert!(parse_pkcs7(&[0x30, 0x00]).is_err()); // empty SEQUENCE
        assert!(parse_pkcs7(b"\x30\x80\x00\x00").is_err());
        let mut garbage = vec![0x30, 0x0A];
        garbage.extend_from_slice(&[0xAB; 10]);
        assert!(parse_pkcs7(&garbage).is_err());
    }
}