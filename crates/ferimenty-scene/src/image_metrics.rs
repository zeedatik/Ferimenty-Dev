//! Métricas de PNG para el arnés y para la futura comprobación tras la captura.

use std::{collections::VecDeque, io::Cursor};

use ferimenty_domain::ShotMetrics;
use image::{ImageFormat, ImageReader, Limits, Rgb, RgbImage, imageops::FilterType};

const MAX_SIDE: u32 = 4096;
const WINDOW: usize = 5;
const ALMOST_IDENTICAL: f32 = 0.08;
const MIN_VISIBLE_DELTA: u8 = 8;

/// Contrafactuales alineados con el cuadro original, con la misma resolución y aspecto.
/// Cada PNG debe provenir de la misma composición y variar solo en las capas ocultas.
#[derive(Debug, Default)]
pub struct PngReferences<'a> {
    /// Se oculta el sujeto dejando fondo, rótulos y demás objetos.
    pub without_subject: Option<&'a [u8]>,
    /// Se oculta todo el contenido narrativo dejando fondo y rótulos editoriales.
    pub without_content: Option<&'a [u8]>,
}

/// Contiene exclusivamente las huellas de los cuatro cuadros anteriores de una secuencia.
#[derive(Debug, Default)]
pub struct ImageSequence {
    previous: VecDeque<Fingerprint>,
}

impl ImageSequence {
    /// El área se obtiene de los píxeles que cambia el sujeto. Sin PNG de referencia se omite.
    /// Un par se cuenta una sola vez, en el cuadro posterior, dentro de la ventana de cinco.
    /// El piso opcional de altura se expresa como fracción del alto del cuadro.
    pub fn measure(
        &mut self,
        png: &[u8],
        references: PngReferences<'_>,
        min_subject_height: Option<f32>,
    ) -> Result<ShotMetrics, String> {
        if min_subject_height.is_some_and(|floor| !(0.0..=1.0).contains(&floor)) {
            return Err("el piso de altura debe estar entre 0 y 1".into());
        }
        let frame = decode(png)?;
        let subject = references
            .without_subject
            .map(|png| difference(&frame, png))
            .transpose()?;
        let content = references
            .without_content
            .map(|png| difference(&frame, png))
            .transpose()?;

        let fingerprint = Fingerprint::new(&frame);
        let novelty = self.novelty(&fingerprint);
        if self.previous.len() == WINDOW - 1 {
            self.previous.pop_front();
        }
        self.previous.push_back(fingerprint);
        let area = frame.width() * frame.height();
        Ok(ShotMetrics {
            subject_area: subject.map(|diff| diff.pixels as f32 / area as f32),
            sticker: subject.zip(min_subject_height).map(|(diff, floor)| {
                diff.pixels > 0 && (diff.height as f32 / frame.height() as f32) < floor
            }),
            empty_frame: content.map(|diff| diff.pixels == 0),
            ..novelty
        })
    }

    /// Comprueba una captura candidata sin añadirla a la ventana. Un segundo PNG del mismo
    /// plano se compara contra los mismos cuatro cuadros aprobados.
    pub fn preview_novelty(&self, png: &[u8]) -> Result<ShotMetrics, String> {
        Ok(self.novelty(&Fingerprint::new(&decode(png)?)))
    }

    fn novelty(&self, fingerprint: &Fingerprint) -> ShotMetrics {
        let frame_novelty = self.previous.back().map(|last| last.distance(fingerprint));
        let pairs = self
            .previous
            .iter()
            .filter(|previous| previous.distance(fingerprint) < ALMOST_IDENTICAL)
            .count() as u32;
        ShotMetrics {
            frame_novelty,
            dup_in_window: Some(pairs),
            ..ShotMetrics::default()
        }
    }
}

/// Verifica la decodificación completa y las dimensiones antes de sustituir una captura.
pub fn valid_dimensions(png: &[u8], width: u32, height: u32) -> bool {
    decode(png).is_ok_and(|image| image.dimensions() == (width, height))
}

