// The Print tab: the printer (with the machine settings G-code needs), and estimates and checks
// for the toolpath the recipe prints (`print path`).
//
// A printer profile has the same fields as the engine's `gcode::Profile` (camelCase). The
// defaults are EasyGCode's, so G-code starts out exactly as EasyGCode would write it; changes are
// remembered on this device, per printer.

import { el, fmt, loadJSON, numberField, parseNumber } from './dom.js';

/** EasyGCode's machine settings (travel 6000 mm/min, end lift 50 mm, the bed centre at 125/125). */
const EASYGCODE = {
  multiplier: 1,
  includeStartEnd: true,
  endLift: 50,
  travelSpeed: 100,
  center: [125, 125],
  rotation: 0,
  // A minimum layer time (s; 0: off), eased in from `layerTimeEase` s, never under `minLayerSlowest` %.
  minLayerTime: 0,
  layerTimeEase: 0,
  minLayerSlowest: 50,
  // Copies on the bed, one after another (crates/core/src/copies.rs); 1 × 1: the print.
  copies: { columns: 1, rows: 1, x: 200, y: 200, stagger: 0, alternate: false, byColumns: false, clearance: 20, primeLength: 0, primeX: 0, primeY: -100, primeFlow: 0, primeFirst: false },
  // How each print (each copy) ends (crates/core/src/finish.rs); all 0: as the recipe ends it.
  finish: { coast: 0, wipe: 0, exit: 0, rise: 0, inward: 0, retract: 0, retractSpeed: 50, lift: 0, liftSpeed: 2, wait: 0, snap: 0 },
  // The string snapped off after the pellet printer's purge (crates/core/src/purge_snap.rs); all 0: straight to the print.
  purgeSnap: { coast: 0, retract: 0, retractSpeed: 50, lift: 0, liftSpeed: 2, wait: 0, snap: 0, height: 30 },
  filament: { diameter: 1.75, nozzle: 205, bed: 60, fan: 100 },
  // The part fan on where the wall starts climbing off the bottom, not after the first layer
  // (EasyGCode's way, which takes the wall's first turn with it).
  fanAtWall: true,
  pellet: {
    up: 210, mid: 210, down: 210, bed: 50, pa: 0.3, purge: 5000, fan: 0,
    // The start block's machine settings, EasyGCode's values.
    rotationDistance: 456, mixingDistance: 8000, mixingMultiplier: 1, purgeLength: 400, purgeSpeed: 500, parkingLayer: 2, parkingSpeed: 10000, smoothTime: 0.5,
  },
};

/**
 * The Ginger Additive G1, a pellet printer running Klipper, from its wiki
 * (wiki.gingeradditive.com), whose figures come from the machine's printer.cfg and Ginger
 * Slicer's shipped profiles. docs/printers.md has the pages.
 */
export const G1 = {
  /** Heater and motion limits from printer.cfg: Klipper stops a print that asks for more. */
  limits: { minExtrudeTemp: 160, maxTemp: 280, maxBed: 110, maxSpeed: 300 },
  /** Build volume (mm): where a recipe's origin goes is the middle of its X and Y. */
  bed: [1000, 1000, 1000],
  /**
   * The interchangeable nozzles, with the layer height and line width Ginger's process profiles
   * use (layers about half the nozzle: thicker ones drag the nozzle on the layer below), and the
   * most flow a nozzle manages where the wiki gives it (mm³/s). For the agent's advice: the
   * nozzle is chosen per project (the owner mostly runs the 5 mm), not a printer setting.
   */
  nozzles: [
    { d: 1, layer: 0.6, line: 1.2, maxFlow: 150 },
    { d: 1.8, layer: 0.9, line: 1.9 },
    { d: 3, layer: 1.3, line: 3.2, maxFlow: 300 },
    { d: 5, layer: 2.5, line: 5.5 },
    { d: 8, layer: 4, line: 9.5, maxFlow: 500 },
  ],
  /**
   * Below about 150 mm³/s the barrel inlet can plug (it bites around 100): the pellets passing
   * through are what cools it. The fix is a cooler upper (feeding) zone, never a hotter one.
   */
  lowFlow: 150,
  /** Part cooling above about 70 % can pull the nozzle zone down into a heating error. */
  maxFan: 70,
  /** Ginger Slicer's shipped material profiles: zones top to bottom, bed (°C), max flow (mm³/s). */
  materials: [
    ['Generic PLA', 200, 200, 200, 50, 200],
    ['FormFutura PLA', 200, 200, 200, 50, 200],
    ['SmartMaterials PLA', 185, 185, 185, 50, 200],
    ['Azure PLA', 215, 210, 210, 60, 200],
    ['Ginger rPLA', 205, 200, 200, 55, 180],
    ['colorFabb FOAM PLA', 185, 210, 210, 70, 500],
    ['Generic PETG', 220, 240, 240, 80, 200],
    ['Azure PETG', 210, 210, 210, 80, 250],
    ['FormFutura rPETG', 215, 235, 235, 80, 200],
    ['FormFutura rPETG 10GF', 205, 225, 225, 80, 200],
    ['FormFutura rPETG 20GF', 220, 235, 245, 80, 200],
    ['Generic PETG GF', 220, 235, 245, 80, 200],
    ['Polymaker PETG 10GF', 190, 230, 240, 80, 200],
    ['Polymaker PETG 20GF', 220, 230, 240, 80, 200],
    ['Generic PP', 170, 240, 230, 80, 200],
    ['Generic ABS / ASA', 220, 240, 260, 80, 200],
    ['Generic HIPS', 210, 230, 230, 80, 200],
  ].map(([name, up, mid, down, bed, maxFlow]) => ({ name: /** @type {string} */ (name), up, mid, down, bed, maxFlow })),
};

const { minExtrudeTemp, maxTemp, maxBed, maxSpeed } = G1.limits;

