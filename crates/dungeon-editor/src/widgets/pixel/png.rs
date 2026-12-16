//! PNG import and export of pixel art. A PNG from disk is untrusted input.

use dungeon_core::model::{Palette, Pixels};
use dungeon_core::paint;
use image::imageops::FilterType;

/// The largest PNG side that import reads, in pixels.
const MAX_SIDE: u32 = 4096;

/// The most memory that decoding one PNG can use, in bytes.
const MAX_ALLOC: u64 = 128 * 1024 * 1024;

/// Ask for a PNG and read it as `w` by `h` pixels matched to `palette`.
///
/// Returns `Ok(None)` when the user cancels.
///
/// # Errors
///
/// Returns a message for the user when the file cannot be read or decoded.
pub fn import(
    w: usize,
    h: usize,
    palette: &Palette,
    max: u8,
    transparent: bool,
) -> Result<Option<Pixels>, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("PNG image", &["png"])
        .pick_file()
    else {
        return Ok(None);
    };

    let fail = |e: &dyn std::fmt::Display| format!("Cannot read {}: {e}", path.display());
    let mut reader = image::ImageReader::open(&path)
        .map_err(|e| fail(&e))?
        .with_guessed_format()
        .map_err(|e| fail(&e))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| fail(&e))?;

    let (tw, th) = (
        u32::try_from(w).map_err(|e| fail(&e))?,
        u32::try_from(h).map_err(|e| fail(&e))?,
    );
    let filter = if img.width() > tw.saturating_mul(2) {
        FilterType::Triangle
    } else {
        FilterType::Nearest
    };
    let rgba = img.resize_exact(tw, th, filter).to_rgba8();

    Ok(Some(paint::from_rgba(
        rgba.as_raw(),
        w,
        h,
        palette,
        max,
        transparent,
    )))
}

/// Ask where to save `px` as a PNG, proposing `name.png`, and write it.
///
/// # Errors
///
/// Returns a message for the user when the file cannot be written.
pub fn export(px: &Pixels, palette: &Palette, max: u8, name: &str) -> Result<(), String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("PNG image", &["png"])
        .set_file_name(format!("{name}.png"))
        .save_file()
    else {
        return Ok(());
    };

    let fail = |e: &dyn std::fmt::Display| format!("Cannot write {}: {e}", path.display());
    let (w, h) = (
        u32::try_from(px.width()).map_err(|e| fail(&e))?,
        u32::try_from(px.height()).map_err(|e| fail(&e))?,
    );
    let rgba = paint::to_rgba(px, palette, max);
    image::save_buffer(&path, &rgba, w, h, image::ExtendedColorType::Rgba8).map_err(|e| fail(&e))
}
