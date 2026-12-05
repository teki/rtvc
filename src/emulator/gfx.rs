//! `.gfx` image source: plain text read by the assembler's `INCGFX` and
//! edited by the IDE's image editor.
//!
//! ```text
//! ; ship.gfx
//! mode 4                  ; 2, 4 or 16 colours
//! palette SHIP_PAL 0 12 10 9  ; optional, colour numbers 0-15
//! sprite SHIP 8x2
//! ..1111..
//! .122221.
//! ```
//!
//! Pixels are `.` (0) or one hex digit. In 2- and 4-colour modes a pixel is
//! a palette index; in 16-colour mode it is the colour number itself. Colour
//! numbers are BASIC's: bit 3 intensity, bit 2 green, bit 1 red, bit 0 blue.

use std::fmt;

/// A TVC video mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GfxMode {
    Two,
    Four,
    Sixteen,
}

impl GfxMode {
    pub const ALL: [GfxMode; 3] = [GfxMode::Two, GfxMode::Four, GfxMode::Sixteen];

    pub fn colors(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            Self::Sixteen => 16,
        }
    }

    pub fn pixels_per_byte(self) -> usize {
        match self {
            Self::Two => 8,
            Self::Four => 4,
            Self::Sixteen => 2,
        }
    }

    /// The mode of port 06H's mode bits (2 and 3 are both 16 colours).
    pub fn from_port(bits: u8) -> Self {
        match bits & 3 {
            0 => Self::Two,
            1 => Self::Four,
            _ => Self::Sixteen,
        }
    }

    /// The full-screen size in this mode's pixels.
    pub fn screen_size(self) -> (usize, usize) {
        (64 * self.pixels_per_byte(), 240)
    }

    /// A pixel's width relative to its height on a 4:3 screen.
    pub fn pixel_aspect(self) -> f32 {
        match self {
            Self::Two => 0.5,
            Self::Four => 1.0,
            Self::Sixteen => 2.0,
        }
    }

    /// The palette the firmware sets with the mode (port 59H bit 6 set).
    pub fn default_palette(self) -> Vec<u8> {
        match self {
            Self::Two => vec![0, 12],
            Self::Four => vec![0, 12, 10, 9],
            Self::Sixteen => Vec::new(),
        }
    }

    fn of(value: &str) -> Option<Self> {
        match value {
            "2" => Some(Self::Two),
            "4" => Some(Self::Four),
            "16" => Some(Self::Sixteen),
            _ => None,
        }
    }
}

impl fmt::Display for GfxMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.colors())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GfxPalette {
    /// The label `INCGFX` gives the palette's port values, if any.
    pub name: Option<String>,
    /// Colour numbers 0-15, one per palette index.
    pub colors: Vec<u8>,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GfxSprite {
    pub name: String,
    pub width: usize,
    pub height: usize,
    /// Row-major pixel values.
    pub pixels: Vec<u8>,
    /// The `sprite` line, 1-based; 0 for sprites not read from text.
    pub line: usize,
    /// The line of each pixel row.
    pub row_lines: Vec<usize>,
}

impl GfxSprite {
    pub fn new(name: &str, width: usize, height: usize) -> Self {
        Self {
            name: name.to_string(),
            width,
            height,
            pixels: vec![0; width * height],
            line: 0,
            row_lines: Vec::new(),
        }
    }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.pixels[y * self.width + x]
    }

    pub fn set(&mut self, x: usize, y: usize, value: u8) {
        self.pixels[y * self.width + x] = value;
    }

    /// Resizes to `width` x `height`, keeping the top-left pixels.
    pub fn resize(&mut self, width: usize, height: usize) {
        let mut pixels = vec![0; width * height];
        for y in 0..height.min(self.height) {
            for x in 0..width.min(self.width) {
                pixels[y * width + x] = self.get(x, y);
            }
        }
        self.width = width;
        self.height = height;
        self.pixels = pixels;
        self.row_lines.clear();
    }

    /// One row packed into TVC video bytes.
    pub fn pack_row(&self, mode: GfxMode, y: usize) -> Vec<u8> {
        let row = &self.pixels[y * self.width..(y + 1) * self.width];
        row.chunks(mode.pixels_per_byte())
            .map(|pixels| pack_byte(mode, pixels))
            .collect()
    }

