//! The client against devices that misbehave, each a thread of this program. Each device counts what it received.
use busframe_client::{Client, Error, WriteError, Writer};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

const SHORT: Duration = Duration::from_millis(150);
/// For an answer that must come in time, also on a busy machine, and a request that must run out of it.
const MEDIUM: Duration = Duration::from_millis(1500);
const LONG: Duration = Duration::from_secs(20);

/// A device. For each connection in turn it calls `serve` with the stream and the number of the connection. At the end it
/// can be joined, and the receiver has the whole requests that it got.
fn device<F>(
    connections: usize,
    serve: F,
) -> (SocketAddr, Receiver<Vec<u8>>, thread::JoinHandle<()>)
where
    F: Fn(&mut TcpStream, usize, &mut dyn FnMut() -> Option<Vec<u8>>) + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = channel();
    let thread = thread::spawn(move || {
        for number in 0..connections {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reading = stream.try_clone().unwrap();
            let sender = sender.clone();
            let mut next = move || {
                let request = frame(&mut reading)?;
                let _ = sender.send(request.clone());
                Some(request)
            };
            serve(&mut stream, number, &mut next);
            // Whatever else comes until the client closes: a second copy of a write would be counted here.
            while let Some(_) = next() {}
        }
    });
    (address, receiver, thread)
}

/// One whole frame, or nothing once the other side has closed.
fn frame(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut bytes = vec![0u8; 6];
    stream.read_exact(&mut bytes).ok()?;
    let mut rest = vec![0u8; bytes[4] as usize * 256 + bytes[5] as usize];
    stream.read_exact(&mut rest).ok()?;
    bytes.extend_from_slice(&rest);
    Some(bytes)
}

