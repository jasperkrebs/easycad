# Spaghetti bowl

Bruno's bowl (22 Dec 2026): half a globe, clean and geometric inside, random spaghetti outside.
Template `web/templates/spaghetti-bowl.easycad`, for the Ginger G1 with a 5 mm nozzle.

- **One line.** A spiral bottom, then in every layer a clean circle and a loose turn outside it;
  a last circle closes the rim. The line climbs to the next layer while it's outside, so the
  inside shows no step, only the seam (+X), where the loose turn leaves a narrow gap.
- **The globe** is cut flat where it's as wide as the bottom, widest at the rim. A smaller bottom
  makes it deeper and its wall lean more just above the bottom (warned when a clean circle would
  hang more than half a line past the one below).
- **Drawn loops:** each loop has its own random length, reach and curl, each layer its own number
  of them. The same pattern number always gives the same bowl.
- **Falling plastic:** the loose turn is a plain circle with the nozzle `Falls from` mm above its
  layer and more plastic (`Plastic outside`, a wider bead, so slower at the same flow). The picture
  shows the nozzle's line, not where the plastic lands, and the time and weight are the nozzle's.
- The first loose turn is a plain ring on the bed in both: the next clean circle, which leans out
  the most, rests on it.

Untested on the printer: whether falling plastic holds on to the clean wall (`Falls this far
outside`), and whether the pile grows faster than the layers and reaches the nozzle.