/** The middle of a bed (X, Y). */
function bedCentre(bed) {
  return [bed[0] / 2, bed[1] / 2];
}

/**
 * The KUKA KR50 R2500 pellet cell of the SPHR handover (KRC5, KSS 8.7.9, extruder over
 * EthernetKRL). Its program is KRL (`easycad_core::krl`), not G-code; these are the handover's
 * settings (docs/printers.md). The bed is the cell's 1200 × 2800 mm table with the recipe origin
 * at the handover's print centre (world X 1088.30, Y −115.14); `robot.origin` is that centre in
 * world mm, its z the measured bed.
 */
export const KR50 = {
  robot: {
    program: 'EASYCAD',
    channel: 'EthernetKRL_Config',
    origin: [1088.304936, -115.143158, -659],
    base: [0, 50, -0.3, 0, 0, 0],
    tool: [-508, 3.5, 139.34, -180, -90, 0],
    loadData: 6,
    mass: 18,
    com: [-90.65, 5.95, 164.92],
    heat: [220, 190, 70],
    partFan: 255,
    firecapFan: 5,
    purgeAt: [1088.304936, 134.856842, -590],
    purgeSeconds: 20,
    purgeCommand: 12000,
    transferSpeed: 100,
    approachSpeed: 20,
    screw: 30,
    step: 2,
    maxSpeed: 25,
    maxTurn: 30,
    tolerance: 0.2,
    block: 1000,
    stopAt: 0,
    lift: 50,
    uprightSpeed: 30,
    wristMargin: 10,
    rollRate: 1.5,
  },
};

// maxFlow: the most volumetric flow (mm³/s) the printer melts reliably, for the Print tab's check
// (0: not checked). The P1P's hotend manages about 20 mm³/s with PLA; Ginger's profiles run the
// G1 at 200. recipeName: what a recipe's `printer "…"` line says for it. limits: ranges the
// machine itself sets for some settings. The G1's heater limits also go to the engine, which
// refuses G-code (machine events included) that would ask for more.
export const PRINTERS = {
  p1p: { name: 'Bambu P1P', recipeName: 'Bambu P1P 0.4', nozzle: 0.4, defaults: { ...EASYGCODE, mode: 'filament', bed: [256, 256, 256], maxFlow: 20, nozzleSize: 0.4 } },
  pellet: {
    name: 'Ginger G1',
    recipeName: 'Ginger G1',
    nozzle: null, // interchangeable, chosen per project
    machine: G1,
    limits: {
      'pellet.up': [minExtrudeTemp, maxTemp],
      'pellet.mid': [minExtrudeTemp, maxTemp],
      'pellet.down': [minExtrudeTemp, maxTemp],
      'pellet.bed': [0, maxBed],
      travelSpeed: [1, maxSpeed],
    },
    defaults: {
      ...EASYGCODE,
      mode: 'pellet',
      bed: [...G1.bed],
      center: bedCentre(G1.bed), // the bed's centre, from the printer
      maxFlow: 200,
      pellet: { ...EASYGCODE.pellet, minExtrudeTemp, maxTemp, maxBed },
    },
  },
  robot: {
    name: 'KUKA KR50 (SPHR cell)',
    recipeName: 'KUKA KR50',
    nozzle: null,
    robot: true,
    defaults: { ...EASYGCODE, mode: 'pellet', bed: [1200, 2800, 1000], center: [375, 1750], maxFlow: 0, robot: structuredClone(KR50.robot) },
  },
};

/** What a field applies to: a robot's own settings, or a printer's mode. */
function kindOf(profile) {
  return profile.robot ? 'robot' : profile.mode;
}

/** Whether a field is a setting of this printer. */
function applies(f, profile) {
  const kind = kindOf(profile);
  if (f.not === kind) return false;
  return !f.only || f.only === kind;
}

/** Whether the printer is a robot arm, whose file is a program (a ZIP of KRL), not G-code. */
export function isRobot(id) {
  return Boolean(PRINTERS[id]?.robot);
}

/** The bed the pellet printer had before it was the G1, replaced when found in saved settings. */
const OLD_PELLET_BED = [400, 400, 400];

/** EasyGCode's origin, which the G1 had before it followed its bed: not the user's choice. */
const OLD_PELLET_CENTER = [125, 125];

/**
 * Sets a field. On the G1 the recipe origin follows the bed: changing the bed's width or depth
 * moves that axis of the origin along, as long as the origin still sat at the old bed's centre
 * (an origin the user moved stays where they put it).
 */
function setField(id, profile, key, value) {
  const axis = id === 'pellet' ? ['bed.0', 'bed.1'].indexOf(key) : -1;
  if (axis >= 0 && profile.center[axis] === profile.bed[axis] / 2) profile.center[axis] = value / 2;
  setPath(profile, key, value);
}

