# Pulso app icon

**Figure:** Eadweard Muybridge. He studied motion frame by frame, which is what a motion graphics tool does.

**Style:** the figure in flat colours, head and shoulders, with skin, hair and clothes each in
their own tones and the features in a layer of ink, full colour, over one big drawing of its trade: the frames of his moving pictures, one behind another. Pure vector:
no raster, no gradients. Nodalia icon family: one historical figure per app, one treatment per suite.

**Tile:** 512 × 512 viewBox, rounded square `rx=112`, clipped; no border or roundel.

**Provenance:** the portrait is "Portrait of Eadweard Muybridge, pioneer of early action photography.png" from
[Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Portrait_of_Eadweard_Muybridge,_pioneer_of_early_action_photography.png) (public domain). It was redrawn in flat pieces.
Licence: see [LICENSE.txt](LICENSE.txt).

**Linux:** the hicolor icons (`hicolor/scalable` and every PNG size) put the tile on the Nodalix
app grid, like the Colloid icons around it: a 224 px tile inside a 256 px canvas (16 px margin),
a 51.5 px corner radius and a soft shadow. Every file is made by
`tools/app-icon` in [nodalia-design](https://github.com/getnodalia/nodalia-design). macOS, the Windows `.ico` and the
1024 px render keep the full-bleed tile. The window and taskbar icon on Windows is the 256 px
hicolor PNG, so it has the Linux margin and shadow.

## Files

| File | What |
|---|---|
| `pulso.svg` | master: the vector drawing on the full-bleed tile (canonical) |
| `pulso-small.svg` | lighter 512 px version; also the web favicon where there is one |
| `pulso-1024.png` | 1024 px render |
| `pulso-macos-512.png` | runtime Dock icon on macOS, on Apple's 824/1024 grid |
| `pulso.icns` | macOS icon (Apple grid) |
| `pulso.ico` | Windows icon, 16–256 px; embedded in `pulso.exe` by `apps/pulso/build.rs` |
| `hicolor/<n>x<n>/apps/dev.danielmiguelt.Pulso.png` | Linux icon theme, 16–512 px; the 256 px one is the runtime icon on Windows and Linux |
| `hicolor/scalable/apps/dev.danielmiguelt.Pulso.svg` | Linux scalable icon |

App ID: `dev.danielmiguelt.Pulso` (Wayland app ID, `packaging/linux/dev.danielmiguelt.Pulso.desktop`).

## Regenerate

From a checkout of [nodalia-design](https://github.com/getnodalia/nodalia-design):

```bash
python3 tools/app-icon/apply.py pulso PATH/TO/pulso --old PATH/TO/pulso/assets/app-icon/pulso-1024.png
```

It writes every file here again, each in its own format, size and grid.