/// The answer to a request to read registers: each holds `value`.
fn registers(request: &[u8], value: u16) -> Vec<u8> {
    let count = request[11] as usize;
    let mut bytes =
        vec![request[0], request[1], 0, 0, 0, 3 + 2 * count as u8, request[6], request[7], 2 * count as u8];
    for _ in 0..count {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes
}

fn echo(request: &[u8]) -> Vec<u8> {
    let mut bytes = request[..12].to_vec();
    bytes[5] = 6;
    bytes
}

fn client(address: SocketAddr, timeout: Duration) -> Client {
    Client::connect(address, timeout).unwrap()
}

fn writer(address: SocketAddr, timeout: Duration) -> Writer {
    client(address, timeout).into_writer()
}

/// The answer comes cut at each byte, in two pieces.
#[test]
fn an_answer_in_two_pieces() {
    let (address, _, thread) = device(1, |stream, _, next| {
        stream.set_nodelay(true).unwrap();
        for cut in 0..15 {
            let Some(request) = next() else { return };
            let bytes = registers(&request, 700 + cut as u16);
            stream.write_all(&bytes[..cut]).unwrap();
            thread::sleep(Duration::from_millis(5));
            stream.write_all(&bytes[cut..]).unwrap();
        }
    });
    let mut client = client(address, LONG);
    for cut in 0..15u16 {
        assert!(client.read_holding_registers(1, 0, 3) == Ok(vec![700 + cut; 3]));
    }
    drop(client);
    thread.join().unwrap();
}

/// The device closes the connection after each number of bytes of the answer.
#[test]
fn closed_after_each_byte() {
    let (address, received, thread) = device(15, |stream, cut, next| {
        let request = next().unwrap();
        stream.write_all(&registers(&request, 7)[..cut]).unwrap();
        stream.shutdown(std::net::Shutdown::Both).unwrap();
    });
    let mut client = client(address, LONG);
    for cut in 0..15 {
        assert!(client.read_holding_registers(1, 0, 3) == Err(Error::Lost));
        assert!(!client.is_open());
        assert!(client.read_holding_registers(1, 0, 3) == Err(Error::Closed));
        if cut < 14 {
            client.reconnect().unwrap();
        }
    }
    drop(client);
    thread.join().unwrap();
    assert_eq!(received.iter().count(), 15);
}

/// The echo of a write is lost after each byte: the write may be done, and it is sent once.
#[test]
fn a_write_whose_echo_is_cut() {
    let (address, received, thread) = device(12, |stream, cut, next| {
        let request = next().unwrap();
        stream.write_all(&echo(&request)[..cut]).unwrap();
        // It still listens, so that a second copy would be counted.
        stream.shutdown(std::net::Shutdown::Write).unwrap();
    });
    let mut writer = writer(address, LONG);
    for cut in 0..12 {
        assert!(writer.write_registers(1, 0, &[1, 2]) == Err(WriteError::Unknown(Error::Lost)));
        assert!(writer.write_registers(1, 0, &[1, 2]) == Err(WriteError::NotSent(Error::Closed)));
        if cut < 11 {
            writer.client().reconnect().unwrap();
        }
    }
    drop(writer);
    thread.join().unwrap();
    assert_eq!(received.iter().count(), 12);
}

/// The device says nothing, for a read and then for a write. The write is sent once.
#[test]
fn a_device_that_says_nothing() {
    let (address, received, thread) = device(2, |_, _, _| ());
    let mut writer = writer(address, SHORT);
    let begun = Instant::now();
    assert!(writer.client().read_coils(1, 0, 1) == Err(Error::Timeout));
    assert!(begun.elapsed() >= SHORT);
    writer.client().reconnect().unwrap();
    assert!(writer.write_coil(1, 0, true) == Err(WriteError::Unknown(Error::Timeout)));
    drop(writer);
    thread.join().unwrap();
    assert_eq!(received.iter().count(), 2);
}

/// A request never ends before its time, and ends soon after it. A busy machine may be late, so one of twenty must be close.
#[test]
fn the_time_is_kept() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = client(listener.local_addr().unwrap(), SHORT);
    let mut least = LONG;
    for _ in 0..20 {
        let begun = Instant::now();
        assert!(client.read_coils(1, 0, 1) == Err(Error::Timeout));
        let took = begun.elapsed();
        assert!(took >= SHORT, "{:?}", took);
        least = if took < least { took } else { least };
        if least < SHORT * 6 / 5 {
            return;
        }
        client.reconnect().unwrap();
    }
    panic!("the best took {:?}", least);
}

/// One byte at a time, each in time but not the whole: the time is that of the request, and not of each byte.
#[test]
fn a_device_that_drips() {
    let (address, _, thread) = device(1, |stream, _, next| {
        let request = next().unwrap();
        for byte in registers(&request, 7) {
            thread::sleep(SHORT / 3);
            if stream.write_all(&[byte]).is_err() {
                return;
            }
        }
    });
    let mut client = client(address, SHORT);
    let begun = Instant::now();
    assert!(client.read_holding_registers(1, 0, 100) == Err(Error::Timeout));
    assert!(begun.elapsed() < LONG);
    drop(client);
    thread.join().unwrap();
}

/// A device that sends frames about another request as fast as it can does not hold the client past its time. It stops after 6 s,
/// so that this test ends whatever the client does.
#[test]
fn a_device_that_never_comes_to_it() {
    let (address, _, thread) = device(1, |stream, _, next| {
        let mut bytes = registers(&next().unwrap(), 7);
        bytes[0] ^= 1;
        let begun = Instant::now();
        while begun.elapsed() < MEDIUM * 4 && stream.write_all(&bytes).is_ok() {}
    });
    let mut client = client(address, SHORT);
    let begun = Instant::now();
    assert!(client.read_holding_registers(1, 0, 3) == Err(Error::Timeout));
    assert!(begun.elapsed() < MEDIUM * 2);
    drop(client);
    thread.join().unwrap();
}

