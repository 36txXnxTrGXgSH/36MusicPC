//! Lecture d'images de tous formats. Ce que Rust ne décode pas passe par le composant de Windows
//! (HEIC, AVIF, RAW…), qui dépend des extensions installées sur le PC.

use egui::Color32;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use std::io::Read;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::HSTRING;

/// Formats décodés par l'application elle-même.
const NATIVE: [&str; 27] = [
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "webp", "gif", "bmp", "dib", "tif", "tiff", "tga", "ico",
    "qoi", "pnm", "pbm", "pgm", "ppm", "pam", "dds", "hdr", "exr", "ff", "farbfeld", "svg", "svgz",
];
/// Formats confiés à Windows.
const SYSTEM: [&str; 22] = [
    "heic", "heif", "hif", "avif", "jxl", "jxr", "wdp", "hdp", "cr2", "cr3", "crw", "nef", "nrw", "arw",
    "srw", "dng", "raf", "orf", "rw2", "pef", "cur", "3fr",
];

pub fn extensions() -> Vec<&'static str> {
    NATIVE.iter().chain(&SYSTEM).copied().collect()
}

pub fn is_picture(p: &Path) -> bool {
    let e = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    NATIVE.contains(&e.as_str()) || SYSTEM.contains(&e.as_str())
}

/// Images d'un dossier, par nom.
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut all: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| is_picture(p)).collect();
    all.sort();
    all
}

/// Mémoire au plus pour une image ou un dessin décompressé. Au-delà, le fichier est piégé ou démesuré.
const LARGEST: u64 = 512 << 20;
const LARGEST_DRAWING: u64 = 64 << 20;

/// Décode une image, redressée selon son étiquette d'orientation, `max` pixels au plus de côté.
pub fn load(path: &Path, max: u32) -> Option<RgbaImage> {
    let svg = path.extension().is_some_and(|e| e.to_string_lossy().to_lowercase().starts_with("svg"));
    if svg {
        return vector(path, max);
    }
    let img = native(path).or_else(|| match system(path, max) {
        Ok(i) => Some(DynamicImage::ImageRgba8(i)),
        Err(e) => {
            tracing::warn!("image illisible : {} : {e}", path.display());
            None
        }
    })?;
    Some(if img.width().max(img.height()) > max { img.thumbnail(max, max) } else { img }.to_rgba8())
}

fn native(path: &Path) -> Option<DynamicImage> {
    let mut decoder = ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    // Quelques octets suffisent pour annoncer une image immense : Windows, lui, la lit déjà réduite.
    if decoder.total_bytes() > LARGEST {
        return None;
    }
    let turn = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(t) = turn {
        img.apply_orientation(t);
    }
    Some(img)
}

fn vector(path: &Path, max: u32) -> Option<RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let mut raw = Vec::new();
    std::fs::File::open(path).ok()?.take(LARGEST_DRAWING).read_to_end(&mut raw).ok()?;
    if raw.starts_with(&[0x1f, 0x8b]) {
        let mut open = Vec::new();
        flate2::read::GzDecoder::new(&raw[..]).take(LARGEST_DRAWING).read_to_end(&mut open).ok()?;
        raw = open;
    }
    let mut o = usvg::Options::default();
    // Un dessin peut citer un autre fichier, y compris sur un serveur : rien n'est jamais ouvert.
    o.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_str(std::str::from_utf8(&raw).ok()?, &o).ok()?;
    let size = tree.size();
    let k = max.min(2048) as f32 / size.width().max(size.height());
    let (w, h) = ((size.width() * k).ceil().max(1.0) as u32, (size.height() * k).ceil().max(1.0) as u32);
    let mut map = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    let px = map.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    RgbaImage::from_raw(w, h, px.collect())
}

fn system(path: &Path, max: u32) -> windows::core::Result<RgbaImage> {
    // SAFETY : appels COM sur ce fil ; chaque tampon passé vit pendant l'appel et a la taille annoncée.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let name = HSTRING::from(path.as_os_str());
        let d = f.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = d.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let k = (f64::from(max) / f64::from(w.max(h).max(1))).min(1.0);
        let (w, h) = (((f64::from(w) * k) as u32).max(1), ((f64::from(h) * k) as u32).max(1));
        let scaler = f.CreateBitmapScaler()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut data = vec![0u8; w as usize * h as usize * 4];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        RgbaImage::from_raw(w, h, data).ok_or_else(windows::core::Error::empty)
    }
}