/** The fields of the printer settings, by path into the profile. `only`: for one mode. */
const FIELDS = [
  { key: 'bed.0', label: 'Bed width', unit: 'mm', min: 10, max: 5000 },
  { key: 'bed.1', label: 'Bed depth', unit: 'mm', min: 10, max: 5000 },
  { key: 'bed.2', label: 'Build height', unit: 'mm', min: 1, max: 5000 },
  { key: 'center.0', label: 'Recipe origin at X', unit: 'mm', min: -5000, max: 5000 },
  { key: 'center.1', label: 'Recipe origin at Y', unit: 'mm', min: -5000, max: 5000 },
  { key: 'rotation', label: 'Turn the print on the bed', unit: '°', min: -360, max: 360, not: 'robot' },
  { key: 'travelSpeed', label: 'Travel speed', unit: 'mm/s', min: 1, max: 2000, not: 'robot' },
  { key: 'maxFlow', label: 'Max flow (0: no check)', unit: 'mm³/s', min: 0, max: 2000 },
  // Each layer gets this long to cool: shorter ones print slower (crates/core/src/cooling.rs).
  { key: 'minLayerTime', label: 'Min layer time (0: off)', unit: 's', min: 0, max: 3600 },
  { key: 'layerTimeEase', label: 'Ease in below (layer time)', unit: 's', min: 0, max: 3600 },
  { key: 'minLayerSlowest', label: 'Slowest for the layer time', unit: '%', min: 1, max: 100 },
  // Copies of the print on the bed, printed one after another (a production run).
  { key: 'copies.columns', label: 'Copies: columns (X)', unit: '', min: 1, max: 50, not: 'robot' },
  { key: 'copies.rows', label: 'Copies: rows (Y)', unit: '', min: 1, max: 50, not: 'robot' },
  { key: 'copies.x', label: 'Copies: X spacing (centre to centre)', unit: 'mm', min: -5000, max: 5000, not: 'robot' },
  { key: 'copies.y', label: 'Copies: Y spacing (centre to centre)', unit: 'mm', min: -5000, max: 5000, not: 'robot' },
  { key: 'copies.stagger', label: 'Copies: Y stagger per column', unit: 'mm', min: -5000, max: 5000, not: 'robot' },
  { key: 'copies.alternate', label: 'Copies: stagger every other column only (zigzag)', kind: 'toggle', not: 'robot' },
  { key: 'copies.byColumns', label: 'Copies: column by column (off: row by row)', kind: 'toggle', not: 'robot' },
  { key: 'copies.clearance', label: 'Copies: travel above the tallest', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'copies.primeLength', label: 'Prime line before each copy (0: none)', unit: 'mm', min: 0, max: 2000, not: 'robot' },
  { key: 'copies.primeX', label: 'Prime line start from the copy, X', unit: 'mm', min: -5000, max: 5000, not: 'robot' },
  { key: 'copies.primeY', label: 'Prime line start from the copy, Y', unit: 'mm', min: -5000, max: 5000, not: 'robot' },
  { key: 'copies.primeFlow', label: 'Prime flow (0: as the print)', unit: 'mm³/s', min: 0, max: 2000, not: 'robot' },
  { key: 'copies.primeFirst', label: 'Prime line before the first copy too', kind: 'toggle', not: 'robot' },
  { key: 'purgeSnap.coast', label: 'After the purge: coast on (no extrusion)', unit: 'mm', min: 0, max: 1000, only: 'pellet' },
  { key: 'purgeSnap.retract', label: 'After the purge: retract (0: none)', unit: 'mm³', min: 0, max: 1000, only: 'pellet' },
  { key: 'purgeSnap.retractSpeed', label: 'After the purge: retract speed', unit: 'mm³/s', min: 0.1, max: 10000, only: 'pellet' },
  { key: 'purgeSnap.lift', label: 'After the purge: then lift slowly', unit: 'mm', min: 0, max: 1000, only: 'pellet' },
  { key: 'purgeSnap.liftSpeed', label: 'After the purge: lift speed', unit: 'mm/s', min: 0.1, max: 100, only: 'pellet' },
  { key: 'purgeSnap.wait', label: 'After the purge: wait there (fan on)', unit: 's', min: 0, max: 600, only: 'pellet' },
  { key: 'purgeSnap.snap', label: 'After the purge: snap off, to the right', unit: 'mm', min: 0, max: 1000, only: 'pellet' },
  { key: 'purgeSnap.height', label: 'After the purge: travel to the print at this height', unit: 'mm', min: 1, max: 1000, only: 'pellet' },
  { key: 'finish.coast', label: 'End: coast (no extrusion) for the last', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'finish.wipe', label: 'End: wipe back along the bead', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'finish.exit', label: 'End: exit along the bead, rising', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'finish.rise', label: 'End: exit rises', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'finish.inward', label: 'End: exit drifts inward (negative: out)', unit: 'mm', min: -1000, max: 1000, not: 'robot' },
  { key: 'finish.retract', label: 'End: retract (0: none)', unit: 'mm³', min: 0, max: 1000, not: 'robot' },
  { key: 'finish.retractSpeed', label: 'End: retract speed', unit: 'mm³/s', min: 0.1, max: 10000, not: 'robot' },
  { key: 'finish.lift', label: 'End: then lift slowly', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'finish.liftSpeed', label: 'End: lift speed', unit: 'mm/s', min: 0.1, max: 100, not: 'robot' },
  { key: 'finish.wait', label: 'End: wait there', unit: 's', min: 0, max: 600, not: 'robot' },
  { key: 'finish.snap', label: 'End: snap off, onwards', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'multiplier', label: 'Extrusion multiplier', unit: '×', min: 0.01, max: 5 },
  { key: 'endLift', label: 'Lift at the end', unit: 'mm', min: 0, max: 1000, not: 'robot' },
  { key: 'includeStartEnd', label: 'Start and end G-code', kind: 'toggle', not: 'robot' },
  { key: 'fanAtWall', label: 'Part fan on where the wall starts (off: after the first layer)', kind: 'toggle', not: 'robot' },
  // The nozzle fitted (Bambu's apps check it against the printer's before sending).
  { key: 'nozzleSize', label: 'Nozzle size', unit: 'mm', min: 0.2, max: 0.8, only: 'filament' },
  { key: 'filament.diameter', label: 'Filament diameter', unit: 'mm', min: 0.6, max: 4.9, only: 'filament' },
  { key: 'filament.nozzle', label: 'Nozzle temperature', unit: '°C', min: 0, max: 350, only: 'filament' },
  { key: 'filament.bed', label: 'Bed temperature', unit: '°C', min: 0, max: 150, only: 'filament' },
  { key: 'filament.fan', label: 'Part fan', unit: '%', min: 0, max: 100, only: 'filament' },
  { key: 'pellet.up', label: 'Upper zone (feeding)', unit: '°C', min: 0, max: 350, only: 'pellet' },
  { key: 'pellet.mid', label: 'Middle zone (melting)', unit: '°C', min: 0, max: 350, only: 'pellet' },
  { key: 'pellet.down', label: 'Lower zone (nozzle)', unit: '°C', min: 0, max: 350, only: 'pellet' },
  { key: 'pellet.bed', label: 'Bed temperature', unit: '°C', min: 0, max: 150, only: 'pellet' },
  { key: 'pellet.pa', label: 'Pressure advance', unit: '', min: 0, max: 2, only: 'pellet' },
  { key: 'pellet.purge', label: 'Purge amount', unit: '', min: 0, max: 100000, only: 'pellet' },
  { key: 'pellet.fan', label: 'Part fan', unit: '%', min: 0, max: 100, only: 'pellet' },
  { key: 'pellet.rotationDistance', label: 'Screw rotation distance', unit: 'mm³/turn', min: 1, max: 5000, only: 'pellet' },
  { key: 'pellet.mixingDistance', label: 'Mixing stepper rotation distance (hopper auger)', unit: '', min: 1, max: 100000, only: 'pellet' },
  { key: 'pellet.mixingMultiplier', label: 'Mixing multiplier', unit: '×', min: 0, max: 10, only: 'pellet' },
  { key: 'pellet.purgeLength', label: 'Purge length', unit: '', min: 0, max: 10000, only: 'pellet' },
  { key: 'pellet.purgeSpeed', label: 'Purge speed', unit: '', min: 1, max: 10000, only: 'pellet' },
  { key: 'pellet.parkingLayer', label: 'Parking purge layer height', unit: 'mm', min: 0.1, max: 20, only: 'pellet' },
  { key: 'pellet.parkingSpeed', label: 'Parking purge speed', unit: '', min: 1, max: 30000, only: 'pellet' },
  { key: 'pellet.smoothTime', label: 'Pressure advance smooth time', unit: 's', min: 0, max: 0.5, only: 'pellet' },
  { key: 'robot.stopAt', label: 'Stop at this height (a test print; 0: all)', unit: 'mm', min: 0, max: 5000, only: 'robot' },
  { key: 'robot.screw', label: 'Screw command per mm³/s', unit: '', min: 0.01, max: 1000, only: 'robot' },
  { key: 'robot.maxSpeed', label: 'Fastest print move', unit: 'mm/s', min: 0.5, max: 250, only: 'robot' },
  { key: 'robot.maxTurn', label: 'Fastest wrist turn', unit: '°/s', min: 1, max: 200, only: 'robot' },
  { key: 'robot.tolerance', label: 'Points left out within (0: keep all)', unit: 'mm', min: 0, max: 5, only: 'robot' },
  { key: 'robot.block', label: 'Segments per SPLINE block', unit: '', min: 2, max: 10000, only: 'robot' },
  { key: 'robot.wristMargin', label: 'Joints kept this far inside their limits (rolling the tool)', unit: '°', min: 0, max: 45, only: 'robot' },
  { key: 'robot.rollRate', label: 'Tool roll changes at most', unit: '°/mm', min: 0.1, max: 30, only: 'robot' },
  { key: 'robot.heat.0', label: 'Heater T0', unit: '°C', min: 0, max: 300, only: 'robot' },
  { key: 'robot.heat.1', label: 'Heater T1', unit: '°C', min: 0, max: 300, only: 'robot' },
  { key: 'robot.heat.2', label: 'Heater T2 (firecap)', unit: '°C', min: 0, max: 300, only: 'robot' },
  { key: 'robot.partFan', label: 'Part fan (FAN1, from layer 2)', unit: '/255', min: 0, max: 255, only: 'robot' },
  { key: 'robot.firecapFan', label: 'Firecap fan (FAN2)', unit: '/255', min: 0, max: 255, only: 'robot' },
  { key: 'robot.purgeSeconds', label: 'Purge time', unit: 's', min: 0, max: 600, only: 'robot' },
  { key: 'robot.purgeCommand', label: 'Purge screw command', unit: '', min: 0, max: 20000, only: 'robot' },
  { key: 'robot.origin.0', label: 'Print centre, world X', unit: 'mm', min: -5000, max: 5000, only: 'robot' },
  { key: 'robot.origin.1', label: 'Print centre, world Y', unit: 'mm', min: -5000, max: 5000, only: 'robot' },
  { key: 'robot.origin.2', label: 'Bed, world Z', unit: 'mm', min: -5000, max: 5000, only: 'robot' },
];

