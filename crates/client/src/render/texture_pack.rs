//! Texture packs: zips in the `texturepacks` folder, with the user's jar as the default pack and as the
//! fallback for every file a pack leaves out.

use super::batch::Renderer;
use super::jar::{decode_png, Archive, Image};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Longest description line a pack can show.
const LINE_LENGTH: usize = 34;
const UNKNOWN_ICON: &str = "gui/unknown_pack.png";

#[derive(Clone, Debug)]
pub struct TexturePack {
    /// Zip file name, or `Default`. This is what `options.txt` stores as `skin`.
    pub name: String,
    pub description: [String; 2],
    icon: Option<Image>,
    path: Option<PathBuf>,
    stamp: Option<(u64, SystemTime)>,
}

impl TexturePack {
    fn default_pack() -> Self {
        Self {
            name: "Default".into(),
            description: ["The default look of Minecraft".into(), String::new()],
            icon: Archive::open_default().and_then(|jar| jar.image("pack.png")),
            path: None,
            stamp: None,
        }
    }

    fn read(path: &Path, stamp: Option<(u64, SystemTime)>) -> Self {
        let zip = Archive::open(path);
        let text = zip.as_ref().and_then(|z| z.read("pack.txt")).unwrap_or_default();
        let text = decode_text(&text, CP_THREAD_ACP);
        let mut lines = text.lines().map(|l| l.chars().take(LINE_LENGTH).collect::<String>());
        Self {
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            description: [lines.next().unwrap_or_default(), lines.next().unwrap_or_default()],
            icon: zip.and_then(|z| decode_png(&z.read("pack.png")?)),
            path: Some(path.to_path_buf()),
            stamp,
        }
    }

    pub fn is_default(&self) -> bool {
        self.path.is_none()
    }

    /// Name of the texture that shows the pack.
    pub fn icon_name(&self) -> String {
        match &self.icon {
            Some(_) => format!("texture-pack-icon/{}", self.name),
            None => UNKNOWN_ICON.into(),
        }
    }

    /// Loads the pack's icon. Returns its name, ready to use in a batch.
    pub fn icon_texture(&self, renderer: &mut Renderer) -> String {
        let name = self.icon_name();
        if let Some(icon) = &self.icon {
            renderer.set_texture(&name, icon);
        }
        name
    }
}

/// The code page of the user's region. Java 8 reads text files in it.
const CP_THREAD_ACP: u32 = 3;

