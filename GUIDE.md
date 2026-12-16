**English · [Deutsch](ANLEITUNG.md)**

# PitWindow – Passthrough masks for Virtual Desktop

PitWindow lets you see the real world at chosen spots while racing in VR – for example your wheel, your hands or your button box.

**How it works:** PitWindow paints the areas you choose into the game image in a key color (default: magenta). Virtual Desktop replaces exactly this color with the camera image of the Quest 3.

The same guide is also built into the program (*Guide* in the sidebar), in English and German.

![PitWindow with masks for wheel, button box, shifter and handbrake](docs/screenshots/en/overview.png)

## Set up once

1. Open **Virtual Desktop** on the PC (Streamer) and on the Quest, then in the headset go to *Streaming › VR Passthrough*:
   - Set the passthrough mode to **Chroma Key**.
   - Set the color to **R 255, G 0, B 255** (magenta) – the same color as in PitWindow.
   - If a thin colored fringe stays around the masks, raise the tolerance (similarity/smoothness) slightly.
   - The color is on the program page *Key color & settings*:

   ![Key color & settings page](docs/screenshots/en/keycolor.png)
2. Open **PitWindow** from the Start menu. The top right must say "Layer active". If not, open *System* at the bottom left and press *Install*.
3. Start the game through Virtual Desktop as usual (for LMU, ACE and AC Rally also through the Sim-QVFR launcher).

**Language:** PitWindow follows the Windows display language. Switch between English and German with *EN | DE* in the title bar or under *Key color & settings › Language*. The texts in the headset follow as well.

## Placing masks

The easiest way is **in the headset** while the game is running. All keys are pressed together with **Ctrl+Shift**. The program lists them under *Hotkeys*:

![Hotkeys page](docs/screenshots/en/hotkeys.png)

**General**

| Key | Action |
|---|---|
| E | Edit mode on/off (saves automatically) |
| P | Show/hide masks |
| H | Show help |

**Select and add masks**

| Key | Action |
|---|---|
| N | New mask right in front of you |
| Space | Bring the selected mask in front of you |
| Tab | Select next mask (yellow outline) |
| Del (2×) | Delete mask |

**Position and rotation**

| Key | Action |
|---|---|
| Arrow keys | Move |
| PgUp / PgDn | Farther / closer |
| Alt + arrow keys | Rotate (yaw/pitch) |
| Alt + PgUp/PgDn | Roll |

**Size and shape**

| Key | Action |
|---|---|
| + / − | Larger / smaller |
| L / J | Wider / narrower |
| I / K | Taller / lower |
| F | Change shape (ellipse, rectangle, rounded, ring, freeform) |
| T / G | Ring width or corner rounding |
| X | Mask on/off |

**Draw freeform** (point by point, see below)

| Key | Action |
|---|---|
| D | Start drawing / done |
| Enter | Set a point where the crosshair points |
| Backspace | Remove last point |
| R | Smooth edges on/off |

**Typical workflow:**

1. Sit in the car and press Ctrl+Shift+E.
2. Look at the wheel and press Ctrl+Shift+Space.
3. Use the arrow keys and PgUp/PgDn to put the mask exactly onto the wheel.
4. Use Alt+arrow keys to match the tilt of the wheel.
5. Use +/− to adjust the size.
6. Press Ctrl+Shift+E to finish.

## Freeform: click points

Instead of an ellipse or rectangle you can define the outline yourself, e.g. wheel and button box in one piece, or a slanted shifter gate.

**In the headset:**

1. Press Ctrl+Shift+E to edit, select the mask with Tab (or add one with N and bring it in front of you with Space).
2. Press **Ctrl+Shift+D**. A large drawing area appears around the mask – you see the real world through it – plus a crosshair in the middle of your view.
3. Turn your head until the crosshair sits on a corner of the area, then press **Ctrl+Shift+Enter**. Go round all corners; the first point is yellow.
4. Finish with **Ctrl+Shift+D**. At least 3 points are needed; the mask is then fitted tightly around the shape.
5. **Ctrl+Shift+R** smooths the edges.

**In the desktop program:** choose the shape "Freeform" for the mask and press *Draw shape*.

![Freeform editor with the shifter mask](docs/screenshots/en/freeform.png)

- A click sets a point, a click on an edge inserts one there.
- Points can be dragged, right-click deletes one.
- *Redraw* starts empty, *Center* puts the mask back around the shape, *Done* closes the editor.
- If you switch an ellipse or rectangle to "Freeform", its outline is used as the starting point.

## Several masks

Each mask is its own area in the game image. Overlapping masks simply form one larger passthrough area, because all are drawn in the same key color. How many masks work at once is decided by the VR runtime: at least 16 layers in total, of which the game itself uses one or two. In practice a dozen masks per game are easily possible.

## Desktop program

In the **desktop program** you can also change every value as a number, add games and choose the key color. Changes are saved automatically and apply immediately, even in a running game.

- **Preview:** shows all masks of the game from the front. Drag a mask to move it, turn the mouse wheel over a mask to resize it.
- **Number fields:** drag left/right, turn the mouse wheel or click −/+. Hold Shift for finer steps.
- **Delete** (game or mask) needs a second click to confirm.
- PitWindow recognizes games by the name of their `.exe`.
- A game that already ran in VR appears in the sidebar under "Already started in VR" and can be added with one click.
- Pressing Ctrl+Shift+N in a game creates a profile automatically.

## Good to know

- **Virtual Desktop only.** Meta Quest Link has no chroma key; the masks would just be magenta areas. With Link, hide them with Ctrl+Shift+P or switch the game off in the program.
- **Cable:** Virtual Desktop can also stream over USB cable (beta branch); passthrough works the same there.
- **Games:** works with all OpenXR games using Direct3D 11 or 12 (LMU, ACE, AC Rally, …). Games using SteamVR/OpenVR do not go through OpenXR and get no masks.
- **Anchoring:** the default is "Room-fixed". The masks then stay on the wheel even when you recenter the view in the game.
- **Sim-QVFR:** both tools hook into OpenXR and should run together. This combination is not tested yet. If there are problems, switch PitWindow off for that game.

## If something does not work

- **Logs:** `%USERPROFILE%\PitWindow\logs\<game>.log`, in the program via *Open logs*.
  - "Session ready" means PitWindow is active in the game.
  - If the file is missing, the layer was not loaded. The game probably does not use OpenXR.
- **Emergency off for a game:** set the environment variable `PITWINDOW_DISABLE=1`, or switch the game off in the program.
- **Remove completely:** in the program under *System* press *Unregister* twice, then delete the folder `%USERPROFILE%\PitWindow`.

## Files

| What | Where |
|---|---|
| Program, layer, manifest | `%USERPROFILE%\PitWindow\bin\` |
| Settings | `%USERPROFILE%\PitWindow\config.toml` |
| Registration | `HKCU\Software\Khronos\OpenXR\1\ApiLayers\Implicit` |