/// The first 8 bytes of an answer to another request, and then nothing: the client waits for the rest, and no longer than its time.
#[test]
fn a_part_of_another_answer() {
    let (address, _, thread) = device(2, |stream, _, next| {
        let mut bytes = next().unwrap()[..8].to_vec();
        bytes[0] ^= 1;
        bytes[5] = 6;
        stream.write_all(&bytes).unwrap();
    });
    let mut writer = writer(address, SHORT);
    assert!(writer.client().read_holding_registers(1, 0, 3) == Err(Error::Timeout));
    assert!(!writer.client().is_open());
    writer.client().reconnect().unwrap();
    assert!(writer.write_register(1, 0, 9) == Err(WriteError::Unknown(Error::Timeout)));
    assert!(!writer.client().is_open());
    drop(writer);
    thread.join().unwrap();
}

/// The answer to request 1 comes after its time, and request 2 must not get it.
#[test]
fn a_late_answer() {
    let (address, _, thread) = device(2, |stream, number, next| {
        let request = next().unwrap();
        if number == 0 {
            thread::sleep(MEDIUM * 2);
            let _ = stream.write_all(&registers(&request, 1111));
        } else {
            stream.write_all(&registers(&request, 2222)).unwrap();
        }
    });
    let mut client = client(address, MEDIUM);
    assert!(client.read_holding_registers(1, 0, 3) == Err(Error::Timeout));
    assert!(!client.is_open());
    client.reconnect().unwrap();
    thread::sleep(MEDIUM * 3 / 2);
    assert!(client.read_holding_registers(1, 0, 3) == Ok(vec![2222; 3]));
    drop(client);
    thread.join().unwrap();
}

/// A device that answers each request twice: the second copy is about an older request.
#[test]
fn answers_that_come_twice() {
    let (address, _, thread) = device(1, |stream, _, next| {
        for value in 0..50u16 {
            let Some(request) = next() else { return };
            let bytes = registers(&request, value);
            stream
                .write_all(&[bytes.as_slice(), bytes.as_slice()].concat())
                .unwrap();
        }
    });
    let mut client = client(address, LONG);
    for value in 0..50u16 {
        assert!(client.read_holding_registers(1, 0, 125) == Ok(vec![value; 125]));
    }
    drop(client);
    thread.join().unwrap();
}

/// What the device sends for an answer, and what the client says. All but the exception close the connection.
#[test]
fn wrong_answers() {
    let (address, _, thread) = device(6, |stream, number, next| {
        let request = next().unwrap();
        let mut bytes = registers(&request, 7);
        match number {
            0 => bytes[3] = 1,
            1 => bytes[6] ^= 1,
            2 => bytes[7] = 4,
            3 => bytes[8] = 4,
            4 => bytes = b"HTTP/1.1 400 Bad Request\r\n".to_vec(),
            _ => bytes = vec![request[0], request[1], 0, 0, 0, 3, 1, 0x83, 2],
        }
        stream.write_all(&bytes).unwrap();
    });
    let mut client = client(address, LONG);
    let want = [
        Error::NotModbus,
        Error::WrongAnswer,
        Error::WrongAnswer,
        Error::WrongAnswer,
        Error::NotModbus,
        Error::Exception(2),
    ];
    for (number, error) in want.into_iter().enumerate() {
        assert!(client.read_holding_registers(1, 0, 3) == Err(error));
        assert_eq!(client.is_open(), number == 5);
        if number < 5 {
            client.reconnect().unwrap();
        }
    }
    drop(client);
    thread.join().unwrap();
}

/// The echo of another address, or of another value, is no echo.
#[test]
fn wrong_echoes() {
    let (address, received, thread) = device(4, |stream, number, next| {
        let mut bytes = echo(&next().unwrap());
        match number {
            0 => bytes[9] ^= 1,
            1 => bytes[11] ^= 1,
            2 => bytes[2] = 1,
            _ => bytes = vec![bytes[0], bytes[1], 0, 0, 0, 3, 1, 0x86, 4],
        }
        stream.write_all(&bytes).unwrap();
    });
    let mut writer = writer(address, LONG);
    for _ in 0..2 {
        assert!(writer.write_register(1, 0, 7) == Err(WriteError::Unknown(Error::WrongAnswer)));
        writer.client().reconnect().unwrap();
    }
    assert!(writer.write_register(1, 0, 7) == Err(WriteError::Unknown(Error::NotModbus)));
    writer.client().reconnect().unwrap();
    assert!(writer.write_register(1, 0, 7) == Err(WriteError::Exception(4)));
    assert!(writer.client().is_open());
    drop(writer);
    thread.join().unwrap();
    assert_eq!(received.iter().count(), 4);
}