/// Teinte la plus présente, en favorisant les couleurs vives sur les gris.
pub fn dominant(pixels: impl Iterator<Item = [u8; 3]>) -> Color32 {
    let mut bins = [([0f32; 3], 0f32); 512];
    for p in pixels.step_by(5) {
        let i = usize::from(p[0] >> 5) << 6 | usize::from(p[1] >> 5) << 3 | usize::from(p[2] >> 5);
        let (max, min) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        let vivid = f32::from(max - min) / 255.0;
        let light = f32::from(max) / 255.0;
        let weight = 0.05 + vivid * light.min(0.8);
        for (sum, v) in bins[i].0.iter_mut().zip(p) {
            *sum += f32::from(v) * weight;
        }
        bins[i].1 += weight;
    }
    let best = bins.iter().max_by(|a, b| a.1.total_cmp(&b.1));
    best.filter(|b| b.1 > 0.0).map_or(Color32::GRAY, |(sum, w)| {
        let c = sum.map(|v| (v / w).round() as u8);
        Color32::from_rgb(c[0], c[1], c[2])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_formats_are_read() {
        let d = tempfile::tempdir().unwrap();
        let mut img = image::RgbImage::new(40, 20);
        img.pixels_mut().for_each(|p| p.0 = [200, 40, 30]);
        let img = DynamicImage::ImageRgb8(img);
        for e in ["jpg", "png", "webp", "gif", "bmp", "tiff", "tga", "qoi", "ppm", "ico"] {
            let p = d.path().join(format!("a.{e}"));
            if e == "gif" || e == "ico" || e == "webp" {
                img.to_rgba8().save(&p).unwrap();
            } else {
                img.save(&p).unwrap();
            }
            let r = load(&p, 32).unwrap_or_else(|| panic!("{e}"));
            assert_eq!(r.dimensions(), (32, 16), "{e}");
            assert!(r.get_pixel(5, 5)[0] > 180, "{e}");
        }
        let svg = d.path().join("a.svg");
        std::fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#c8281e"/></svg>"##,
        )
        .unwrap();
        assert!(load(&svg, 64).unwrap().get_pixel(5, 5)[0] > 180);
        // Le relais de Windows, sur un format qu'il connaît à coup sûr.
        assert_eq!(system(&d.path().join("a.png"), 20).unwrap().dimensions(), (20, 10));
        std::fs::write(d.path().join("faux.jpg"), b"non").unwrap();
        assert!(load(&d.path().join("faux.jpg"), 64).is_none());
        assert_eq!(list(d.path()).len(), 12);
    }

    #[test]
    fn a_drawing_never_opens_another_file() {
        let d = tempfile::tempdir().unwrap();
        let red = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#f00"/></svg>"##;
        std::fs::write(d.path().join("autre.svg"), red).unwrap();
        let drawing = |href: &str| {
            let p = d.path().join("a.svg");
            let text = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><image width="20" height="20" href="{href}"/></svg>"#
            );
            std::fs::write(&p, text).unwrap();
            load(&p, 20).unwrap().get_pixel(10, 10)[3]
        };
        let near = d.path().join("autre.svg").display().to_string();
        assert_eq!((drawing(&near), drawing("autre.svg")), (0, 0));
        let inside = red.replace('#', "%23").replace('<', "%3C").replace('"', "'");
        assert_eq!(
            drawing(&format!("data:image/svg+xml;utf8,{inside}")),
            255,
            "une image incluse reste visible"
        );
    }

    #[test]
    fn huge_pictures_are_refused_before_decoding() {
        let d = tempfile::tempdir().unwrap();
        // GIF de 65 535 pixels de côté, en quelques octets.
        let mut gif = b"GIF89a\xff\xff\xff\xff\x80\0\0\0\0\0\xff\xff\xff".to_vec();
        gif.extend(b"\x2c\0\0\0\0\xff\xff\xff\xff\0\x02\x02\x44\x01\0\x3b");
        let p = d.path().join("a.gif");
        std::fs::write(&p, &gif).unwrap();
        assert!(native(&p).is_none());
        assert!(crate::film::frames(&p).is_none());
        // 256 Mo d'espaces dans un dessin compressé d'un mégaoctet.
        let p = d.path().join("a.svgz");
        let mut z =
            flate2::write::GzEncoder::new(std::fs::File::create(&p).unwrap(), flate2::Compression::fast());
        (0..256).for_each(|_| std::io::Write::write_all(&mut z, &vec![b' '; 1 << 20]).unwrap());
        z.finish().unwrap();
        assert!(load(&p, 64).is_none());
    }

    #[test]
    fn dominant_prefers_vivid_colors() {
        let gray = std::iter::repeat_n([120, 120, 120], 700);
        let red = std::iter::repeat_n([210, 30, 40], 300);
        let c = dominant(gray.chain(red));
        assert!(c.r() > 180 && c.g() < 60, "{c:?}");
    }
}
