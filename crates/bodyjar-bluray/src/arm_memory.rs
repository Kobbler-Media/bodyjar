//! On 32-bit ARM the compiler copies and clears memory through `__aeabi_*` functions, and Rust
//! brings its own, which move a word at a time. These hand over to Android's tuned ones.

std::arch::global_asm!(
    ".syntax unified",
    ".thumb",
    ".macro function name",
    ".globl \\name",
    ".hidden \\name",
    ".type \\name, %function",
    ".thumb_func",
    "\\name:",
    ".endm",
    "function __aeabi_memcpy",
    "function __aeabi_memcpy4",
    "function __aeabi_memcpy8",
    "b memcpy",
    "function __aeabi_memmove",
    "function __aeabi_memmove4",
    "function __aeabi_memmove8",
    "b memmove",
    "function __aeabi_memclr",
    "function __aeabi_memclr4",
    "function __aeabi_memclr8",
    "mov r2, r1",
    "movs r1, #0",
    "b memset",
    ".purgem function",
);

#[cfg(test)]
mod tests {
    use std::hint::black_box;

    /// Through the compiler's own calls, at every small length and alignment.
    #[test]
    fn memory_is_copied_moved_and_cleared() {
        for start in 0..9 {
            for len in 0..70 {
                let from: Vec<u8> = (1..=100).collect();
                let mut to = [255u8; 100];
                to[start..start + black_box(len)].copy_from_slice(&from[..len]);
                assert_eq!(to[start..start + len], from[..len]);
                assert!(to[start + len..].iter().all(|&b| b == 255));
                to.copy_within(start..start + black_box(len), start + 3);
                assert_eq!(to[start + 3..start + 3 + len], from[..len]);
                to[start..start + black_box(len)].fill(0);
                assert!(to[start..start + len].iter().all(|&b| b == 0));
                assert!(to[90..].iter().all(|&b| b == 255));
            }
        }
    }
}