/// What the protocol doesn't have is not sent, and the connection stays.
#[test]
fn nothing_to_send() {
    let (address, received, thread) = device(1, |_, _, _| ());
    let mut writer = writer(address, LONG);
    let none = Err(Error::NoSuchRequest);
    assert!(writer.client().read_coils(1, 0, 0) == none);
    assert!(writer.client().read_discrete_inputs(1, 0, 2001) == none);
    assert!(writer.client().read_coils(1, 65535, 2) == none);
    let none = Err(Error::NoSuchRequest);
    assert!(writer.client().read_holding_registers(1, 0, 126) == none);
    assert!(writer.client().read_input_registers(1, 65411, 126) == none);
    let none = Err(WriteError::NotSent(Error::NoSuchRequest));
    assert!(writer.write_coils(1, 0, &[]) == none);
    assert!(writer.write_coils(1, 0, &[true; 1969]) == none);
    assert!(writer.write_coils(1, 65535, &[true; 2]) == none);
    assert!(writer.write_registers(1, 65535, &[0; 2]) == none);
    assert!(writer.write_registers(1, 0, &[0; 124]) == none);
    assert!(writer.write_registers(1, 0, &[0; 65537]) == none);
    assert!(writer.client().is_open());
    drop(writer);
    thread.join().unwrap();
    assert_eq!(received.iter().count(), 0);
}

/// The four reads ask for what they were asked, with these bytes, and give what came.
#[test]
fn reads_that_are_answered() {
    let (address, received, thread) = device(1, |stream, _, next| {
        let answers: [&[u8]; 4] = [
            &[0, 1, 0, 0, 0, 5, 1, 1, 2, 0b0000_0101, 0b0000_0010],
            &[0, 2, 0, 0, 0, 4, 2, 2, 1, 0b0000_0110],
            &[0, 3, 0, 0, 0, 7, 3, 3, 4, 0x11, 0x12, 0x13, 0x14],
            &[0, 4, 0, 0, 0, 5, 4, 4, 2, 0x21, 0x22],
        ];
        for bytes in answers {
            let _ = next();
            stream.write_all(bytes).unwrap();
        }
    });
    let mut client = client(address, LONG);
    let coils = client.read_coils(1, 0x0102, 10).unwrap();
    assert!(coils == [true, false, true, false, false, false, false, false, false, true]);
    assert!(client.read_discrete_inputs(2, 0x0203, 3).unwrap() == [false, true, true]);
    assert!(client.read_holding_registers(3, 0x0304, 2).unwrap() == [0x1112, 0x1314]);
    assert!(client.read_input_registers(4, 0x0405, 1).unwrap() == [0x2122]);
    drop(client);
    thread.join().unwrap();
    let want: [&[u8]; 4] = [
        &[0, 1, 0, 0, 0, 6, 1, 1, 1, 2, 0, 10],
        &[0, 2, 0, 0, 0, 6, 2, 2, 2, 3, 0, 3],
        &[0, 3, 0, 0, 0, 6, 3, 3, 3, 4, 0, 2],
        &[0, 4, 0, 0, 0, 6, 4, 4, 4, 5, 0, 1],
    ];
    assert!(received.iter().eq(want.iter().map(|bytes| bytes.to_vec())));
}