fn decode(png: &[u8]) -> Result<RgbImage, String> {
    let mut reader = ImageReader::with_format(Cursor::new(png), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|error| format!("PNG: {error}"))?;
    let mut rgb = image.to_rgb8();
    if image.color().has_alpha() {
        // Chromium suele emitir PNG opaco. Las fuentes con alfa se componen sobre blanco.
        for (pixel, original) in rgb.pixels_mut().zip(image.to_rgba8().pixels()) {
            let alpha = u16::from(original[3]);
            for channel in &mut pixel.0 {
                *channel = ((u16::from(*channel) * alpha + 255 * (255 - alpha)) / 255) as u8;
            }
        }
    }
    Ok(rgb)
}

#[derive(Clone, Copy)]
struct Difference {
    pixels: u32,
    height: u32,
}

fn difference(frame: &RgbImage, reference: &[u8]) -> Result<Difference, String> {
    let reference = decode(reference)?;
    if frame.dimensions() != reference.dimensions() {
        return Err("el PNG de referencia no coincide en dimensiones".into());
    }
    let mut pixels = 0;
    let mut rows = None;
    for ((_, y, original), comparison) in frame.enumerate_pixels().zip(reference.pixels()) {
        if original
            .0
            .iter()
            .zip(comparison.0)
            .any(|(&a, b)| a.abs_diff(b) >= MIN_VISIBLE_DELTA)
        {
            pixels += 1;
            let (top, _) = rows.get_or_insert((y, y));
            rows = Some((*top, y));
        }
    }
    Ok(Difference {
        pixels,
        height: rows.map_or(0, |(top, bottom)| bottom - top + 1),
    })
}

#[derive(Debug)]
struct Fingerprint {
    dhash: u64,
    thumbnail: [Rgb<u8>; 9 * 8],
}

impl Fingerprint {
    fn new(frame: &RgbImage) -> Self {
        let rgb = image::imageops::resize(frame, 9, 8, FilterType::Triangle);
        let luma = |x, y| {
            let [r, g, b] = rgb.get_pixel(x, y).0.map(u32::from);
            54 * r + 183 * g + 19 * b
        };
        let mut dhash = 0;
        for y in 0..8 {
            for x in 0..8 {
                dhash = (dhash << 1) | u64::from(luma(x, y) > luma(x + 1, y) + 3 * 256);
            }
        }
        let mut thumbnail = [Rgb([0; 3]); 72];
        for (target, pixel) in thumbnail.iter_mut().zip(rgb.pixels()) {
            *target = *pixel;
        }
        Self { dhash, thumbnail }
    }

    fn distance(&self, other: &Self) -> f32 {
        let shape = (self.dhash ^ other.dhash).count_ones() as f32 / 64.0;
        // Un dHash de luminancia solo confunde superficies planas de distinto color.
        let rgb_delta: u32 = self
            .thumbnail
            .iter()
            .zip(&other.thumbnail)
            .flat_map(|(a, b)| a.0.into_iter().zip(b.0))
            .map(|(a, b)| u32::from(a.abs_diff(b)))
            .sum();
        let color = rgb_delta as f32 / (72.0 * 3.0 * 255.0);
        shape.max(color)
    }
}

fn open(bytes: &[u8]) -> Result<image::ImageReader<std::io::Cursor<&[u8]>>, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err("La imagen no es un PNG ni un JPG.".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader)
}

/// Tamaño de un PNG o JPG, sin decodificarlo.
pub fn dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    open(bytes)?
        .into_dimensions()
        .map_err(|e| format!("La imagen no se puede leer: {e}"))
}

