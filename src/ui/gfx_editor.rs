//! The IDE's image editor for `.gfx` files: a pixel canvas in a TVC mode
//! with the file's palette, pen, line, rectangle, fill and pick tools, a
//! grid and zoom. The `.gfx` text stays the buffer the IDE saves; every
//! edit writes it again (comments in the file are not kept).

use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};

use crate::gfx::{self, GfxError, GfxFile, GfxMode, GfxPalette, GfxSprite};

/// Undo steps kept per editor.
const MAX_UNDO: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Line,
    Rect,
    Fill,
    Pick,
}

impl Tool {
    const ALL: [Tool; 5] = [Tool::Pen, Tool::Line, Tool::Rect, Tool::Fill, Tool::Pick];

    fn label(self) -> &'static str {
        match self {
            Tool::Pen => "Pen",
            Tool::Line => "Line",
            Tool::Rect => "Rect",
            Tool::Fill => "Fill",
            Tool::Pick => "Pick",
        }
    }

    fn key(self) -> Key {
        match self {
            Tool::Pen => Key::P,
            Tool::Line => Key::L,
            Tool::Rect => Key::R,
            Tool::Fill => Key::F,
            Tool::Pick => Key::I,
        }
    }
}

/// A press on the canvas being dragged.
struct Drag {
    start: (usize, usize),
    last: (usize, usize),
    value: u8,
}

pub struct GfxEditor {
    file: Option<GfxFile>,
    /// The text `file` was read from or last written as.
    text: String,
    error: Option<GfxError>,
    sprite: usize,
    tool: Tool,
    /// The pen's pixel value; the right button draws 0.
    color: u8,
    /// Screen points per pixel row.
    zoom: f32,
    grid: bool,
    stroke: Option<Drag>,
    undo: Vec<GfxFile>,
    redo: Vec<GfxFile>,
    new_size: (usize, usize),
}

impl Default for GfxEditor {
    fn default() -> Self {
        Self {
            file: None,
            text: String::new(),
            error: None,
            sprite: 0,
            tool: Tool::Pen,
            color: 1,
            zoom: 12.0,
            grid: true,
            stroke: None,
            undo: Vec::new(),
            redo: Vec::new(),
            new_size: (16, 16),
        }
    }
}

/// What the IDE should do after the editor drew.
pub enum GfxAction {
    /// The text cannot be read as an image; show it as text.
    ShowText,
}