/// The smallest and the greatest counts are sent.
#[test]
fn the_smallest_and_the_greatest() {
    let (address, _, thread) = device(1, |stream, _, next| {
        while let Some(request) = next() {
            let count = request[10] as usize * 256 + request[11] as usize;
            let bytes = match request[7] {
                1 => {
                    let size = (count + 7) / 8;
                    let mut bytes =
                        vec![request[0], request[1], 0, 0, 0, 3 + size as u8, 1, 1, size as u8];
                    bytes.resize(9 + size, 0);
                    bytes
                }
                3 => registers(&request, 7),
                _ => echo(&request),
            };
            stream.write_all(&bytes).unwrap();
        }
    });
    let mut writer = writer(address, LONG);
    for count in [1, 2000] {
        assert!(writer.client().read_coils(1, 0, count) == Ok(vec![false; count as usize]));
    }
    for count in [1, 125] {
        assert!(writer.client().read_holding_registers(1, 0, count) == Ok(vec![7; count as usize]));
    }
    for count in [1, 1968] {
        assert!(writer.write_coils(1, 0, &vec![true; count]) == Ok(()));
    }
    for count in [1, 123] {
        assert!(writer.write_registers(1, 0, &vec![7; count]) == Ok(()));
    }
    assert!(writer.write_coils(1, 65535, &[true]) == Ok(()));
    assert!(writer.write_registers(1, 65535, &[7]) == Ok(()));
    drop(writer);
    thread.join().unwrap();
}

/// A part of a frame is there when the caller connects again. It is not the start of the next answer.
#[test]
fn connected_again_in_the_middle() {
    let (address, _, thread) = device(2, |stream, number, next| {
        let bytes = registers(&next().unwrap(), 7);
        let more = if number == 0 { &bytes[..5] } else { &[] };
        stream
            .write_all(&[bytes.as_slice(), more].concat())
            .unwrap();
    });
    let mut client = client(address, LONG);
    assert!(client.read_holding_registers(1, 0, 3) == Ok(vec![7; 3]));
    assert!(client.is_open());
    client.reconnect().unwrap();
    assert!(client.read_holding_registers(1, 0, 3) == Ok(vec![7; 3]));
    drop(client);
    thread.join().unwrap();
}

/// The device drops the connection with the request unread, and the system says so with an error of its own.
#[test]
fn a_connection_that_is_reset() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let thread = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        thread::sleep(SHORT);
        drop(stream);
    });
    let mut client = client(address, LONG);
    assert!(client.read_coils(1, 0, 1) == Err(Error::Lost));
    assert!(!client.is_open());
    thread.join().unwrap();
}

/// A device that reads nothing, and sends the echo of each write before it. In the end a write can't leave, and its time ends.
#[test]
fn a_send_that_blocks() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut writer = writer(listener.local_addr().unwrap(), MEDIUM * 2);
    let (stream, _) = listener.accept().unwrap();
    let mut echoes = stream.try_clone().unwrap();
    let thread = thread::spawn(move || {
        for number in 1..=65_535u16 {
            let bytes = [
                (number / 256) as u8,
                number as u8,
                0,
                0,
                0,
                6,
                1,
                15,
                0,
                0,
                7,
                176,
            ];
            if echoes.write_all(&bytes).is_err() {
                return;
            }
        }
    });
    let values = [true; 1968];
    let mut last = Ok(());
    for _ in 0..65_535 {
        last = writer.write_coils(1, 0, &values);
        if last != Ok(()) {
            break;
        }
    }
    assert!(last == Err(WriteError::NotSent(Error::Timeout)));
    assert!(writer.write_coils(1, 0, &values) == Err(WriteError::NotSent(Error::Closed)));
    drop(stream);
    thread.join().unwrap();
}

/// The same connection can read again after `into_client`.
#[test]
fn a_writer_that_reads_again() {
    let (address, _, thread) = device(1, |stream, _, next| {
        stream.write_all(&registers(&next().unwrap(), 7)).unwrap();
    });
    let mut client = writer(address, LONG).into_client();
    assert!(client.read_holding_registers(1, 0, 3) == Ok(vec![7; 3]));
    drop(client);
    thread.join().unwrap();
}

