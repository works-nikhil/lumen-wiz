pub struct SceneDef {
    pub id: i32,
    pub key: &'static str,
    pub dynamic: bool,
}

pub fn all() -> Vec<SceneDef> {
    vec![
        def(11, "warmWhite", false),
        def(12, "dayLight", false),
        def(13, "coolWhite", false),
        def(14, "nightLight", false),
        def(6, "cozy", false),
        def(17, "trueColors", false),
        def(16, "relax", false),
        def(15, "focus", false),
        def(18, "tvTime", false),
        def(19, "plantGrowth", false),
        def(29, "candleLight", true),
        def(31, "pulse", true),
        def(30, "goldenWhite", true),
        def(32, "steampunk", true),
        def(5, "fireplace", true),
        def(22, "fall", true),
        def(26, "club", true),
        def(3, "sunset", true),
        def(2, "romance", true),
        def(4, "party", true),
        def(8, "pastelColors", true),
        def(20, "spring", true),
        def(21, "summer", true),
        def(7, "forest", true),
        def(24, "jungle", true),
        def(25, "mojito", true),
        def(1, "ocean", true),
        def(23, "deepDive", true),
        def(27, "christmas", true),
        def(28, "halloween", true),
        def(10, "bedtime", true),
        def(9, "wakeUp", true),
    ]
}

fn def(id: i32, key: &'static str, dynamic: bool) -> SceneDef {
    SceneDef { id, key, dynamic }
}

pub fn name(key: &str, _lang: &str) -> String {
    let text = match key {
        "warmWhite" => "Warm White",
        "dayLight" => "Day Light",
        "coolWhite" => "Cool White",
        "nightLight" => "Night Light",
        "cozy" => "Cozy",
        "trueColors" => "True Colors",
        "relax" => "Relax",
        "focus" => "Focus",
        "tvTime" => "TV Time",
        "plantGrowth" => "Plant Growth",
        "candleLight" => "Candle Light",
        "pulse" => "Pulse",
        "goldenWhite" => "Golden White",
        "steampunk" => "Steampunk",
        "fireplace" => "Fireplace",
        "fall" => "Fall",
        "club" => "Club",
        "sunset" => "Sunset",
        "romance" => "Romance",
        "party" => "Party",
        "pastelColors" => "Pastel Colors",
        "spring" => "Spring",
        "summer" => "Summer",
        "forest" => "Forest",
        "jungle" => "Jungle",
        "mojito" => "Mojito",
        "ocean" => "Ocean",
        "deepDive" => "Deep Dive",
        "christmas" => "Christmas",
        "halloween" => "Halloween",
        "bedtime" => "Bedtime",
        "wakeUp" => "Wake Up",
        _ => key,
    };
    text.to_string()
}

pub fn label_for_id(id: i32, lang: &str) -> String {
    all()
        .into_iter()
        .find(|scene| scene.id == id)
        .map(|scene| name(scene.key, lang))
        .unwrap_or_else(|| id.to_string())
}

/// Representative color for a WiZ scene, used when the bulb has not reported RGB.
pub fn swatch(id: i32) -> (u8, u8, u8) {
    match id {
        1 => (46, 140, 255),
        2 => (226, 90, 120),
        3 => (255, 122, 58),
        4 => (196, 75, 255),
        5 => (226, 88, 50),
        6 => (255, 156, 74),
        7 => (62, 140, 88),
        8 => (240, 184, 212),
        9 => (242, 197, 110),
        10 => (110, 90, 150),
        11 => (255, 214, 164),
        12 => (255, 236, 206),
        13 => (214, 230, 255),
        14 => (255, 168, 96),
        15 => (206, 226, 255),
        16 => (255, 196, 140),
        17 => (255, 244, 230),
        18 => (109, 124, 255),
        19 => (198, 240, 154),
        20 => (182, 224, 138),
        21 => (240, 193, 78),
        22 => (212, 120, 60),
        23 => (28, 78, 140),
        24 => (47, 138, 92),
        25 => (120, 214, 106),
        26 => (122, 75, 255),
        27 => (226, 75, 75),
        28 => (224, 122, 34),
        29 => (255, 177, 94),
        30 => (240, 208, 144),
        31 => (122, 108, 255),
        32 => (196, 132, 74),
        _ => (215, 226, 245),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_swatches_cover_known_ids() {
        assert_eq!(swatch(11), (255, 214, 164));
        assert_eq!(swatch(1), (46, 140, 255));
        assert_ne!(swatch(0), swatch(11));
    }
}