    /// All rows packed, top to bottom.
    pub fn pack(&self, mode: GfxMode) -> Vec<u8> {
        (0..self.height)
            .flat_map(|y| self.pack_row(mode, y))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GfxFile {
    pub mode: GfxMode,
    pub palette: Option<GfxPalette>,
    pub sprites: Vec<GfxSprite>,
}

impl GfxFile {
    pub fn new(mode: GfxMode) -> Self {
        Self {
            mode,
            palette: None,
            sprites: Vec::new(),
        }
    }

    /// The colour numbers used to show palette indexes: the file's palette
    /// or the firmware default; identity in 16-colour mode.
    pub fn display_colors(&self) -> Vec<u8> {
        match (self.mode, &self.palette) {
            (GfxMode::Sixteen, _) => (0..16).collect(),
            (_, Some(palette)) => palette.colors.clone(),
            (mode, None) => mode.default_palette(),
        }
    }

    /// Checks names, sizes and pixel values, as the parser does.
    pub fn validate(&self) -> Result<(), GfxError> {
        let mut names: Vec<&str> = Vec::new();
        if let Some(palette) = &self.palette {
            if self.mode == GfxMode::Sixteen {
                return Err(GfxError::new(palette.line, "16-colour mode has no palette"));
            }
            if palette.colors.len() != self.mode.colors() {
                return Err(GfxError::new(
                    palette.line,
                    format!(
                        "a {}-colour palette needs {} colours",
                        self.mode,
                        self.mode.colors()
                    ),
                ));
            }
            if let Some(name) = &palette.name {
                names.push(name);
            }
        }
        for sprite in &self.sprites {
            if names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&sprite.name))
            {
                return Err(GfxError::new(
                    sprite.line,
                    format!("duplicate name {}", sprite.name),
                ));
            }
            names.push(&sprite.name);
            check_width(self.mode, sprite.width, sprite.line)?;
            if let Some(&bad) = sprite
                .pixels
                .iter()
                .find(|&&value| usize::from(value) >= self.mode.colors())
            {
                return Err(GfxError::new(
                    sprite.line,
                    format!("pixel {bad:X} is out of range in {}-colour mode", self.mode),
                ));
            }
        }
        Ok(())
    }

    /// The file as `.gfx` text. Comments of a parsed file are not kept.
    pub fn to_text(&self) -> String {
        let mut out = format!("mode {}\n", self.mode);
        if let Some(palette) = &self.palette {
            out.push_str("palette");
            if let Some(name) = &palette.name {
                out.push(' ');
                out.push_str(name);
            }
            for color in &palette.colors {
                out.push_str(&format!(" {color}"));
            }
            out.push('\n');
        }
        for sprite in &self.sprites {
            out.push_str(&format!(
                "\nsprite {} {}x{}\n",
                sprite.name, sprite.width, sprite.height
            ));
            for y in 0..sprite.height {
                for x in 0..sprite.width {
                    out.push(match sprite.get(x, y) {
                        0 => '.',
                        value => char::from_digit(u32::from(value), 16)
                            .unwrap_or('?')
                            .to_ascii_uppercase(),
                    });
                }
                out.push('\n');
            }
        }
        out
    }
}

/// A `.gfx` error at a 1-based line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GfxError {
    pub line: usize,
    pub message: String,
}

impl GfxError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for GfxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for GfxError {}

/// Packs up to one byte's worth of pixels (left to right).
pub fn pack_byte(mode: GfxMode, pixels: &[u8]) -> u8 {
    let mut byte = 0;
    for (index, &value) in pixels.iter().enumerate() {
        match mode {
            GfxMode::Two => byte |= (value & 1) << (7 - index),
            GfxMode::Four => {
                byte |= (value & 1) << (7 - index);
                byte |= ((value >> 1) & 1) << (3 - index);
            }
            GfxMode::Sixteen => {
                // Left pixel on the odd bits, right pixel on the even bits.
                let shift = 1 - index;
                byte |= ((value >> 3) & 1) << (6 + shift);
                byte |= ((value >> 2) & 1) << (4 + shift);
                byte |= ((value >> 1) & 1) << (2 + shift);
                byte |= (value & 1) << shift;
            }
        }
    }
    byte
}

