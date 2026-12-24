//! Chat text rules shared by both ends.

/// Characters beyond printable ASCII that the bitmap font covers and chat accepts.
const EXTRA: &str = "\u{2302}ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»";

/// Whether chat accepts this character. The backquote is not in the font table.
pub fn is_allowed(c: char) -> bool {
    matches!(c, ' '..='_' | 'a'..='~') || EXTRA.contains(c)
}

/// Color code prefix.
pub const SECTION: char = '\u{a7}';
