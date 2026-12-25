//! Dump a `.pd2` file: header + the start of the decoded record stream.
use pd2::{Pd2File, Value};

fn main() {
    let path = match std::env::args().nth(1) {
        Some(p) => p,
        None => {
            eprintln!("usage: pd2dump <file.pd2> [max_records]");
            std::process::exit(2);
        }
    };
    let max = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(40usize);

    let f = match Pd2File::open(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    println!("file      : {path}");
    println!("version   : {}", f.version);
    println!("date      : {}", f.date);
    println!("document  : {}", f.document_name);
    println!("product   : {}", f.product_name);
    println!("encrypted : {}", f.encrypted);
    println!("payload   : {} bytes", f.payload.len());
    if let Some(s) = pd2::model::Summary::parse(&f) {
        println!("--- summary ---");
        println!("layers={} parts(layer0)={} graffiti={}", s.layer_count, s.parts_in_layer0, s.graffiti_count);
        println!("doc={:?} product={:?} comment={:?}", s.document_name, s.product_name, s.canvas_comment);
        println!("parts_count={} size_count={} master_size={}", s.parts_count, s.size_count, s.master_size);
    }
    println!("--- records ---");

    let mut r = f.records();
    let mut n = 0usize;
    while !r.at_end() && n < max {
        match r.read() {
            Ok(v) => {
                let (maj, min) = r.last_ver;
                println!("[{:>4}] @{:>7}  v{maj}.{min:02}  {}", n, r.pos(), describe(&v));
                n += 1;
            }
            Err(e) => {
                println!("[{:>4}] @{:>7}  <stop: {e}>", n, r.pos());
                break;
            }
        }
    }
    println!("--- stopped after {n} records, {} payload bytes left ---", r.remaining());
}

fn describe(v: &Value) -> String {
    match v {
        Value::Bytes(b) => format!("Bytes[{}] {}", b.len(), preview(b)),
        Value::Str(s) => format!("Str {s:?}"),
        Value::Chars(s) => format!("Chars {s:?}"),
        Value::Int(i) => format!("Int {i}"),
        Value::Short(i) => format!("Short {i}"),
        Value::UShort(i) => format!("UShort {i}"),
        Value::Double(d) => format!("Double {d}"),
        Value::Bool(b) => format!("Bool {b}"),
        Value::Guid(g) => format!("Guid {}", hex(g)),
        other => format!("{other:?}"),
    }
}

fn preview(b: &[u8]) -> String {
    // show as UTF-16 if it looks texty, else hex head
    let txt: String = b.chunks(2).take(24).filter(|c| c.len() == 2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .map(|u| if (0x20..0x7f).contains(&u) { u as u8 as char } else { '·' })
        .collect();
    format!("\"{txt}\"")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
