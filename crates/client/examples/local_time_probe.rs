//! Prints the time zone's offset for each moment on standard input, in milliseconds. For tools/test_local_time_parity.py.

use melon_client::screenshot::utc_offset;
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        println!("{}", utc_offset(line.trim().parse().expect("a number")));
    }
}