/// The code of an exception is the device's own, whatever it is.
#[test]
fn each_code_of_an_exception() {
    let (address, _, thread) = device(1, |stream, _, next| {
        while let Some(request) = next() {
            stream
                .write_all(&[
                    request[0],
                    request[1],
                    0,
                    0,
                    0,
                    3,
                    1,
                    request[7] + 128,
                    request[9],
                ])
                .unwrap();
        }
    });
    let mut writer = writer(address, LONG);
    for code in 0..=255u8 {
        assert!(writer.client().read_coils(1, code as u16, 1) == Err(Error::Exception(code)));
        assert!(writer.write_coil(1, code as u16, true) == Err(WriteError::Exception(code)));
    }
    drop(writer);
    thread.join().unwrap();
}

/// Each error has its own words.
#[test]
fn the_words_of_each_error() {
    assert_eq!(Error::Closed.to_string(), "the connection was closed before");
    assert_eq!(Error::Lost.to_string(), "the connection was lost");
    assert_eq!(Error::NotModbus.to_string(), "what came is not Modbus TCP");
    assert_eq!(Error::WrongAnswer.to_string(), "the answer is not the one to this request");
    assert_eq!(WriteError::Exception(4).to_string(), "the device answered the write with exception 4");
}

/// The device resets the connection while the client does nothing. On macOS the system then refuses to set a time limit. The
/// next request didn't leave, and a write says so.
#[test]
fn reset_between_two_requests() {
    for writes in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut writer = writer(listener.local_addr().unwrap(), LONG);
        let (mut stream, _) = listener.accept().unwrap();
        let thread = thread::spawn(move || {
            // The other 8 bytes of the request stay unread: closing sends a reset.
            stream.read_exact(&mut [0u8; 4]).unwrap();
            stream.write_all(&[0, 1, 0, 0, 0, 4, 1, 1, 1, 1]).unwrap();
            thread::sleep(SHORT);
        });
        assert!(writer.client().read_coils(1, 0, 1) == Ok(vec![true]));
        thread.join().unwrap();
        thread::sleep(SHORT);
        if writes {
            assert!(writer.write_coil(1, 0, true) == Err(WriteError::NotSent(Error::Lost)));
        } else {
            assert!(writer.client().read_coils(1, 0, 1) == Err(Error::Lost));
        }
        assert!(!writer.client().is_open());
    }
}

/// Is there a connection now? It changes nothing in the device.
fn ready(writer: &mut Writer, unit: u8, address: u16) -> bool {
    let client = writer.client();
    match client.read_holding_registers(unit, address, 1) {
        Ok(_) => true,
        Err(Error::Lost) | Err(Error::Closed) => client.reconnect().is_ok()
            && client.read_holding_registers(unit, address, 1).is_ok(),
        Err(_) => false,
    }
}

/// The device closes a connection that is quiet. A write is then `Unknown`, though the device never got it. A read first, as
/// `ready` of docs/OPERATION.md does it, finds it out without a doubt about a write.
#[test]
fn a_quiet_connection() {
    for read_first in [false, true] {
        let (address, requests, thread) = device(2, |stream, number, next| {
            stream.write_all(&registers(&next().unwrap(), 7)).unwrap();
            if number == 0 {
                stream.shutdown(std::net::Shutdown::Both).unwrap();
                return;
            }
            let write = next().unwrap();
            stream.write_all(&write).unwrap();
        });
        let mut writer = writer(address, LONG);
        assert!(writer.client().read_holding_registers(1, 0, 1) == Ok(vec![7]));
        thread::sleep(SHORT * 2);
        assert!(writer.client().is_open());
        if read_first {
            assert!(ready(&mut writer, 1, 0));
        } else {
            assert!(writer.write_register(1, 0, 9) == Err(WriteError::Unknown(Error::Lost)));
            writer.client().reconnect().unwrap();
            assert!(writer.client().read_holding_registers(1, 0, 1) == Ok(vec![7]));
        }
        assert!(writer.write_register(1, 0, 9) == Ok(()));
        drop(writer);
        thread.join().unwrap();
        // The device got one write: the one that gave `Ok`.
        assert!(requests.try_iter().filter(|request| request[7] == 6).count() == 1);
    }
}

