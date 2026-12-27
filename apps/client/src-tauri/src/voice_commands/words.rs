use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Clothing,
    Intimate,
    Accessory,
    Body,
    Other
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    English,
    French
}

pub struct Word {
    pub category: Category,
    keys: &'static str,
    english: &'static str,
    french: &'static str
}

impl Word {
    pub fn keys(&self) -> impl Iterator<Item = &'static str> {
        self.keys.split('|')
    }

    pub fn spoken(&self, language: Language) -> impl Iterator<Item = &'static str> {
        match language {
            Language::English => self.english,
            Language::French => self.french
        }
        .split('|')
    }
}

const fn word(category: Category, keys: &'static str, english: &'static str, french: &'static str) -> Word {
    Word { category, keys, english, french }
}

use Category::{Accessory, Body, Clothing, Intimate};

pub static EVERYDAY: &[&str] = &[
    "the", "and", "you", "that", "was", "for", "are", "with", "his", "they", "this", "have", "from", "one", "had", "but", "what", "all", "were", "when", "your", "can",
    "said", "there", "use", "an", "each", "which", "she", "do", "how", "their", "if", "will", "up", "other", "about", "out", "many", "then", "them", "these", "so", "some",
    "her", "would", "make", "like", "him", "into", "time", "has", "look", "two", "more", "write", "go", "see", "no", "way", "could", "people", "my", "than", "first",
    "been", "call", "who", "its", "now", "find", "long", "down", "day", "did", "get", "come", "made", "may", "part", "over", "new", "take", "only", "little", "work",
    "know", "place", "year", "live", "me", "back", "give", "most", "very", "after", "thing", "our", "just", "name", "good", "man", "think", "say", "great", "where", "help",
    "through", "much", "before", "line", "right", "too", "mean", "old", "any", "same", "tell", "boy", "follow", "came", "want", "show", "also", "around", "form", "three",
    "small", "set", "put", "end", "does", "another", "well", "large", "must", "big", "even", "such", "because", "turn", "here", "why", "ask", "went", "men", "read", "need",
    "land", "different", "home", "us", "move", "try", "kind", "hand", "picture", "again", "change", "off", "play", "spell", "air", "away", "animal", "house", "point",
    "page", "letter", "mother", "answer", "found", "study", "still", "learn", "should", "world", "to", "tool", "took", "it", "kit", "kid", "kick", "cool", "cookie", "at",
    "talk", "quick", "cut", "talking", "total", "local", "book", "cloud", "close", "called", "hey"
];

pub static SOUNDS_LIKE: &[(&str, &[&str])] = &[
    ("domi", &["dough me", "dummy", "dom me"]),
    ("diamo", &["d amo", "di ammo", "dynamo"]),
    ("osci", &["aussie", "ah ski"]),
    ("exomoon", &["exo moon"]),
    ("hyphy", &["high fee", "hifi", "hi fi"]),
    ("spinel", &["spin l", "spin all", "spinal"]),
    ("tenera", &["ten era", "to nero", "ten er a"]),
    ("velvo", &["val vo"]),
    ("vulse", &["vols", "vault"]),
    ("dolp", &["dope", "dollop"])
];

