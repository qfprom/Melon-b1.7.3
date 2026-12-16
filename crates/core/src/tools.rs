pub fn tool_speed(tool_id: u16, block_id: u8) -> f32 {
    let base = match tool_id {
        270|274|257|285|278 => match block_id {1|4|14|15|16|21|22|23|41|42|43|44|45|48|49|56|57|61|62|67|71|73|74=>true,_=>false},
        271|275|258|286|279 => match block_id {5|17|47|53|54|58|63|64|68|72|85=>true,_=>false},
        269|273|256|284|277 => match block_id {2|3|12|13|60|82=>true,_=>false},
        _ => false,
    };
    if !base { return 1.0; }
    match tool_id {
        269|270|271 => 2.0, // wood
        273|274|275 => 4.0, // stone
        256|257|258 => 6.0, // iron
        277|278|279 => 8.0, // diamond
        284|285|286 => 12.0, // gold
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speed_basics() {
        assert_eq!(tool_speed(0,1), 1.0);
        assert!(tool_speed(278,1) > tool_speed(270,1));
        assert!(tool_speed(274,1) > 1.0);
    }
}