/// Text of a file without a stated encoding.
#[cfg(windows)]
fn decode_text(bytes: &[u8], code_page: u32) -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(page: u32, flags: u32, text: *const u8, len: i32, out: *mut u16, room: i32) -> i32;
    }
    // No code page needs more units than there are bytes.
    let mut wide = vec![0u16; bytes.len()];
    let Ok(len) = i32::try_from(bytes.len()) else { return String::new() };
    // SAFETY: both buffers have the sizes that are given.
    let len = unsafe { MultiByteToWideChar(code_page, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    String::from_utf16_lossy(&wide[..len as usize])
}

/// Text of a file without a stated encoding, UTF-8 on these systems.
#[cfg(not(windows))]
fn decode_text(bytes: &[u8], _code_page: u32) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The list behind the texture pack screen.
pub struct TexturePacks {
    folder: PathBuf,
    packs: Vec<TexturePack>,
    selected: String,
}

impl TexturePacks {
    /// Lists `<game_dir>/texturepacks`, creating the folder when missing. `selected` is the name saved in the
    /// options. Call [`TexturePacks::apply`] once to load it.
    pub fn new(game_dir: &Path, selected: &str) -> Self {
        let folder = game_dir.join("texturepacks");
        let _ = std::fs::create_dir_all(&folder);
        let mut packs = Self { folder, packs: vec![TexturePack::default_pack()], selected: selected.into() };
        packs.refresh();
        packs
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The default pack first, then every zip in the folder.
    pub fn list(&self) -> &[TexturePack] {
        &self.packs
    }

    /// Index of the active pack in `list`.
    pub fn selected(&self) -> usize {
        self.packs.iter().position(|p| p.name == self.selected).unwrap_or(0)
    }

    /// Looks at the folder again. Packs that did not change keep their loaded description and icon.
    pub fn refresh(&mut self) {
        let mut old: Vec<TexturePack> = self.packs.drain(1..).collect();
        for entry in std::fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let zip = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
            if !zip || !path.is_file() {
                continue;
            }
            let stamp = entry.metadata().ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
            let known = old.iter().position(|p| p.stamp == stamp && p.path.as_deref() == Some(path.as_path()));
            self.packs.push(match known {
                Some(i) => old.swap_remove(i),
                None => TexturePack::read(&path, stamp),
            });
        }
    }

    /// Switches to a pack and reloads every texture. Returns false when it was already active.
    pub fn select(&mut self, index: usize, renderer: &mut Renderer) -> bool {
        if index == self.selected() || index >= self.packs.len() {
            return false;
        }
        self.selected = self.packs[index].name.clone();
        self.apply(renderer);
        true
    }

    /// Loads the active pack into the renderer. A zip that cannot be read falls back to the jar.
    pub fn apply(&self, renderer: &mut Renderer) {
        let pack = &self.packs[self.selected()];
        renderer.set_texture_pack(pack.path.as_deref().and_then(Archive::open));
    }

    /// Name to store in the options.
    pub fn selected_name(&self) -> &str {
        &self.packs[self.selected()].name
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::render::jar::encode_png;
    use std::io::Write;

    /// Minimal zip with stored (uncompressed) entries.
    pub fn stored_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let at = out.len() as u32;
            let sizes = [(data.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes()].concat();
            let name_len = (name.len() as u16).to_le_bytes();
            out.extend([0x50, 0x4b, 3, 4, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend(sizes.iter().chain(&name_len).chain(&[0, 0]).chain(name.as_bytes()).chain(data));
            dir.extend([0x50, 0x4b, 1, 2, 10, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            dir.extend(sizes.iter().chain(&name_len).chain(&[0; 12]).chain(&at.to_le_bytes()).chain(name.as_bytes()));
        }
        let count = (files.len() as u16).to_le_bytes();
        let start = (out.len() as u32).to_le_bytes();
        out.extend(&dir);
        out.extend([0x50, 0x4b, 5, 6, 0, 0, 0, 0].iter().chain(&count).chain(&count));
        out.extend((dir.len() as u32).to_le_bytes().iter().chain(&start).chain(&[0, 0]));
        out
    }

    fn flat(size: u32, px: [u8; 4]) -> Image {
        Image { width: size, height: size, rgba: px.repeat((size * size) as usize) }
    }

    /// Many packs colour their description, and the sign for it is one byte in the usual code page of Windows.
    #[cfg(windows)]
    #[test]
    fn text_is_read_in_the_code_page_of_the_system() {
        assert_eq!(decode_text(b"\xa7cRed \x80", 1252), "\u{a7}cRed \u{20ac}");
        assert_eq!(decode_text("\u{a7}".as_bytes(), 1252), "\u{c2}\u{a7}");
        assert_eq!(decode_text(b"", CP_THREAD_ACP), "");
        assert_eq!(decode_text(b"plain", CP_THREAD_ACP), "plain");
    }

    #[test]
    fn pack_overrides_jar_and_falls_back() {
        let root = std::env::temp_dir().join(format!("melon-pack-test-{}", std::process::id()));
        let folder = root.join("texturepacks");
        std::fs::create_dir_all(&folder).unwrap();
        let red = encode_png(&flat(16, [255, 0, 0, 255]));
        let text = b"A line that is much longer than the screen can show\nSecond\n".to_vec();
        std::fs::write(folder.join("Red.ZIP"), stored_zip(&[("terrain.png", red.clone()), ("pack.txt", text), ("pack.png", red)]))
            .unwrap();
        std::fs::write(folder.join("broken.zip"), b"not a zip").unwrap();
        std::fs::write(folder.join("notes.txt"), b"ignored").unwrap();

        let mut packs = TexturePacks::new(&root, "Default");
        assert_eq!(packs.list().len(), 3);
        assert_eq!(packs.selected(), 0);
        let red = packs.list().iter().position(|p| p.name == "Red.ZIP").unwrap();
        assert_eq!(packs.list()[red].description, ["A line that is much longer than th", "Second"]);

        let mut r = match Renderer::try_offscreen(16, 16) {
            Ok(r) => r,
            Err(e) if e.starts_with("No graphics card") => {
                // Written straight to the stream, because the test runner hides what a passing test prints.
                let _ = writeln!(std::io::stderr(), "SKIPPED the second half of pack_overrides_jar_and_falls_back: {e}");
                std::fs::remove_dir_all(root).unwrap();
                return;
            }
            Err(e) => panic!("{e}"),
        };
        assert_eq!(packs.list()[red].icon_texture(&mut r), "texture-pack-icon/Red.ZIP");
        let jar = r.image("terrain.png");
        let clouds = r.image("environment/clouds.png");
        let before = r.texture_generation();
        assert!(packs.select(red, &mut r));
        assert!(!packs.select(red, &mut r));
        assert_eq!(r.image("terrain.png").unwrap().pixel(3, 3), [255, 0, 0, 255]);
        assert_eq!(r.image("environment/clouds.png"), clouds);
        assert_ne!(r.texture_generation(), before);
        assert!(packs.select(0, &mut r));
        assert_eq!(r.image("terrain.png"), jar);

        std::fs::remove_file(folder.join("Red.ZIP")).unwrap();
        packs.refresh();
        assert_eq!(packs.list().len(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }
}
