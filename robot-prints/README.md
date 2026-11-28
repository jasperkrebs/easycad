# Robot prints

Packages for the KUKA KR50 pellet cell of the SPHR handover (`SPHR_Full_Print_Handover-2/`),
made with EasyCAD, each laid out like the handover: its programs (`.SRC`, `.DAT`, `.zip`), an
animated simulation in the handover's viewer, the simulation's checks, and a `HANDOVER.md`.

| Folder | |
|---|---|
| `Straight_2_Upright/` | the owner's `straight-2` Thread pendant, nozzle always upright: whole print and a 40 mm test (our own KRL program) |
| `Mosso_Lamp_300/` | the owner's Mosso lamp, two prints that screw together: bead centrelines for the cell's own pipeline, a thread fit test, and `rebuild.mjs` to tune the threads (`docs/printers.md`, "Bead centreline") |

From the Mosso lamp on, a package hands over the toolpath, not the program: the cell's pipeline
plans the arm. Its ZIP adds the engine (`engine/`, a copy of the built `web/pkg/`), which isn't
committed here; in the repository `rebuild.mjs` uses `web/pkg/` (`scripts/build-web.sh`).
