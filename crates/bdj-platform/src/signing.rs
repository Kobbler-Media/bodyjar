//! JAR signature verification: `bdj_disc::signing` parses the `META-INF` files, and this judges
//! them.

use std::sync::Arc;

use bdj_disc::{
    base64_decode, parse_pkcs7, Error, JarFile, MemorySource, ParsedManifest, Result,
};
use sha2::{
    digest::{const_oid::ObjectIdentifier, FixedOutput, HashMarker, OutputSizeUser, Update},
    Digest,
};

/// The logger that reports a JAR's signature status when it is loaded.
pub const SIGNING_LOGGER: &str = "org.bodyjar.signing";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureStatus {
    /// The JAR has no signature files.
    Unsigned,
    /// Every signature verifies and at least one signer is trusted.
    Valid,
    /// Every signature verifies but no signer is trusted.
    UnknownSigner,
    /// A digest or a signature does not match.
    Tampered,
}

impl std::fmt::Display for SignatureStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SignatureStatus::Unsigned => "Unsigned",
            SignatureStatus::Valid => "Valid",
            SignatureStatus::UnknownSigner => "UnknownSigner",
            SignatureStatus::Tampered => "Tampered",
        })
    }
}

/// The certificates whose signatures count as trusted. Empty by default, so nothing is `Valid`
/// until the embedder supplies some.
#[derive(Debug, Clone, Default)]
pub struct TrustList {
    certs: Vec<Vec<u8>>,
}

impl TrustList {
    /// A list of DER-encoded certificates.
    pub fn from_certs(certs: Vec<Vec<u8>>) -> Self {
        Self { certs }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    /// Whether this exact DER-encoded certificate is on the list.
    pub fn contains(&self, der: &[u8]) -> bool {
        self.certs.iter().any(|c| c == der)
    }

    pub fn is_empty(&self) -> bool {
        self.certs.is_empty()
    }
}

const OID_RSA_ENCRYPTION: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];

const OID_MD5_WITH_RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x04];
const OID_SHA1_WITH_RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05];
const OID_SHA224_WITH_RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0e];
const OID_SHA256_WITH_RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
const OID_SHA384_WITH_RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c];
const OID_SHA512_WITH_RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d];

const OID_MD5: [u8; 8] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x05];
const OID_SHA1_BSAFE: [u8; 5] = [0x2b, 0x0e, 0x03, 0x02, 0x1a];
const OID_SHA1_PKCS1: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05];
const OID_SHA224: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x04];
const OID_SHA256: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_SHA384: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02];
const OID_SHA512: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];

/// A digest type that reports `$oid` as its own. `pkcs1v15_verify` puts that OID in the DigestInfo,
/// where the JDK's signer writes the digest algorithm's OID.
macro_rules! rsassa {
    ($name:ident, $inner:ty, $oid:expr) => {
        #[derive(Default, Clone)]
        struct $name {
            inner: $inner,
        }

        impl Update for $name {
            fn update(&mut self, data: &[u8]) {
                <$inner as Update>::update(&mut self.inner, data);
            }
        }

        impl OutputSizeUser for $name {
            type OutputSize = <$inner as OutputSizeUser>::OutputSize;
        }

        impl FixedOutput for $name {
            fn finalize_into(self, out: &mut sha2::digest::Output<Self>) {
                <$inner as FixedOutput>::finalize_into(self.inner, out);
            }
        }

        impl HashMarker for $name {}

        impl sha2::digest::const_oid::AssociatedOid for $name {
            const OID: ObjectIdentifier = ObjectIdentifier::new_unwrap($oid);
        }
    };
}

rsassa!(Md5WithRsa, md5::Md5, "1.2.840.113549.1.1.4");
rsassa!(Sha1WithRsa, sha1::Sha1, "1.3.14.3.2.26");
rsassa!(Sha224WithRsa, sha2::Sha224, "2.16.840.1.101.3.4.2.4");
rsassa!(Sha256WithRsa, sha2::Sha256, "2.16.840.1.101.3.4.2.1");
rsassa!(Sha384WithRsa, sha2::Sha384, "2.16.840.1.101.3.4.2.2");
rsassa!(Sha512WithRsa, sha2::Sha512, "2.16.840.1.101.3.4.2.3");