/// Nobody takes the connections. Once the system keeps no more of them, `connect` ends after its time. One of ten must be close.
/// Each is closed at once, and the system still keeps it: a shell often allows 1024 open files, and Linux keeps 4096 connections.
#[test]
fn a_connection_that_nobody_takes() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (mut kept, mut late) = (0, 0);
    while late < 10 && kept < 5000 {
        let begun = Instant::now();
        match Client::connect(address, SHORT) {
            Ok(_) => kept += 1,
            Err(_) => {
                assert!(begun.elapsed() >= SHORT);
                if begun.elapsed() < SHORT * 2 {
                    return;
                }
                late += 1;
            }
        }
    }
    panic!("{} connections, {} late", kept, late);
}

/// Writes to a device that reads nothing and sends each echo before its write, until a write has no `Ok`: see
/// `a_send_that_blocks`. Which write it was, and how long it took. If that is write `last`, the device sends no echo of it, and
/// reads once two thirds of its time are over.
#[cfg(target_os = "macos")]
fn filled(last: u16) -> (u16, Result<(), WriteError>, Duration) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut writer = writer(listener.local_addr().unwrap(), MEDIUM);
    let (stream, _) = listener.accept().unwrap();
    let mut echoes = stream.try_clone().unwrap();
    let thread = thread::spawn(move || {
        for number in 1..=65_535u16 {
            let bytes = [
                (number / 256) as u8,
                number as u8,
                0,
                0,
                0,
                6,
                1,
                15,
                0,
                0,
                7,
                176,
            ];
            if number == last || echoes.write_all(&bytes).is_err() {
                return;
            }
        }
    });
    let mut number = 0;
    loop {
        number += 1;
        let begun = Instant::now();
        if number == last {
            let mut reads = stream.try_clone().unwrap();
            thread::spawn(move || {
                thread::sleep(MEDIUM * 2 / 3);
                while reads.read(&mut [0u8; 4096]).unwrap_or(0) > 0 {}
            });
        }
        let said = writer.write_coils(1, 0, &[true; 1968]);
        if said != Ok(()) {
            let time = begun.elapsed();
            drop(writer);
            let _ = stream.shutdown(std::net::Shutdown::Both);
            thread.join().unwrap();
            return (number, said, time);
        }
    }
}

/// The time of a write starts before it is sent, and not when it has left. If it started then, the time of the second write here
/// would be at least 5/3 of `MEDIUM`. That holds if this write blocks as the first one did, which its error doesn't say. On macOS
/// it is nearly always the same one. Two of five must be shorter: a busy machine can be late, and one may not have blocked.
#[cfg(target_os = "macos")]
#[test]
fn the_time_to_send_counts() {
    let (mut seen, mut shorter) = (Vec::new(), 0);
    for _ in 0..5 {
        let (number, first, _) = filled(0);
        let (same, second, time) = filled(number);
        if first == Err(WriteError::NotSent(Error::Timeout))
            && second == Err(WriteError::Unknown(Error::Timeout))
            && same == number
            && time < MEDIUM * 5 / 3
        {
            shorter += 1;
            if shorter == 2 {
                return;
            }
        }
        seen.push((number, first, same, second, time));
    }
    panic!("{:?}", seen);
}

