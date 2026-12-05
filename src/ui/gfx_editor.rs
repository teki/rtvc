//! The IDE's image editor for `.gfx` files: a pixel canvas in a TVC mode
//! with the file's palette, pen, line, rectangle, fill, pick and select
//! tools, a grid and zoom, and a grab of the TVC screen. The `.gfx` text
//! stays the buffer the IDE saves; every edit writes it again (comments in
//! the file are not kept).

use eframe::egui::{self, Color32, Event, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};

use crate::gfx::{self, GfxError, GfxFile, GfxMode, GfxPalette, GfxSprite};
use crate::tvc_vid::ScreenCapture;

/// Undo steps kept per editor.
const MAX_UNDO: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Line,
    Rect,
    Fill,
    Pick,
    Select,
}

impl Tool {
    const ALL: [Tool; 6] = [
        Tool::Pen,
        Tool::Line,
        Tool::Rect,
        Tool::Fill,
        Tool::Pick,
        Tool::Select,
    ];

    fn label(self) -> &'static str {
        match self {
            Tool::Pen => "Pen",
            Tool::Line => "Line",
            Tool::Rect => "Rect",
            Tool::Fill => "Fill",
            Tool::Pick => "Pick",
            Tool::Select => "Select",
        }
    }

    fn key(self) -> Key {
        match self {
            Tool::Pen => Key::P,
            Tool::Line => Key::L,
            Tool::Rect => Key::R,
            Tool::Fill => Key::F,
            Tool::Pick => Key::I,
            Tool::Select => Key::S,
        }
    }
}

/// A rectangle of sprite pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Area {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Area {
    pub(crate) fn from_corners(a: (usize, usize), b: (usize, usize)) -> Area {
        Area {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: a.0.abs_diff(b.0) + 1,
            h: a.1.abs_diff(b.1) + 1,
        }
    }
}

/// The selected rectangle of a sprite. Once moved, its pixels are lifted:
/// the sprite is `base` (the sprite without them) with `pixels` stamped at
/// `x`, `y`, so it can move on without losing what it covers.
#[derive(Clone, Debug)]
struct Selection {
    sprite: usize,
    x: i64,
    y: i64,
    w: usize,
    h: usize,
    lifted: Option<(GfxSprite, GfxSprite)>,
}

impl Selection {
    /// The part inside a sprite of `width` x `height`.
    fn clip(&self, width: usize, height: usize) -> Option<Area> {
        let left = self.x.max(0);
        let top = self.y.max(0);
        let right = (self.x + self.w as i64).min(width as i64);
        let bottom = (self.y + self.h as i64).min(height as i64);
        (left < right && top < bottom).then(|| Area {
            x: left as usize,
            y: top as usize,
            w: (right - left) as usize,
            h: (bottom - top) as usize,
        })
    }

    fn contains(&self, x: i64, y: i64) -> bool {
        (self.x..self.x + self.w as i64).contains(&x)
            && (self.y..self.y + self.h as i64).contains(&y)
    }
}

/// What a drag with the Select tool is doing.
#[derive(Clone, Copy)]
enum SelectDrag {
    /// Drawing a new selection from this pixel.
    Area((usize, usize)),
    /// Moving the selection, held at this offset from its corner.
    Move(i64, i64),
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
    selection: Option<Selection>,
    select_drag: Option<SelectDrag>,
    /// The last copied pixels, for Paste when the system clipboard has none.
    clipboard: Option<GfxSprite>,
    /// A grab that did not fit the image, shown in the tool row.
    message: Option<String>,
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
            selection: None,
            select_drag: None,
            clipboard: None,
            message: None,
            undo: Vec::new(),
            redo: Vec::new(),
            new_size: (16, 16),
        }
    }
}

/// Reads the TVC screen for Grab screen; `None` when the machine is not a
/// TVC.
pub type ScreenSource<'a> = &'a dyn Fn() -> Option<ScreenCapture>;