pub static WORDS: &[Word] = &[
    word(Clothing, "pants|pant|trousers|sweatpants|joggers", "pants|trousers", "pantalon"),
    word(Clothing, "jeans|jean", "jeans|pants", "jean|pantalon"),
    word(Clothing, "leggings|legging", "leggings", "legging|leggings"),
    word(Clothing, "shorts|short", "shorts", "short"),
    word(Clothing, "skirt", "skirt", "jupe"),
    word(Clothing, "dress|gown", "dress", "robe"),
    word(Clothing, "top|tops", "top|shirt", "haut"),
    word(Clothing, "shirt|tshirt|t shirt|tee|blouse", "shirt|top", "chemise|tee shirt|haut"),
    word(Clothing, "crop top|croptop|crop", "crop top|top", "haut court|haut"),
    word(Clothing, "tank top|tanktop|tank", "tank top|top", "débardeur|haut"),
    word(Clothing, "hoodie|hoody", "hoodie", "sweat|pull"),
    word(Clothing, "sweater|jumper|pullover|cardigan|knit|shrug", "sweater", "pull"),
    word(Clothing, "jacket|blazer|vest", "jacket", "veste"),
    word(Clothing, "coat|parka|robe|kimono|cape|cloak", "coat", "manteau"),
    word(Clothing, "bodysuit|body suit|bodysuite|leotard", "body suit", "body"),
    word(Clothing, "suit|plugsuit|catsuit|latex|romper|jumpsuit", "suit|plug suit", "combinaison"),
    word(Clothing, "swimsuit|swim suit|one piece|onepiece", "swimsuit|one piece", "maillot de bain|maillot"),
    word(Clothing, "bikini", "bikini", "bikini|maillot"),
    word(Clothing, "bikini top", "bikini top", "haut de bikini"),
    word(Clothing, "bikini bottom|bikini bottoms", "bikini bottom", "bas de bikini"),
    word(Clothing, "bra|bralette", "bra", "soutien gorge"),
    word(Clothing, "panties|panty|thong|underwear|undies|boxers|briefs|lingerie", "panties|underwear", "culotte|string"),
    word(Clothing, "corset", "corset", "corset"),
    word(Clothing, "stockings|stocking|tights|pantyhose|hosiery|nylons", "stockings|tights", "collants|bas"),
    word(Clothing, "thigh highs|thigh high|thighhighs|thighhigh", "thigh highs|stockings", "bas"),
    word(Clothing, "fishnets|fishnet|mesh", "fishnets", "résille|bas résille"),
    word(Clothing, "socks|sock", "socks", "chaussettes"),
    word(Clothing, "shoes|shoe|sneakers|sneaker|footwear", "shoes|sneakers", "chaussures|baskets"),
    word(Clothing, "boots|boot", "boots|shoes", "bottes|chaussures"),
    word(Clothing, "heels|heel|stiletto|stilettos|platforms", "heels|shoes", "talons|chaussures"),
    word(Clothing, "gloves|glove", "gloves", "gants"),
    word(Clothing, "sleeves|sleeve|arm warmers|arm warmer|arm warm|warmers", "sleeves", "manches"),
    word(Clothing, "garter|garters", "garter", "jarretelles|jarretière"),
    word(Clothing, "pasties|pasty", "pasties", "caches"),
    word(Clothing, "bottom|bottoms", "bottoms", "bas"),
    word(Clothing, "outfit|outfits|clothes|clothing|costume|uniform|apron", "outfit|clothes", "tenue|vêtements"),
    word(Intimate, "nipple|nipples|nip|nips|nipring|niprings", "nipples", "tétons"),
    word(Intimate, "boob|boobs|breast|breasts|tits|booba", "boobs|breasts", "seins"),
    word(Intimate, "dick|penis|cock|futa|lollipop|shaft|bulge", "dick", "bite|pénis"),
    word(Intimate, "pussy|vagina|cooch|coochie|genitals|nsfw|nude|naked|naky", "pussy", "chatte"),
    word(Intimate, "pubes|pubic", "pubic hair", "poils"),
    word(Intimate, "plug|buttplug", "plug", "plug"),
    word(Accessory, "glasses|eyeglasses|spectacles|goggles", "glasses", "lunettes"),
    word(Accessory, "sunglasses|shades", "sunglasses|glasses", "lunettes de soleil|lunettes"),
    word(Accessory, "watch|wrist watch", "watch", "montre"),
    word(Accessory, "ring|rings", "rings|ring", "bagues|bague"),
    word(Accessory, "bracelet|bracelets|bangles|bangle|cuff|cuffs", "bracelets|bracelet", "bracelets|bracelet"),
    word(Accessory, "choker|chokers", "choker", "collier|ras du cou"),
    word(Accessory, "collar", "collar", "collier"),
    word(Accessory, "necklace|pendant", "necklace", "collier"),
    word(Accessory, "earrings|earring|gauges", "earrings", "boucles d'oreilles"),
    word(Accessory, "piercing|piercings|septum|dermals|dermal|derms|nose bridge|angel bites|jewelry", "piercings|piercing", "piercings|piercing"),
    word(Accessory, "harness", "harness", "harnais"),
    word(Accessory, "belt", "belt", "ceinture"),
    word(Accessory, "straps|strap|arm bands|arm band|leg straps", "straps", "sangles"),
    word(Accessory, "hat|cap|beanie", "hat", "chapeau"),
    word(Accessory, "crown|tiara", "crown", "couronne"),
    word(Accessory, "mask", "mask", "masque"),
    word(Accessory, "blindfold", "blindfold", "bandeau"),
    word(Accessory, "leash", "leash", "laisse"),
    word(Accessory, "bag|backpack|purse", "bag", "sac"),
    word(Accessory, "bow|bows|ribbon|ribbons", "bow|ribbon", "nœud|ruban"),
    word(Accessory, "scarf|boa", "scarf", "écharpe"),
    word(Accessory, "headphones|headset|earmuff|earmuffs|ear muffs|ear muff", "headphones|ear muffs", "casque"),
    word(Accessory, "visor", "visor", "visière"),
    word(Accessory, "chain|chains|waist chain", "chain", "chaîne"),
    word(Accessory, "hair clip|hairclip|clip", "hair clip", "barrette"),
    word(Accessory, "bandaid|bandaids|bandage|bandages", "bandages", "pansements"),
    word(Accessory, "sword|knife|gun|weapon|whip", "weapon", "arme"),
    word(Body, "hair", "hair", "cheveux"),
    word(Body, "bangs|fringe", "bangs", "frange"),
    word(Body, "ears|ear", "ears", "oreilles"),
    word(Body, "tail", "tail", "queue"),
    word(Body, "horns|horn|antlers", "horns", "cornes"),
    word(Body, "wings|wing", "wings", "ailes"),
    word(Body, "halo", "halo", "auréole"),
    word(Body, "tattoos|tattoo|tats|tat", "tattoos", "tatouages"),
    word(Body, "freckles", "freckles", "taches de rousseur"),
    word(Body, "makeup|lipstick|blush", "makeup", "maquillage"),
    word(Body, "lashes|eyelashes", "lashes", "cils"),
    word(Body, "eyes|eye|iris|pupils", "eyes", "yeux"),
    word(Body, "sclera", "eyes", "yeux"),
    word(Body, "fangs|teeth", "teeth|fangs", "dents|crocs"),
    word(Body, "claws|nails|nail", "nails|claws", "ongles|griffes"),
    word(Body, "tongue", "tongue", "langue"),
    word(Body, "whiskers", "whiskers", "moustaches"),
    word(Body, "skin", "skin", "peau")
];