/// `?` takes both errors, and each says what it is.
#[test]
fn errors_say_what_they_are() {
    fn read(client: &mut Client) -> Result<(), Box<dyn std::error::Error>> {
        client.read_coils(1, 0, 0)?;
        Ok(())
    }
    fn write(writer: &mut Writer) -> Result<(), Box<dyn std::error::Error>> {
        writer.write_coils(1, 0, &[])?;
        Ok(())
    }
    let (address, _, thread) = device(1, |_, _, _| ());
    let mut writer = writer(address, LONG);
    let none = "the protocol has no such request";
    assert_eq!(read(writer.client()).unwrap_err().to_string(), none);
    assert_eq!(write(&mut writer).unwrap_err().to_string(), format!("this write was not sent: {none}"));
    assert_eq!(Error::Exception(2).to_string(), "the device answered with exception 2");
    assert_eq!(
        WriteError::Unknown(Error::Timeout).to_string(),
        "the device may have written, or may still do so: no whole answer came in time"
    );
    assert_eq!(format!("{:?}", WriteError::Unknown(Error::Lost)), "Unknown(Lost)");
    drop(writer);
    thread.join().unwrap();
}

/// Each write is done once and with these bytes. Before each echo comes one of an older write.
#[test]
fn writes_that_are_echoed() {
    let (address, received, thread) = device(1, |stream, _, next| {
        while let Some(request) = next() {
            let mut late = echo(&request);
            late[0] ^= 1;
            stream.write_all(&late).unwrap();
            stream.write_all(&echo(&request)).unwrap();
        }
    });
    let mut writer = writer(address, LONG);
    assert!(writer.write_coil(1, 0x0102, true) == Ok(()));
    assert!(writer.write_coil(2, 0x0102, false) == Ok(()));
    assert!(writer.write_register(3, 0x0203, 0x0405) == Ok(()));
    let coils = [
        true, false, true, false, false, false, false, false, false, true,
    ];
    assert!(writer.write_coils(4, 0x0304, &coils) == Ok(()));
    assert!(writer.write_registers(5, 0x0405, &[0x0607, 0x0809]) == Ok(()));
    drop(writer);
    thread.join().unwrap();
    let want: [&[u8]; 5] = [
        &[0, 1, 0, 0, 0, 6, 1, 5, 1, 2, 255, 0],
        &[0, 2, 0, 0, 0, 6, 2, 5, 1, 2, 0, 0],
        &[0, 3, 0, 0, 0, 6, 3, 6, 2, 3, 4, 5],
        &[0, 4, 0, 0, 0, 9, 4, 15, 3, 4, 0, 10, 2, 5, 2],
        &[0, 5, 0, 0, 0, 11, 5, 16, 4, 5, 0, 2, 4, 6, 7, 8, 9],
    ];
    assert!(received.iter().eq(want.iter().map(|bytes| bytes.to_vec())));
}

/// The longest time that can be said is not taken for none.
#[test]
fn a_very_long_time() {
    let (address, _, thread) = device(1, |stream, _, next| {
        let request = next().unwrap();
        thread::sleep(SHORT);
        stream.write_all(&registers(&request, 7)).unwrap();
    });
    let mut client = client(address, Duration::MAX);
    assert!(client.read_holding_registers(1, 0, 3) == Ok(vec![7; 3]));
    drop(client);
    thread.join().unwrap();
}

/// Each request has its own transaction, also where the number starts again.
#[test]
fn seventy_thousand_requests() {
    let (address, received, thread) = device(1, |stream, _, next| {
        while let Some(request) = next() {
            if stream
                .write_all(&registers(&request, request[11] as u16))
                .is_err()
            {
                return;
            }
        }
    });
    let mut client = client(address, LONG);
    for number in 0..70_000u32 {
        let count = 1 + (number % 125) as u16;
        assert!(client.read_input_registers(9, 0, count) == Ok(vec![count; count as usize]));
    }
    drop(client);
    thread.join().unwrap();
    let mut last = 0u16;
    for request in received.iter() {
        let transaction = request[0] as u16 * 256 + request[1] as u16;
        assert_eq!(transaction, last.wrapping_add(1));
        last = transaction;
    }
}

#[test]
fn nobody_there() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    assert!(Client::connect(address, SHORT).is_err());
}
