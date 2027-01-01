//! Reads one case on each line of the file `cases.txt`, and prints what `busframe` says of it.
//!
//!     answer TRANSACTION UNIT FUNCTION COUNT BYTES           what `read_answer` says
//!     echo TRANSACTION UNIT FUNCTION START NUMBER BYTES      what `read_echo` says
//!     write BYTES                                            what `read_write` says
//!     set TRANSACTION UNIT FUNCTION START VALUE..            the bytes of the request to write
use busframe::writes::{self, Echo, Write};
use busframe::{read_answer, Answer};
use std::fmt::Write as _;

fn unhex(hex: &str) -> Vec<u8> {
    let digit = |c: u8| if c >= b'a' { c - b'a' + 10 } else { c - b'0' };
    let hex = hex.as_bytes();
    let mut bytes = Vec::new();
    for i in 0..hex.len() / 2 {
        bytes.push(digit(hex[2 * i]) * 16 + digit(hex[2 * i + 1]));
    }
    bytes
}

fn bits(out: &mut String, values: &[bool]) {
    for value in values {
        out.push(if *value { '1' } else { '0' });
    }
}

fn registers(out: &mut String, values: &[u16]) {
    for value in values {
        write!(out, " {}", value).unwrap();
    }
}

fn main() {
    let text = std::fs::read_to_string("cases.txt").expect("cases.txt");
    let mut out = String::new();
    for line in text.lines() {
        let mut parts = line.split(' ');
        let kind = parts.next().unwrap_or("");
        let mut number = |parts: &mut std::str::Split<'_, char>| parts
            .next()
            .expect("a number")
            .parse::<u16>()
            .expect("a number");
        if kind == "answer" {
            let (t, u, f, n) = (
                number(&mut parts),
                number(&mut parts) as u8,
                number(&mut parts) as u8,
                number(&mut parts),
            );
            match read_answer(t, u, f, n, &unhex(parts.next().unwrap_or(""))) {
                Answer::More => out.push_str("more"),
                Answer::Bad => out.push_str("bad"),
                Answer::Wrong => out.push_str("wrong"),
                Answer::Other => out.push_str("other"),
                Answer::Exception { code, .. } => write!(out, "exception {}", code).unwrap(),
                Answer::Bits { values, .. } => {
                    out.push_str("bits ");
                    bits(&mut out, &values);
                }
                Answer::Registers { values, .. } => {
                    out.push_str("registers");
                    registers(&mut out, &values);
                }
            }
        } else if kind == "echo" {
            let (t, u, f) = (
                number(&mut parts),
                number(&mut parts) as u8,
                number(&mut parts) as u8,
            );
            let (s, n) = (number(&mut parts), number(&mut parts));
            match writes::read_echo(t, u, f, s, n, &unhex(parts.next().unwrap_or(""))) {
                Echo::More => out.push_str("more"),
                Echo::Bad => out.push_str("bad"),
                Echo::Wrong => out.push_str("wrong"),
                Echo::Other => out.push_str("other"),
                Echo::Done { .. } => out.push_str("done"),
                Echo::Exception { code, .. } => write!(out, "exception {}", code).unwrap(),
            }
        } else if kind == "write" {
            match writes::read_write(&unhex(parts.next().unwrap_or(""))) {
                Write::More => out.push_str("more"),
                Write::Other => out.push_str("other"),
                Write::Bad => out.push_str("bad"),
                Write::Coil {
                    transaction: t,
                    unit: u,
                    address: a,
                    on,
                    ..
                } => write!(out, "coil {} {} {} {}", t, u, a, on as u8).unwrap(),
                Write::Register {
                    transaction: t,
                    unit: u,
                    address: a,
                    value: v,
                    ..
                } => write!(out, "register {} {} {} {}", t, u, a, v).unwrap(),
                Write::Coils {
                    transaction: t,
                    unit: u,
                    start: s,
                    values,
                    ..
                } => {
                    write!(out, "coils {} {} {} ", t, u, s).unwrap();
                    bits(&mut out, &values);
                }
                Write::Registers {
                    transaction: t,
                    unit: u,
                    start: s,
                    values,
                    ..
                } => {
                    write!(out, "registers {} {} {}", t, u, s).unwrap();
                    registers(&mut out, &values);
                }
            }
        } else {
            let (t, u, f, s) = (
                number(&mut parts),
                number(&mut parts) as u8,
                number(&mut parts) as u8,
                number(&mut parts),
            );
            let mut values = Vec::new();
            for part in parts {
                values.push(part.parse::<u16>().expect("a value"));
            }
            let on: Vec<bool> = values.iter().map(|v| *v != 0).collect();
            let bytes = match f {
                5 => writes::set_coil(t, u, s, on[0]),
                6 => writes::set_register(t, u, s, values[0]),
                15 => writes::set_coils(t, u, s, &on),
                _ => writes::set_registers(t, u, s, &values),
            };
            for byte in bytes {
                write!(out, "{:02x}", byte).unwrap();
            }
        }
        out.push('\n');
    }
    print!("{}", out);
}
