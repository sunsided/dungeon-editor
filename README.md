# Dungeon Editor

An editor for small first-person dungeon crawlers, written in Rust on
[game-toolkit](https://crates.io/crates/game-toolkit) and egui.

- `dungeon-core`: the project model, NOVA load/save, an importer for upstream JSON projects,
  validation, reachability (`heuristic-search`), map generation (`amaze`) and a software
  raycaster for the first-person view.
- `dungeon-editor`: the egui editor. Run `cargo run -p dungeon-editor -- [game.nova | game.json]`.
  Without a file it opens the sample game.

## Status

Done: core model, import, validation, the Levels tab (map painter, objects, scenery, events
with a script editor, shop, live 3D preview with arrow-key walking, map generator,
reachability and path overlays), undo/redo and the problem bar.

Planned: the player, the pixel and palette editors, the content forms, audio, font, HUD and
screens.

## Credits

This is a Rust rebuild of [dungeon-editor-md](https://github.com/haroldo-ok/dungeon-editor-md)
by Haroldo de Oliveira Pinheiro, a browser editor for a Sega Genesis dungeon crawler. The
sample game in `tests/fixtures/default.json` comes from that project, under the MIT license
in `tests/fixtures/LICENSE-upstream`. Genesis ROM export is out of scope here.

## License

MIT