struct Family {
    /// The prefix of the `.SF` digest attributes, such as `SHA-256` in `SHA-256-Digest`.
    label: &'static str,
    digest_oids: &'static [&'static [u8]],
    /// The signature algorithm OID that must go with the digest.
    sig_oid: &'static [u8],
    digest: fn(&[u8]) -> Vec<u8>,
    verify: VerifyFn,
}

type VerifyFn =
    fn(&rsa::PublicKey, &[u8], &[u8]) -> std::result::Result<(), rsa::Error>;

fn verify_md5(k: &rsa::PublicKey, m: &[u8], s: &[u8]) -> std::result::Result<(), rsa::Error> {
    k.pkcs1v15_verify::<Md5WithRsa>(m, s)
}
fn verify_sha1(k: &rsa::PublicKey, m: &[u8], s: &[u8]) -> std::result::Result<(), rsa::Error> {
    k.pkcs1v15_verify::<Sha1WithRsa>(m, s)
}
fn verify_sha224(k: &rsa::PublicKey, m: &[u8], s: &[u8]) -> std::result::Result<(), rsa::Error> {
    k.pkcs1v15_verify::<Sha224WithRsa>(m, s)
}
fn verify_sha256(k: &rsa::PublicKey, m: &[u8], s: &[u8]) -> std::result::Result<(), rsa::Error> {
    k.pkcs1v15_verify::<Sha256WithRsa>(m, s)
}
fn verify_sha384(k: &rsa::PublicKey, m: &[u8], s: &[u8]) -> std::result::Result<(), rsa::Error> {
    k.pkcs1v15_verify::<Sha384WithRsa>(m, s)
}
fn verify_sha512(k: &rsa::PublicKey, m: &[u8], s: &[u8]) -> std::result::Result<(), rsa::Error> {
    k.pkcs1v15_verify::<Sha512WithRsa>(m, s)
}

fn digest_md5(data: &[u8]) -> Vec<u8> {
    <md5::Md5 as Digest>::digest(data).to_vec()
}
fn digest_sha1(data: &[u8]) -> Vec<u8> {
    <sha1::Sha1 as Digest>::digest(data).to_vec()
}
fn digest_sha224(data: &[u8]) -> Vec<u8> {
    <sha2::Sha224 as Digest>::digest(data).to_vec()
}
fn digest_sha256(data: &[u8]) -> Vec<u8> {
    <sha2::Sha256 as Digest>::digest(data).to_vec()
}
fn digest_sha384(data: &[u8]) -> Vec<u8> {
    <sha2::Sha384 as Digest>::digest(data).to_vec()
}
fn digest_sha512(data: &[u8]) -> Vec<u8> {
    <sha2::Sha512 as Digest>::digest(data).to_vec()
}

static FAMILIES: &[Family] = &[
    Family {
        label: "MD5",
        digest_oids: &[&OID_MD5],
        sig_oid: &OID_MD5_WITH_RSA,
        digest: digest_md5,
        verify: verify_md5,
    },
    Family {
        label: "SHA-1",
        digest_oids: &[&OID_SHA1_BSAFE, &OID_SHA1_PKCS1],
        sig_oid: &OID_SHA1_WITH_RSA,
        digest: digest_sha1,
        verify: verify_sha1,
    },
    Family {
        label: "SHA-224",
        digest_oids: &[&OID_SHA224],
        sig_oid: &OID_SHA224_WITH_RSA,
        digest: digest_sha224,
        verify: verify_sha224,
    },
    Family {
        label: "SHA-256",
        digest_oids: &[&OID_SHA256],
        sig_oid: &OID_SHA256_WITH_RSA,
        digest: digest_sha256,
        verify: verify_sha256,
    },
    Family {
        label: "SHA-384",
        digest_oids: &[&OID_SHA384],
        sig_oid: &OID_SHA384_WITH_RSA,
        digest: digest_sha384,
        verify: verify_sha384,
    },
    Family {
        label: "SHA-512",
        digest_oids: &[&OID_SHA512],
        sig_oid: &OID_SHA512_WITH_RSA,
        digest: digest_sha512,
        verify: verify_sha512,
    },
];