const storageKey = (id) => `easycad.printer.${id}`;

/** @param {any} obj @param {string} key a path like 'filament.fan' or 'bed.0' */
function getPath(obj, key) {
  return key.split('.').reduce((o, k) => (o == null ? undefined : o[k]), obj);
}

function setPath(obj, key, value) {
  const keys = key.split('.');
  const last = /** @type {string} */ (keys.pop());
  keys.reduce((o, k) => o[k], obj)[last] = value;
}

/** A field's range on this printer: the machine's own limits where it has them. */
function range(id, f) {
  const [min, max] = PRINTERS[id]?.limits?.[f.key] ?? [f.min, f.max];
  return { min, max };
}

/** A fresh copy of a printer's defaults. */
function defaults(id) {
  return structuredClone(PRINTERS[id].defaults);
}

/** A printer's settings as they come: its defaults (a project without settings of its own). */
export function newProfile(id) {
  return defaults(id);
}

/**
 * The printer's settings this device kept before they went into the project file (23 Nov 2026):
 * its defaults with those changes (kept inside today's ranges). Only read, for a project left
 * open from before then; nothing writes them any more.
 */
export function loadProfile(id) {
  const profile = defaults(id);
  const saved = loadJSON(storageKey(id), null);
  if (saved && typeof saved === 'object') {
    // Saved before the pellet printer was the G1: its old bed size wasn't the user's choice.
    if (id === 'pellet' && JSON.stringify(saved.bed) === JSON.stringify(OLD_PELLET_BED)) delete saved.bed;
    // Same for the origin at EasyGCode's 125/125: it's replaced by the bed's centre (below).
    const oldCenter = id === 'pellet' && JSON.stringify(saved.center) === JSON.stringify(OLD_PELLET_CENTER);
    if (oldCenter) delete saved.center;
    for (const f of FIELDS) {
      if (!applies(f, profile)) continue;
      const v = getPath(saved, f.key);
      if (typeof v !== typeof getPath(profile, f.key) || (typeof v === 'number' && !Number.isFinite(v))) continue;
      if (typeof v === 'number') {
        const { min, max } = range(id, f);
        setField(id, profile, f.key, Math.min(max ?? v, Math.max(min ?? v, v)));
      } else {
        setPath(profile, f.key, v);
      }
    }
    // An origin that wasn't saved follows a bed that was (the G1's bed is the user's to size).
    if (id === 'pellet' && !Array.isArray(saved.center)) profile.center = bedCentre(profile.bed);
  }
  return profile;
}

