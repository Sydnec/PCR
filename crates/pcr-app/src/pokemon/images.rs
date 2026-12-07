//! Les images que dessine le bot : la vitrine (les Pokémon exposés en grille, trois par ligne, une
//! case de `showcase.imageCell` quel que soit leur nombre : une galerie Discord changerait leur
//! taille avec leur nombre) et `/zarbi` (un message écrit en Zarbi sur la pierre des Ruines d'Alpha).
//!
//! Les illustrations se téléchargent par le port `Web`, se réduisent une fois, et restent en cache
//! (borné, les moins récemment servies sortent d'abord) : une vitrine se redessine sans rien
//! retélécharger. Le calcul des pixels part dans `spawn_blocking`, loin de la boucle des
//! interactions. Rien ici ne lève : une image ratée s'omet.

use std::{
    collections::VecDeque,
    io::Cursor,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use futures_util::future::join_all;
use pcr_core::cotd::USER_AGENT;

use crate::outbox::Web;

mod emoji;
pub use emoji::emoji;

/// Illustrations réduites gardées.
const CACHE_SIZE: usize = 200;
/// Une vitrine fait trois cases de large, comme sur le site.
const COLUMNS: usize = 3;
/// La pierre des Ruines d'Alpha : un fond clair, où les Zarbi, gris sombre, se lisent aussi sur le
/// thème sombre de Discord, que la transparence rendrait presque invisibles.
const STONE: [u8; 3] = [0xe8, 0xe2, 0xd0];

/// Une illustration réduite : `size`² pixels RGBA.
type Cell = Arc<Vec<u8>>;

/// Le cache des illustrations réduites, par taille et adresse.
#[derive(Debug, Default)]
pub struct Sprites(Mutex<VecDeque<(String, Cell)>>);

impl Sprites {
    fn get(&self, key: &str) -> Option<Cell> {
        let mut cache = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = cache.iter().position(|(k, _)| k == key)?;
        let entry = cache.remove(at)?;
        let cell = entry.1.clone();
        cache.push_back(entry);
        Some(cell)
    }

    fn put(&self, key: String, cell: Cell) {
        let mut cache = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        cache.retain(|(k, _)| *k != key);
        cache.push_back((key, cell));
        while cache.len() > CACHE_SIZE {
            cache.pop_front();
        }
    }
}

/// Une image décodée en RGBA.
struct Rgba {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    buffer.truncate(info.buffer_size());
    let data = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 0xff])
            .collect(),
        png::ColorType::GrayscaleAlpha => buffer
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buffer.iter().flat_map(|g| [*g, *g, *g, 0xff]).collect(),
        png::ColorType::Indexed => return Err("indexed image left unexpanded".to_owned()),
    };
    Ok(Rgba {
        width: usize::try_from(info.width).map_err(|e| e.to_string())?,
        height: usize::try_from(info.height).map_err(|e| e.to_string())?,
        data,
    })
}

fn encode(width: usize, height: usize, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut out,
        u32::try_from(width).map_err(|e| e.to_string())?,
        u32::try_from(height).map_err(|e| e.to_string())?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(data).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Réduit une image pour qu'elle tienne dans un carré de `size`, centrée. Chaque pixel est la
/// moyenne des pixels qu'il couvre, pondérée par leur opacité : les bords transparents ne
/// noircissent pas le contour (la v1 faisait de même).
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)] // des pixels : quelques centaines par côté, des valeurs de 0 à 255
fn fit(src: &Rgba, size: usize) -> Vec<u8> {
    let scale = src.width.max(src.height) as f64 / size as f64;
    let width = ((src.width as f64 / scale).round() as usize).clamp(1, size);
    let height = ((src.height as f64 / scale).round() as usize).clamp(1, size);
    let left = (size - width) / 2;
    let top = (size - height) / 2;
    let mut out = vec![0; size * size * 4];
    for y in 0..height {
        let y0 = y as f64 * scale;
        let y1 = (y0 + scale).min(src.height as f64);
        for x in 0..width {
            let x0 = x as f64 * scale;
            let x1 = (x0 + scale).min(src.width as f64);
            let (mut color, mut alpha, mut area) = ([0.0_f64; 3], 0.0, 0.0);
            for j in (y0.floor() as usize)..(y1.ceil() as usize) {
                let wy = y1.min(j as f64 + 1.0) - y0.max(j as f64);
                for i in (x0.floor() as usize)..(x1.ceil() as usize) {
                    let weight = wy * (x1.min(i as f64 + 1.0) - x0.max(i as f64));
                    let at = (j * src.width + i) * 4;
                    let opacity = f64::from(src.data[at + 3]) * weight;
                    for (channel, sum) in color.iter_mut().enumerate() {
                        *sum += f64::from(src.data[at + channel]) * opacity;
                    }
                    alpha += opacity;
                    area += weight;
                }
            }
            let to = ((top + y) * size + left + x) * 4;
            if alpha > 0.0 {
                for (channel, sum) in color.iter().enumerate() {
                    out[to + channel] = (sum / alpha).round() as u8;
                }
            }
            out[to + 3] = if area > 0.0 {
                (alpha / area).round() as u8
            } else {
                0
            };
        }
    }
    out
}

