//! The parts that the Monsters, People, Props and Scenery tabs share: the list with new,
//! copy and delete, the id field, the size choice and the sprite editor.
//!
//! Kind ids are unique across all four kinds, because levels place them by id.

use dungeon_core::model::{
    Decor, Monster, Npc, Palette, Pixels, Project, Prop, TRANSPARENT, free_id,
};
use game_toolkit::prelude::egui;

use crate::state::State;
use crate::textures::Textures;
use crate::widgets::id_edit;
use crate::widgets::pixel::{Edit, PixelUi, PreviewKind, Target};

/// A kind of placed thing: monster, prop, person or scenery.
pub trait Kind: Clone + 'static {
    /// The kinds of this type in `p`.
    fn all(p: &Project) -> &Vec<Self>;
    /// The kinds of this type in `p`, to change.
    fn all_mut(p: &mut Project) -> &mut Vec<Self>;
    /// The id.
    fn id(&self) -> &str;
    /// The id, to change.
    fn id_mut(&mut self) -> &mut String;
    /// The sprite of the list thumbnail.
    fn sprite(&self) -> &Pixels;
    /// The second line of the list entry.
    fn sub(&self) -> String;
    /// A new kind for `p` with the id `id`.
    fn fresh(p: &Project, id: String) -> Self;
    /// The id stem of a new kind.
    const STEM: &'static str;
    /// Whether `p` has room for one more kind of this type.
    fn room(p: &Project) -> bool {
        let total = p.monsters.len() + p.props.len() + p.npcs.len() + p.decor.len();
        total < usize::from(p.limits.kinds)
    }
}

/// An empty sprite of the size of the project limits.
fn empty_sprite(p: &Project) -> Pixels {
    let n = usize::from(p.limits.sprite);
    Pixels::filled(n, n, TRANSPARENT)
}

/// The first size class id, for a new kind.
fn first_size(p: &Project, want: &str) -> String {
    p.sizes
        .iter()
        .find(|s| s.id == want)
        .or_else(|| p.sizes.first())
        .map_or_else(String::new, |s| s.id.clone())
}

impl Kind for Monster {
    const STEM: &'static str = "MONSTER";

    fn all(p: &Project) -> &Vec<Self> {
        &p.monsters
    }

    fn all_mut(p: &mut Project) -> &mut Vec<Self> {
        &mut p.monsters
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn sprite(&self) -> &Pixels {
        &self.idle
    }

    fn sub(&self) -> String {
        format!(
            "HP {} · ATK {}{}",
            self.hp,
            self.atk,
            if self.boss { " · boss" } else { "" }
        )
    }

    fn fresh(p: &Project, id: String) -> Self {
        Self {
            id,
            name: "MONSTER".into(),
            plural: "MONSTERS".into(),
            group: "A PACK OF".into(),
            attack: "A MONSTER ATTACKS!".into(),
            death: " FALLS!".into(),
            hp: 10,
            atk: 5,
            df: 1,
            xp: 5,
            gold: 3,
            run: 50,
            size: first_size(p, "standing"),
            boss: false,
            fire_weak: false,
            spell: None,
            idle: empty_sprite(p),
            strike: empty_sprite(p),
        }
    }

    fn room(p: &Project) -> bool {
        let total = p.monsters.len() + p.props.len() + p.npcs.len() + p.decor.len();
        total < usize::from(p.limits.kinds) && p.monsters.len() < usize::from(p.limits.monsters)
    }
}

impl Kind for Prop {
    const STEM: &'static str = "THING";

    fn all(p: &Project) -> &Vec<Self> {
        &p.props
    }

    fn all_mut(p: &mut Project) -> &mut Vec<Self> {
        &mut p.props
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn sprite(&self) -> &Pixels {
        &self.sprite
    }

    fn sub(&self) -> String {
        let solid = if self.blocks { "solid" } else { "walk-through" };
        if self.shop {
            format!("{solid} · shop")
        } else {
            solid.to_owned()
        }
    }

    fn fresh(p: &Project, id: String) -> Self {
        Self {
            id,
            size: first_size(p, "small"),
            blocks: false,
            shop: false,
            bump: None,
            sprite: empty_sprite(p),
        }
    }
}

impl Kind for Decor {
    const STEM: &'static str = "THING";

