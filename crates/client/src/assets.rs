use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct RuntimeAssets {
    pub jar: PathBuf,
    pub tmp: PathBuf,
}

impl RuntimeAssets {
    pub fn locate() -> Option<Self> {
        let jar = std::env::var("MELON_BETA_JAR").ok().map(PathBuf::from)
            .filter(|p| p.exists())
            .or_else(|| {
                let default = PathBuf::from(r"C:\Users\liqui\AppData\Roaming\PrismLauncher\libraries\com\mojang\minecraft\b1.7.3\minecraft-b1.7.3-client.jar");
                if default.exists() { Some(default) } else { None }
            })?;
        let tmp = std::env::temp_dir().join("melon-b173-assets");
        let _ = fs::create_dir_all(&tmp);
        Some(Self { jar, tmp })
    }

    pub fn extract(&self, entry: &str) -> Option<PathBuf> {
        let out = self.tmp.join(entry.replace('/', "_"));
        if out.exists() { return Some(out); }
        // Use PowerShell/.NET to extract a single entry from jar (zip)
        let ps = format!(
            "$jar='{}'; $entry='{}'; $out='{}'; Add-Type -AssemblyName System.IO.Compression.FileSystem; $z=[System.IO.Compression.ZipFile]::OpenRead($jar); $e=$z.GetEntry($entry); if($e){{ [System.IO.Compression.ZipFileExtensions]::ExtractToFile($e,$out,$true); 'ok' }} else {{ 'miss' }}; $z.Dispose()",
            self.jar.display().to_string().replace("'","''"),
            entry.replace("'","''"),
            out.display().to_string().replace("'","''"),
        );
        let status = Command::new("powershell").args(["-NoProfile","-Command", &ps]).output().ok()?;
        if String::from_utf8_lossy(&status.stdout).contains("ok") && out.exists() { Some(out) } else { None }
    }

    pub fn load_png_rgba(&self, entry: &str) -> Option<(u32,u32,Vec<u8>)> {
        let path = self.extract(entry)?;
        let data = fs::read(path).ok()?;
        let decoder = png::Decoder::new(std::io::Cursor::new(data));
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let bytes = &buf[..info.buffer_size()];
        let (w,h) = (info.width, info.height);
        let rgba = match info.color_type {
            png::ColorType::Rgba => bytes.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((w*h*4) as usize);
                for c in bytes.chunks_exact(3) { out.extend_from_slice(&[c[0],c[1],c[2],255]); }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity((w*h*4) as usize);
                for c in bytes.chunks_exact(2) { out.extend_from_slice(&[c[0],c[0],c[0],c[1]]); }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity((w*h*4) as usize);
                for &g in bytes { out.extend_from_slice(&[g,g,g,255]); }
                out
            }
            png::ColorType::Indexed => {
                // expand palette
                let palette = reader.info().palette.as_ref()?;
                let trns = reader.info().trns.as_ref();
                let mut out = Vec::with_capacity((w*h*4) as usize);
                for &idx in bytes {
                    let i = idx as usize;
                    let r = palette.get(i*3).copied().unwrap_or(0);
                    let g = palette.get(i*3+1).copied().unwrap_or(0);
                    let b = palette.get(i*3+2).copied().unwrap_or(0);
                    let a = trns.and_then(|t| t.get(i).copied()).unwrap_or(255);
                    out.extend_from_slice(&[r,g,b,a]);
                }
                out
            }
        };
        Some((w,h,rgba))
    }
}