/// L'illustration `url` réduite à `size`, du cache ou téléchargée.
async fn cell(
    sprites: &Sprites,
    web: &dyn Web,
    url: &str,
    size: usize,
    timeout: Duration,
) -> Result<Cell, String> {
    let key = format!("{size}|{url}");
    if let Some(cell) = sprites.get(&key) {
        return Ok(cell);
    }
    let bytes = web.bytes(url, USER_AGENT, timeout).await?;
    let cell = tokio::task::spawn_blocking(move || decode(&bytes).map(|image| fit(&image, size)))
        .await
        .map_err(|e| e.to_string())??;
    let cell = Arc::new(cell);
    sprites.put(key, cell.clone());
    Ok(cell)
}

/// Les cellules de `urls`, dans l'ordre ; une illustration injoignable rend son erreur. Une même
/// illustration (six Pikachu) ne se télécharge qu'une fois.
async fn cells(
    sprites: &Sprites,
    web: &dyn Web,
    urls: &[String],
    size: usize,
    timeout: Duration,
) -> Vec<Result<Cell, String>> {
    let mut distinct: Vec<&String> = Vec::new();
    for url in urls {
        if !distinct.contains(&url) {
            distinct.push(url);
        }
    }
    let fetched = join_all(
        distinct
            .iter()
            .map(|url| cell(sprites, web, url, size, timeout)),
    )
    .await;
    urls.iter()
        .map(|url| {
            let at = distinct.iter().position(|known| *known == url).unwrap_or(0);
            fetched[at].clone()
        })
        .collect()
}

fn size_of(value: u32) -> usize {
    usize::try_from(value.max(1)).unwrap_or(1)
}

/// La grille de la vitrine : trois cases de large, la dernière ligne, incomplète, centrée ; une
/// case ratée reste vide.
fn grid(cells: &[Option<Cell>], size: usize) -> Result<Vec<u8>, String> {
    let lines = cells.len().div_ceil(COLUMNS);
    let width = COLUMNS * size;
    let mut data = vec![0; width * lines * size * 4];
    for (index, cell) in cells.iter().enumerate() {
        let Some(cell) = cell else { continue };
        let line = index / COLUMNS;
        let in_line = COLUMNS.min(cells.len() - line * COLUMNS);
        let left = (COLUMNS - in_line) * size / 2 + (index % COLUMNS) * size;
        for y in 0..size {
            let to = ((line * size + y) * width + left) * 4;
            data[to..to + size * 4].copy_from_slice(&cell[y * size * 4..(y + 1) * size * 4]);
        }
    }
    encode(width, lines * size, &data)
}

/// L'image de la vitrine (`urls` : les illustrations des Pokémon exposés, dans l'ordre), ou `None`
/// si aucune n'a pu se lire : la vitrine s'affiche alors sans image plutôt que pas du tout.
pub async fn showcase(app: &crate::App, web: &dyn Web, urls: &[String]) -> Option<Vec<u8>> {
    if urls.is_empty() {
        return None;
    }
    let config = &app.game_config().pokemon.showcase;
    let size = size_of(config.image_cell);
    let timeout = Duration::from_secs(u64::from(config.image_timeout_seconds.max(1)));
    let results = cells(&app.sprites, web, urls, size, timeout).await;
    if let Some(Err(error)) = results.iter().find(|result| result.is_err()) {
        tracing::warn!(%error, "a showcase sprite could not be read");
    }
    if results.iter().all(Result::is_err) {
        return None;
    }
    let cells: Vec<Option<Cell>> = results.into_iter().map(Result::ok).collect();
    match tokio::task::spawn_blocking(move || grid(&cells, size)).await {
        Ok(Ok(png)) => Some(png),
        Ok(Err(error)) => {
            tracing::warn!(%error, "drawing the showcase failed");
            None
        }
        Err(error) => {
            tracing::warn!(%error, "drawing the showcase failed");
            None
        }
    }
}

