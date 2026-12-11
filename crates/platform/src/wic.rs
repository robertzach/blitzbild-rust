//! Windows Imaging Component als Zusatz-Decoder für Formate, die die eingebauten
//! Decoder nicht lesen (HEIC/HEIF und AVIF mit den Erweiterungen aus dem Microsoft Store,
//! JPEG XR und andere installierte Codecs).

use image::RgbaImage;
use std::path::Path;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{HSTRING, Interface};

/// Liest ein Bild über WIC, verkleinert auf höchstens `max_side` Pixel, mit EXIF-Ausrichtung.
pub fn decode(path: &Path, max_side: u32) -> Option<RgbaImage> {
    match unsafe { decode_inner(path, max_side) } {
        Ok(img) => Some(img),
        Err(e) => {
            log::info!("WIC kann {} nicht lesen: {e}", path.display());
            None
        }
    }
}

unsafe fn decode_inner(path: &Path, max_side: u32) -> windows::core::Result<RgbaImage> {
    unsafe {
        // Mehrfaches Initialisieren im selben Thread ist erlaubt.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(
            &HSTRING::from(path.as_os_str()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let orientation = frame
            .GetMetadataQueryReader()
            .ok()
            .and_then(|reader| {
                let mut value = PROPVARIANT::default();
                reader
                    .GetMetadataByName(&HSTRING::from("System.Photo.Orientation"), &mut value)
                    .ok()?;
                u16::try_from(&value).ok()
            })
            .unwrap_or(1);

        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        let mut source: IWICBitmapSource = frame.cast()?;
        let longest = w.max(h).max(1);
        if max_side > 0 && longest > max_side {
            let scale = max_side as f64 / longest as f64;
            let (sw, sh) = (
                ((w as f64 * scale).round() as u32).max(1),
                ((h as f64 * scale).round() as u32).max(1),
            );
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&source, sw, sh, WICBitmapInterpolationModeFant)?;
            source = scaler.cast()?;
            (w, h) = (sw, sh);
        }
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &source,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut buf = vec![0u8; w as usize * h as usize * 4];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut buf)?;
        let img = RgbaImage::from_raw(w, h, buf)
            .ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))?;
        let mut dynamic = image::DynamicImage::ImageRgba8(img);
        if let Some(o) = image::metadata::Orientation::from_exif(orientation as u8) {
            dynamic.apply_orientation(o);
        }
        Ok(dynamic.into_rgba8())
    }
}