/**
 * The printer's settings as a project file keeps them: each field that applies to it, by key.
 * @param {keyof typeof PRINTERS} id
 * @param {any} profile
 * @returns {Record<string, unknown>}
 */
export function settingsOf(id, profile) {
  /** @type {Record<string, unknown>} */
  const out = {};
  for (const f of FIELDS) if (applies(f, profile)) out[f.key] = getPath(profile, f.key);
  return out;
}

/**
 * A printer's profile from a project file's settings: its defaults, each setting checked and
 * kept inside its range as the Print tab does (one that isn't a setting of this printer, or of
 * the wrong kind, is left out). Nothing is saved on the device.
 * @param {keyof typeof PRINTERS} id
 * @param {Record<string, unknown>} settings
 */
export function profileFrom(id, settings) {
  const profile = defaults(id);
  for (const f of FIELDS) {
    if (!applies(f, profile) || !(f.key in settings)) continue;
    const v = settings[f.key];
    if (f.kind === 'toggle') {
      if (typeof v === 'boolean') setPath(profile, f.key, v);
    } else if (typeof v === 'number' && Number.isFinite(v)) {
      const { min, max } = range(id, f);
      setField(id, profile, f.key, Math.min(max ?? v, Math.max(min ?? v, v)));
    }
  }
  return profile;
}


/**
 * The printer profile a recipe's `printer "…"` line names. Older projects name the G1 "Klipper
 * pellet"; it's the only Klipper printer so far.
 */
export function printerFor(name) {
  if (/kuka|\bkr ?50\b|robot/i.test(name || '')) return 'robot';
  return /ginger|\bg1\b|pellet|klipper/i.test(name || '') ? 'pellet' : 'p1p';
}

/** The G1's material preset these settings match, if any. */
export function materialOf(id, profile) {
  const p = profile.pellet;
  return (PRINTERS[id]?.machine?.materials ?? []).find(
    (m) => m.up === p.up && m.mid === p.mid && m.down === p.down && m.bed === p.bed && m.maxFlow === profile.maxFlow,
  );
}

/**
 * Sets the zones, bed and max flow from one of Ginger Slicer's material profiles (the G1 only),
 * for the project.
 * @param {keyof typeof PRINTERS} id
 * @param {any} profile edited in place
 * @param {string} name
 * @returns {{ changed: string[], notes: string[] }}
 */
export function applyMaterial(id, profile, name) {
  const materials = PRINTERS[id]?.machine?.materials ?? [];
  const m = materials.find((x) => x.name.toLowerCase() === String(name).trim().toLowerCase());
  if (!m) {
    const which = materials.length ? `one of: ${materials.map((x) => x.name).join(', ')}` : `none: the ${PRINTERS[id].name} has no material presets`;
    return { changed: [], notes: [`there's no material preset "${name}" (${which})`] };
  }
  return changeSettings(id, profile, { 'pellet.up': m.up, 'pellet.mid': m.mid, 'pellet.down': m.down, 'pellet.bed': m.bed, maxFlow: m.maxFlow });
}

/**
 * Changes settings by key (the agent's set_printer), as the Print tab's fields do: checked and
 * clamped to each field's range (the project keeps them, and its file).
 * @param {keyof typeof PRINTERS} id
 * @param {any} profile edited in place
 * @param {Record<string, unknown>} patch key (as in FIELDS) → new value
 * @returns {{ changed: string[], notes: string[] }}
 */
export function changeSettings(id, profile, patch) {
  const changed = [];
  const notes = [];
  for (const [key, raw] of Object.entries(patch)) {
    const f = FIELDS.find((x) => x.key === key);
    if (!f || !applies(f, profile)) {
      notes.push(`\`${key}\` is not a setting of the ${PRINTERS[id].name}`);
      continue;
    }
    if (f.kind === 'toggle') {
      if (typeof raw !== 'boolean') {
        notes.push(`\`${key}\` is on or off: true or false`);
        continue;
      }
      setPath(profile, key, raw);
    } else {
      const v = typeof raw === 'number' || (typeof raw === 'string' && raw.trim()) ? Number(raw) : NaN;
      if (!Number.isFinite(v)) {
        notes.push(`\`${key}\` needs a number`);
        continue;
      }
      const { min, max } = range(id, f);
      const tidy = Math.min(max ?? v, Math.max(min ?? v, v));
      if (tidy !== v) notes.push(`\`${key}\` clamped to ${tidy} (range ${min}..${max})`);
      setField(id, profile, key, tidy);
    }
    changed.push(key);
  }
  return { changed, notes };
}

/**
 * The printers, the chosen one and all its settings, as text for the agent.
 * @param {keyof typeof PRINTERS} id
 * @param {any} profile
 */