impl GfxEditor {
    /// Draws the editor for the `.gfx` source `text`, writing it on edits.
    pub fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id, text: &mut String) -> Option<GfxAction> {
        if *text != self.text || (self.file.is_none() && self.error.is_none()) {
            self.load(text);
        }
        let Some(file) = self.file.as_mut() else {
            return self.start_ui(ui, text);
        };
        let before = file.clone();
        self.sprite = self.sprite.min(file.sprites.len().saturating_sub(1));

        ui.horizontal_wrapped(|ui| self.controls(ui));
        ui.horizontal_wrapped(|ui| self.palette_row(ui));
        // The controls can add, delete or undo sprites.
        let count = self.file().sprites.len();
        self.sprite = self.sprite.min(count.saturating_sub(1));
        ui.separator();
        self.canvas(ui, id, &before);

        let file = self.file.as_ref().unwrap_or_else(|| unreachable!());
        if *file != before {
            let new_text = file.to_text();
            self.text = new_text.clone();
            *text = new_text;
        }
        None
    }

    fn load(&mut self, text: &str) {
        self.text = text.to_string();
        match gfx::parse(text) {
            Ok(file) => {
                if self.file.as_ref().map(|f| f.mode) != Some(file.mode) {
                    self.color = self.color.min(file.mode.colors() as u8 - 1);
                }
                self.file = Some(file);
                self.error = None;
            }
            Err(err) => {
                self.file = None;
                self.error = (!text.trim().is_empty()).then_some(err);
            }
        }
        self.stroke = None;
    }

    /// Shown when the text is empty or not a valid image.
    fn start_ui(&mut self, ui: &mut egui::Ui, text: &mut String) -> Option<GfxAction> {
        let mut action = None;
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            if let Some(err) = &self.error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("This is not a valid image: {err}"),
                );
                if ui.button("Edit as text").clicked() {
                    action = Some(GfxAction::ShowText);
                }
                return;
            }
            ui.label("New image:");
            ui.horizontal(|ui| {
                for mode in GfxMode::ALL {
                    if ui.button(format!("{mode} colours")).clicked() {
                        let mut file = GfxFile::new(mode);
                        let width = 16usize.next_multiple_of(mode.pixels_per_byte());
                        file.sprites.push(GfxSprite::new("SPRITE1", width, 16));
                        *text = file.to_text();
                        self.load(text);
                        self.undo.clear();
                        self.redo.clear();
                    }
                }
            });
        });
        action
    }

    fn file(&mut self) -> &mut GfxFile {
        self.file.as_mut().unwrap_or_else(|| unreachable!())
    }

    fn push_undo(&mut self, state: GfxFile) {
        self.undo.push(state);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.file().clone();
        // Sprite selector, add, delete, name and size.
        let names: Vec<String> = snapshot.sprites.iter().map(|s| s.name.clone()).collect();
        let current = names.get(self.sprite).cloned().unwrap_or_default();
        egui::ComboBox::from_id_salt(ui.id().with("gfx_sprite"))
            .selected_text(if current.is_empty() {
                "(no sprite)".into()
            } else {
                current
            })
            .width(110.0)
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.sprite, index, name);
                }
            });
        if ui.button("+").on_hover_text("Add a sprite").clicked() {
            self.add_sprite();
        }
        if ui
            .add_enabled(!snapshot.sprites.is_empty(), egui::Button::new("−"))
            .on_hover_text("Delete this sprite")
            .clicked()
        {
            self.delete_sprite();
        }
        // + and − change the file and the selection, so read them again.
        let snapshot = self.file().clone();
        let has_sprite = !snapshot.sprites.is_empty();
        if has_sprite {
            let mode = snapshot.mode;
            let index = self.sprite;
            let mut name = snapshot.sprites[index].name.clone();
            let response = ui.add(egui::TextEdit::singleline(&mut name).desired_width(80.0));
            if response.changed() {
                let name: String = name
                    .chars()
                    .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect::<String>()
                    .to_ascii_uppercase();
                let taken = snapshot
                    .sprites
                    .iter()
                    .enumerate()
                    .any(|(i, s)| i != index && s.name == name);
                if !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && !taken {
                    self.file().sprites[index].name = name;
                }
            }
            let (mut width, mut height) = (
                snapshot.sprites[index].width,
                snapshot.sprites[index].height,
            );
            let step = mode.pixels_per_byte();
            let w = ui.add(
                egui::DragValue::new(&mut width)
                    .range(step..=mode.screen_size().0)
                    .speed(0.2)
                    .prefix("W "),
            );
            let h = ui.add(
                egui::DragValue::new(&mut height)
                    .range(1..=240)
                    .speed(0.2)
                    .prefix("H "),
            );
            if w.changed() || h.changed() {
                let width = width.next_multiple_of(step).min(mode.screen_size().0);
                // One undo step per drag.
                if w.drag_started() || h.drag_started() || !(w.dragged() || h.dragged()) {
                    self.push_undo(snapshot.clone());
                }
                self.file().sprites[index].resize(width, height);
                self.new_size = (width, height);
            }
        }
        ui.separator();
        let mut mode = snapshot.mode;
        egui::ComboBox::from_id_salt(ui.id().with("gfx_mode"))
            .selected_text(format!("{mode} colours"))
            .width(90.0)
            .show_ui(ui, |ui| {
                for option in GfxMode::ALL {
                    ui.selectable_value(&mut mode, option, format!("{option} colours"));
                }
            });
        if mode != snapshot.mode {
            self.push_undo(snapshot.clone());
            *self.file() = change_mode(&snapshot, mode);
            self.color = self.color.min(mode.colors() as u8 - 1);
        }
        ui.separator();
        for tool in Tool::ALL {
            let hint = format!("{} ({:?})", tool.label(), tool.key());
            if ui
                .selectable_label(self.tool == tool, tool.label())
                .on_hover_text(hint)
                .clicked()
            {
                self.tool = tool;
            }
        }
        ui.separator();
        ui.checkbox(&mut self.grid, "Grid");
        ui.add(
            egui::DragValue::new(&mut self.zoom)
                .range(2.0..=48.0)
                .speed(0.2)
                .suffix(" zoom"),
        );
        if ui
            .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
            .clicked()
        {
            self.undo_step();
        }
        if ui
            .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
            .clicked()
        {
            self.redo_step();
        }
    }

    /// Adds a sprite of the last used size and selects it.
    pub fn add_sprite(&mut self) {
        let snapshot = self.file().clone();
        let mode = snapshot.mode;
        let (w, h) = self.new_size;
        let name = (1..)
            .map(|n| format!("SPRITE{n}"))
            .find(|name| !snapshot.sprites.iter().any(|s| s.name == *name))
            .unwrap_or_default();
        let width = w.max(1).next_multiple_of(mode.pixels_per_byte());
        self.push_undo(snapshot);
        self.file()
            .sprites
            .push(GfxSprite::new(&name, width, h.max(1)));
        self.sprite = self.file().sprites.len() - 1;
    }

    /// Deletes the selected sprite and selects the one before it.
    pub fn delete_sprite(&mut self) {
        let index = self.sprite;
        if index >= self.file().sprites.len() {
            return;
        }
        let snapshot = self.file().clone();
        self.push_undo(snapshot);
        self.file().sprites.remove(index);
        self.sprite = index.saturating_sub(1);
    }

    fn undo_step(&mut self) {
        if let Some(previous) = self.undo.pop() {
            let current = std::mem::replace(self.file(), previous);
            self.redo.push(current);
        }
    }

    fn redo_step(&mut self) {
        if let Some(next) = self.redo.pop() {
            let current = std::mem::replace(self.file(), next);
            self.undo.push(current);
        }
    }

    /// Pen colour swatches; in 2- and 4-colour modes a click with the
    /// right button (or the menu) changes the palette entry.
    fn palette_row(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.file().clone();
        let colors = snapshot.display_colors();
        ui.label("Colour:");
        for (index, &color) in colors.iter().enumerate() {
            let selected = usize::from(self.color) == index;
            let size = Vec2::splat(20.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let painter = ui.painter();
            painter.rect_filled(rect, 2.0, rgb(color));
            let outline = if selected {
                Stroke::new(2.0_f32, ui.visuals().selection.stroke.color)
            } else {
                Stroke::new(1.0_f32, ui.visuals().weak_text_color())
            };
            painter.rect_stroke(rect, 2.0, outline, egui::StrokeKind::Inside);
            let response = response.on_hover_text(format!(
                "Index {index}: colour {color}{}",
                if snapshot.mode == GfxMode::Sixteen {
                    ""
                } else {
                    " (right-click to change)"
                }
            ));
            if response.clicked() {
                self.color = index as u8;
            }
            if snapshot.mode != GfxMode::Sixteen {
                response.context_menu(|ui| {
                    ui.label(format!("Palette entry {index}"));
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(180.0);
                        for choice in 0..16u8 {
                            let (rect, swatch) =
                                ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                            ui.painter().rect_filled(rect, 2.0, rgb(choice));
                            if swatch.on_hover_text(format!("colour {choice}")).clicked() {
                                let mut file = snapshot.clone();
                                let palette = file.palette.get_or_insert_with(|| GfxPalette {
                                    name: None,
                                    colors: file.mode.default_palette(),
                                    line: 0,
                                });
                                palette.colors[index] = choice;
                                self.push_undo(snapshot.clone());
                                *self.file() = file;
                                ui.close();
                            }
                        }
                    });
                });
            }
        }
        if let Some(sprite) = snapshot.sprites.get(self.sprite) {
            ui.separator();
            ui.weak(format!(
                "{}x{}, {} bytes",
                sprite.width,
                sprite.height,
                sprite.width / snapshot.mode.pixels_per_byte() * sprite.height
            ));
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, id: egui::Id, before: &GfxFile) {
        let file = self.file().clone();
        let Some(sprite) = file.sprites.get(self.sprite) else {
            ui.centered_and_justified(|ui| {
                ui.weak("No sprites. Add one with +.");
            });
            return;
        };
        let colors = file.display_colors();
        let cell = Vec2::new(self.zoom * file.mode.pixel_aspect(), self.zoom);
        let canvas_id = id.with("gfx_canvas");

        // Keys while the canvas has focus.
        if ui.memory(|m| m.has_focus(canvas_id)) {
            ui.input_mut(|input| {
                if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || input.consume_key(Modifiers::COMMAND, Key::Y)
                {
                    self.redo_step();
                } else if input.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.undo_step();
                }
                for tool in Tool::ALL {
                    if input.consume_key(Modifiers::NONE, tool.key()) {
                        self.tool = tool;
                    }
                }
                if input.consume_key(Modifiers::NONE, Key::G) {
                    self.grid = !self.grid;
                }
            });
        }
        // Ctrl+wheel and pinch.
        let zoom = ui.input(|i| Some(i.zoom_delta()).filter(|delta| *delta != 1.0));

        egui::ScrollArea::both()
            .id_salt(id.with("gfx_scroll"))
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                let size = Vec2::new(cell.x * sprite.width as f32, cell.y * sprite.height as f32);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let response = response.on_hover_cursor(egui::CursorIcon::Crosshair);
                if let Some(delta) = zoom.filter(|_| response.hovered()) {
                    self.zoom = (self.zoom * delta).clamp(2.0, 48.0);
                }
                let pixel_at = |pos: Pos2| {
                    let x = ((pos.x - rect.left()) / cell.x).floor();
                    let y = ((pos.y - rect.top()) / cell.y).floor();
                    (x >= 0.0
                        && y >= 0.0
                        && (x as usize) < sprite.width
                        && (y as usize) < sprite.height)
                        .then_some((x as usize, y as usize))
                };
                let clamp = |pos: Pos2| {
                    let x = ((pos.x - rect.left()) / cell.x)
                        .floor()
                        .clamp(0.0, sprite.width as f32 - 1.0);
                    let y = ((pos.y - rect.top()) / cell.y)
                        .floor()
                        .clamp(0.0, sprite.height as f32 - 1.0);
                    (x as usize, y as usize)
                };

                // Start, continue and finish strokes.
                let (pressed, down, released, secondary, pos) = ui.input(|i| {
                    (
                        i.pointer.any_pressed(),
                        i.pointer.any_down(),
                        i.pointer.any_released(),
                        i.pointer.secondary_down() || i.pointer.secondary_pressed(),
                        i.pointer.interact_pos(),
                    )
                });
                if pressed
                    && response.contains_pointer()
                    && let Some(at) = pos.and_then(pixel_at)
                {
                    response.request_focus();
                    let value = if secondary { 0 } else { self.color };
                    match self.tool {
                        Tool::Pick => self.color = sprite.get(at.0, at.1),
                        Tool::Fill => {
                            self.push_undo(before.clone());
                            let index = self.sprite;
                            flood_fill(&mut self.file().sprites[index], at, value);
                        }
                        _ => {
                            self.push_undo(before.clone());
                            self.stroke = Some(Drag {
                                start: at,
                                last: at,
                                value,
                            });
                            if self.tool == Tool::Pen {
                                let index = self.sprite;
                                self.file().sprites[index].set(at.0, at.1, value);
                            }
                        }
                    }
                }
                if let (Some(stroke), Some(pos)) = (self.stroke.as_mut(), pos)
                    && down
                {
                    let at = clamp(pos);
                    if self.tool == Tool::Pen && at != stroke.last {
                        let (from, value) = (stroke.last, stroke.value);
                        stroke.last = at;
                        let index = self.sprite;
                        let target =
                            &mut self.file.as_mut().unwrap_or_else(|| unreachable!()).sprites
                                [index];
                        for (x, y) in line_points(from, at) {
                            target.set(x, y, value);
                        }
                    } else {
                        stroke.last = at;
                    }
                }
                if released && let Some(stroke) = self.stroke.take() {
                    let (index, tool) = (self.sprite, self.tool);
                    let target = &mut self.file().sprites[index];
                    match tool {
                        Tool::Line => {
                            for (x, y) in line_points(stroke.start, stroke.last) {
                                target.set(x, y, stroke.value);
                            }
                        }
                        Tool::Rect => {
                            for (x, y) in rect_points(stroke.start, stroke.last) {
                                target.set(x, y, stroke.value);
                            }
                        }
                        _ => {}
                    }
                }

                // Paint the pixels, the preview of a line or rectangle, and
                // the grid.
                let file = self.file.as_ref().unwrap_or_else(|| unreachable!());
                let sprite = &file.sprites[self.sprite];
                let mut preview = Vec::new();
                if let Some(stroke) = &self.stroke {
                    preview = match self.tool {
                        Tool::Line => line_points(stroke.start, stroke.last),
                        Tool::Rect => rect_points(stroke.start, stroke.last),
                        _ => Vec::new(),
                    };
                }
                let painter = ui.painter_at(rect);
                let visible = ui.clip_rect().intersect(rect);
                let first_x = ((visible.left() - rect.left()) / cell.x).floor().max(0.0) as usize;
                let last_x =
                    (((visible.right() - rect.left()) / cell.x).ceil() as usize).min(sprite.width);
                let first_y = ((visible.top() - rect.top()) / cell.y).floor().max(0.0) as usize;
                let last_y =
                    (((visible.bottom() - rect.top()) / cell.y).ceil() as usize).min(sprite.height);
                let cell_rect = |x: usize, y: usize| {
                    Rect::from_min_size(
                        rect.min + Vec2::new(x as f32 * cell.x, y as f32 * cell.y),
                        cell,
                    )
                };
                for y in first_y..last_y {
                    for x in first_x..last_x {
                        let value = sprite.get(x, y);
                        let color = colors.get(usize::from(value)).copied().unwrap_or(0);
                        painter.rect_filled(cell_rect(x, y), 0.0, rgb(color));
                    }
                }
                if let Some(stroke) = &self.stroke {
                    let color = rgb(colors.get(usize::from(stroke.value)).copied().unwrap_or(0));
                    for &(x, y) in &preview {
                        painter.rect_filled(cell_rect(x, y), 0.0, color);
                    }
                }
                if self.grid && cell.x.min(cell.y) >= 4.0 {
                    let thin = Stroke::new(1.0_f32, Color32::from_white_alpha(28));
                    let byte = Stroke::new(1.0_f32, Color32::from_white_alpha(70));
                    let per_byte = file.mode.pixels_per_byte();
                    for x in first_x..=last_x {
                        let px = rect.left() + x as f32 * cell.x;
                        let stroke = if x % per_byte == 0 { byte } else { thin };
                        painter.vline(px, rect.y_range(), stroke);
                    }
                    for y in first_y..=last_y {
                        painter.hline(rect.x_range(), rect.top() + y as f32 * cell.y, thin);
                    }
                }
                if let Some(at) = pos.filter(|_| response.hovered()).and_then(pixel_at) {
                    painter.rect_stroke(
                        cell_rect(at.0, at.1),
                        0.0,
                        Stroke::new(1.0_f32, Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                    response.on_hover_text_at_pointer(format!(
                        "{},{} = {:X}",
                        at.0,
                        at.1,
                        sprite.get(at.0, at.1)
                    ));
                }
            });
    }
}

