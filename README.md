# Dungeon Editor

An editor for small first-person dungeon crawlers, written in Rust on
[game-toolkit](https://crates.io/crates/game-toolkit) and egui.

- `dungeon-core`: the project model, NOVA load/save, an importer for upstream JSON projects,
  validation, reachability (`heuristic-search`), map generation (`amaze`) and a software
  raycaster for the first-person view.
- `dungeon-editor`: the egui editor. Run `cargo run -p dungeon-editor -- [game.nova | game.json]`.
  Without a file it opens the sample game. **Play** runs the game from the title, **Test from
  here** (Levels tab, over the preview) from the preview position.
- `dungeon-player`: plays a game. Run
  `cargo run -p dungeon-player -- game.nova [--level ID --at X,Y --face N|E|S|W]`.
  Keys: arrows walk and turn, Z/Enter use and confirm, X/Esc menu and back, A/D strafe,
  Tab step mode. Saves go to `game.save.nova` next to the game.

## Screenshots

![Levels: map painter, reachability overlay and live 3D preview](docs/screenshots/levels.png)

![Texture sets: pixel editor with tiled and shaded preview](docs/screenshots/themes.png)

![Monsters: stats, battle texts and sprite frames](docs/screenshots/monsters.png)

![People: talk script and conversation simulator](docs/screenshots/npcs.png)

![Music: songs, instruments and piano roll](docs/screenshots/music.png)

![Sounds: waveform, import, export and sound designer](docs/screenshots/sounds.png)

![Font & HUD: glyphs, font sheet and HUD tiles](docs/screenshots/font.png)

![Screens: layout grid and the game-drawn preview](docs/screenshots/screens.png)

## Status

Done: core model, import, validation, the Levels tab (map painter, objects, scenery, events
with a script editor, shop, live 3D preview with arrow-key walking, map generator,
reachability and path overlays), undo/redo and the problem bar. The game engine is a port
of the original: exploration, events and talk scripts, battles, shop and inn, items, status,
automap, saves, title and ending. A headless test plays the whole sample quest.

The Texture sets and Palettes tabs have a pixel editor (pencil, line, rectangle, fill,
colour pick, mirror, flip, rotate, wrap-scroll, copy and paste, PNG import matched to the
palette, PNG export), map characters, floors and ceilings, open cell types, 16-colour
palettes with east/west shading and a live preview.

The Monsters, People, Props, Scenery, Items and Game tabs edit the content: sprites (idle
and attack frames, with the generated hit flash), stats and battle texts, special attacks,
talk scripts with a conversation simulator and a quest flag overview, merchants, gear,
consumables and loot, the title screen, story texts, start, hero stats, experience curve
and spells. Renaming a kind, an item or a flag updates every reference.

Audio runs on the game-toolkit synth (`dungeon-audio`). Songs become tracker lanes: a lead
on an instrument preset, a bass, a softer echo of the lead and a drum pattern; the player
and the editor's test window play them, with the sound effects. The Music tab edits songs
as note text and on a piano roll (click to add or remove notes, transpose, pad), picks the
songs of the game situations and the instruments. The Sounds tab plays, imports (WAV, OGG,
MP3, FLAC) and exports (WAV) the 8-bit sounds, and designs new ones from up to four
layered synth notes.

The Font & HUD tab draws the 7 by 7 glyphs, picks the text and shadow colours, imports and
exports the font as a PNG sheet (16 characters per row in 8 by 8 cells), and edits the HUD
background, frame and arrow tiles (a corner or edge can be mirrored to the others). The
Screens tab edits the explore, battle, status, ending and title layouts as 32 by 28 text
grids, lists their problems, and shows each screen as the game draws it, with sample
values.

## Credits

This is a Rust rebuild of [dungeon-editor-md](https://github.com/haroldo-ok/dungeon-editor-md)
by Haroldo de Oliveira Pinheiro, a browser editor for a Sega Genesis dungeon crawler. The
sample game in `tests/fixtures/default.json` comes from that project, under the MIT license
in `tests/fixtures/LICENSE-upstream`. Genesis ROM export is out of scope here.

## License

MIT
