pub const LINE_CHARS: usize = 15;

#[derive(Debug, Clone, PartialEq)]
pub struct Sign {
    pub lines: [String; 4],
    /// The line with the cursor while the sign editor is open.
    pub editing: Option<usize>,
    /// Signs read from a save cannot be edited.
    pub editable: bool,
}

impl Default for Sign {
    fn default() -> Self { Self { lines: Default::default(), editing: None, editable: true } }
}