/// Unpacks one video byte into its pixels, the inverse of [`pack_byte`].
pub fn unpack_byte(mode: GfxMode, byte: u8) -> Vec<u8> {
    (0..mode.pixels_per_byte())
        .map(|index| match mode {
            GfxMode::Two => (byte >> (7 - index)) & 1,
            GfxMode::Four => ((byte >> (7 - index)) & 1) | (((byte >> (3 - index)) & 1) << 1),
            GfxMode::Sixteen => {
                let shift = 1 - index;
                (((byte >> (6 + shift)) & 1) << 3)
                    | (((byte >> (4 + shift)) & 1) << 2)
                    | (((byte >> (2 + shift)) & 1) << 1)
                    | ((byte >> shift) & 1)
            }
        })
        .collect()
}

/// A sprite of `width_bytes` by `lines` video bytes (row after row)
/// unpacked in `mode`.
pub fn sprite_from_bytes(
    name: &str,
    mode: GfxMode,
    width_bytes: usize,
    lines: usize,
    bytes: &[u8],
) -> GfxSprite {
    let mut sprite = GfxSprite::new(name, width_bytes * mode.pixels_per_byte(), lines);
    sprite.pixels = bytes
        .iter()
        .take(width_bytes * lines)
        .flat_map(|&byte| unpack_byte(mode, byte))
        .collect();
    sprite.pixels.resize(sprite.width * sprite.height, 0);
    sprite
}

/// A colour number as the palette port value (`IxGxRxB`, bits 6, 4, 2, 0).
pub fn port_value(color: u8) -> u8 {
    ((color & 8) << 3) | ((color & 4) << 2) | ((color & 2) << 1) | (color & 1)
}

/// A colour number as RGB, with the dim level at `7FH`.
pub fn color_rgb(color: u8) -> [u8; 3] {
    let level = if color & 8 != 0 { 0xFF } else { 0x7F };
    let on = |bit: u8| if color & bit != 0 { level } else { 0 };
    [on(2), on(4), on(1)]
}

