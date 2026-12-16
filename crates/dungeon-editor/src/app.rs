//! The game-toolkit application: a full-window egui overlay that draws the editor.

use dungeon_core::io;
use game_toolkit::prelude::*;

use crate::state::{State, TABS, tab_name};
use crate::tabs::{self, TabsUi};
use crate::textures::Textures;
use crate::{problems, widgets};

/// The editor application.
pub struct EditorApp {
    /// The egui overlay.
    ui: Ui,
    /// The editor state.
    state: State,
    /// The texture cache.
    tex: Textures,
    /// The per-tab interface state.
    tabs: TabsUi,
    /// The window title last set, to set it only on change.
    title: String,
}

impl Game for EditorApp {
    fn init(ctx: &mut Context) -> Result<Self> {
        let ui = Ui::new(&ctx.gfx)?;
        let state = initial_state();

        Ok(Self {
            ui,
            state,
            tex: Textures::default(),
            tabs: TabsUi::default(),
            title: String::new(),
        })
    }

    fn raw_window_event(&mut self, _ctx: &mut Context, event: &winit::event::WindowEvent) -> bool {
        self.ui.on_window_event(event)
    }

    fn update(&mut self, _ctx: &mut Context, _dt: f32) {}

    fn render(&mut self, ctx: &mut Context, frame: &mut Frame) {
        {
            let mut p = frame.painter(&mut ctx.gfx);
            p.clear([0.08, 0.08, 0.1, 1.0]);
        }

        let Self {
            ui,
            state,
            tex,
            tabs,
            ..
        } = self;
        let audio = &mut ctx.audio;
        ui.run(&mut ctx.gfx, frame, |ectx| {
            draw(ectx, state, tex, tabs, audio);
        });

        let title = self.state.title();
        if title != self.title {
            ctx.window.set_title(&title);
            self.title = title;
        }
    }
}

/// The state for the project named on the command line, or the sample game.
fn initial_state() -> State {
    let Some(arg) = std::env::args_os().nth(1) else {
        return State::new();
    };

    let path = std::path::PathBuf::from(arg);
    match io::load_path(&path) {
        Ok(project) => {
            let is_nova = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("nova"));
            State::with_project(project, is_nova.then_some(path))
        }
        Err(e) => {
            let mut s = State::new();
            s.status = Some(format!("Cannot open {}: {e}", path.display()));
            s
        }
    }
}

/// Draw the whole editor for one frame.
fn draw(
    ctx: &egui::Context,
    state: &mut State,
    tex: &mut Textures,
    tabs: &mut TabsUi,
    audio: &mut Option<Audio>,
) {
    tex.sync(state.generation);
    handle_shortcuts(ctx, state);

    ctx.root_ui(|ui| {
        egui::Panel::top("menu").show(ui, |ui| menu_bar(ui, state, tabs));
        egui::Panel::top("tabs").show(ui, |ui| tab_bar(ui, state));
        egui::Panel::bottom("problems")
            .resizable(true)
            .default_size(110.0)
            .show(ui, |ui| problems::panel(ui, state));
        egui::CentralPanel::default()
            .show(ui, |ui| tabs::show(ui, state, tex, tabs, audio.as_mut()));
    });
    tabs.play.show(ctx, audio.as_mut());

    let typing = ctx.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { .. }))
    });
    if typing {
        state.touch();
    }

    state.settle(ctx.input(|i| i.pointer.any_down()));
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}

/// Undo, redo and save keyboard shortcuts.
fn handle_shortcuts(ctx: &egui::Context, state: &mut State) {
    let undo = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
    let redo = egui::KeyboardShortcut::new(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::Z,
    );
    let redo_y = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
    let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);

    if ctx.input_mut(|i| i.consume_shortcut(&redo) || i.consume_shortcut(&redo_y)) {
        state.redo();
    } else if ctx.input_mut(|i| i.consume_shortcut(&undo)) {
        state.undo();
    }

    if ctx.input_mut(|i| i.consume_shortcut(&save)) {
        state.save();
    }
}

/// The menu bar: file operations, undo and redo, and the status message.
fn menu_bar(ui: &mut egui::Ui, state: &mut State, tabs: &mut TabsUi) {
    egui::MenuBar::new().ui(ui, |ui| {
        if ui
            .button("Play")
            .on_hover_text("Play the game from the title")
            .clicked()
        {
            tabs.play.start(&state.project, None);
        }

        ui.separator();
        ui.menu_button("File", |ui| {
            if ui.button("New (sample game)").clicked() {
                state.replace(State::new().project, None);
                ui.close();
            }

            if ui.button("Open…").clicked() {
                state.open_dialog();
                ui.close();
            }

            if ui.button("Save").clicked() {
                state.save();
                ui.close();
            }

            if ui.button("Save as…").clicked() {
                state.save_as_dialog();
                ui.close();
            }
        });

        ui.separator();
        if ui
            .add_enabled(state.can_undo(), egui::Button::new("Undo"))
            .clicked()
        {
            state.undo();
        }

        if ui
            .add_enabled(state.can_redo(), egui::Button::new("Redo"))
            .clicked()
        {
            state.redo();
        }

        if let Some(msg) = &state.status {
            ui.separator();
            ui.label(msg);
        }
    });
}

/// The tab bar, with a problem count on tabs that have problems.
fn tab_bar(ui: &mut egui::Ui, state: &mut State) {
    ui.horizontal_wrapped(|ui| {
        for tab in TABS.into_iter().filter(|&t| tabs::is_available(t)) {
            let count = state.problems.iter().filter(|d| d.loc.tab == tab).count();
            let label = widgets::with_count(tab_name(tab), count);
            if ui.selectable_label(state.tab == tab, label).clicked() {
                state.tab = tab;
            }
        }
    });
}