export function describePrinter(id, profile) {
  const all = Object.entries(PRINTERS).map(([k, p]) => `${k} (${p.name}, ${p.robot ? 'robot arm, KRL program' : p.defaults.mode})`);
  const fields = FIELDS.filter((f) => applies(f, profile)).map(
    (f) => `${f.key} = ${getPath(profile, f.key)}${f.unit ? ` ${f.unit}` : ''} (${f.label})`,
  );
  const material = PRINTERS[id].machine ? ` Material preset: ${materialOf(id, profile)?.name ?? 'none (own settings)'}.` : '';
  return `${PRINTERS[id].name} (${id}). Printers: ${all.join(', ')}. Its machine settings on this device, by set_printer key: ${fields.join('; ')}.${material}`;
}

/** What the agent should know about the G1, for its (cached) instructions. */
export function machineGuide() {
  const nozzles = G1.nozzles.map((n) => `${n.d} mm: layer ${n.layer}, line ${n.line}${n.maxFlow ? `, up to ~${n.maxFlow} mm³/s` : ''}`);
  return `The pellet printer is a Ginger Additive G1 (Klipper, 3 heating zones, E in mm³), and every pellet template is made for it:
- Build volume 1000 × 1000 × 1000 mm. The recipe origin sits at the bed's centre (X500 Y500, from the bed size; set_printer \`center.0\`/\`center.1\` offsets it; \`rotation\` (degrees, counter-clockwise) turns the whole print about the origin on the bed, 180 to put the front at the back, as the part fan blows harder from the front). The bed's temperature sensor is there too: a large solid bottom right over it can fool the bed into its 110 °C cutoff.
- Nozzles are interchangeable and chosen per project (the user mostly runs the 5 mm; a project's notes may say which), with Ginger's layer height and line width: ${nozzles.join('; ')}. Layers thicker than about half the nozzle drag it on the layer below.
- Flow: Ginger's profiles run 200 mm³/s (up to 500 on big nozzles with the right material). Below about ${G1.lowFlow} mm³/s (and really around 100) the barrel inlet can plug, because the passing pellets are what cool it: at low flow, run the upper (feeding) zone 10–40 °C below the other two, never hotter. Layer time, not flow, is usually what limits a good print: thick beads need time to cool.
- Zones: upper (feeding, Klipper's \`extruder\`), middle (melting, \`extruder1\`), lower (nozzle, \`extruder2\`), each ${minExtrudeTemp}–${maxTemp} °C (Klipper won't extrude below ${minExtrudeTemp}); bed up to ${maxBed} °C. Material presets (set_printer \`material\`, from Ginger Slicer): ${G1.materials.map((m) => `${m.name} ${m.up}/${m.mid}/${m.down}, bed ${m.bed}, ${m.maxFlow} mm³/s`).join('; ')}.
- Pressure advance 0 for vase-mode spirals (otherwise a repeating texture on the wall). Part fan at most about ${G1.maxFan} %. Travel up to ${maxSpeed} mm/s.
- If it stops with "stepper too far in past", the G-code has too many tiny segments: raise the recipe's chord tolerance.
The robot (\`robot\`) is the SPHR handover's KUKA KR50 pellet cell: its file is a KRL program (a ZIP of .SRC and .DAT), not G-code. It prints one continuous line (no travels, no machine events). For the arm to hold the nozzle along the wall, the toolpath ends with \`tilt(max: 45 deg, smooth: 20 mm, bed: 60 mm)\` (keep overhang compensation by layer height on: it steps each layer along the wall; \`tilt\` gives each move its full bead back). \`robot.stopAt\` makes a test print that stops at that height; \`robot.screw\` (screw command per mm³/s, 30 from the handover's wall) needs calibrating.`;
}

/**
 * The printer settings: number fields for the machine, a material preset on the G1, and a reset
 * to the defaults.
 * @param {HTMLElement} host
 * @param {keyof typeof PRINTERS} id
 * @param {any} profile edited in place
 * @param {() => void} onChange after every change (already saved)
 */
export function renderPrinterSettings(host, id, profile, onChange) {
  host.replaceChildren();
  const materials = PRINTERS[id].machine?.materials ?? [];
  if (materials.length) {
    const select = /** @type {HTMLSelectElement} */ (el('select', { id: 'printer-material' }));
    select.append(el('option', { value: '', text: 'Own settings' }));
    for (const m of materials) select.append(el('option', { value: m.name, text: m.name }));
    select.value = materialOf(id, profile)?.name ?? '';
    select.addEventListener('change', () => {
      if (!select.value) return;
      applyMaterial(id, profile, select.value);
      renderPrinterSettings(host, id, profile, onChange);
      onChange();
    });
    host.append(el('div', { className: 'setting choice' }, [el('label', { htmlFor: 'printer-material', text: 'Material (Ginger Slicer’s profiles)' }), select]));
  }
  for (const f of FIELDS) {
    if (!applies(f, profile)) continue;
    const fieldId = `printer-${f.key.replace('.', '-')}`;
    const row = el('div', { className: `setting ${f.kind || 'number'}` }, [el('label', { htmlFor: fieldId, text: f.label })]);
    if (f.kind === 'toggle') {
      const box = /** @type {HTMLInputElement} */ (el('input', { type: 'checkbox', id: fieldId, className: 'switch', checked: getPath(profile, f.key) === true }));
      box.addEventListener('change', () => {
        setPath(profile, f.key, box.checked);
        onChange();
      });
      row.append(box);
    } else {
      const { min, max } = range(id, f);
      const { input } = numberField({ id: fieldId, value: String(getPath(profile, f.key)) });
      input.addEventListener('change', () => {
        const v = parseNumber(input.value);
        if (input.value.trim() === '' || !Number.isFinite(v)) {
          input.value = String(getPath(profile, f.key));
          return;
        }
        const tidy = Math.min(max ?? v, Math.max(min ?? v, v));
        input.value = String(tidy);
        setField(id, profile, f.key, tidy);
        for (const k of ['center.0', 'center.1']) {
          const centre = /** @type {HTMLInputElement | null} */ (host.querySelector(`#printer-${k.replace('.', '-')}`));
          if (centre) centre.value = String(getPath(profile, k));
        }
        if (materials.length) {
          const select = /** @type {HTMLSelectElement | null} */ (host.querySelector('#printer-material'));
          if (select) select.value = materialOf(id, profile)?.name ?? '';
        }
        onChange();
      });
      row.append(el('span', { className: 'num' }, [input, el('span', { className: 'unit', text: f.unit })]));
    }
    host.append(row);
  }
  const reset = el('button', { className: 'btn', type: 'button', text: 'Back to the defaults' });
  reset.addEventListener('click', () => {
    Object.assign(profile, defaults(id));
    renderPrinterSettings(host, id, profile, onChange);
    onChange();
  });
  host.append(el('div', { className: 'buttons' }, [reset]));
}

