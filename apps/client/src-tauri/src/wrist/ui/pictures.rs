use egui::{Color32, ColorImage, Id, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2};

const HEADSET: (&str, &[u8]) = ("headset", include_bytes!("../../../pictures/headset.png"));

const LOVENSE: [(&str, &[u8]); 32] = [
    ("lush4", include_bytes!("../../../pictures/lush-4.png")),
    ("lushanal", include_bytes!("../../../pictures/lush-anal.png")),
    ("lush", include_bytes!("../../../pictures/lush.png")),
    ("ambi", include_bytes!("../../../pictures/ambi.png")),
    ("calor", include_bytes!("../../../pictures/calor.png")),
    ("diamo", include_bytes!("../../../pictures/diamo.png")),
    ("dolce", include_bytes!("../../../pictures/dolce.png")),
    ("domi", include_bytes!("../../../pictures/domi.png")),
    ("edge", include_bytes!("../../../pictures/edge.png")),
    ("exomoon", include_bytes!("../../../pictures/exomoon.png")),
    ("ferri", include_bytes!("../../../pictures/ferri.png")),
    ("gush", include_bytes!("../../../pictures/gush.png")),
    ("hush", include_bytes!("../../../pictures/hush.png")),
    ("max", include_bytes!("../../../pictures/max.png")),
    ("nora", include_bytes!("../../../pictures/nora.png")),
    ("osci", include_bytes!("../../../pictures/osci.png")),
    ("fizz", include_bytes!("../../../pictures/fizz.png")),
    ("flexer", include_bytes!("../../../pictures/flexer.png")),
    ("gemini", include_bytes!("../../../pictures/gemini.png")),
    ("gravity", include_bytes!("../../../pictures/gravity.png")),
    ("hyphy", include_bytes!("../../../pictures/hyphy.png")),
    ("lapis", include_bytes!("../../../pictures/lapis.png")),
    ("mission", include_bytes!("../../../pictures/mission.png")),
    ("ridge", include_bytes!("../../../pictures/ridge.png")),
    ("solacepro", include_bytes!("../../../pictures/solace-pro.png")),
    ("solace", include_bytes!("../../../pictures/solace.png")),
    ("spinel", include_bytes!("../../../pictures/spinel.png")),
    ("tenera", include_bytes!("../../../pictures/tenera.png")),
    ("velvo", include_bytes!("../../../pictures/velvo.png")),
    ("vulse", include_bytes!("../../../pictures/vulse.png")),
    ("sexmachine", include_bytes!("../../../pictures/sex-machine.png")),
    ("minisexmachine", include_bytes!("../../../pictures/sex-machine.png"))
];

fn lovense(name: &str) -> Option<&'static (&'static str, &'static [u8])> {
    let name: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let model = name.split_once("lovense").or_else(|| name.split_once("loveai"))?.1;
    LOVENSE.iter().find(|(toy, _)| model.starts_with(toy))
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(info.buffer_size());
    if info.color_type == png::ColorType::GrayscaleAlpha {
        pixels = pixels.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect();
    }
    Some(ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &pixels))
}

fn draw(ui: &Ui, center: Pos2, size: f32, color: Color32, key: &str, bytes: impl FnOnce() -> Option<Vec<u8>>) -> bool {
    let id = Id::unique(("picture", key));
    let known = ui.data(|data| data.get_temp::<Option<TextureHandle>>(id));
    let texture = known.unwrap_or_else(|| {
        let texture = bytes().and_then(|bytes| decode(&bytes)).map(|image| ui.ctx().load_texture(key, image, TextureOptions::LINEAR));
        ui.data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    });
    let Some(texture) = texture else {
        return false;
    };
    let shape = texture.resolution_vec2();
    let rect = Rect::from_center_size(center, shape * (size / shape.max_elem()));
    ui.painter().image(texture.id(), rect, Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0)), color);
    true
}

pub fn headset(ui: &Ui, center: Pos2, size: f32, color: Color32) -> bool {
    draw(ui, center, size, color, HEADSET.0, || Some(HEADSET.1.to_vec()))
}

pub fn toy(ui: &Ui, center: Pos2, size: f32, color: Color32, name: &str) -> bool {
    lovense(name).is_some_and(|(key, bytes)| draw(ui, center, size, color, key, || Some(bytes.to_vec())))
}

pub fn file(ui: &Ui, center: Pos2, size: f32, path: &str) -> bool {
    draw(ui, center, size, Color32::WHITE, path, || std::fs::read(path).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lovense_toys_are_known_by_name() {
        let known = |name| lovense(name).map(|(toy, _)| *toy);
        assert_eq!(known("Lovense Lush"), Some("lush"));
        assert_eq!(known("Lovense Lush 3"), Some("lush"));
        assert_eq!(known("Lovense Lush 4"), Some("lush4"));
        assert_eq!(known("lovense edge2"), Some("edge"));
        assert_eq!(known("Lovense Solace Pro"), Some("solacepro"));
        assert_eq!(known("Lovense Mini Sex Machine"), Some("minisexmachine"));
        assert_eq!(known("Loveai Fizz"), Some("fizz"));
        assert_eq!(known("Lovense Lush Anal"), Some("lushanal"));
        assert_eq!(known("Lovense Synth"), None);
        assert_eq!(known("Satisfyer Max"), None);
    }

    #[test]
    fn every_picture_decodes() {
        for (name, bytes) in LOVENSE.iter().chain([&HEADSET]) {
            let image = decode(bytes).unwrap_or_else(|| panic!("{name}"));
            assert!(image.pixels().iter().any(|pixel| pixel.a() == 255), "{name}");
        }
        assert!(decode(b"not a picture").is_none());
    }
}
