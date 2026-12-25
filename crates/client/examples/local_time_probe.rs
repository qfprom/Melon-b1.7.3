//! Prints the time zone's offset for each moment on standard input, in milliseconds. For tools/test_local_time_parity.py.
//! With the argument `dates`, the lines are a region and a moment, and the answers are what the world list shows.
//! For tools/test_date_format_parity.py.

use melon_client::gui::dates::short_date;
use melon_client::screenshot::utc_offset;
use std::io::BufRead;

fn main() {
    let dates = std::env::args().nth(1).as_deref() == Some("dates");
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if dates {
            let (region, moment) = line.trim_end().split_once(' ').expect("a region and a moment");
            println!("{}", short_date(moment.parse().expect("a number"), region));
        } else {
            println!("{}", utc_offset(line.trim().parse().expect("a number")));
        }
    }
}
