//! Chargement et affichage de la bannière Ghostrider.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Cursor,
    sync::{Arc, OnceLock},
    thread,
};

use eframe::egui::{
    self, pos2, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Ui, Vec2,
};
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::{archive::Archive, library::ModId, net, storage};

/// Adresses de la bannière Ghostrider, essayées dans l'ordre.
const GHOSTRIDER_URLS: [&str; 2] = [
    "https://external-content.duckduckgo.com/iu/?u=https%3A%2F%2Fwww.motard-geek.fr%2Fimages%2F201112%2Fghost-rider-666-wheel-out.jpg&f=1&nofb=1&ipt=2ca1950f910f4397173d336f2ee028e6940fecb7081392255c7c54c4bb1438a3&ipo=images",
    "https://www.motard-geek.fr/images/201112/ghost-rider-666-wheel-out.jpg",
];

/// Au-delà, certaines cartes graphiques refusent la texture.
const MAX_SIDE: u32 = 2560;

/// La bannière Ghostrider, chargée en arrière-plan.
pub struct Banner(Arc<OnceLock<TextureHandle>>);

impl Banner {
    pub fn load(ctx: &egui::Context) -> Self {
        let banner = Arc::new(OnceLock::new());
        let (slot, ctx) = (banner.clone(), ctx.clone());
        thread::spawn(move || {
            if let Some(image) = load_ghostrider() {
                let _ = slot.set(upload(&ctx, image));
                ctx.request_repaint();
            }
        });
        Self(banner)
    }

    /// `None` tant qu'elle n'est pas chargée, ou si elle est introuvable.
    pub fn get(&self) -> Option<&TextureHandle> {
        self.0.get()
    }
}

/// Le cache d'abord, sinon le réseau, sinon rien.
fn load_ghostrider() -> Option<DynamicImage> {
    // Changer les adresses change le nom du fichier, donc ignore l'ancien cache.
    let mut hasher = DefaultHasher::new();
    GHOSTRIDER_URLS.hash(&mut hasher);
    let cache = storage::data_dir().join(format!("ghostrider-{:x}", hasher.finish()));

    let cached = fs::read(&cache).ok().and_then(|bytes| decode(&bytes).ok());
    cached.or_else(|| {
        GHOSTRIDER_URLS.iter().find_map(|url| {
            let bytes = net::download(url).ok()?;
            let image = decode(&bytes).ok()?;
            // Sans cache, l'image sera simplement retéléchargée la prochaine fois.
            let _ = fs::create_dir_all(storage::data_dir()).and_then(|()| fs::write(&cache, bytes));
            Some(image)
        })
    })
}

/// La bannière d'un mod, lue dans son zip.
pub fn mod_banner(ctx: &egui::Context, id: ModId) -> Option<TextureHandle> {
    let mut archive = Archive::open(&storage::archive_path(id)).ok()?;
    let path = archive.manifest.banner.clone()?;
    texture(ctx, &archive.image(&path)?)
}

pub fn texture(ctx: &egui::Context, bytes: &[u8]) -> Option<TextureHandle> {
    Some(upload(ctx, decode(bytes).ok()?))
}

/// Taille de l'image entière, la plus grande possible dans `max`.
pub fn fit(texture: &TextureHandle, max: Vec2) -> Vec2 {
    let size = texture.size_vec2();
    size * (max.x / size.x).min(max.y / size.y)
}

/// Dessine l'image entière au centre de `rect`, sans jamais la recadrer.
/// Renvoie la zone qu'elle occupe.
pub fn paint(ui: &Ui, texture: &TextureHandle, rect: Rect) -> Rect {
    let area = Rect::from_center_size(rect.center(), fit(texture, rect.size()));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), area, uv, Color32::WHITE);
    area
}

fn decode(bytes: &[u8]) -> image::ImageResult<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?.into_decoder()?;
    // Les photos de téléphone sont souvent stockées couchées.
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
    }
    Ok(image)
}

fn upload(ctx: &egui::Context, image: DynamicImage) -> TextureHandle {
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let pixels = ColorImage::from_rgba_unmultiplied(size, &rgba);
    let options = TextureOptions {
        // Garde les vignettes nettes quand l'image est très réduite.
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..TextureOptions::LINEAR
    };
    ctx.load_texture("image", pixels, options)
}