/// What the IDE should do after the editor drew.
pub enum GfxAction {
    /// The text cannot be read as an image; show it as text.
    ShowText,
}

impl GfxEditor {
    /// Draws the editor for the `.gfx` source `text`, writing it on edits.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        text: &mut String,
        screen: ScreenSource,
    ) -> Option<GfxAction> {
        if *text != self.text || (self.file.is_none() && self.error.is_none()) {
            self.load(text);
        }
        let Some(file) = self.file.as_mut() else {
            return self.start_ui(ui, text, screen);
        };
        let before = file.clone();
        self.sprite = self.sprite.min(file.sprites.len().saturating_sub(1));

        ui.horizontal_wrapped(|ui| self.controls(ui, screen));
        ui.horizontal_wrapped(|ui| self.palette_row(ui));
        // The controls can add, delete or undo sprites.
        let count = self.file().sprites.len();
        self.sprite = self.sprite.min(count.saturating_sub(1));
        if self
            .selection
            .as_ref()
            .is_some_and(|sel| sel.sprite != self.sprite)
            || self.tool != Tool::Select
        {
            self.deselect();
        }
        if let Some(message) = &self.message {
            ui.colored_label(ui.visuals().warn_fg_color, message);
        }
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
        self.deselect();
    }

    /// Shown when the text is empty or not a valid image.
    fn start_ui(
        &mut self,
        ui: &mut egui::Ui,
        text: &mut String,
        screen: ScreenSource,
    ) -> Option<GfxAction> {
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
            if ui
                .button("From the TVC screen")
                .on_hover_text("A sprite of the whole screen, in its mode and palette")
                .clicked()
            {
                match screen() {
                    Some(capture) => {
                        let mode = GfxMode::from_port(capture.mode);
                        if let Ok((file, _)) = grab_screen(&GfxFile::new(mode), &capture) {
                            *text = file.to_text();
                            self.load(text);
                            self.undo.clear();
                            self.redo.clear();
                        }
                    }
                    None => self.message = Some("Grab needs a TVC.".to_string()),
                }
            }
            if let Some(message) = &self.message {
                ui.weak(message);
            }
        });
        action
    }

    /// The selected sprite.
    fn current(&self) -> Option<&GfxSprite> {
        self.file.as_ref()?.sprites.get(self.sprite)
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

    fn controls(&mut self, ui: &mut egui::Ui, screen: ScreenSource) {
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
                self.deselect();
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
            self.deselect();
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
        ui.separator();
        if ui
            .button("Grab screen")
            .on_hover_text(
                "Add the TVC screen as a sprite, in the image's mode and the screen's palette",
            )
            .clicked()
        {
            self.message = match screen() {
                Some(capture) => self.grab(&capture).err(),
                None => Some("Grab needs a TVC.".to_string()),
            };
        }
        if self.selection.is_some() {
            if ui
                .button("Crop")
                .on_hover_text("Cut the sprite down to the selection (widened to whole bytes)")
                .clicked()
            {
                self.crop_to_selection();
            }
            if ui
                .button("New sprite")
                .on_hover_text("A new sprite from the selection (widened to whole bytes)")
                .clicked()
            {
                self.sprite_from_selection();
            }
        }
    }

    /// Adds the screen as a sprite and selects it.
    pub(crate) fn grab(&mut self, capture: &ScreenCapture) -> Result<(), String> {
        let snapshot = self.file().clone();
        let (file, index) = grab_screen(&snapshot, capture)?;
        self.push_undo(snapshot);
        *self.file() = file;
        self.sprite = index;
        Ok(())
    }

    fn deselect(&mut self) {
        self.selection = None;
        self.select_drag = None;
    }

    /// Selects all of the current sprite.
    pub(crate) fn select_all(&mut self) {
        let Some(sprite) = self.current() else {
            return;
        };
        let (w, h) = (sprite.width, sprite.height);
        self.tool = Tool::Select;
        self.selection = Some(Selection {
            sprite: self.sprite,
            x: 0,
            y: 0,
            w,
            h,
            lifted: None,
        });
    }

    /// Selects `area` of the current sprite.
    pub(crate) fn select(&mut self, area: Area) {
        self.tool = Tool::Select;
        self.selection = Some(Selection {
            sprite: self.sprite,
            x: area.x as i64,
            y: area.y as i64,
            w: area.w,
            h: area.h,
            lifted: None,
        });
    }

    /// The selected pixels.
    fn selected_pixels(&mut self) -> Option<GfxSprite> {
        let index = self.sprite;
        let selection = self.selection.as_ref()?;
        if let Some((pixels, _)) = &selection.lifted {
            return Some(pixels.clone());
        }
        let sprite = self.file.as_ref()?.sprites.get(index)?;
        let area = selection.clip(sprite.width, sprite.height)?;
        Some(copy_area(sprite, area))
    }

    /// Moves the selection's corner to `x`, `y`, lifting its pixels first.
    pub(crate) fn move_selection_to(&mut self, x: i64, y: i64) {
        let index = self.sprite;
        let Some(mut selection) = self.selection.take() else {
            return;
        };
        if selection.lifted.is_none() {
            let snapshot = self.file().clone();
            let mut base = snapshot.sprites[index].clone();
            let Some(area) = selection.clip(base.width, base.height) else {
                return;
            };
            let pixels = copy_area(&base, area);
            clear_area(&mut base, area);
            self.push_undo(snapshot);
            selection.lifted = Some((pixels, base));
        }
        let Some((pixels, base)) = &selection.lifted else {
            return;
        };
        let mut sprite = base.clone();
        stamp(&mut sprite, pixels, x, y);
        self.file().sprites[index] = sprite;
        selection.x = x;
        selection.y = y;
        self.selection = Some(selection);
    }

    /// Clears the selected pixels to 0; the selection stays.
    pub(crate) fn delete_selection(&mut self) {
        let index = self.sprite;
        let Some(selection) = self.selection.as_mut() else {
            return;
        };
        if let Some((_, base)) = selection.lifted.take() {
            self.file().sprites[index] = base;
            return;
        }
        let selection = selection.clone();
        let snapshot = self.file().clone();
        let sprite = &snapshot.sprites[index];
        let Some(area) = selection.clip(sprite.width, sprite.height) else {
            return;
        };
        self.push_undo(snapshot);
        clear_area(&mut self.file().sprites[index], area);
    }

    /// Copies the selection as rows of pixel digits, the `.gfx` notation.
    fn copy_selection(&mut self, ctx: &egui::Context) {
        if let Some(pixels) = self.selected_pixels() {
            ctx.copy_text(pixel_rows(&pixels));
            self.clipboard = Some(pixels);
        }
    }

    /// Pastes `pixels` as a lifted selection at the selection's corner, or
    /// at the top left.
    pub(crate) fn paste(&mut self, pixels: GfxSprite) {
        let index = self.sprite;
        if index >= self.file().sprites.len() {
            return;
        }
        let max = self.file().mode.colors() as u8 - 1;
        let mut pixels = pixels;
        for value in &mut pixels.pixels {
            *value = (*value).min(max);
        }
        let (x, y) = self
            .selection
            .as_ref()
            .map_or((0, 0), |sel| (sel.x.max(0), sel.y.max(0)));
        let snapshot = self.file().clone();
        let base = snapshot.sprites[index].clone();
        self.push_undo(snapshot);
        self.tool = Tool::Select;
        self.selection = Some(Selection {
            sprite: index,
            x,
            y,
            w: pixels.width,
            h: pixels.height,
            lifted: Some((pixels, base)),
        });
        self.move_selection_to(x, y);
    }

    /// The selection widened to whole bytes, inside the sprite.
    fn byte_area(&mut self) -> Option<Area> {
        let mode = self.file.as_ref()?.mode;
        let sprite = self.current()?;
        let area = self.selection.as_ref()?.clip(sprite.width, sprite.height)?;
        Some(byte_aligned(area, mode, sprite.width))
    }

    /// Cuts the sprite down to the selection.
    pub(crate) fn crop_to_selection(&mut self) {
        let Some(area) = self.byte_area() else {
            return;
        };
        let index = self.sprite;
        let snapshot = self.file().clone();
        let sprite = &snapshot.sprites[index];
        let mut cropped = copy_area(sprite, area);
        cropped.name = sprite.name.clone();
        self.push_undo(snapshot);
        self.file().sprites[index] = cropped;
        self.new_size = (area.w, area.h);
        self.deselect();
    }

    /// Adds a sprite with the selected pixels and selects it.
    pub(crate) fn sprite_from_selection(&mut self) {
        let Some(area) = self.byte_area() else {
            return;
        };
        let Some(pixels) = self.current().map(|sprite| copy_area(sprite, area)) else {
            return;
        };
        self.new_size = (area.w, area.h);
        self.add_sprite();
        let index = self.sprite;
        let name = self.file().sprites[index].name.clone();
        self.file().sprites[index] = GfxSprite { name, ..pixels };
        self.deselect();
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
        self.deselect();
        if let Some(previous) = self.undo.pop() {
            let current = std::mem::replace(self.file(), previous);
            self.redo.push(current);
        }
    }

    fn redo_step(&mut self) {
        self.deselect();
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
                if input.consume_key(Modifiers::COMMAND, Key::A) {
                    self.select_all();
                }
                if self.selection.is_some() {
                    if input.consume_key(Modifiers::NONE, Key::Escape)
                        || input.consume_key(Modifiers::NONE, Key::Enter)
                    {
                        self.deselect();
                    } else if input.consume_key(Modifiers::NONE, Key::Delete)
                        || input.consume_key(Modifiers::NONE, Key::Backspace)
                    {
                        self.delete_selection();
                    }
                }
                // Arrows nudge the selection a pixel; with Shift, a byte
                // across or 8 rows down.
                let byte = file.mode.pixels_per_byte() as i64;
                for (key, dx, dy) in [
                    (Key::ArrowLeft, -1, 0),
                    (Key::ArrowRight, 1, 0),
                    (Key::ArrowUp, 0, -1),
                    (Key::ArrowDown, 0, 1),
                ] {
                    for (modifiers, step) in
                        [(Modifiers::NONE, (1, 1)), (Modifiers::SHIFT, (byte, 8))]
                    {
                        while let Some(sel) = &self.selection
                            && input.consume_key(modifiers, key)
                        {
                            let (x, y) = (sel.x + dx * step.0, sel.y + dy * step.1);
                            self.move_selection_to(x, y);
                        }
                    }
                }
            });
            // Clipboard events, or the plain Cmd+C/X/V keys where the host
            // sends no clipboard event (the internal clipboard serves then).
            let events = ui.input(|input| input.events.clone());
            let command_key = |key: Key| {
                events.iter().any(|event| {
                    matches!(event, Event::Key { key: k, pressed: true, modifiers, .. }
                        if *k == key && modifiers.command_only())
                })
            };
            let has = |want: fn(&Event) -> bool| events.iter().any(want);
            let copy = has(|e| matches!(e, Event::Copy)) || command_key(Key::C);
            let cut = has(|e| matches!(e, Event::Cut)) || command_key(Key::X);
            let pasted = events.iter().find_map(|event| match event {
                Event::Paste(text) => Some(text.clone()),
                _ => None,
            });
            if cut {
                self.copy_selection(ui.ctx());
                self.delete_selection();
            } else if copy {
                self.copy_selection(ui.ctx());
            }
            let max = file.mode.colors() as u8 - 1;
            let paste = match pasted {
                Some(text) => pixels_from_rows(&text, max).or_else(|| self.clipboard.clone()),
                None if command_key(Key::V) => self.clipboard.clone(),
                None => None,
            };
            if let Some(pixels) = paste {
                self.paste(pixels);
            }
        }
        // Ctrl+wheel and pinch.
        let zoom = ui.input(|i| Some(i.zoom_delta()).filter(|delta| *delta != 1.0));

        egui::ScrollArea::both()
            .id_salt(id.with("gfx_scroll"))
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                let size = Vec2::new(cell.x * sprite.width as f32, cell.y * sprite.height as f32);
                // The canvas's own id, so the keys above find it focused.
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let response = ui
                    .interact(rect, canvas_id, Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Crosshair);
                if response.has_focus() {
                    // Arrows and Escape act on the selection, not on focus.
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            canvas_id,
                            egui::EventFilter {
                                tab: false,
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                escape: true,
                            },
                        )
                    });
                }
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
                let cell_at = |pos: Pos2| {
                    (
                        ((pos.x - rect.left()) / cell.x).floor() as i64,
                        ((pos.y - rect.top()) / cell.y).floor() as i64,
                    )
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
                        Tool::Select => {
                            let (x, y) = (at.0 as i64, at.1 as i64);
                            match &self.selection {
                                Some(sel) if sel.contains(x, y) => {
                                    self.select_drag = Some(SelectDrag::Move(x - sel.x, y - sel.y));
                                }
                                _ => {
                                    self.deselect();
                                    self.select_drag = Some(SelectDrag::Area(at));
                                }
                            }
                        }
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
                if down && let (Some(drag), Some(pos)) = (self.select_drag, pos) {
                    match drag {
                        SelectDrag::Area(start) => {
                            self.select(Area::from_corners(start, clamp(pos)));
                        }
                        SelectDrag::Move(dx, dy) => {
                            let (x, y) = cell_at(pos);
                            let target = (x - dx, y - dy);
                            if self
                                .selection
                                .as_ref()
                                .is_some_and(|sel| (sel.x, sel.y) != target)
                            {
                                self.move_selection_to(target.0, target.1);
                            }
                        }
                    }
                }
                if released && let Some(drag) = self.select_drag.take() {
                    // A click without a drag clears the selection.
                    if let SelectDrag::Area(start) = drag
                        && self.selection.as_ref().is_some_and(|sel| {
                            (sel.x, sel.y, sel.w, sel.h) == (start.0 as i64, start.1 as i64, 1, 1)
                        })
                    {
                        self.selection = None;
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
                if let Some(sel) = &self.selection {
                    let outline = Rect::from_min_size(
                        rect.min + Vec2::new(sel.x as f32 * cell.x, sel.y as f32 * cell.y),
                        Vec2::new(sel.w as f32 * cell.x, sel.h as f32 * cell.y),
                    );
                    for (width, color) in [(3.0_f32, Color32::BLACK), (1.0, Color32::WHITE)] {
                        painter.rect_stroke(
                            outline,
                            0.0,
                            Stroke::new(width, color),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(pos) = pos.filter(|_| response.hovered()) {
                        let (x, y) = cell_at(pos);
                        if sel.contains(x, y) {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
                        }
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

/// The pixels of `area`.
pub(crate) fn copy_area(sprite: &GfxSprite, area: Area) -> GfxSprite {
    let mut out = GfxSprite::new(&sprite.name, area.w, area.h);
    for y in 0..area.h {
        for x in 0..area.w {
            out.set(x, y, sprite.get(area.x + x, area.y + y));
        }
    }
    out
}

/// Sets `area` to 0.
pub(crate) fn clear_area(sprite: &mut GfxSprite, area: Area) {
    for y in area.y..area.y + area.h {
        for x in area.x..area.x + area.w {
            sprite.set(x, y, 0);
        }
    }
}

/// Writes `pixels` with their corner at `x`, `y`; what falls outside the
/// sprite is dropped.
pub(crate) fn stamp(sprite: &mut GfxSprite, pixels: &GfxSprite, x: i64, y: i64) {
    for py in 0..pixels.height {
        for px in 0..pixels.width {
            let (tx, ty) = (x + px as i64, y + py as i64);
            if (0..sprite.width as i64).contains(&tx) && (0..sprite.height as i64).contains(&ty) {
                sprite.set(tx as usize, ty as usize, pixels.get(px, py));
            }
        }
    }
}

/// `area` widened to whole bytes of `mode`, inside a sprite `width` wide
/// (itself whole bytes).
pub(crate) fn byte_aligned(area: Area, mode: GfxMode, width: usize) -> Area {
    let step = mode.pixels_per_byte();
    let left = area.x / step * step;
    let right = (area.x + area.w).next_multiple_of(step).min(width);
    Area {
        x: left,
        w: right - left,
        ..area
    }
}

/// Pixels as `.gfx` rows: `.` for 0, else one hex digit.
pub(crate) fn pixel_rows(pixels: &GfxSprite) -> String {
    let mut out = String::new();
    for y in 0..pixels.height {
        for x in 0..pixels.width {
            let value = pixels.get(x, y);
            out.push(if value == 0 {
                '.'
            } else {
                char::from_digit(u32::from(value), 16)
                    .unwrap_or('.')
                    .to_ascii_uppercase()
            });
        }
        out.push('\n');
    }
    out
}

/// Pixel rows as [`pixel_rows`] writes them, or `None` when `text` is not
/// a rectangle of them. Values above `max` become `max`.
pub(crate) fn pixels_from_rows(text: &str, max: u8) -> Option<GfxSprite> {
    let rows: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|row| !row.is_empty())
        .collect();
    let width = rows.first()?.chars().count();
    if rows.iter().any(|row| row.chars().count() != width) {
        return None;
    }
    let mut pixels = GfxSprite::new("CLIP", width, rows.len());
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let value = if ch == '.' { 0 } else { ch.to_digit(16)? as u8 };
            pixels.set(x, y, value.min(max));
        }
    }
    Some(pixels)
}

/// `file` with the screen added as a sprite named `SCREEN` (or `SCREEN2`,
/// ...), and the new sprite's index. An image with no sprites takes the
/// screen's mode; the 2- and 4-colour palette becomes the screen's.
pub(crate) fn grab_screen(
    file: &GfxFile,
    capture: &ScreenCapture,
) -> Result<(GfxFile, usize), String> {
    let mode = GfxMode::from_port(capture.mode);
    if file.mode != mode && !file.sprites.is_empty() {
        return Err(format!(
            "The screen is in {mode}-colour mode and this image in {}: grab into a new image.",
            file.mode
        ));
    }
    let mut out = file.clone();
    out.mode = mode;
    if mode == GfxMode::Sixteen {
        out.palette = None;
    } else {
        let colors = capture.palette[..mode.colors()].to_vec();
        if out.palette.is_some() || colors != mode.default_palette() {
            out.palette = Some(GfxPalette {
                name: out.palette.as_ref().and_then(|p| p.name.clone()),
                colors,
                line: 0,
            });
        }
    }
    let name = std::iter::once("SCREEN".to_string())
        .chain((2..).map(|n| format!("SCREEN{n}")))
        .find(|name| !out.sprites.iter().any(|s| s.name == *name))
        .unwrap_or_default();
    let lines = capture.lines.min(mode.screen_size().1);
    out.sprites.push(gfx::sprite_from_bytes(
        &name,
        mode,
        capture.width_bytes,
        lines,
        &capture.bytes,
    ));
    Ok((out.clone(), out.sprites.len() - 1))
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
