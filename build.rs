//! Puts the Rusty Island logo and version details into ilot.exe, so Explorer, the taskbar, Task Manager and
//! the file's Properties show them. The Windows resource file is written here directly (no rc.exe or
//! Windows SDK needed) and handed to the MSVC linker, which accepts .res files.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/rusty-island.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let ico = fs::read("assets/rusty-island.ico").expect("assets/rusty-island.ico");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let res = resources(&ico, &version);
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("ilot.res");
    fs::write(&out, res).expect("write ilot.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;

fn pad4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn wide(v: &mut Vec<u8>, s: &str) {
    for c in s.encode_utf16() {
        u16le(v, c);
    }
    u16le(v, 0);
}

/// One entry of a .res file: header (numeric type and name), then the data, aligned to 4 bytes.
fn entry(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, language: u16, data: &[u8]) {
    u32le(out, data.len() as u32);
    u32le(out, 32);
    u16le(out, 0xffff);
    u16le(out, kind);
    u16le(out, 0xffff);
    u16le(out, id);
    u32le(out, 0);
    u16le(out, flags);
    u16le(out, language);
    u32le(out, 0);
    u32le(out, 0);
    out.extend_from_slice(data);
    pad4(out);
}

fn resources(ico: &[u8], version: &str) -> Vec<u8> {
    let mut out = Vec::new();
    // A .res file starts with an empty entry.
    entry(&mut out, 0, 0, 0, 0, &[]);

    // Icon images (RT_ICON 1..n) and the group that lists them (RT_GROUP_ICON 1: the exe's icon).
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = Vec::new();
    u16le(&mut group, 0);
    u16le(&mut group, 1);
    u16le(&mut group, count as u16);
    for i in 0..count {
        let e = &ico[6 + 16 * i..6 + 16 * (i + 1)];
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let offset = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        entry(&mut out, RT_ICON, (i + 1) as u16, 0x1010, 0x0409, &ico[offset..offset + size]);
        group.extend_from_slice(&e[0..12]);
        u16le(&mut group, (i + 1) as u16);
    }
    entry(&mut out, RT_GROUP_ICON, 1, 0x1030, 0x0409, &group);

    // Version details for the file's Properties.
    let parts: Vec<u16> = version.split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    let (major, minor, patch) = (parts.first().copied().unwrap_or(0), parts.get(1).copied().unwrap_or(0), parts.get(2).copied().unwrap_or(0));
    let ms = ((major as u32) << 16) | minor as u32;
    let ls = (patch as u32) << 16;
    let mut fixed = Vec::new();
    for x in [0xFEEF04BDu32, 0x0001_0000, ms, ls, ms, ls, 0x3f, 0, 0x0004_0004, 1, 0, 0, 0] {
        u32le(&mut fixed, x);
    }
    let strings = [
        ("CompanyName", "Rusty Island"),
        ("FileDescription", "Rusty Island"),
        ("FileVersion", version),
        ("InternalName", "ilot"),
        ("LegalCopyright", "Rusty Island"),
        ("OriginalFilename", "ilot.exe"),
        ("ProductName", "Rusty Island"),
        ("ProductVersion", version),
    ];
    let string_nodes: Vec<Vec<u8>> = strings.iter().map(|(k, v)| node(k, Value::Text(v), Vec::new())).collect();
    let table = node("040904b0", Value::None, string_nodes);
    let string_info = node("StringFileInfo", Value::None, vec![table]);
    let translation = node("Translation", Value::Binary(&[0x09, 0x04, 0xb0, 0x04]), Vec::new());
    let var_info = node("VarFileInfo", Value::None, vec![translation]);
    let info = node("VS_VERSION_INFO", Value::Binary(&fixed), vec![string_info, var_info]);
    entry(&mut out, RT_VERSION, 1, 0x0030, 0x0409, &info);
    out
}

enum Value<'a> {
    None,
    Binary(&'a [u8]),
    Text(&'a str),
}

/// A node of the version resource: length, value length, type, key, value, children (each 4-byte aligned).
fn node(key: &str, value: Value, children: Vec<Vec<u8>>) -> Vec<u8> {
    let mut v = Vec::new();
    u16le(&mut v, 0);
    let (value_len, kind) = match &value {
        Value::None => (0, 1),
        Value::Binary(b) => (b.len() as u16, 0),
        Value::Text(t) => (t.encode_utf16().count() as u16 + 1, 1),
    };
    u16le(&mut v, value_len);
    u16le(&mut v, kind);
    wide(&mut v, key);
    pad4(&mut v);
    match value {
        Value::None => {}
        Value::Binary(b) => v.extend_from_slice(b),
        Value::Text(t) => wide(&mut v, t),
    }
    for child in children {
        pad4(&mut v);
        v.extend_from_slice(&child);
    }
    let len = v.len() as u16;
    v[0..2].copy_from_slice(&len.to_le_bytes());
    pad4(&mut v);
    v
}