pub static WEAK: &[&str] = &["top", "tops", "bottom", "bottoms", "short", "suit", "robe", "tank", "crop", "clip", "cap", "mesh"];

pub static SETTINGS: &[&str] = &[
    "hue", "saturation", "sat", "brightness", "color", "colors", "colour", "size", "length", "scale", "scaling", "shift", "tone", "shine", "gloss", "glow", "emission", "emissive",
    "metallic", "metallics", "power", "gamma", "jiggle", "wag", "idle", "wetness", "width", "rotation", "source", "shader"
];

pub static NOISE: &[&str] = &["toggle", "toggles", "on", "enable", "enabled", "active", "show", "option", "options", "bool", "the", "my"];

pub static NEGATIONS: &[&str] = &["hide", "hidden", "no", "without", "remove", "disable", "disabled", "off", "sans"];

pub static TRANSLATIONS: &[(&str, &str)] = &[
    ("black", "noir"), ("white", "blanc"), ("red", "rouge"), ("blue", "bleu"), ("green", "vert"), ("pink", "rose"), ("purple", "violet"), ("yellow", "jaune"), ("grey", "gris"),
    ("small", "petit"), ("large", "grand"), ("big", "grand"), ("long", "long"), ("left", "gauche"), ("right", "droite"), ("front", "devant"), ("back", "derrière"), ("upper", "haut"),
    ("lower", "bas"), ("arm", "bras"), ("leg", "jambe"), ("face", "visage"), ("body", "corps"), ("nose", "nez"), ("belly", "ventre"), ("lip", "lèvre"), ("head", "tête"),
    ("hue", "couleur"), ("color", "couleur"), ("size", "taille"), ("length", "longueur"), ("brightness", "luminosité"), ("saturation", "saturation"), ("wolf", "loup"), ("cat", "chat"),
    ("elf", "elfe"), ("bunny", "lapin"), ("devil", "démon"), ("casual", "décontracté"), ("wet", "mouillé"), ("style", "style")
];

pub fn number(digits: &str, language: Language) -> Option<&'static str> {
    const ENGLISH: [&str; 21] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
        "nineteen", "twenty"
    ];
    const FRENCH: [&str; 21] = [
        "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "dix sept", "dix huit", "dix neuf",
        "vingt"
    ];
    let at: usize = digits.parse().ok()?;
    match language {
        Language::English => ENGLISH.get(at),
        Language::French => FRENCH.get(at)
    }
    .copied()
}