/// Les lignes de `/zarbi` posées sur la pierre, une marge d'un quart de case autour : les bords des
/// illustrations, semi-transparents, se fondent dans la pierre au lieu de la remplacer.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)] // des canaux de 0 à 255
fn stone(lines: &[Vec<Option<usize>>], cells: &[Cell], size: usize) -> Result<Vec<u8>, String> {
    let margin = (size as f64 / 4.0).round() as usize;
    let columns = lines.iter().map(Vec::len).max().unwrap_or(0);
    let width = columns * size + 2 * margin;
    let height = lines.len() * size + 2 * margin;
    let mut data: Vec<u8> =
        std::iter::repeat_n([STONE[0], STONE[1], STONE[2], 0xff], width * height)
            .flatten()
            .collect();
    for (row, line) in lines.iter().enumerate() {
        for (column, letter) in line.iter().enumerate() {
            let Some(cell) = letter.and_then(|index| cells.get(index)) else {
                continue;
            };
            let (left, top) = (margin + column * size, margin + row * size);
            for y in 0..size {
                for x in 0..size {
                    let from = (y * size + x) * 4;
                    let alpha = f64::from(cell[from + 3]) / 255.0;
                    if alpha == 0.0 {
                        continue;
                    }
                    let to = ((top + y) * width + left + x) * 4;
                    for channel in 0..3 {
                        data[to + channel] = (f64::from(cell[from + channel]) * alpha
                            + f64::from(STONE[channel]) * (1.0 - alpha))
                            .round() as u8;
                    }
                }
            }
        }
    }
    encode(width, height, &data)
}

/// L'image de `/zarbi` : `lines` désigne pour chaque case l'illustration de `urls` à poser (`None` :
/// un blanc entre deux mots). `None` si une seule lettre n'a pas pu se lire : un message à trous
/// ne se publie pas.
pub async fn unown(
    app: &crate::App,
    web: &dyn Web,
    urls: &[String],
    lines: Vec<Vec<Option<usize>>>,
) -> Option<Vec<u8>> {
    let config = &app.game_config().pokemon.unown_text;
    let size = size_of(config.image_cell);
    let timeout = Duration::from_secs(u64::from(config.image_timeout_seconds.max(1)));
    let mut cells = Vec::with_capacity(urls.len());
    for result in self::cells(&app.sprites, web, urls, size, timeout).await {
        match result {
            Ok(cell) => cells.push(cell),
            Err(error) => {
                tracing::warn!(%error, "an unown sprite could not be read");
                return None;
            }
        }
    }
    match tokio::task::spawn_blocking(move || stone(&lines, &cells, size)).await {
        Ok(Ok(png)) => Some(png),
        Ok(Err(error)) => {
            tracing::warn!(%error, "drawing the unown text failed");
            None
        }
        Err(error) => {
            tracing::warn!(%error, "drawing the unown text failed");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: usize, pixel: [u8; 4]) -> Rgba {
        Rgba {
            width: side,
            height: side,
            data: std::iter::repeat_n(pixel, side * side).flatten().collect(),
        }
    }

    /// Une réduction garde la couleur des pixels opaques, et un bord transparent ne la noircit pas.
    #[test]
    fn fitting_averages_by_opacity() {
        let mut image = square(4, [200, 100, 50, 255]);
        for pixel in image.data.chunks_exact_mut(4).step_by(2) {
            pixel.copy_from_slice(&[0, 0, 0, 0]);
        }
        let cell = fit(&image, 2);
        assert_eq!(&cell[..4], &[200, 100, 50, 128]);
        // Plus large que haute : centrée verticalement, le haut reste vide.
        let wide = Rgba {
            width: 4,
            height: 2,
            data: std::iter::repeat_n([9, 9, 9, 255], 8).flatten().collect(),
        };
        let cell = fit(&wide, 4);
        assert_eq!(cell[3], 0);
        assert_eq!(&cell[(4 + 1) * 4..(4 + 1) * 4 + 4], &[9, 9, 9, 255]);
    }

    /// Ce qui s'écrit se relit : quatre Pokémon font deux lignes de trois cases, la seconde centrée.
    #[test]
    fn the_grid_keeps_three_columns_and_centres_the_last_line() {
        let red: Cell = Arc::new(fit(&square(2, [255, 0, 0, 255]), 2));
        let cells = vec![Some(red.clone()), None, Some(red.clone()), Some(red)];
        let png = grid(&cells, 2).expect("png");
        let image = decode(&png).expect("decode");
        assert_eq!((image.width, image.height), (6, 4));
        let at = |x: usize, y: usize| &image.data[(y * 6 + x) * 4..(y * 6 + x) * 4 + 4];
        assert_eq!(at(0, 0), [255, 0, 0, 255]);
        assert_eq!(at(2, 0)[3], 0, "case ratée : vide");
        // Seule sur sa ligne, la quatrième est au milieu.
        assert_eq!(at(0, 2)[3], 0);
        assert_eq!(at(2, 2), [255, 0, 0, 255]);
    }

    #[test]
    fn the_unown_text_sits_on_the_stone() {
        let dark: Cell = Arc::new(fit(&square(4, [0, 0, 0, 255]), 4));
        let png = stone(&[vec![Some(0), None, Some(0)]], &[dark], 4).expect("png");
        let image = decode(&png).expect("decode");
        assert_eq!((image.width, image.height), (3 * 4 + 2, 4 + 2));
        assert_eq!(&image.data[..4], &[STONE[0], STONE[1], STONE[2], 0xff]);
        let at = (14 + 1) * 4;
        assert_eq!(&image.data[at..at + 4], &[0, 0, 0, 0xff]);
    }
}