/// PNG o JPG terminado al tamaño exacto del lienzo. Una diferencia de proporción de hasta el 3 % se recorta por
/// igual en los bordes; más que eso se rechaza para no cortar lo que la imagen muestra.
pub fn fit_cover(bytes: &[u8], canvas: (u32, u32)) -> Result<Vec<u8>, String> {
    let picture = open(bytes)?
        .decode()
        .map_err(|e| format!("La imagen no se puede leer: {e}"))?;
    let (w, h) = (picture.width(), picture.height());
    let (have, want) = (
        f64::from(w) / f64::from(h.max(1)),
        f64::from(canvas.0) / f64::from(canvas.1.max(1)),
    );
    if (have / want - 1.).abs() > 0.03 {
        return Err(format!(
            "La portada mide {w}x{h} y el video {}x{}: la proporción no coincide.",
            canvas.0, canvas.1
        ));
    }
    // Ya está como debe: se guarda el mismo archivo, sin recodificar.
    let png = image::guess_format(bytes).is_ok_and(|f| f == image::ImageFormat::Png);
    if (w, h) == canvas && png && !picture.color().has_alpha() {
        return Ok(bytes.to_vec());
    }
    let fitted = if (w, h) == canvas {
        picture
    } else {
        picture.resize_to_fill(canvas.0, canvas.1, image::imageops::FilterType::Lanczos3)
    };
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(fitted.to_rgb8())
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Codifica un fotograma RGB de 8 bits sin cabecera como PNG.
pub fn rgb_to_png(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    if rgb.len() as u64 != u64::from(width) * u64::from(height) * 3 {
        return Err("Tamaño RGB inesperado".into());
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(png)
}

/// Convierte a PNG un fotograma JPEG de un motor sin salida RGB.
pub fn jpeg_to_png(jpeg: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let mut reader = ImageReader::with_format(Cursor::new(jpeg), ImageFormat::Jpeg);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let frame = reader.decode().map_err(|e| e.to_string())?.to_rgb8();
    let (width, height) = frame.dimensions();
    Ok((rgb_to_png(&frame, width, height)?, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(image: RgbImage) -> Vec<u8> {
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, ImageFormat::Png).unwrap();
        png.into_inner()
    }

    #[test]
    fn measures_visible_subject_excluding_titles_in_three_formats() {
        for (width, height) in [(9, 16), (16, 16), (16, 9)] {
            let mut title_only = RgbImage::from_pixel(width, height, Rgb([255; 3]));
            title_only.put_pixel(0, 0, Rgb([0; 3]));
            let mut drawing = title_only.clone();
            for y in 2..5 {
                for x in 2..5 {
                    drawing.put_pixel(x, y, Rgb([0; 3]));
                }
            }
            let reference = encode(title_only);
            let with_drawing = encode(drawing);
            let mut sequence = ImageSequence::default();
            let measured = sequence
                .measure(
                    &with_drawing,
                    PngReferences {
                        without_subject: Some(&reference),
                        without_content: Some(&reference),
                    },
                    Some(0.18),
                )
                .unwrap();
            assert_eq!(measured.subject_area, Some(9.0 / (width * height) as f32));
            assert_eq!(measured.sticker, Some(false));
            assert_eq!(measured.empty_frame, Some(false));
            assert_eq!(measured.frame_novelty, None);
            let title_only = sequence
                .measure(
                    &reference,
                    PngReferences {
                        without_content: Some(&reference),
                        ..PngReferences::default()
                    },
                    Some(0.18),
                )
                .unwrap();
            assert_eq!(title_only.empty_frame, Some(true));
            assert_eq!(title_only.subject_area, None);
        }
    }

    #[test]
    fn uses_height_for_stickers_and_area_for_coverage() {
        let reference = RgbImage::from_pixel(100, 100, Rgb([255; 3]));
        let mut frame = reference.clone();
        for y in 0..17 {
            for x in 0..100 {
                frame.put_pixel(x, y, Rgb([0; 3]));
            }
        }
        let reference = encode(reference);
        let drawing = encode(frame.clone());
        let refs = || PngReferences {
            without_subject: Some(&reference),
            ..PngReferences::default()
        };
        let mut sequence = ImageSequence::default();
        let before = sequence.measure(&drawing, refs(), Some(0.18)).unwrap();
        for x in 0..100 {
            frame.put_pixel(x, 17, Rgb([0; 3]));
        }
        let at_floor = sequence
            .measure(&encode(frame), refs(), Some(0.18))
            .unwrap();
        assert_eq!(before.sticker, Some(true));
        assert_eq!(before.subject_area, Some(0.17));
        assert_eq!(at_floor.sticker, Some(false));
        assert_eq!(at_floor.subject_area, Some(0.18));
    }

    #[test]
    fn deduplicates_pairs_over_the_previous_four_frames() {
        let solid = |color| encode(RgbImage::from_pixel(9, 8, Rgb([color; 3])));
        let mut sequence = ImageSequence::default();
        for (color, expected) in [
            (0, 0),
            (0, 1),
            (64, 0),
            (128, 0),
            (192, 0),
            (255, 0),
            (0, 0),
        ] {
            let metrics = sequence
                .measure(&solid(color), PngReferences::default(), None)
                .unwrap();
            assert_eq!(metrics.dup_in_window, Some(expected));
            if expected == 1 {
                assert_eq!(metrics.frame_novelty, Some(0.0));
            }
        }
    }

    #[test]
    fn tiny_gradients_do_not_make_a_repeated_frame_novel() {
        let flat = RgbImage::from_pixel(90, 80, Rgb([160; 3]));
        let gradient = RgbImage::from_fn(90, 80, |x, _| Rgb([160 - (x / 10) as u8; 3]));
        let mut sequence = ImageSequence::default();
        sequence
            .measure(&encode(flat), PngReferences::default(), None)
            .unwrap();
        let repeated = sequence
            .measure(&encode(gradient), PngReferences::default(), None)
            .unwrap();
        assert_eq!(repeated.dup_in_window, Some(1));
    }

    #[test]
    fn png_guard_keeps_rejected_candidates_out_of_the_window() {
        let original = encode(RgbImage::from_pixel(16, 9, Rgb([0; 3])));
        let alternative = encode(RgbImage::from_pixel(16, 9, Rgb([255; 3])));
        let mut sequence = ImageSequence::default();
        sequence
            .measure(&original, PngReferences::default(), None)
            .unwrap();
        for _ in 0..2 {
            let issue = crate::continuity::png_repeat_finding(&sequence, &original)
                .unwrap()
                .unwrap();
            assert_eq!(issue.code, "repetition_blocked");
            assert_eq!(
                sequence.preview_novelty(&original).unwrap().dup_in_window,
                Some(1)
            );
        }
        assert!(
            crate::continuity::png_repeat_finding(&sequence, &alternative)
                .unwrap()
                .is_none()
        );
        assert!(crate::continuity::png_repeat_finding(&sequence, b"incorrecto").is_err());
        assert_eq!(
            sequence
                .measure(&alternative, PngReferences::default(), None)
                .unwrap()
                .frame_novelty,
            Some(1.0)
        );
    }

    #[test]
    fn a_failed_measurement_does_not_advance_the_sequence() {
        let good = encode(RgbImage::from_pixel(16, 9, Rgb([255; 3])));
        let small = encode(RgbImage::from_pixel(9, 9, Rgb([255; 3])));
        let mut sequence = ImageSequence::default();
        assert!(
            sequence
                .measure(
                    &good,
                    PngReferences {
                        without_content: Some(&small),
                        ..PngReferences::default()
                    },
                    None
                )
                .is_err()
        );
        assert!(
            sequence
                .measure(b"fake", PngReferences::default(), None)
                .is_err()
        );
        assert_eq!(
            sequence
                .measure(&good, PngReferences::default(), None)
                .unwrap()
                .frame_novelty,
            None
        );
    }
}
