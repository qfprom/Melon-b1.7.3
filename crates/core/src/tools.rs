pub fn tool_speed(tool_id: u16, block_id: u8) -> f32 {
    // Shears special cases (Beta 1.7.3, observed via MiningOracle)
    if tool_id == 359 {
        return match block_id { 18 => 15.0, 30 => 15.0, 35 => 5.0, _ => 1.0 };
    }
    // Sword special case
    if tool_id == 268 {
        return if block_id == 30 { 15.0 } else { 1.0 };
    }
    let effective = match tool_id {
        269|273|256|284|277 => matches!(block_id, 2|3|12|13|60|78|80|82), // shovels
        270|274|257|285|278 => matches!(block_id, 1|4|14|15|16|21|22|24|41|42|43|44|48|56|57|79|87), // pickaxes
        271|275|258|286|279 => matches!(block_id, 5|17|47|54), // axes
        _ => false,
    };
    if !effective { return 1.0; }
    match tool_id {
        269|270|271 => 2.0, // wood
        273|274|275 => 4.0, // stone
        256|257|258 => 6.0, // iron
        277|278|279 => 8.0, // diamond
        284|285|286 => 12.0, // gold
        _ => 1.0,
    }
}

pub fn can_harvest(tool_id: u16, block_id: u8) -> bool {
    // Derived from Beta 1.7.3 oracle (MiningOracle) for tool items.
    match tool_id {
        269|273|256|277|284 => matches!(block_id, 78|80), // shovels: snow/snow_block
        270|285 => matches!(block_id, 1|4|7|16|23|24|43|44|45|48|52|61|62|67|70|71|87|89), // wood/gold pick
        274 => matches!(block_id, 1|4|7|15|16|21|22|23|24|42|43|44|45|48|52|61|62|67|70|71|87|89), // stone pick
        257 => matches!(block_id, 1|4|7|14|15|16|21|22|23|24|41|42|43|44|45|48|52|56|57|61|62|67|70|71|73|74|87|89), // iron pick
        278 => matches!(block_id, 1|4|7|14|15|16|21|22|23|24|41|42|43|44|45|48|49|52|56|57|61|62|67|70|71|73|74|87|89), // diamond pick
        271|275|258|279|286 => false, // axes do not set canHarvest for these blocks in Beta
        359 => matches!(block_id, 30), // shears: cobweb
        268 => matches!(block_id, 30), // sword: cobweb
        0 => true, // hand: approximate (not harness-verified)
        _ => false,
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