function duration(seconds) {
  const m = Math.round(seconds / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`;
}

/**
 * The checks for a toolpath on a printer, as [kind, text] with kind 'ok', 'warn' or 'bad'.
 * @param {Record<string, any>} st the engine's print statistics
 * @param {keyof typeof PRINTERS} printerId
 * @param {any} profile the printer's settings
 * @returns {[string, string][]}
 */
export function printChecks(st, printerId, profile) {
  const printer = PRINTERS[printerId] || PRINTERS.p1p;
  const machine = printer.machine;
  const [bx, by, bz] = profile.bed;
  const [cx, cy] = profile.center;
  // The print's footprint as it goes on the bed: its box's corners turned by `rotation` (the
  // box of the turned box: a little larger than the print at an angle, exact at 90° steps).
  const b = st.bounds;
  const turn = ((profile.rotation || 0) * Math.PI) / 180;
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  const corners = [[b.min[0], b.min[1]], [b.max[0], b.min[1]], [b.max[0], b.max[1]], [b.min[0], b.max[1]]].map(([x, y]) => [x * c - y * s, x * s + y * c]);
  const x0 = Math.min(...corners.map((q) => q[0])) + cx;
  const x1 = Math.max(...corners.map((q) => q[0])) + cx;
  const y0 = Math.min(...corners.map((q) => q[1])) + cy;
  const y1 = Math.max(...corners.map((q) => q[1])) + cy;
  const onBed = x0 >= 0 && x1 <= bx && y0 >= 0 && y1 <= by;
  // Word joiners keep a range like "65–186" on one line.
  const span = (axis, a, z) => `${axis} ${fmt(a)}⁠–⁠${fmt(z)}`;
  const where = `${span('X', x0, x1)}, ${span('Y', y0, y1)}`;
  /** @type {[string, string][]} */
  const checks = [
    [
      onBed ? 'ok' : 'bad',
      onBed
        ? `On the ${fmt(bx)} × ${fmt(by)} mm bed: ${where}`
        : `Off the ${fmt(bx)} × ${fmt(by)} mm bed (${where}): make it smaller or move the recipe origin in the printer settings`,
    ],
    [st.printedHeightMm <= bz ? 'ok' : 'bad', `${fmt(st.printedHeightMm, 1)} mm tall, the build height is ${fmt(bz)} mm`],
  ];
  // The overhang is measured between the turns of a regular spiral, point by point.
  const spiral = st.samplesPerTurn > 0 && st.layers > 1;
  // Vase mode: one continuous line over several layers (a regular spiral or not).
  const continuous = st.layers > 1 && (spiral || st.travelLengthMm === 0);
  if (spiral) {
    const overhang = st.maxOverhangDeg;
    checks.push([overhang < 40 ? 'ok' : overhang < 55 ? 'warn' : 'bad', `Steepest overhang ${fmt(overhang, 1)}° (under ~45° prints cleanly)`]);
  }
  const q = st.flowMm3S;
  if (profile.maxFlow > 0) {
    const ceiling = profile.maxFlow;
    checks.push([
      q <= ceiling ? 'ok' : q <= ceiling * 1.15 ? 'warn' : 'bad',
      `Flow up to ${fmt(q, 1)} mm³/s; this printer manages about ${fmt(ceiling)} mm³/s`,
    ]);
  }
  if (machine && q > 0 && q < machine.lowFlow) {
    const p = profile.pellet;
    const below = Math.min(p.mid, p.down) - p.up;
    checks.push(
      below >= 10
        ? ['ok', `Low flow (under ~${machine.lowFlow} mm³/s), with the upper zone ${fmt(below)} °C below the others, as the G1 needs`]
        : [
            'warn',
            `Flow up to ${fmt(q, 1)} mm³/s: below ~${machine.lowFlow} mm³/s the G1's barrel inlet can plug (it bites around 100). Run the upper (feeding) zone 10–40 °C below the other two`,
          ],
    );
  }
  // No check of the line width against the nozzle: much wider lines print well (5 mm from a
  // 0.8 mm nozzle). The flow and the bed are what's checked.
  if (printer.robot) {
    const tilt = st.maxTiltDeg || 0;
    checks.push(
      tilt > 0
        ? [tilt <= 45 ? 'ok' : 'warn', `Nozzle along the wall, up to ${fmt(tilt, 1)}° from upright`]
        : ['warn', 'Nozzle upright everywhere: add `tilt` to the toolpath for the arm to follow the wall'],
    );
    if (st.travelLengthMm > 0) checks.push(['bad', 'Travel moves: the robot prints one continuous line for now']);
    const stop = profile.robot?.stopAt || 0;
    if (stop > 0) checks.push(['warn', `A test print: stops ${fmt(stop)} mm above the bed`]);
  }
  if (machine) {
    if (continuous && profile.pellet.pa > 0) {
      checks.push(['warn', `A vase-mode spiral with pressure advance ${fmt(profile.pellet.pa, 2)}: set it to 0 for vase mode (otherwise it leaves a repeating texture on the wall)`]);
    }
    const fan = Math.max(profile.pellet.fan, st.maxFanPct || 0);
    if (fan > machine.maxFan) {
      checks.push(['warn', `Part fan up to ${fmt(fan)} %: keep it under ~${machine.maxFan} % on the G1 (more can cool the nozzle zone into a heating error that stops the print)`]);
    }
  }
  return checks;
}

