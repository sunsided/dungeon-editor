//! The pixel editor: drawing tools, transforms, copy and paste, PNG import and export.
//!
//! The editor edits a [`Pixels`] of the project in place. It tells the caller what kind of
//! change it made ([`Edit`]): a pencil stroke is live and becomes one undo step when the
//! pointer is up; a fill, a transform, a paste or an import is complete at once.

mod canvas;
pub mod png;
mod preview;

use dungeon_core::model::{Palette, Pixels, TRANSPARENT};
use dungeon_core::paint;
use game_toolkit::prelude::egui;

pub use preview::PreviewKind;

/// A drawing tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// Free drawing.
    #[default]
    Pencil,
    /// A straight line from the press to the release.
    Line,
    /// A rectangle outline from the press to the release.
    Rect,
    /// A flood fill of a region of one colour.
    Fill,
    /// Pick the colour under the pointer.
    Pick,
}

impl Tool {
    /// All tools, with their names and keys, in toolbar order.
    const ALL: [(Tool, &'static str, egui::Key); 5] = [
        (Tool::Pencil, "Pencil (P)", egui::Key::P),
        (Tool::Line, "Line (L)", egui::Key::L),
        (Tool::Rect, "Rect (R)", egui::Key::R),
        (Tool::Fill, "Fill (F)", egui::Key::F),
        (Tool::Pick, "Pick (I)", egui::Key::I),
    ];
}

/// What the editor did to the pixels in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Edit {
    /// Nothing changed.
    None,
    /// A stroke is in progress: the change is not complete yet.
    Live,
    /// A complete change: commit it as one undo step.
    Done,
}

impl Edit {
    /// The larger of two edits: `Done` over `Live` over `None`.
    fn max(self, other: Self) -> Self {
        match (self, other) {
            (Self::Done, _) | (_, Self::Done) => Self::Done,
            (Self::Live, _) | (_, Self::Live) => Self::Live,
            _ => Self::None,
        }
    }
}

/// The image that the editor works on, and how to show it.
pub struct Target<'a> {
    /// The pixels, edited in place.
    pub pixels: &'a mut Pixels,
    /// The palette that shows the pixels.
    pub palette: &'a Palette,
    /// The largest channel value of a palette colour.
    pub max: u8,
    /// Whether the image can have transparent pixels.
    pub transparent: bool,
    /// The preview next to the canvas.
    pub preview: PreviewKind,
    /// The file name for PNG export, without extension.
    pub name: &'a str,
}

/// A shape drag in progress: line or rectangle.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// The pixel where the drag started.
    start: paint::Point,
    /// The pixel under the pointer in the last frame.
    last: paint::Point,
    /// The colour of the drag: primary or secondary.
    value: u8,
}

/// The state of the pixel editor, kept between frames and shared by all images.
pub struct PixelUi {
    /// The active tool.
    tool: Tool,
    /// The colour of the primary button: a slot or [`TRANSPARENT`].
    prim: u8,
    /// The colour of the secondary button: a slot or [`TRANSPARENT`].
    sec: u8,
    /// The copied image.
    clipboard: Option<Pixels>,
    /// The drag in progress.
    drag: Option<Drag>,
    /// The canvas texture, updated every frame.
    canvas: Option<egui::TextureHandle>,
    /// The preview texture, updated every frame.
    preview: Option<egui::TextureHandle>,
    /// The result of the last copy, paste, import or export.
    status: Option<String>,
    /// The screen rectangle of the canvas in the last frame.
    last_canvas: Option<egui::Rect>,
}

impl Default for PixelUi {
    fn default() -> Self {
        Self {
            tool: Tool::Pencil,
            prim: 2,
            sec: 0,
            clipboard: None,
            drag: None,
            canvas: None,
            preview: None,
            status: None,
            last_canvas: None,
        }
    }
}

impl PixelUi {
    /// Draw the editor for `t` and apply the user's edits to it.
    pub fn show(&mut self, ui: &mut egui::Ui, mut t: Target<'_>) -> Edit {
        if !t.transparent {
            self.prim = opaque(self.prim);
            self.sec = opaque(self.sec);
        }

        self.toolbar(ui);
        let mut edit = self.actions(ui, &mut t);
        ui.horizontal_top(|ui| {
            edit = edit.max(self.canvas(ui, &mut t));
            ui.vertical(|ui| {
                self.swatches(ui, &t);
                self.draw_preview(ui, &t);
            });
        });
        if let Some(s) = &self.status {
            ui.label(egui::RichText::new(s).weak());
        }

        edit
    }

