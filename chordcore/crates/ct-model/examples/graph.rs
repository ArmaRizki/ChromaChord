//! Print the operator histogram of an ONNX graph.
//!
//! `cargo run --release -p ct-model --example graph -- ../assets/lv_chordia.onnx`
//!
//! The ONNX protobuf is parsed by hand: only enough of the wire format to walk
//! `ModelProto.graph.node` and `ModelProto.graph.initializer`, which is all the
//! M5 work needs. Adding `onnx` or `prost` for one diagnostic is not worth the
//! dependency, and neither is a Python toolchain.

use std::collections::BTreeMap;

fn varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut value: u64 = 0;
    let mut shift = 0;
    while *pos < buf.len() {
        let byte = buf[*pos];
        *pos += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
    None
}

fn skip(buf: &[u8], pos: &mut usize, wire: u8) -> Option<()> {
    match wire {
        0 => {
            varint(buf, pos)?;
        }
        1 => *pos += 8,
        2 => {
            let len = varint(buf, pos)? as usize;
            *pos += len;
        }
        5 => *pos += 4,
        _ => return None,
    }
    (*pos <= buf.len()).then_some(())
}

/// Walk one message, calling `field` with (number, wire type, payload).
fn walk<'a>(
    buf: &'a [u8],
    mut field: impl FnMut(u64, u8, &'a [u8]) -> Option<()>,
) -> Option<()> {
    let mut pos = 0;
    while pos < buf.len() {
        let key = match varint(buf, &mut pos) {
            Some(k) => k,
            None => {
                eprintln!("bad key at {pos} of {}", buf.len());
                return None;
            }
        };
        let number = key >> 3;
        let wire = (key & 7) as u8;
        if wire == 2 {
            let len = match varint(buf, &mut pos) {
                Some(l) => l as usize,
                None => {
                    eprintln!("bad length for field {number} at {pos}");
                    return None;
                }
            };
            let end = pos.checked_add(len)?;
            if end > buf.len() {
                eprintln!(
                    "field {number} at {pos} claims {len} bytes but only {} remain",
                    buf.len() - pos
                );
                return None;
            }
            let payload = &buf[pos..end];
            pos = end;
            if field(number, wire, payload).is_none() {
                eprintln!("field {number} (len {len}) rejected");
                return None;
            }
        } else {
            let start = pos;
            if skip(buf, &mut pos, wire).is_none() {
                eprintln!("bad skip for field {number} wire {wire} at {pos}");
                return None;
            }
            // Hand the raw bytes to the caller so a varint field can be read
            // without a second parser.
            let payload = &buf[start..pos];
            if field(number, wire, payload).is_none() {
                eprintln!("field {number} (wire {wire}) rejected");
                return None;
            }
        }
    }
    Some(())
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/lv_chordia.onnx".into());
    let bytes = std::fs::read(&path).expect("read model");
    println!("{}  {:.2} MB", path, bytes.len() as f64 / 1e6);

    let mut ops: BTreeMap<String, usize> = BTreeMap::new();
    let mut initializers: BTreeMap<String, (i32, u64, usize)> = BTreeMap::new();
    let mut nodes = 0usize;
    let mut domain = String::new();

    walk(&bytes, |number, _, payload| {
        // ModelProto.ir_version (1), producer_name (2), opset_import (8).
        if number == 7 {
            walk(payload, |graph_field, _, graph_payload| {
                match graph_field {
                    // GraphProto.node
                    1 => {
                        nodes += 1;
                        let mut op = String::new();
                        walk(graph_payload, |node_field, _, node_payload| {
                            if node_field == 4 {
                                op = String::from_utf8_lossy(node_payload).into_owned();
                            }
                            Some(())
                        })?;
                        *ops.entry(op).or_default() += 1;
                    }
                    // GraphProto.initializer
                    5 => {
                        let mut name = String::new();
                        let mut dtype = 0i32;
                        let mut elems: u64 = 1;
                        walk(graph_payload, |t, wire, p| {
                            match t {
                                8 => name = String::from_utf8_lossy(p).into_owned(),
                                2 => {
                                    if wire == 0 {
                                        dtype = varint(p, &mut 0)? as i32;
                                    }
                                }
                                1 => {
                                    if wire == 2 {
                                        // Packed int64 dims.
                                        let mut at = 0;
                                        while at < p.len() {
                                            elems = elems.saturating_mul(varint(p, &mut at)?);
                                        }
                                    } else if wire == 0 {
                                        elems = elems.saturating_mul(varint(p, &mut 0)?);
                                    }
                                }
                                _ => {}
                            }
                            Some(())
                        })?;
                        initializers.insert(name, (dtype, elems, graph_payload.len()));
                    }
                    _ => {}
                }
                Some(())
            })?;
        }
        // ModelProto.opset_import (8): domain + version.
        if number == 8 {
            walk(payload, |f, _, p| {
                if f == 1 {
                    domain = String::from_utf8_lossy(p).into_owned();
                }
                Some(())
            })?;
        }
        Some(())
    })
    .expect("model parses");

    println!("nodes: {nodes}   opset domain: {domain:?}");
    let mut total = 0usize;
    for (op, count) in &ops {
        println!("  {op:<24} {count}");
        total += count;
    }
    println!("sum: {total}");

    let names: Vec<&str> = ["Conv", "MatMul", "Gemm", "LSTM", "Softmax"]
        .into_iter()
        .filter(|n| ops.contains_key(*n))
        .collect();
    println!("heavy ops present: {names:?}");

    // Weight budget by dtype: 1 = float32, 2 = uint8, 3 = int8, 10 = float16.
    let mut by_dtype: BTreeMap<i32, (usize, u64)> = BTreeMap::new();
    for (dtype, elems, _) in initializers.values() {
        let slot = by_dtype.entry(*dtype).or_insert((0, 0));
        slot.0 += 1;
        slot.1 += *elems;
    }
    println!("initializers: {}", initializers.len());
    for (dtype, (count, elems)) in by_dtype {
        let name = match dtype {
            1 => "float32",
            2 => "uint8",
            3 => "int8",
            6 => "int32",
            7 => "int64",
            10 => "float16",
            11 => "float64",
            _ => "other",
        };
        println!("  {name:<8} tensors={count:<4} elements={elems}");
    }
}
