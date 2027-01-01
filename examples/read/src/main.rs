//! read ADDRESS UNIT START COUNT: prints holding registers of a device, as in `read 192.0.2.7:502 1 0 10`. It only reads.
use busframe_client::{Client, Error};
use std::time::Duration;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [address, unit, start, count] = arguments.as_slice() else {
        return usage()
    };
    let (Ok(address), Ok(unit), Ok(start), Ok(count)) = (
        address.parse(),
        unit.parse(),
        start.parse(),
        count.parse(),
    ) else {
        return usage();
    };
    let mut client = match Client::connect(address, Duration::from_secs(2)) {
        Ok(client) => client,
        Err(error) => return stop(&format!("no connection: {}", error)),
    };
    match client.read_holding_registers(unit, start, count) {
        Ok(values) => {
            for (i, value) in values.iter().enumerate() {
                println!("{} {}", start as usize + i, value);
            }
        }
        Err(Error::Exception(code)) => stop(
            &format!("the device answered with exception {}", code),
        ),
        Err(Error::NoSuchRequest) => stop(
            "the protocol has no such request: 1 to 125 registers, and none past 65535",
        ),
        Err(Error::Timeout) => stop("no whole answer in 2 seconds"),
        Err(Error::NotModbus) => stop("what came is not Modbus TCP"),
        Err(Error::WrongAnswer) => stop("the answer is not the one to this request"),
        Err(Error::Lost) | Err(Error::Closed) => stop("the connection is closed"),
    }
}

fn usage() {
    stop("usage: read ADDRESS:PORT UNIT START COUNT");
}

fn stop(why: &str) {
    eprintln!("{}", why);
    std::process::exit(1);
}
