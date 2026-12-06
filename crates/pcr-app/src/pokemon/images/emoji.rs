//! L'image d'un emoji d'application : l'illustration rognée à ce qu'elle montre (les sprites de
//! PokéAPI ont de larges marges transparentes, qui rapetissaient l'emoji), mise au carré, puis
//! agrandie d'un facteur entier, sans lissage : un sprite de 30 px reste net en pixel art, là où
//! Discord l'aurait flouté en l'agrandissant lui-même.

use std::time::Duration;

use pcr_core::cotd::USER_AGENT;

use super::{Rgba, decode, encode, fit};
use crate::outbox::Web;

/// Le plus grand côté qu'accepte Discord pour un emoji.
const MAX_SIDE: usize = 128;

/// L'image `url` prête à téléverser en emoji, ou `None` (téléchargement raté, image vide).
pub async fn emoji(web: &dyn Web, url: &str, timeout: Duration) -> Option<Vec<u8>> {
    let bytes = match web.bytes(url, USER_AGENT, timeout).await {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(%error, url, "downloading an emoji image failed");
            return None;
        }
    };
    let result = tokio::task::spawn_blocking(move || prepare(&bytes)).await;
    match result {
        Ok(Ok(png)) => png,
        Ok(Err(error)) => {
            tracing::warn!(%error, url, "preparing an emoji image failed");
            None
        }
        Err(error) => {
            tracing::warn!(%error, url, "preparing an emoji image panicked");
            None
        }
    }
}

fn prepare(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let image = decode(bytes)?;
    let Some(square) = crop_square(&image) else {
        return Ok(None);
    };
    // Une grande illustration se réduit (moyenne des pixels) ; une petite s'agrandit sans lissage.
    if square.width > MAX_SIDE {
        return encode(MAX_SIDE, MAX_SIDE, &fit(&square, MAX_SIDE)).map(Some);
    }
    let scaled = scale(&square, MAX_SIDE / square.width);
    encode(scaled.width, scaled.height, &scaled.data).map(Some)
}

/// Le plus petit carré qui contient tous les pixels visibles, l'image centrée ; `None` si rien ne
/// se voit.
fn crop_square(image: &Rgba) -> Option<Rgba> {
    let visible = |x: usize, y: usize| image.data[(y * image.width + x) * 4 + 3] > 0;
    let (mut left, mut top, mut right, mut bottom) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..image.height {
        for x in 0..image.width {
            if visible(x, y) {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x);
                bottom = bottom.max(y);
            }
        }
    }
    if left == usize::MAX {
        return None;
    }
    let (width, height) = (right - left + 1, bottom - top + 1);
    let side = width.max(height);
    let (dx, dy) = ((side - width) / 2, (side - height) / 2);
    let mut data = vec![0; side * side * 4];
    for y in 0..height {
        let from = ((top + y) * image.width + left) * 4;
        let to = ((dy + y) * side + dx) * 4;
        data[to..to + width * 4].copy_from_slice(&image.data[from..from + width * 4]);
    }
    Some(Rgba {
        width: side,
        height: side,
        data,
    })
}

/// Agrandit d'un facteur entier, chaque pixel devenant un carré (plus proche voisin).
fn scale(image: &Rgba, factor: usize) -> Rgba {
    if factor <= 1 {
        return Rgba {
            width: image.width,
            height: image.height,
            data: image.data.clone(),
        };
    }
    let (width, height) = (image.width * factor, image.height * factor);
    let mut data = vec![0; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let from = ((y / factor) * image.width + x / factor) * 4;
            let to = (y * width + x) * 4;
            data[to..to + 4].copy_from_slice(&image.data[from..from + 4]);
        }
    }
    Rgba {
        width,
        height,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sprite_is_cropped_squared_and_scaled_under_discord_limit() {
        // 10 × 6, un seul pixel visible en (3, 2) et un en (5, 2) : 3 × 1 utile.
        let mut data = vec![0; 10 * 6 * 4];
        for x in [3, 5] {
            data[(2 * 10 + x) * 4 + 3] = 255;
        }
        let png = encode(10, 6, &data).expect("encode");
        let out = prepare(&png).expect("prepare").expect("visible");
        let image = decode(&out).expect("decode");
        // Carré de 3, agrandi ×42 : 126 px, sous les 128 de Discord.
        assert_eq!((image.width, image.height), (126, 126));
        let empty = encode(4, 4, &[0; 64]).expect("encode");
        assert_eq!(prepare(&empty).expect("prepare"), None);
    }
}
