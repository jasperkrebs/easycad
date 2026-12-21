# The Stacking pendant

A hanging lamp of shades that screw into each other, after a street lamp with three rings (the
owner's idea, 21 Dec 2026, sketched first as an artifact). Template: `stacking-pendant`.

## The parts

| Print | What it is | On the bed |
|---|---|---|
| `cap` | A tube closed by a disc with a hole for the cable; its open end screws into the top shade | upside down, disc first |
| `connector` | The neck, a step in the wall, a shade | neck first, as it hangs |
| `bottom` | A closed disc, a fillet, a short straight wall, a shade | disc first, as it hangs |

The connector is printed one time fewer than there are shades: 3 shades take 2. **Shades** only
changes how many are drawn; the G-code of all three prints stays the same, so a lamp grows by
printing another connector.

## How it holds

- **The thread** is the vase wall itself, as in the Lamp ([lamp-builder.md](lamp-builder.md)): one
  bead a turn at the layer height, on both faces. A neck runs a line (plus **Thread fit**) inside
  the straight wall it screws into, for the **Joint length** (20 mm: 8 turns at 2.5 mm).
- **The stop** is the step: the wall moves in from the wide radius to the neck's over **Height of
  the step**, an S-curve, and the neck above lands on it. In the bottom shade the disc's fillet is
  the stop. Both are curves, so a neck wedges in the last turn rather than stopping dead.
- **The lampholder** carries the lamp: the cap's disc rests on its cable end, the cable through the
  hole. The hole has to let the cable's grip through (13 mm on the standard E27) and stay 6 mm
  narrower than the holder's body (40 mm, E14 28 mm); a wider one is an error.

The threads are straight walls, so overhang compensation leaves them at exactly a pitch a turn; it
only closes the layers up on the step, the fillets and the shades.

## In the app

Shown assembled, as it hangs. The recipe says where the lampholder is with a port named `holder`,
`[its face's height, which way its body goes from there]`: a lamp that rests on the holder has no
thread round it for the app to find it by. The Plan's bulb, light and marks work as for the Lamp;
its ⇅ (the bulb the other way) isn't offered.

## Open

- A test print: the fit, how firmly the step stops the neck, the disc under the lamp's weight (one
  layer thick; the lamp is about 0.9 kg at a 6 mm line).
- Closed at both ends, it holds the bulb's heat: a low-power LED, tried warm. No vents yet.
- "Taken apart" isn't offered: it follows the Lamp's mounted parts, and these are placed by the
  recipe.
- The version without a cylinder (a lid on the top shade, the lowest shade's wall leaning straight
  from its disc) needs something for the lowest joint to screw onto: a collar inside, two walls a
  layer.