/** A part's statistics as cards: layers, height, time, material, length and speed or flow. */
function statCards(st) {
  const cards = [
    [fmt(st.layers), st.layers === 1 ? 'layer' : 'layers'],
    [`${fmt(st.printedHeightMm, 1)} mm`, 'printed height'],
    [duration(st.timeS), st.byFlow ? `at ${fmt(st.flowMm3S, 1)} mm³/s` : `at ${fmt(st.speedMmS)} mm/s`],
    [`${fmt(st.massGPla)} g`, `PLA · ${fmt(st.volumeMm3 / 1000, 1)} cm³`],
    [`${fmt(st.pathLengthMm / 1000, 1)} m`, 'toolpath length'],
    st.byFlow ? [`${fmt(st.speedMmS)} mm/s`, 'nozzle speed (full bead)'] : [`${fmt(st.flowMm3S, 1)} mm³/s`, 'volumetric flow'],
  ];
  return cards.map(([big, small]) => el('div', { className: 'stat' }, [el('b', { text: big }), el('span', { text: small })]));
}

const checkItem = ([kind, text]) => el('li', {}, [el('span', { className: `dot ${kind === 'ok' ? '' : kind}` }), el('span', { text })]);

/**
 * The print estimate and checks: for the one part a recipe prints, or for each of its parts.
 * @param {HTMLElement} statsHost
 * @param {HTMLElement} checksHost
 * @param {{ name: string, stats: Record<string, any> }[]} prints the engine's PrintInfo list
 * @param {keyof typeof PRINTERS} printerId
 * @param {any} profile the printer's settings
 */
export function renderPrint(statsHost, checksHost, prints, printerId, profile) {
  statsHost.replaceChildren();
  checksHost.replaceChildren();
  if (!prints.length) {
    statsHost.append(
      el('p', {
        className: 'hint',
        text: 'Nothing to print.',
      }),
    );
    return;
  }
  if (prints.length === 1) {
    statsHost.append(...statCards(prints[0].stats));
    checksHost.append(...printChecks(prints[0].stats, printerId, profile).map(checkItem));
    return;
  }
  // Several parts (a container and its lid): each its own G-code file, estimate and checks.
  for (const part of prints) {
    statsHost.append(
      el('h3', { className: 'part-title', text: part.name }),
      ...statCards(part.stats),
      el('ul', { className: 'checks part-checks' }, printChecks(part.stats, printerId, profile).map(checkItem)),
    );
  }
}

/**
 * A scale factor as the ratio it's written in (0.1 → "1:10", 2 → "2:1").
 * @param {number} factor
 */
export function scaleRatio(factor) {
  const tidy = (v) => String(Math.round(v * 1000) / 1000);
  return factor < 1 ? `1:${tidy(1 / factor)}` : `${tidy(factor)}:1`;
}

/**
 * A scale from what's typed: "10", "1:10", "1/10" (a tenth the size), "2:1" or "0.5" (a
 * factor written as such: under 1); null for anything else or past 1:100 and 100:1.
 * @param {string} text
 */
export function parseScale(text) {
  const t = String(text).trim().replace(',', '.');
  const m = t.match(/^(\d*\.?\d+)\s*[:/]\s*(\d*\.?\d+)$/);
  let f;
  if (m) f = Number(m[1]) / Number(m[2]);
  else if (/^\d*\.?\d+$/.test(t)) f = Number(t) >= 1 ? 1 / Number(t) : Number(t);
  else return null;
  return Number.isFinite(f) && f >= 0.01 && f <= 100 ? f : null;
}

/**
 * A part's print estimate when it's saved scaled (the engine's `Toolpath::scaled`): lengths
 * by the factor, volumes by its cube, each move at the same flow up to the printer's max flow,
 * the nozzle at most the travel speed. An estimate: the G-code's own header has the exact.
 * @param {Record<string, any>} st the engine's stats for the part
 * @param {number} factor
 * @param {any} profile the printer's settings (maxFlow, travelSpeed)
 */
export function scaledStats(st, factor, profile) {
  if (factor === 1) return st;
  const f = factor;
  const box = (p) => p.map((v) => v * f);
  const width = st.widthMm * f;
  const layer = st.layerMm * f;
  const area = st.beadAreaMm2 * f * f;
  const cap = profile.maxFlow > 0 ? profile.maxFlow : Infinity;
  const fastest = profile.travelSpeed > 0 ? profile.travelSpeed : Infinity;
  // The flow each move had, and has now: the same mm³/s up to the limit (by speed: the same
  // mm/s, so a smaller flow), the nozzle no faster than the travel speed.
  const flowWas = st.flowMm3S;
  let speed = st.byFlow ? Math.min(flowWas, cap) / Math.max(area, 1e-9) : st.speedMmS;
  speed = Math.min(speed, fastest, cap / Math.max(area, 1e-9));
  const flow = speed * area;
  const volume = st.volumeMm3 * f ** 3;
  const length = st.pathLengthMm * f;
  // Time: the printed length at the new speed, plus the travels as they were (shorter).
  const travel = st.travelLengthMm * f;
  const timeS = length / Math.max(speed, 1e-9) + travel / (profile.travelSpeed || 100);
  return {
    ...st,
    printedHeightMm: st.printedHeightMm * f,
    pathLengthMm: length,
    travelLengthMm: travel,
    beadAreaMm2: area,
    volumeMm3: volume,
    massGPla: st.massGPla * f ** 3,
    timeS,
    flowMm3S: flow,
    speedMmS: speed,
    widthMm: width,
    layerMm: layer,
    bounds: { ...st.bounds, min: box(st.bounds.min), max: box(st.bounds.max) },
  };
}
