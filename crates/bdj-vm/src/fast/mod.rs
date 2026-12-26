//! The fast tier: methods translated once into register operations and run by a
//! single loop over a contiguous register stack.
//!
//! | module | role |
//! |---|---|
//! | `flow` | types every local and operand; decides which methods qualify |
//! | `lower` | stack bytecode to register ops, reference maps, step accounting |
//! | `op` | the instruction format |
//! | `body` | translated methods, frames, inline-cache storage |
//! | `exec` | the dispatch loop |
//! | `resolve` | first-execution resolution that rewrites ops in place |
//! | `call` | calls that leave the loop: natives, monitors, the checked tier |
//! | `reentry` | natives calling methods by name |
//! | `unwind` | exception dispatch and collection roots |
//!
//! Methods that do not qualify run on the checked interpreter in
//! [`crate::interp`], which also defines the fault every instruction must raise.
//!
//! # What the unsafe code relies on
//!
//! - Types. `flow` proves that each register an op reads holds a value of the
//!   op's type, so registers are untyped words and references are plain heap
//!   addresses.
//! - Liveness. Objects never move and every register the reference maps list is
//!   a root, so an address in a live register always names a live object.
//! - Exclusion. The loop runs inside a [`crate::mem::MemoryCore::hold`]: no
//!   other thread touches the heap except at the points that suspend the hold
//!   (polls, monitor waits, blocking natives).
//! - Classes. An op touches a field or element only after comparing the
//!   object's class id with the one its offset was resolved for. Address 0 reads
//!   class id 0, which never matches, so null takes the slow path.

mod body;
mod call;
mod exec;
mod flow;
mod lower;
mod op;
mod reentry;
mod resolve;
mod unwind;

pub(crate) use body::FastState;
pub(crate) use flow::Kind;
pub(crate) use lower::Translation;