fn check_width(mode: GfxMode, width: usize, line: usize) -> Result<(), GfxError> {
    let per_byte = mode.pixels_per_byte();
    if !width.is_multiple_of(per_byte) {
        return Err(GfxError::new(
            line,
            format!(
                "width {width} does not fill whole bytes in {mode}-colour mode (use a multiple of {per_byte})"
            ),
        ));
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn parse_name(line: usize, name: &str) -> Result<String, GfxError> {
    if valid_name(name) {
        Ok(name.to_ascii_uppercase())
    } else {
        Err(GfxError::new(line, format!("{name:?} is not a valid name")))
    }
}

/// Parses `.gfx` text.
pub fn parse(text: &str) -> Result<GfxFile, GfxError> {
    let mut mode = None;
    let mut palette = None;
    let mut sprites: Vec<GfxSprite> = Vec::new();
    let mut last_line = 0;
    let open_rows = |sprites: &[GfxSprite]| {
        sprites
            .last()
            .filter(|sprite| sprite.row_lines.len() < sprite.height)
            .is_some()
    };
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        last_line = line;
        let content = raw.split(';').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let mut words = content.split_whitespace();
        let keyword = words.next().unwrap_or("").to_ascii_lowercase();
        let args: Vec<&str> = words.collect();
        let is_row = content
            .chars()
            .all(|ch| ch == '.' || ch.is_ascii_hexdigit());
        if open_rows(&sprites) && is_row {
            let sprite = sprites.last_mut().unwrap_or_else(|| unreachable!());
            let row: Vec<u8> = content
                .chars()
                .map(|ch| ch.to_digit(16).unwrap_or(0) as u8)
                .collect();
            if row.len() != sprite.width {
                return Err(GfxError::new(
                    line,
                    format!(
                        "row has {} pixels; sprite {} is {} wide",
                        row.len(),
                        sprite.name,
                        sprite.width
                    ),
                ));
            }
            let colors = mode.map_or(16, GfxMode::colors);
            if let Some(&bad) = row.iter().find(|&&value| usize::from(value) >= colors) {
                return Err(GfxError::new(
                    line,
                    format!("pixel {bad:X} is out of range in {colors}-colour mode"),
                ));
            }
            let y = sprite.row_lines.len();
            sprite.pixels[y * sprite.width..(y + 1) * sprite.width].copy_from_slice(&row);
            sprite.row_lines.push(line);
            continue;
        }
        if let Some(sprite) = sprites.last().filter(|_| open_rows(&sprites)) {
            return Err(GfxError::new(
                line,
                format!(
                    "sprite {} has {} of {} rows",
                    sprite.name,
                    sprite.row_lines.len(),
                    sprite.height
                ),
            ));
        }
        match keyword.as_str() {
            "mode" => {
                if mode.is_some() {
                    return Err(GfxError::new(line, "mode is set twice"));
                }
                if !sprites.is_empty() || palette.is_some() {
                    return Err(GfxError::new(line, "mode must come first"));
                }
                mode = match args.as_slice() {
                    [value] => GfxMode::of(value),
                    _ => None,
                };
                if mode.is_none() {
                    return Err(GfxError::new(line, "mode must be 2, 4 or 16"));
                }
            }
            "palette" => {
                if mode.is_none() {
                    return Err(GfxError::new(line, "palette before mode"));
                }
                if palette.is_some() {
                    return Err(GfxError::new(line, "palette is set twice"));
                }
                let (name, numbers) = match args.first() {
                    Some(first) if first.parse::<u8>().is_err() => {
                        (Some(parse_name(line, first)?), &args[1..])
                    }
                    _ => (None, &args[..]),
                };
                let colors = numbers
                    .iter()
                    .map(|value| match value.parse::<u8>() {
                        Ok(color) if color < 16 => Ok(color),
                        _ => Err(GfxError::new(
                            line,
                            format!("{value:?} is not a colour number 0-15"),
                        )),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // The count is checked against the mode by validate.
                palette = Some(GfxPalette { name, colors, line });
            }
            "sprite" => {
                let Some(mode) = mode else {
                    return Err(GfxError::new(line, "sprite before mode"));
                };
                let [name, size] = args.as_slice() else {
                    return Err(GfxError::new(
                        line,
                        "sprite needs a name and a size like 16x8",
                    ));
                };
                let name = parse_name(line, name)?;
                let size = size
                    .to_ascii_lowercase()
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse::<usize>().ok()?, h.parse::<usize>().ok()?)))
                    .filter(|&(w, h)| (1..=512).contains(&w) && (1..=240).contains(&h));
                let Some((width, height)) = size else {
                    return Err(GfxError::new(
                        line,
                        format!(
                            "{size:?} is not a size like 16x8 (up to 512x240)",
                            size = args[1]
                        ),
                    ));
                };
                check_width(mode, width, line)?;
                let mut sprite = GfxSprite::new(&name, width, height);
                sprite.line = line;
                sprites.push(sprite);
            }
            _ if is_row => {
                return Err(GfxError::new(line, "pixel row outside a sprite"));
            }
            other => {
                return Err(GfxError::new(line, format!("unknown keyword {other:?}")));
            }
        }
    }
    if let Some(sprite) = sprites.last().filter(|_| open_rows(&sprites)) {
        return Err(GfxError::new(
            last_line.max(sprite.line),
            format!(
                "sprite {} has {} of {} rows",
                sprite.name,
                sprite.row_lines.len(),
                sprite.height
            ),
        ));
    }
    let file = GfxFile {
        mode: mode.ok_or_else(|| GfxError::new(last_line.max(1), "missing mode line"))?,
        palette,
        sprites,
    };
    file.validate()?;
    Ok(file)
}

/// The assembler lines `INCGFX` emits, each with the `.gfx` line it comes
/// from: the palette's port values, then per sprite `NAME_W`, `NAME_H` and
/// `NAME_BW` (bytes per row) and the `NAME:` label with one `DB` per row.
pub fn asm_lines(file: &GfxFile) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    if let Some(GfxPalette {
        name: Some(name),
        colors,
        line,
    }) = &file.palette
    {
        let values: Vec<String> = colors.iter().map(|&c| port_value(c).to_string()).collect();
        out.push((*line, format!("{name}: DB {}", values.join(","))));
    }
    for sprite in &file.sprites {
        let name = &sprite.name;
        let bytes_per_row = sprite.width / file.mode.pixels_per_byte();
        out.push((sprite.line, format!("{name}_W EQU {}", sprite.width)));
        out.push((sprite.line, format!("{name}_H EQU {}", sprite.height)));
        out.push((sprite.line, format!("{name}_BW EQU {bytes_per_row}")));
        out.push((sprite.line, format!("{name}:")));
        for y in 0..sprite.height {
            let line = sprite.row_lines.get(y).copied().unwrap_or(sprite.line);
            let values: Vec<String> = sprite
                .pack_row(file.mode, y)
                .iter()
                .map(u8::to_string)
                .collect();
            out.push((line, format!(" DB {}", values.join(","))));
        }
    }
    out
}

#[cfg(test)]
#[path = "gfx_tests.rs"]
mod tests;