    fn all(p: &Project) -> &Vec<Self> {
        &p.decor
    }

    fn all_mut(p: &mut Project) -> &mut Vec<Self> {
        &mut p.decor
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn sprite(&self) -> &Pixels {
        &self.sprite
    }

    fn sub(&self) -> String {
        if self.blocks {
            "solid".into()
        } else {
            "walk-through".into()
        }
    }

    fn fresh(p: &Project, id: String) -> Self {
        Self {
            id,
            size: first_size(p, "standing"),
            blocks: true,
            bump: None,
            sprite: empty_sprite(p),
        }
    }
}

impl Kind for Npc {
    const STEM: &'static str = "STRANGER";

    fn all(p: &Project) -> &Vec<Self> {
        &p.npcs
    }

    fn all_mut(p: &mut Project) -> &mut Vec<Self> {
        &mut p.npcs
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn sprite(&self) -> &Pixels {
        &self.sprite
    }

    fn sub(&self) -> String {
        self.name.clone()
    }

    fn fresh(p: &Project, id: String) -> Self {
        use dungeon_core::script::{Action, Cond};

        let flag = format!("MET_{id}");
        Self {
            name: "STRANGER".into(),
            size: first_size(p, "standing"),
            sprite: p
                .npcs
                .first()
                .map_or_else(|| empty_sprite(p), |n| n.sprite.clone()),
            talk: vec![Action::If {
                cond: Cond::Not(Box::new(Cond::Flag(flag.clone()))),
                then: vec![
                    Action::Say("STRANGER: WELL MET,|TRAVELLER.".into()),
                    Action::Set(flag),
                ],
                otherwise: vec![Action::Say("STRANGER: SAFE TRAVELS.".into())],
            }],
            id,
        }
    }
}

/// The interface state that the kind tabs share.
#[derive(Default)]
pub struct KindUi {
    /// The id being edited, applied when the field loses focus.
    pub id_edit: Option<String>,
    /// The sprite editor.
    pub pixel: PixelUi,
    /// The last refused change, for the user.
    pub status: Option<String>,
}

/// The index of the selected kind of type `K`: the one named by the selection, else the
/// first. `None` when there is none.
pub fn selected<K: Kind>(state: &State) -> Option<usize> {
    let all = K::all(&state.project);
    if all.is_empty() {
        return None;
    }

    let found = state
        .sel
        .id
        .as_deref()
        .and_then(|id| all.iter().position(|k| k.id() == id));
    Some(found.unwrap_or(0))
}

/// The palette that shows the kind `id`: the palette of the first level that places it,
/// else the first palette.
pub fn palette_for(p: &Project, id: &str) -> Option<Palette> {
    p.levels
        .iter()
        .find(|l| l.objects.iter().any(|o| o.kind == id) || l.decor.iter().any(|d| d.kind == id))
        .and_then(|l| p.palette(&l.palette))
        .or_else(|| p.palettes.first())
        .cloned()
}

/// The list of kinds of type `K` with new, copy and delete.
pub fn list<K: Kind>(
    ui: &mut egui::Ui,
    state: &mut State,
    tex: &mut Textures,
    kui: &mut KindUi,
    title: &str,
) {
    ui.heading(title);
    let sel = selected::<K>(state);
    let max = state.project.limits.color_max();
    let mut pick = None;
    for (i, k) in K::all(&state.project).iter().enumerate() {
        ui.horizontal(|ui| {
            if let Some(pal) = palette_for(&state.project, k.id()) {
                let h = tex.get(
                    ui.ctx(),
                    &format!("kind:{}:{}", k.id(), pal.id),
                    k.sprite(),
                    &pal,
                    max,
                );
                ui.add(egui::Image::new(&h).fit_to_exact_size(egui::vec2(28.0, 28.0)));
            }

            if ui
                .selectable_label(sel == Some(i), format!("{}\n{}", k.id(), k.sub()))
                .clicked()
            {
                pick = Some(k.id().to_owned());
            }
        });
    }

    if let Some(id) = pick {
        state.sel.id = Some(id);
        kui.id_edit = None;
        kui.status = None;
    }

    list_buttons::<K>(ui, state, kui, sel);
}

/// The new, copy and delete buttons of a kind list.
fn list_buttons<K: Kind>(
    ui: &mut egui::Ui,
    state: &mut State,
    kui: &mut KindUi,
    sel: Option<usize>,
) {
    let room = K::room(&state.project);
    let (new, copy, delete) = ui
        .horizontal(|ui| {
            (
                ui.add_enabled(room, egui::Button::new("New")).clicked(),
                ui.add_enabled(room && sel.is_some(), egui::Button::new("Copy"))
                    .clicked(),
                ui.add_enabled(sel.is_some(), egui::Button::new("Delete"))
                    .clicked(),
            )
        })
        .inner;

    let p = &mut state.project;
    let current = sel.and_then(|i| K::all(p).get(i)).cloned();
    let added = match (new, copy, &current) {
        (true, _, _) => Some(K::fresh(p, free_id(K::STEM, p.kind_ids()))),
        (_, true, Some(k)) => {
            let mut c = k.clone();
            *c.id_mut() = free_id(k.id(), p.kind_ids());
            Some(c)
        }
        _ => None,
    };

    if let Some(k) = added {
        state.sel.id = Some(k.id().to_owned());
        kui.id_edit = None;
        K::all_mut(p).push(k);
        state.commit();
        return;
    }

    if let (true, Some(i), Some(k)) = (delete, sel, current) {
        let users = p.kind_users(k.id());
        if users.is_empty() {
            K::all_mut(p).remove(i);
            kui.id_edit = None;
            state.sel.id = K::all(p)
                .get(i.saturating_sub(1))
                .map(|x| x.id().to_owned());
            state.commit();
        } else {
            kui.status = Some(format!(
                "{} is placed in {}: remove it there first.",
                k.id(),
                users.join(", ")
            ));
        }
    }
}

/// The id field of kind `i`. A new id must be free among all kinds; the levels follow.
pub fn id_field<K: Kind>(ui: &mut egui::Ui, state: &mut State, kui: &mut KindUi, i: usize) {
    let Some(current) = K::all(&state.project).get(i).map(|k| k.id().to_owned()) else {
        return;
    };

    let Some(new) = id_edit(ui, &mut kui.id_edit, &current) else {
        return;
    };

    if !state.project.kind_id_free(&new) {
        kui.status = Some(format!("{new} is already taken."));
        return;
    }

    state.project.rename_kind_refs(&current, &new);
    if let Some(k) = K::all_mut(&mut state.project).get_mut(i) {
        new.clone_into(k.id_mut());
    }

    state.sel.id = Some(new);
    kui.status = None;
    state.commit();
}

/// A choice of the sprite size class. Returns whether it changed.
pub fn size_combo(ui: &mut egui::Ui, sizes: &[String], size: &mut String) -> bool {
    ui.label("Size");
    crate::widgets::id_combo(ui, "kind_size", size, sizes)
}

/// The sprite editor for a kind sprite. `get` finds the pixels in the project.
pub fn sprite_editor(
    ui: &mut egui::Ui,
    state: &mut State,
    pixel: &mut PixelUi,
    id: &str,
    name: &str,
    get: impl FnOnce(&mut Project) -> Option<&mut Pixels>,
) {
    let max = state.project.limits.color_max();
    let Some(palette) = palette_for(&state.project, id) else {
        ui.label("The game has no palette to show the sprite.");
        return;
    };
    let Some(pixels) = get(&mut state.project) else {
        return;
    };

    let target = Target {
        pixels,
        palette: &palette,
        max,
        transparent: true,
        preview: PreviewKind::Sprite,
        name,
    };
    match pixel.show(ui, target) {
        Edit::None => {}
        Edit::Live => state.touch(),
        Edit::Done => state.commit(),
    }
}

/// The status line of a kind tab, if there is a refused change to show.
pub fn status(ui: &mut egui::Ui, kui: &KindUi) {
    if let Some(s) = &kui.status {
        ui.colored_label(egui::Color32::LIGHT_RED, s);
    }
}

/// The size class ids of the project.
pub fn sizes(p: &Project) -> Vec<String> {
    p.sizes.iter().map(|s| s.id.clone()).collect()
}