    /// The tool buttons, and the tool keys while the pointer is over the editor.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (tool, name, _) in Tool::ALL {
                ui.selectable_value(&mut self.tool, tool, name);
            }
        });

        let typing = ui.ctx().egui_wants_keyboard_input();
        if !typing && ui.ui_contains_pointer() {
            ui.input(|i| {
                for (tool, _, key) in Tool::ALL {
                    if i.key_pressed(key) && !i.modifiers.command {
                        self.tool = tool;
                    }
                }
            });
        }
    }

    /// The transform, clipboard and PNG buttons.
    fn actions(&mut self, ui: &mut egui::Ui, t: &mut Target<'_>) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal(|ui| {
            let px = &mut *t.pixels;
            let square = px.width() == px.height();
            let mut act = |label: &str, tip: &str, f: &mut dyn FnMut(&mut Pixels)| {
                if ui.button(label).on_hover_text(tip).clicked() {
                    f(px);
                    edit = Edit::Done;
                }
            };
            act("Mirror", "Mirror left to right", &mut paint::mirror);
            act("Flip", "Flip upside down", &mut paint::flip);
            act(
                "Scroll left",
                "Scroll one pixel left; the edge wraps",
                &mut paint::scroll_left,
            );
            act(
                "Scroll up",
                "Scroll one pixel up; the edge wraps",
                &mut paint::scroll_up,
            );
            if square {
                act("Rotate", "Rotate 90 degrees clockwise", &mut |p| {
                    paint::rotate(p);
                });
            }

            ui.separator();
            edit = edit.max(self.clipboard_buttons(ui, t));
            ui.separator();
            edit = edit.max(self.png_buttons(ui, t));
        });

        edit
    }

    /// Copy and paste of the whole image.
    fn clipboard_buttons(&mut self, ui: &mut egui::Ui, t: &mut Target<'_>) -> Edit {
        let px = &mut *t.pixels;
        if ui.button("Copy").on_hover_text("Copy the image").clicked() {
            self.clipboard = Some(px.clone());
            self.status = Some("Copied.".into());
        }

        if !ui
            .button("Paste")
            .on_hover_text("Paste an image of the same size")
            .clicked()
        {
            return Edit::None;
        }

        let Some(c) = &self.clipboard else {
            self.status = Some("Nothing is copied yet.".into());
            return Edit::None;
        };
        if (c.width(), c.height()) != (px.width(), px.height()) {
            self.status = Some(format!("The copied image is {}x{}.", c.width(), c.height()));
            return Edit::None;
        }

        *px = c.clone();
        if !t.transparent {
            *px = Pixels(px.0.iter().map(|r| r.replace('.', "0")).collect());
        }

        self.status = None;
        Edit::Done
    }

    /// PNG import and export.
    fn png_buttons(&mut self, ui: &mut egui::Ui, t: &mut Target<'_>) -> Edit {
        let (w, h) = (t.pixels.width(), t.pixels.height());
        let tip = if t.transparent {
            format!(
                "Read a PNG, scaled to {w}x{h} and matched to the palette. Magenta or clear pixels become transparent."
            )
        } else {
            format!("Read a PNG, scaled to {w}x{h} and matched to the palette.")
        };
        let mut edit = Edit::None;
        if ui.button("Import PNG...").on_hover_text(tip).clicked() {
            match png::import(w, h, t.palette, t.max, t.transparent) {
                Ok(Some(img)) => {
                    *t.pixels = img;
                    edit = Edit::Done;
                    self.status = None;
                }
                Ok(None) => {}
                Err(e) => self.status = Some(e),
            }
        }

        if ui.button("Export PNG...").clicked() {
            self.status = png::export(t.pixels, t.palette, t.max, t.name).err();
        }

        edit
    }

    /// The colour swatches: the primary button picks the primary colour, the secondary
    /// button the secondary colour.
    fn swatches(&mut self, ui: &mut egui::Ui, t: &Target<'_>) {
        let (palette, max) = (t.palette, t.max);
        let slots: Vec<u8> = if t.transparent {
            std::iter::once(TRANSPARENT).chain(0..16).collect()
        } else {
            (0..16).collect()
        };
        egui::Grid::new("pixel-swatches")
            .spacing([2.0, 2.0])
            .show(ui, |ui| {
                for (i, &slot) in slots.iter().enumerate() {
                    let r = swatch(ui, palette, max, slot, slot == self.prim, slot == self.sec);
                    if r.clicked() {
                        self.prim = slot;
                    }

                    if r.secondary_clicked() {
                        self.sec = slot;
                    }

                    if (i + 1) % 6 == 0 {
                        ui.end_row();
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.label("L");
            swatch(ui, palette, max, self.prim, false, false);
            ui.label("R");
            swatch(ui, palette, max, self.sec, false, false);
        });
    }
}

/// `v`, or slot 0 for a transparent value.
fn opaque(v: u8) -> u8 {
    if v == TRANSPARENT { 0 } else { v }
}

/// The 8-bit colour of a slot, or a checker grey for transparency.
fn swatch_color(palette: &Palette, max: u8, slot: u8) -> egui::Color32 {
    if slot == TRANSPARENT {
        return egui::Color32::from_gray(90);
    }

    let [r, g, b] = palette.rgb8(slot, max);
    egui::Color32::from_rgb(r, g, b)
}

/// One colour swatch. `prim` and `sec` mark it as a selected colour.
fn swatch(
    ui: &mut egui::Ui,
    palette: &Palette,
    max: u8,
    slot: u8,
    prim: bool,
    sec: bool,
) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, swatch_color(palette, max, slot));
    if slot == TRANSPARENT {
        p.line_segment(
            [rect.left_bottom(), rect.right_top()],
            egui::Stroke::new(1.5, egui::Color32::RED),
        );
    }

    let stroke = match (prim, sec) {
        (true, _) => egui::Stroke::new(2.0, egui::Color32::WHITE),
        (_, true) => egui::Stroke::new(2.0, egui::Color32::LIGHT_BLUE),
        _ => egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
    };
    p.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
    let tip = if slot == TRANSPARENT {
        "transparent".to_owned()
    } else {
        format!("colour {slot}")
    };

    r.on_hover_text(tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A headless editor: an egui context, the editor state and an 8 by 8 image.
    struct Rig {
        /// The egui context, without a window.
        ctx: egui::Context,
        /// The editor.
        pui: PixelUi,
        /// The image.
        px: Pixels,
        /// The palette of the image.
        pal: Palette,
    }

    impl Rig {
        /// A rig with the line tool or another tool, and an image of slot 0.
        fn new(tool: Tool) -> Self {
            let pui = PixelUi {
                tool,
                prim: 7,
                sec: 9,
                ..PixelUi::default()
            };
            let pal = Palette {
                id: "P".into(),
                colors: (0..16).map(|i| [i % 8, i % 8, i % 8]).collect(),
                shade: (0..16).collect(),
            };
            Self {
                ctx: egui::Context::default(),
                pui,
                px: Pixels::filled(8, 8, 0),
                pal,
            }
        }

        /// Run one frame with `events` and give the edit of the frame.
        fn frame(&mut self, events: Vec<egui::Event>) -> Edit {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 900.0),
                )),
                events,
                ..egui::RawInput::default()
            };
            let mut edit = Edit::None;
            let (pui, px, pal) = (&mut self.pui, &mut self.px, &self.pal);
            let out = self.ctx.run_ui(input, |ui| {
                let t = Target {
                    pixels: px,
                    palette: pal,
                    max: 7,
                    transparent: false,
                    preview: PreviewKind::Tile,
                    name: "t",
                };
                edit = pui.show(ui, t);
            });
            let mut out = out;
            out.textures_delta.clear();
            edit
        }

        /// The screen position of the centre of pixel `(x, y)`.
        fn at(&self, x: f32, y: f32) -> egui::Pos2 {
            let r = self.pui.last_canvas.expect("a layout frame ran first");
            let s = r.width() / 8.0;
            r.min + egui::vec2((x + 0.5) * s, (y + 0.5) * s)
        }

        /// Move the pointer to pixel `(x, y)` and press or release `button`.
        fn button(
            &mut self,
            x: f32,
            y: f32,
            button: egui::PointerButton,
            pressed: bool,
            alt: bool,
        ) -> Edit {
            let pos = self.at(x, y);
            let modifiers = egui::Modifiers {
                alt,
                ..egui::Modifiers::NONE
            };
            self.frame(vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                },
            ])
        }

        /// Move the pointer to pixel `(x, y)`.
        fn move_to(&mut self, x: f32, y: f32) -> Edit {
            let pos = self.at(x, y);
            self.frame(vec![egui::Event::PointerMoved(pos)])
        }
    }

    /// A pencil drag paints a gapless line and becomes one complete edit on release.
    #[test]
    fn pencil_drag() {
        let mut r = Rig::new(Tool::Pencil);
        assert_eq!(r.frame(Vec::new()), Edit::None);
        assert_eq!(
            r.button(1.0, 1.0, egui::PointerButton::Primary, true, false),
            Edit::Live
        );
        assert_eq!(r.move_to(5.0, 1.0), Edit::Live);
        assert_eq!(
            r.button(5.0, 1.0, egui::PointerButton::Primary, false, false),
            Edit::Done
        );
        assert_eq!(r.px.0[1], "07777700");
    }

    /// A line shows only as an overlay until the release, and the secondary button paints
    /// the secondary colour.
    #[test]
    fn line_on_release() {
        let mut r = Rig::new(Tool::Line);
        assert_eq!(r.frame(Vec::new()), Edit::None);
        assert_eq!(
            r.button(0.0, 2.0, egui::PointerButton::Secondary, true, false),
            Edit::None
        );
        assert_eq!(r.move_to(3.0, 2.0), Edit::None);
        assert_eq!(r.px.0[2], "00000000", "nothing before the release");
        assert_eq!(
            r.button(3.0, 2.0, egui::PointerButton::Secondary, false, false),
            Edit::Done
        );
        assert_eq!(r.px.0[2], "99990000");
    }

    /// Alt and a press pick the colour under the pointer and paint nothing.
    #[test]
    fn alt_picks() {
        let mut r = Rig::new(Tool::Pencil);
        assert!(r.px.set(2, 2, 4));
        assert_eq!(r.frame(Vec::new()), Edit::None);
        assert_eq!(
            r.button(2.0, 2.0, egui::PointerButton::Primary, true, true),
            Edit::None
        );
        assert_eq!(
            r.button(2.0, 2.0, egui::PointerButton::Primary, false, true),
            Edit::None
        );
        assert_eq!(r.pui.prim, 4);
        assert_eq!(r.px.0[2], "00400000");
    }
}
