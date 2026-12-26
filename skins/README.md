# Lunetto skins (format 1, main player)

A skin is a `.zip` with `skin.toml` and its images (PNG or WebP) at the paths the manifest names.
Copy it to the skins folder (Configuration → Skins → Open skins folder). See `compact/skin.toml` for a full example.

- `[main]`: `size = [width, height]` (64×16 to 1600×1200), `background = "#rrggbb"`.
- `[[main.element]]`: `type`, `id`, `rect = [x, y, w, h]`; optional `z`, `hidden`.
- Types: `image`, `text`, `button`, `slider`, `spectrum`, `drag` (moves the window).
- Button ids: `previous play stop next eq playlist shuffle repeat mute config minimize close`.
  `play`, `close` and `config` are required.
- Text ids: `title time total state message`; any other id shows its own `text`.
- Slider ids: `seek`, `volume`. Decorative images and text may use any id, any number of times.
- Images: `normal`, `hover`, `pressed`, `active`, `knob`. Buttons also accept `hit = [x, y, w, h]`, relative to `rect`.
- Style: `color`, `fill`, `font_size`, `bold`, `align` (`left`, `center`, `right`), button `text`.

If a skin stops Lunetto from being usable, start it with `--default-skin`.

## Equalizer and playlist
Optional `[equalizer]` and `[playlist]` sections work like `[main]`; a missing or broken one keeps the default look.
- Equalizer buttons `on`, `presets`, `close`; `vslider` ids `preamp`, `band0`–`band9`; text ids `preset`, `preamp`.
- Playlist: a `list` element with id `list` (`color`, `fill`, `accent`, `highlight`, `alt`, `thumb`), buttons `add remove clear up down close`, a `resize` element.
- `min_height` (playlist), and `anchor = "stretch"` or `"bottom"` for elements that follow its height.
- Image buttons ignore clicks where alpha is below `hit_alpha` (default 32; 0 means rectangular). `hit` overrides this.
