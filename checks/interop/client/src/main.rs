//! client ADDRESS FILE [SECONDS]: does each line of the file on the device, and prints what came. With SECONDS it does the
//! file again until they have passed, and each time after the second must give what the second gave.
//!     rc|rd|rh|ri UNIT START COUNT      wc UNIT ADDRESS 0|1      wr UNIT ADDRESS VALUE
//!     wcs UNIT START 0|1..              wrs UNIT START VALUE..
use busframe_client::{Client, Error, WriteError};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

fn said(error: Error) -> String {
    match error {
        Error::Exception(code) => format!("exception {}", code),
        Error::NoSuchRequest => String::from("no such request"),
        Error::Closed => String::from("closed"),
        Error::Timeout => String::from("timeout"),
        Error::Lost => String::from("lost"),
        Error::NotModbus => String::from("not modbus"),
        Error::WrongAnswer => String::from("wrong answer"),
    }
}

fn wrote(answer: Result<(), WriteError>) -> String {
    match answer {
        Ok(()) => String::from("ok"),
        Err(WriteError::Exception(code)) => format!("exception {}", code),
        Err(WriteError::NotSent(error)) => format!("not sent, {}", said(error)),
        Err(WriteError::Unknown(error)) => format!("unknown, {}", said(error)),
    }
}

fn bits(answer: Result<Vec<bool>, Error>) -> String {
    match answer {
        Ok(values) => values.iter().map(|v| if *v { '1' } else { '0' }).collect(),
        Err(error) => said(error),
    }
}

fn words(answer: Result<Vec<u16>, Error>) -> String {
    match answer {
        Ok(values) => {
            let mut out = String::new();
            for value in values {
                write!(out, "{} ", value).unwrap();
            }
            out
        }
        Err(error) => said(error),
    }
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let address = arguments.next().unwrap().parse().unwrap();
    let text = std::fs::read_to_string(arguments.next().unwrap()).unwrap();
    let seconds: u64 = arguments.next().map_or(0, |n| n.parse().unwrap());
    let mut writer = Client::connect(address, Duration::from_secs(20))
        .unwrap()
        .into_writer();
    let (mut out, mut second, mut times) = (String::new(), String::new(), 0usize);
    let (begun, mut slowest) = (Instant::now(), Duration::ZERO);
    while times == 0 || begun.elapsed() < Duration::from_secs(seconds) {
        out.clear();
        for line in text.lines() {
            let mut parts = line.split(' ');
            let kind = parts.next().unwrap();
            let n: Vec<u16> = parts.map(|n| n.parse().unwrap()).collect();
            let (unit, rest) = (n[0] as u8, &n[2..]);
            let one = Instant::now();
            let answer = match kind {
                "rc" => bits(writer.client().read_coils(unit, n[1], rest[0])),
                "rd" => bits(writer.client().read_discrete_inputs(unit, n[1], rest[0])),
                "rh" => words(writer.client().read_holding_registers(unit, n[1], rest[0])),
                "ri" => words(writer.client().read_input_registers(unit, n[1], rest[0])),
                "wc" => wrote(writer.write_coil(unit, n[1], rest[0] != 0)),
                "wr" => wrote(writer.write_register(unit, n[1], rest[0])),
                "wcs" => wrote(writer.write_coils(
                    unit,
                    n[1],
                    &rest.iter().map(|v| *v != 0).collect::<Vec<bool>>(),
                )),
                "wrs" => wrote(writer.write_registers(unit, n[1], rest)),
                _ => String::from("?"),
            };
            slowest = slowest.max(one.elapsed());
            writeln!(out, "{}", answer.trim_end()).unwrap();
        }
        times += 1;
        if times == 2 {
            second = out.clone();
        }
        assert!(times < 3 || out == second, "the device gave something else");
    }
    eprintln!("{} requests in {:?}, the slowest {:?}", times * text.lines().count(), begun.elapsed(), slowest);
    print!("{}", out);
}
