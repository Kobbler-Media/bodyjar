//! `java/security/HostDigest`: the hash functions behind MessageDigest.

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha224, Sha256, Sha384, Sha512};

use crate::io::{arg_string, byte_array, bytes_value, icce};

const HOST_DIGEST: &str = "java/security/HostDigest";

type Hash = fn(&[u8]) -> Vec<u8>;

/// The digest size in bytes and the function, by any of its JDK names.
fn named(algorithm: &str) -> Option<(i32, Hash)> {
    Some(match algorithm.to_ascii_uppercase().as_str() {
        "MD5" => (16, |m| Md5::digest(m).to_vec()),
        "SHA" | "SHA1" | "SHA-1" => (20, |m| Sha1::digest(m).to_vec()),
        "SHA-224" => (28, |m| Sha224::digest(m).to_vec()),
        "SHA-256" => (32, |m| Sha256::digest(m).to_vec()),
        "SHA-384" => (48, |m| Sha384::digest(m).to_vec()),
        "SHA-512" => (64, |m| Sha512::digest(m).to_vec()),
        _ => return None,
    })
}

pub fn register(reg: &mut NativeRegistry) {
    reg.register(HOST_DIGEST, "length", "(Ljava/lang/String;)I", |args, ctx| {
        let name = arg_string(ctx, args, 0, "HostDigest.length")?;
        Ok(Some(Value::Int(named(&name).map_or(0, |(length, _)| length))))
    });
    reg.register(HOST_DIGEST, "hash", "(Ljava/lang/String;[B)[B", hash);
}

fn hash(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = arg_string(ctx, args, 0, "HostDigest.hash")?;
    let array = byte_array(ctx, args, 1, "HostDigest.hash")?;
    let len = ctx.machine().arr_len_of(array)? as i32;
    let message = crate::io::bytes_of(ctx, array, 0, len)?;
    let (_, digest) = named(&name).ok_or_else(|| icce(format!("no digest named {name}")))?;
    bytes_value(ctx, &digest(&message)).map(Some)
}
