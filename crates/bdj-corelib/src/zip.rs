//! The natives behind `java.util.zip`: the checksums and the deflate codec.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

use crate::io::{arg_int, byte_array, bytes_of, icce};
use crate::raise::throw_new;

const CRC32: &str = "java/util/zip/CRC32";
const ADLER32: &str = "java/util/zip/Adler32";
const INFLATER: &str = "java/util/zip/Inflater";
const DEFLATER: &str = "java/util/zip/Deflater";

type Outcome = Result<Option<Value>, JavaFault>;

/// The open coders of one kind in one machine; the Java object holds a key.
struct Table<T> {
    next: i64,
    open: HashMap<i64, T>,
}

type Shared<T> = Arc<Mutex<Table<T>>>;

fn add<T>(table: &Shared<T>, coder: T) -> Outcome {
    let mut table = lock(table);
    table.next += 1;
    let handle = table.next;
    table.open.insert(handle, coder);
    Ok(Some(Value::Long(handle)))
}

/// A table whose coders `class.close` drops.
fn table<T: Send + 'static>(reg: &mut NativeRegistry, class: &'static str) -> Shared<T> {
    let shared = Arc::new(Mutex::new(Table { next: 0, open: HashMap::new() }));
    let table = Arc::clone(&shared);
    reg.register(class, "close", "(J)V", move |args, _| {
        lock(&table).open.remove(&handle_arg(args)?);
        Ok(None)
    });
    shared
}

pub fn register(reg: &mut NativeRegistry) {
    reg.register(CRC32, "update", "(I[BII)I", |args, ctx| {
        checksum(args, ctx, |crc, bytes| {
            let mut hasher = crc32fast::Hasher::new_with_initial(crc);
            hasher.update(bytes);
            hasher.finalize()
        })
    });
    reg.register(ADLER32, "update", "(I[BII)I", |args, ctx| checksum(args, ctx, adler));
    register_coders(reg);
}

fn register_coders(reg: &mut NativeRegistry) {
    let decoders = table::<Decompress>(reg, INFLATER);
    let opened = Arc::clone(&decoders);
    reg.register(INFLATER, "open", "(Z)J", move |args, _| {
        add(&opened, Decompress::new(arg_int(args, 0, "Inflater.open")? == 0))
    });
    reg.register(INFLATER, "inflate", "(J[BII[BII[I)I", move |args, ctx| {
        code(args, ctx, args.get(7), Side::Output, |input, out| {
            let mut table = lock(&decoders);
            let decoder = open_coder(&mut table, args)?;
            let before = (decoder.total_in(), decoder.total_out());
            let status = decoder.decompress(input, out, FlushDecompress::None).map_err(|e| e.to_string());
            Ok((status, decoder.total_in() - before.0, decoder.total_out() - before.1))
        })
    });

    let encoders = table::<Compress>(reg, DEFLATER);
    let opened = Arc::clone(&encoders);
    reg.register(DEFLATER, "open", "(IZ)J", move |args, _| {
        let level = u32::try_from(arg_int(args, 0, "Deflater.open")?).map_or(Compression::default(), Compression::new);
        add(&opened, Compress::new(level, arg_int(args, 1, "Deflater.open")? == 0))
    });
    reg.register(DEFLATER, "deflate", "(J[BII[BIIZ[I)I", move |args, ctx| {
        let flush = if arg_int(args, 7, "Deflater.deflate")? != 0 { FlushCompress::Finish } else { FlushCompress::None };
        code(args, ctx, args.get(8), Side::Input, |input, out| {
            let mut table = lock(&encoders);
            let encoder = open_coder(&mut table, args)?;
            let before = (encoder.total_in(), encoder.total_out());
            let status = encoder.compress(input, out, flush).map_err(|e| e.to_string());
            Ok((status, encoder.total_in() - before.0, encoder.total_out() - before.1))
        })
    });
}

fn open_coder<'t, T>(table: &'t mut Table<T>, args: &[Value]) -> Result<&'t mut T, JavaFault> {
    let handle = handle_arg(args)?;
    table.open.get_mut(&handle).ok_or_else(|| icce(format!("no coder {handle}")))
}

fn lock<T>(table: &Mutex<Table<T>>) -> MutexGuard<'_, Table<T>> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

fn handle_arg(args: &[Value]) -> Result<i64, JavaFault> {
    match args.first() {
        Some(Value::Long(handle)) => Ok(*handle),
        other => Err(icce(format!("Inflater: expected a handle, got {other:?}"))),
    }
}

fn checksum(args: &[Value], ctx: &mut NativeCtx<'_>, update: fn(u32, &[u8]) -> u32) -> Outcome {
    const WHAT: &str = "Checksum.update";
    let sum = arg_int(args, 0, WHAT)? as u32;
    let array = byte_array(ctx, args, 1, WHAT)?;
    let bytes = bytes_of(ctx, array, arg_int(args, 2, WHAT)?, arg_int(args, 3, WHAT)?)?;
    Ok(Some(Value::Int(update(sum, &bytes) as i32)))
}

fn adler(sum: u32, bytes: &[u8]) -> u32 {
    const MODULUS: u32 = 65521;
    let (mut low, mut high) = (sum & 0xFFFF, sum >> 16);
    // As many as cannot overflow before the remainder is taken.
    for chunk in bytes.chunks(5552) {
        for &b in chunk {
            low += u32::from(b);
            high += low;
        }
        low %= MODULUS;
        high %= MODULUS;
    }
    high << 16 | low
}

/// Which side of a coder its checksum is of.
enum Side {
    Input,
    Output,
}

/// What a coder said, the bytes it took and the bytes it gave.
type Step = Result<(Result<Status, String>, u64, u64), JavaFault>;

/// Run a coder's `(handle, in, inOff, inLen, out, off, len, .., progress)`.
fn code(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    progress: Option<&Value>,
    summed: Side,
    step: impl FnOnce(&[u8], &mut [u8]) -> Step,
) -> Outcome {
    const WHAT: &str = "deflate";
    let input = byte_array(ctx, args, 1, WHAT)?;
    let input = bytes_of(ctx, input, arg_int(args, 2, WHAT)?, arg_int(args, 3, WHAT)?)?;
    let out = byte_array(ctx, args, 4, WHAT)?;
    let (off, len) = (arg_int(args, 5, WHAT)?, arg_int(args, 6, WHAT)?);
    let Some(Value::Ref(progress)) = progress.cloned() else {
        return Err(icce(format!("{WHAT}: no progress array")));
    };
    let mut produced = vec![0u8; usize::try_from(len).unwrap_or(0)];
    let (status, consumed, count) = step(&input, &mut produced)?;
    let ended = match status {
        Ok(status) => status == Status::StreamEnd,
        Err(message) => return throw_new(ctx, "java/util/zip/DataFormatException", Some(&message)),
    };
    let produced = &produced[..count as usize];
    let machine = ctx.machine();
    let sum = machine.prim_words(progress, 2, 1)?[0] as u32;
    let sum = match summed {
        Side::Input => adler(sum, &input[..consumed as usize]),
        Side::Output => adler(sum, produced),
    };
    let words: Vec<i64> = produced.iter().map(|&b| i64::from(b as i8)).collect();
    machine.set_prim_words(out, off, &words)?;
    machine.set_prim_words(progress, 0, &[consumed as i64, i64::from(ended), i64::from(sum as i32)])?;
    Ok(Some(Value::Int(count as i32)))
}
