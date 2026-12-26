//! `java/security/HostRandom`: the host's random numbers.

use bdj_vm::NativeRegistry;

use crate::io::byte_array;
use crate::raise::throw_new;

pub fn register(reg: &mut NativeRegistry) {
    reg.register("java/security/HostRandom", "fill", "([B)V", |args, ctx| {
        let array = byte_array(ctx, args, 0, "HostRandom.fill")?;
        let mut bytes = vec![0; ctx.machine().arr_len_of(array)?.try_into().unwrap_or(0)];
        if let Err(e) = getrandom::fill(&mut bytes) {
            return throw_new(ctx, "java/lang/InternalError", Some(&e.to_string()));
        }
        let words: Vec<i64> = bytes.iter().map(|&b| i64::from(b as i8)).collect();
        ctx.machine().set_prim_words(array, 0, &words)?;
        Ok(None)
    });
}