fn family_for_digest(oid: &[u8]) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.digest_oids.contains(&oid))
}

enum PairOutcome {
    Verified { trusted: bool },
    Tampered,
}

/// The signature covers the authenticated attributes encoded as a DER `SET OF`, not under the
/// implicit tag they are stored with.
fn der_set_of(inner: &[u8]) -> Vec<u8> {
    let n = inner.len();
    let mut out = Vec::with_capacity(n + 4);
    out.push(0x31);
    if n < 0x80 {
        out.push(n as u8);
    } else {
        let be = n.to_be_bytes();
        let start = be.iter().position(|&b| b != 0).unwrap_or(be.len() - 1);
        out.push(0x80 | (be.len() - start) as u8);
        out.extend_from_slice(&be[start..]);
    }
    out.extend_from_slice(inner);
    out
}

/// Checks one `.SF` file and its signature block. Malformed input is an `Err`; a mismatch is
/// `Tampered`.
fn verify_pair(
    sf_bytes: &[u8],
    block_bytes: &[u8],
    manifest_bytes: &[u8],
    manifest: &ParsedManifest,
    trust: &TrustList,
) -> Result<PairOutcome> {
    let sf = ParsedManifest::parse(sf_bytes)?;

    // The JDK skips `.SF` files of other versions; here they are an error.
    let version = sf
        .main()
        .attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("signature-version"))
        .map(|(_, v)| v.trim())
        .ok_or_else(|| Error::format(".SF without a Signature-Version attribute"))?;
    if !version.eq_ignore_ascii_case("1.0") {
        return Err(Error::format(format!(
            "unsupported Signature-Version {version:?}"
        )));
    }

    let block = parse_pkcs7(block_bytes)?;
    let Some(first) = block.signers.first() else {
        return Err(Error::format("PKCS#7 block without a SignerInfo"));
    };
    let family = family_for_digest(&first.digest_alg).ok_or_else(|| {
        Error::format(format!(
            "unsupported digest algorithm OID {:?}",
            first.digest_alg
        ))
    })?;
    // Signers with different digest algorithms are not supported.
    for signer in &block.signers {
        if family_for_digest(&signer.digest_alg).map(|f| f.label) != Some(family.label) {
            return Err(Error::format("signers disagree on the digest family"));
        }
        if signer.sig_alg.as_slice() != family.sig_oid {
            return Err(Error::format(format!(
                "{}-family block with signature OID {:?}",
                family.label, signer.sig_alg
            )));
        }
    }

    let manifest_key = format!("{}-Digest-Manifest", family.label);
    let main_key = format!("{}-Digest-Manifest-Main-Attributes", family.label);
    let entry_key = format!("{}-Digest", family.label);

    let sf_attr = |section: &bdj_disc::ManifestSection, key: &str| -> Result<Vec<u8>> {
        let value: String = section
            .attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.clone())
            .ok_or_else(|| {
                Error::format(format!(".SF section without a {key} attribute"))
            })?;
        base64_decode(value.as_bytes())
    };

    let whole = sf_attr(sf.main(), &manifest_key)?;
    if whole != (family.digest)(manifest_bytes) {
        return Ok(PairOutcome::Tampered);
    }

    let main = sf_attr(sf.main(), &main_key)?;
    if main != (family.digest)(&manifest_bytes[manifest.main().digest_range.clone()]) {
        return Ok(PairOutcome::Tampered);
    }

    // An entry the manifest lacks is an error here, not `Tampered`.
    for section in sf.sections.iter().skip(1) {
        let Some(name) = section.name.as_deref() else {
            return Err(Error::format(".SF section without a Name line"));
        };
        let m_section = manifest.section(name).ok_or_else(|| {
            Error::format(format!(".SF entry {name} missing from the manifest"))
        })?;
        let expected = sf_attr(section, &entry_key)?;
        if expected != (family.digest)(&manifest_bytes[m_section.digest_range.clone()]) {
            return Ok(PairOutcome::Tampered);
        }
    }

    let mut trusted = false;
    for signer in &block.signers {
        let cert = block
            .certificates
            .iter()
            .find(|c| c.serial == signer.serial)
            .ok_or_else(|| {
                Error::format(format!(
                    "SignerInfo without a certificate of serial {:?}",
                    signer.serial
                ))
            })?;
        if cert.spki_alg.as_slice() != OID_RSA_ENCRYPTION {
            return Err(Error::format("certificate public key is not RSA"));
        }
        let (Some(n), Some(e)) = (&cert.rsa_n, &cert.rsa_e) else {
            return Err(Error::format("RSA certificate without key components"));
        };
        let public = rsa::PublicKey::new(
            rsa::BoxedUint::from_be_slice_vartime(n),
            rsa::BoxedUint::from_be_slice_vartime(e),
        )
        .map_err(|e| Error::format(format!("certificate RSA key: {e}")))?;

        // Without authenticated attributes the signature covers the `.SF` file itself.
        let signed: Vec<u8> = match &signer.auth_attrs {
            Some(attrs) => der_set_of(attrs),
            None => sf_bytes.to_vec(),
        };
        if let Some(md) = &signer.message_digest {
            if md != &(family.digest)(sf_bytes) {
                return Ok(PairOutcome::Tampered);
            }
        }
        if (family.verify)(&public, &signed, &signer.signature).is_err() {
            return Ok(PairOutcome::Tampered);
        }
        if trust.contains(&cert.der) {
            trusted = true;
        }
    }

    Ok(PairOutcome::Verified { trusted })
}

