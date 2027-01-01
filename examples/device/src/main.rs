//! device PORT: a small Modbus device in memory, for one client at a time, made of `busframe` alone. It has 1008 of each: coils,
//! inputs, holding registers and input registers. It is an example and a test, and not a server to put on a network.
use busframe::writes::{Write, coil, encode_echo, read_write};
use busframe::{
    Frame, Header, encode_bits, encode_exception, encode_registers, header, read_request,
};
use std::io::{Read, Write as _};
use std::net::{TcpListener, TcpStream};

const SIZE: usize = 1008;

struct Memory {
    coils: Vec<bool>,
    inputs: Vec<bool>,
    holding: Vec<u16>,
    input: Vec<u16>,
}

/// The answer to the whole frame at the start of the bytes, or nothing if the connection has to be closed.
fn answer(memory: &mut Memory, bytes: &[u8], transaction: u16, unit: u8) -> Option<Vec<u8>> {
    let function = bytes[7];
    if function >= 128 {
        return None;
    }
    let refuse = |code: u8| Some(encode_exception(transaction, unit, function, code));
    if let Frame::Read { start, count, .. } = read_request(bytes) {
        let (start, end) = (start as usize, start as usize + count as usize);
        if end > SIZE {
            return refuse(2);
        }
        return Some(match function {
            1 => encode_bits(transaction, unit, function, &memory.coils[start..end]),
            2 => encode_bits(transaction, unit, function, &memory.inputs[start..end]),
            3 => encode_registers(transaction, unit, function, &memory.holding[start..end]),
            _ => encode_registers(transaction, unit, function, &memory.input[start..end]),
        });
    }
    let (start, number) = match read_write(bytes) {
        Write::Coil { address, on, .. } => {
            if address as usize >= SIZE {
                return refuse(2);
            }
            memory.coils[address as usize] = on;
            (address, coil(on))
        }
        Write::Register { address, value, .. } => {
            if address as usize >= SIZE {
                return refuse(2);
            }
            memory.holding[address as usize] = value;
            (address, value)
        }
        Write::Coils { start, values, .. } => {
            if start as usize + values.len() > SIZE {
                return refuse(2);
            }
            memory.coils[start as usize..start as usize + values.len()].copy_from_slice(&values);
            (start, values.len() as u16)
        }
        Write::Registers { start, values, .. } => {
            if start as usize + values.len() > SIZE {
                return refuse(2);
            }
            memory.holding[start as usize..start as usize + values.len()].copy_from_slice(&values);
            (start, values.len() as u16)
        }
        _ => return refuse(if matches!(function, 1..=6 | 15 | 16) {
            3
        } else {
            1
        }),
    };
    Some(encode_echo(transaction, unit, function, start, number))
}

fn serve(stream: &mut TcpStream, memory: &mut Memory) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let (mut bytes, mut more) = (Vec::new(), [0u8; 260]);
    loop {
        match header(&bytes) {
            Header::Good {
                transaction,
                size,
                unit,
                ..
            } if bytes.len() >= size => {
                match answer(memory, &bytes, transaction, unit) {
                    Some(answer) => stream.write_all(&answer)?,
                    None => return Ok(()),
                }
                bytes.drain(..size);
            }
            Header::Bad => return Ok(()),
            _ => match stream.read(&mut more)? {
                0 => return Ok(()),
                n => bytes.extend_from_slice(&more[..n]),
            },
        }
    }
}

fn main() {
    let Some(port) = std::env::args().nth(1).and_then(|port| port.parse::<u16>().ok()) else {
        eprintln!("usage: device PORT");
        std::process::exit(1)
    };
    let mut memory = Memory {
        coils: vec![false; SIZE],
        inputs: (0..SIZE).map(|i| i * 7 % 3 == 0).collect(),
        holding: vec![0; SIZE],
        input: (0..SIZE).map(|i| (i * 40503 % 65536) as u16).collect(),
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("port {}: {}", port, error);
            std::process::exit(1)
        }
    };
    println!("ready");
    for stream in listener.incoming() {
        let _ = serve(&mut stream.unwrap(), &mut memory);
    }
}