fn rgb(color: u8) -> Color32 {
    let [r, g, b] = gfx::color_rgb(color);
    Color32::from_rgb(r, g, b)
}

/// The pixels on a line from `a` to `b` (Bresenham).
pub(crate) fn line_points(a: (usize, usize), b: (usize, usize)) -> Vec<(usize, usize)> {
    let (mut x, mut y) = (a.0 as i64, a.1 as i64);
    let (x1, y1) = (b.0 as i64, b.1 as i64);
    let dx = (x1 - x).abs();
    let dy = -(y1 - y).abs();
    let sx = if x < x1 { 1 } else { -1 };
    let sy = if y < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut out = Vec::new();
    loop {
        out.push((x as usize, y as usize));
        if x == x1 && y == y1 {
            return out;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// The outline of the rectangle with corners `a` and `b`.
pub(crate) fn rect_points(a: (usize, usize), b: (usize, usize)) -> Vec<(usize, usize)> {
    let (left, right) = (a.0.min(b.0), a.0.max(b.0));
    let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
    let mut out = Vec::new();
    for x in left..=right {
        out.push((x, top));
        if bottom != top {
            out.push((x, bottom));
        }
    }
    for y in top + 1..bottom {
        out.push((left, y));
        if right != left {
            out.push((right, y));
        }
    }
    out
}

/// Fills the 4-connected area of `at`'s value with `value`.
pub(crate) fn flood_fill(sprite: &mut GfxSprite, at: (usize, usize), value: u8) {
    let target = sprite.get(at.0, at.1);
    if target == value {
        return;
    }
    let mut stack = vec![at];
    while let Some((x, y)) = stack.pop() {
        if sprite.get(x, y) != target {
            continue;
        }
        sprite.set(x, y, value);
        if x > 0 {
            stack.push((x - 1, y));
        }
        if x + 1 < sprite.width {
            stack.push((x + 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if y + 1 < sprite.height {
            stack.push((x, y + 1));
        }
    }
}

/// `file` in another mode: widths round up to whole bytes, pixel values
/// that do not fit become the highest index, and the palette is dropped
/// for 16 colours or reset to the firmware default.
pub(crate) fn change_mode(file: &GfxFile, mode: GfxMode) -> GfxFile {
    let max = mode.colors() as u8 - 1;
    let mut out = GfxFile::new(mode);
    out.palette = match (mode, &file.palette) {
        (GfxMode::Sixteen, _) => None,
        (_, Some(palette)) if palette.colors.len() == mode.colors() => Some(palette.clone()),
        (_, Some(palette)) => Some(GfxPalette {
            name: palette.name.clone(),
            colors: mode.default_palette(),
            line: 0,
        }),
        (_, None) => None,
    };
    for sprite in &file.sprites {
        let mut sprite = sprite.clone();
        let width = sprite.width.next_multiple_of(mode.pixels_per_byte());
        if width != sprite.width {
            sprite.resize(width, sprite.height);
        }
        for value in &mut sprite.pixels {
            *value = (*value).min(max);
        }
        out.sprites.push(sprite);
    }
    out
}

#[cfg(test)]
#[path = "gfx_editor_tests.rs"]
mod tests;