/// The signature status of a JAR. Fails if its signature files are malformed.
pub fn verify_jar(jar_bytes: &[u8], trust: &TrustList) -> Result<SignatureStatus> {
    let jar = JarFile::open(Arc::new(MemorySource::new(jar_bytes.to_vec())))?;

    let sf_names: Vec<String> = jar
        .entries()
        .filter(|e| {
            let n = e.name.to_ascii_uppercase();
            n.starts_with("META-INF/") && n.ends_with(".SF")
        })
        .map(|e| e.name.clone())
        .collect();
    if sf_names.is_empty() {
        return Ok(SignatureStatus::Unsigned);
    }

    let manifest_bytes = jar.read("META-INF/MANIFEST.MF")?;
    let manifest = ParsedManifest::parse(&manifest_bytes)?;

    let mut any_verified = false;
    let mut any_trusted = false;
    for sf_name in &sf_names {
        let block_name = block_name_for(&jar, sf_name)?;
        let block_bytes = jar.read(&block_name)?;
        let sf_bytes = jar.read(sf_name)?;
        match verify_pair(&sf_bytes, &block_bytes, &manifest_bytes, &manifest, trust)? {
            PairOutcome::Tampered => return Ok(SignatureStatus::Tampered),
            PairOutcome::Verified { trusted } => {
                any_verified = true;
                any_trusted |= trusted;
            }
        }
    }

    if !any_verified {
        return Ok(SignatureStatus::Unsigned);
    }
    Ok(if any_trusted {
        SignatureStatus::Valid
    } else {
        SignatureStatus::UnknownSigner
    })
}

/// The signature block that belongs to a `.SF` file: the same name with another extension.
fn block_name_for(jar: &JarFile, sf_name: &str) -> Result<String> {
    let stem = &sf_name[..sf_name.len() - 3];
    for ext in ["RSA", "DSA", "EC"] {
        let candidate = format!("{stem}.{ext}");
        if jar.entries().any(|e| {
            e.name.len() == candidate.len()
                && e.name.eq_ignore_ascii_case(&candidate)
        }) {
            return Ok(candidate);
        }
    }
    Err(Error::format(format!(
        ".SF entry {sf_name} without a matching signature block"
    )))
}