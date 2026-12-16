//! Bambu Lab's sliced project file (`.gcode.3mf`): the G-code as one plate, packaged as Bambu
//! Studio packages it, so Bambu Connect (and Bambu Studio) take it and send it to the printer.
//! Since Bambu's authorization firmware (2025) a plain `.gcode` can't be sent from either.
//!
//! The package is a 3MF (a ZIP) laid out as Bambu Studio's "export plate sliced file" writes it
//! (`bbs_3mf.cpp`), since Bambu Connect reads the plate, its filament and its filament map from
//! these files alone:
//! - the G-code at `Metadata/plate_1.gcode` and its MD5 (upper-case hex, Studio's);
//! - the plate (`model_settings.config`: its G-code, thumbnail and filament map);
//! - what the slicer would report (`slice_info.config`: printer, nozzle, time, weight, the
//!   filament used and its map);
//! - the project's settings (`project_settings.config`: printer, nozzle, one filament and its
//!   map), the filament order (`filament_sequence.json`) and the plate's summary (`plate_1.json`);
//! - the plate's thumbnail (`plate_1.png`, the toolpath from the front at three-quarters);
//! - an empty model (there's nothing to slice).
//!
//! The filament is always **Generic PLA, white** (`GFL99`): whatever is on the printer's
//! external spool, set it to Generic PLA there and the mapping matches; the temperatures are
//! the G-code's own (EasyCAD's filament settings). The G-code is EasyCAD's, byte for byte.

use crate::toolpath::{Toolpath, ToolpathStats};
use crate::zip;

/// The Bambu Studio version the files say they're from: Connect reads files Studio writes, and
/// this is the version whose writer (`bbs_3mf.cpp`) they follow.
const STUDIO_VERSION: &str = "02.09.02.62";
/// Bambu's filament id for Generic PLA (the external spool's usual setting).
const GENERIC_PLA: &str = "GFL99";
/// The thumbnail's size, px (square).
const THUMB: usize = 256;

/// The printer a package is for: Bambu's model id and nozzle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Printer {
    /// Bambu's printer model id (P1P: `C11`).
    pub model_id: &'static str,
    /// Bambu's printer model name (`Bambu Lab P1P`).
    pub model_name: &'static str,
    /// Nozzle diameter, mm.
    pub nozzle: f64,
}

/// The nozzle sizes Bambu's P1P takes, mm.
pub const NOZZLES: [f64; 4] = [0.2, 0.4, 0.6, 0.8];

/// The Bambu P1P with its standard 0.4 mm nozzle (EasyCAD's filament printer).
pub const P1P: Printer = Printer {
    model_id: "C11",
    model_name: "Bambu Lab P1P",
    nozzle: 0.4,
};

/// What the package says about the print (Bambu Connect shows it).
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    /// Print time, s.
    pub seconds: f64,
    /// Plastic, g.
    pub grams: f64,
    /// Filament used, m.
    pub metres: f64,
    /// Filament type, as Bambu names them (`PLA`).
    pub material: String,
    /// The plate's thumbnail (a PNG); empty: a blank one.
    pub thumbnail: Vec<u8>,
    /// The print's outline on the bed, mm: min x, min y, max x, max y.
    pub bbox: [f64; 4],
    /// Layer height, mm, and the number of layers.
    pub layer: f64,
    pub layers: usize,
}

impl Info {
    /// From a toolpath's numbers: its time, its plastic in PLA, the filament's length for
    /// `diameter` (mm).
    pub fn from_stats(stats: &ToolpathStats, diameter: f64) -> Info {
        let area = std::f64::consts::PI * (diameter / 2.0).powi(2);
        Info {
            seconds: stats.time_s.max(0.0),
            grams: stats.mass_g_pla.max(0.0),
            metres: if area > 0.0 {
                stats.volume_mm3.max(0.0) / area / 1000.0
            } else {
                0.0
            },
            material: "PLA".into(),
            thumbnail: Vec::new(),
            bbox: [
                stats.bounds.min[0],
                stats.bounds.min[1],
                stats.bounds.max[0],
                stats.bounds.max[1],
            ],
            layer: stats.layer_mm,
            layers: stats.layers,
        }
    }

    /// From a toolpath: its numbers, its outline where it sits on the bed (`center`, the
    /// recipe's origin there), and its picture for the thumbnail.
    pub fn from_toolpath(path: &Toolpath, diameter: f64, center: [f64; 2]) -> Info {
        let mut info = Info::from_stats(&path.stats(), diameter);
        for (i, v) in info.bbox.iter_mut().enumerate() {
            *v += center[i % 2];
        }
        info.thumbnail = thumbnail(path);
        info
    }
}

/// The `.gcode.3mf` for G-code `gcode` (one plate), `title` the project.
pub fn package(gcode: &str, title: &str, printer: Printer, info: &Info) -> Vec<u8> {
    let md5 = hex_upper(&md5(gcode.as_bytes()));
    let title_text = title.to_string();
    let title = xml(title);
    let content_types = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
 <Default Extension="png" ContentType="image/png"/>
 <Default Extension="gcode" ContentType="text/x.gcode"/>
</Types>
"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;
    // The producer as Studio writes it: Connect takes Studio's sliced files.
    let model = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021">
 <metadata name="Application">BambuStudio-{STUDIO_VERSION}</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <metadata name="Designer">EasyCAD</metadata>
 <metadata name="Title">{title}</metadata>
 <resources>
 </resources>
 <build/>
</model>
"#
    );
    let model_settings = r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <plate>
    <metadata key="plater_id" value="1"/>
    <metadata key="plater_name" value=""/>
    <metadata key="locked" value="false"/>
    <metadata key="filament_map_mode" value="Auto For Flush"/>
    <metadata key="filament_maps" value="1"/>
    <metadata key="gcode_file" value="Metadata/plate_1.gcode"/>
    <metadata key="thumbnail_file" value="Metadata/plate_1.png"/>
    <metadata key="thumbnail_no_light_file" value="Metadata/plate_no_light_1.png"/>
  </plate>
</config>
"#;
    let n = |v: f64, d: usize| format!("{v:.d$}");
    let slice_info = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <header>
    <header_item key="X-BBL-Client-Type" value="slicer"/>
    <header_item key="X-BBL-Client-Version" value="{STUDIO_VERSION}"/>
  </header>
  <plate>
    <metadata key="index" value="1"/>
    <metadata key="extruder_type" value="0"/>
    <metadata key="nozzle_volume_type" value="0"/>
    <metadata key="printer_model_id" value="{model}"/>
    <metadata key="nozzle_diameters" value="{nozzle}"/>
    <metadata key="timelapse_type" value="0"/>
    <metadata key="prediction" value="{seconds}"/>
    <metadata key="weight" value="{grams}"/>
    <metadata key="pause_count" value="0"/>
    <metadata key="first_layer_time" value="0"/>
    <metadata key="outside" value="false"/>
    <metadata key="support_used" value="false"/>
    <metadata key="label_object_enabled" value="false"/>
    <metadata key="support_material_on_wipe_tower" value="false"/>
    <metadata key="filament_maps" value="1"/>
    <object identify_id="1" name="{title}" skipped="false" />
    <filament id="1" tray_info_idx="{GENERIC_PLA}" type="{material}" color="#FFFFFF" used_m="{metres}" used_g="{grams}" used_for_object="true" used_for_support="false"/>
    <layer_filament_lists>
      <layer_filament_list filament_list="0" layer_ranges="0 {last_layer}" />
    </layer_filament_lists>
  </plate>
</config>
"##,
        model = xml(printer.model_id),
        nozzle = n(printer.nozzle, 1),
        title = title,
        seconds = info.seconds.round().max(0.0) as u64,
        grams = n(info.grams, 2),
        metres = n(info.metres, 2),
        material = xml(&info.material),
        last_layer = info.layers.saturating_sub(1),
    );
    // The project's settings, only what Connect and Studio read for the plate: the printer, its
    // nozzle, and one filament mapped to the one extruder.
    let project_settings = format!(
        r##"{{
    "from": "project",
    "name": "project_settings",
    "version": "{STUDIO_VERSION}",
    "printer_model": "{printer_model}",
    "printer_settings_id": "{printer_model} {nozzle} nozzle",
    "nozzle_diameter": ["{nozzle}"],
    "filament_type": ["{material}"],
    "filament_colour": ["#FFFFFF"],
    "filament_ids": ["{GENERIC_PLA}"],
    "filament_settings_id": ["Generic {material}"],
    "filament_vendor": ["Generic"],
    "filament_diameter": ["1.75"],
    "filament_map": ["1"],
    "filament_map_mode": "Auto For Flush",
    "spiral_mode": "0"
}}
"##,
        printer_model = json(printer.model_name),
        nozzle = n(printer.nozzle, 1),
        material = json(&info.material),
    );
    // The plate's summary as Studio writes it (`PlateBBoxData::to_json`): Connect maps over its
    // lists (an object missing here broke it: "reading 'map'").
    let num = |v: f64| {
        if v.is_finite() {
            format!("{v:.3}")
        } else {
            "0".into()
        }
    };
    let [x0, y0, x1, y1] = info.bbox.map(num);
    let area = num(((info.bbox[2] - info.bbox[0]) * (info.bbox[3] - info.bbox[1])).max(0.0));
    let plate_json = format!(
        r##"{{"bbox_all":[{x0},{y0},{x1},{y1}],"bbox_objects":[{{"area":{area},"bbox":[{x0},{y0},{x1},{y1}],"id":1,"layer_height":{layer},"name":"{name}"}}],"bed_type":"textured_plate","filament_colors":["#FFFFFF"],"filament_ids":[0],"first_extruder":0,"first_layer_time":0,"is_seq_print":false,"nozzle_diameter":{nozzle},"version":2}}"##,
        layer = num(info.layer),
        name = json(&title_text),
        nozzle = n(printer.nozzle, 1),
    );
    let sequence = r#"{"plate_1":{"sequence":[]}}"#;
    let blank;
    let thumb: &[u8] = if info.thumbnail.is_empty() {
        blank = png_gray_alpha(THUMB, THUMB, &vec![0; THUMB * THUMB * 2]);
        &blank
    } else {
        &info.thumbnail
    };
    zip::stored(&[
        ("[Content_Types].xml".into(), content_types.as_bytes()),
        ("_rels/.rels".into(), rels.as_bytes()),
        ("3D/3dmodel.model".into(), model.as_bytes()),
        (
            "Metadata/model_settings.config".into(),
            model_settings.as_bytes(),
        ),
        (
            "Metadata/project_settings.config".into(),
            project_settings.as_bytes(),
        ),
        ("Metadata/slice_info.config".into(), slice_info.as_bytes()),
        (
            "Metadata/filament_sequence.json".into(),
            sequence.as_bytes(),
        ),
        ("Metadata/plate_1.json".into(), plate_json.as_bytes()),
        ("Metadata/plate_1.png".into(), thumb),
        ("Metadata/plate_no_light_1.png".into(), thumb),
        ("Metadata/plate_1.gcode".into(), gcode.as_bytes()),
        ("Metadata/plate_1.gcode.md5".into(), md5.as_bytes()),
    ])
}

/// The plate's thumbnail: the printed moves seen from the front at three-quarters, slightly from
/// above, dark on a transparent background, fitted to the picture.
pub fn thumbnail(path: &Toolpath) -> Vec<u8> {
    let (c, s) = (
        std::f64::consts::FRAC_PI_4.cos(),
        std::f64::consts::FRAC_PI_4.sin(),
    );
    // Turned 45° round the vertical, then seen from 25° above.
    let (tc, ts) = (25f64.to_radians().cos(), 25f64.to_radians().sin());
    let project = |p: &[f64; 3]| {
        let (u, depth) = (p[0] * c - p[1] * s, p[0] * s + p[1] * c);
        (u, p[2] * tc + depth * ts)
    };
    let mut pixels = vec![0u8; THUMB * THUMB * 2];
    let moves: Vec<((f64, f64), (f64, f64))> = path
        .points
        .windows(2)
        .enumerate()
        .filter(|(i, _)| !path.travel.get(i + 1).copied().unwrap_or(false))
        .map(|(_, w)| (project(&w[0]), project(&w[1])))
        .filter(|(a, b)| a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite())
        .collect();
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (a, b) in &moves {
        for p in [a, b] {
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
    }
    let span = (hi.0 - lo.0).max(hi.1 - lo.1);
    if moves.is_empty() || span.is_nan() || span <= 0.0 {
        return png_gray_alpha(THUMB, THUMB, &pixels);
    }
    let margin = 12.0;
    let scale = (THUMB as f64 - 2.0 * margin) / span;
    let (mid_u, mid_v) = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    let half = THUMB as f64 / 2.0;
    let to_px = |p: (f64, f64)| (half + (p.0 - mid_u) * scale, half - (p.1 - mid_v) * scale);
    for (a, b) in moves {
        let (a, b) = (to_px(a), to_px(b));
        let steps = (b.0 - a.0)
            .abs()
            .max((b.1 - a.1).abs())
            .ceil()
            .clamp(1.0, 4096.0) as usize;
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            // A 3 px brush: Bambu's apps show the thumbnail small, and a 1 px line breaks up.
            for (dx, dy) in [
                (-1, -1),
                (-1, 0),
                (-1, 1),
                (0, -1),
                (0, 0),
                (0, 1),
                (1, -1),
                (1, 0),
                (1, 1),
            ] {
                let (px, py) = (x as i64 + dx, y as i64 + dy);
                if x >= 0.0
                    && y >= 0.0
                    && (0..THUMB as i64).contains(&px)
                    && (0..THUMB as i64).contains(&py)
                {
                    let i = (py as usize * THUMB + px as usize) * 2;
                    pixels[i] = 70;
                    pixels[i + 1] = 255;
                }
            }
        }
    }
    png_gray_alpha(THUMB, THUMB, &pixels)
}

/// A PNG, grey and alpha (2 bytes a pixel, rows top to bottom), its image data stored
/// uncompressed in zlib's format: no compression library needed.
fn png_gray_alpha(width: usize, height: usize, pixels: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * 2 + 1) * height);
    for row in pixels.chunks(width * 2).take(height) {
        raw.push(0); // no filter
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    if blocks.peek().is_none() {
        z.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(block) = blocks.next() {
        let len = block.len() as u16;
        z.push(u8::from(blocks.peek().is_none()));
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 4, 0, 0, 0]); // 8 bits, grey and alpha
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    for (kind, data) in [(b"IHDR", &ihdr[..]), (b"IDAT", &z[..]), (b"IEND", &[][..])] {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = zip::crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }
    out
}

/// Text made safe inside a JSON string.
fn json(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .flat_map(|c| match c {
            '"' | '\\' => vec!['\\', c],
            c => vec![c],
        })
        .collect()
}

/// Text made safe inside XML.
fn xml(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            c => c.to_string(),
        })
        .collect()
}

fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// MD5 (RFC 1321) of `data`: the checksum Bambu's firmware checks the plate's G-code against.
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    // K[i] = floor(2^32 · |sin(i + 1)|), as RFC 1321 lists them.
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, v) in [a0, b0, c0, d0].iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc_1321s_test_suite() {
        let hex = |s: &str| hex_upper(&md5(s.as_bytes())).to_lowercase();
        assert_eq!(hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex("message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(
            hex("12345678901234567890123456789012345678901234567890123456789012345678901234567890"),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    fn info() -> Info {
        Info {
            seconds: 3723.4,
            grams: 61.237,
            metres: 20.5,
            material: "PLA".into(),
            thumbnail: Vec::new(),
            bbox: [100.0, 110.0, 150.0, 140.0],
            layer: 0.2,
            layers: 50,
        }
    }

    #[test]
    fn the_package_carries_the_gcode_byte_for_byte_with_its_md5() {
        let gcode = "; EasyCAD\nG28\nG1 X10 Y10 E1.5 F1200\n";
        let files = zip::read_stored(&package(gcode, "Vase", P1P, &info()));
        let get = |name: &str| {
            files
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default()
        };
        assert_eq!(get("Metadata/plate_1.gcode"), gcode);
        assert_eq!(
            get("Metadata/plate_1.gcode.md5"),
            hex_upper(&md5(gcode.as_bytes()))
        );
        assert_eq!(get("Metadata/plate_1.gcode.md5").len(), 32);
        for name in [
            "[Content_Types].xml",
            "_rels/.rels",
            "3D/3dmodel.model",
            "Metadata/model_settings.config",
        ] {
            assert!(!get(name).is_empty(), "{name}");
        }
        let slice = get("Metadata/slice_info.config");
        assert!(slice.contains(r#"key="printer_model_id" value="C11""#));
        assert!(slice.contains(r#"key="nozzle_diameters" value="0.4""#));
        assert!(slice.contains(r#"key="prediction" value="3723""#));
        assert!(slice.contains(r#"key="weight" value="61.24""#));
        assert!(slice.contains(r#"type="PLA""#) && slice.contains(r#"used_m="20.50""#));
        assert!(get("Metadata/model_settings.config").contains("Metadata/plate_1.gcode"));
    }

    /// What Connect reads for the filament agrees in every file: one Generic PLA, white,
    /// mapped to the one extruder; the plate points at its G-code and thumbnail.
    #[test]
    fn the_filament_and_its_map_agree_in_every_file() {
        let files = zip::read_stored(&package("G28\n", "Vase", P1P, &info()));
        let get = |name: &str| {
            files
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, b)| b.clone())
                .unwrap_or_default()
        };
        let text = |name: &str| String::from_utf8_lossy(&get(name)).into_owned();
        let slice = text("Metadata/slice_info.config");
        assert!(slice.contains(r#"key="filament_maps" value="1""#));
        assert!(slice.contains(r##"tray_info_idx="GFL99" type="PLA" color="#FFFFFF""##));
        assert!(slice.contains(&format!(r#"value="{STUDIO_VERSION}""#)));
        let plate = text("Metadata/model_settings.config");
        for key in [
            r#"key="filament_maps" value="1""#,
            r#"key="gcode_file" value="Metadata/plate_1.gcode""#,
            r#"key="thumbnail_file" value="Metadata/plate_1.png""#,
        ] {
            assert!(plate.contains(key), "{key}");
        }
        let project = text("Metadata/project_settings.config");
        for line in [
            r#""printer_model": "Bambu Lab P1P""#,
            r#""nozzle_diameter": ["0.4"]"#,
            r#""filament_type": ["PLA"]"#,
            r##""filament_colour": ["#FFFFFF"]"##,
            r#""filament_ids": ["GFL99"]"#,
            r#""filament_settings_id": ["Generic PLA"]"#,
            r#""filament_map": ["1"]"#,
        ] {
            assert!(project.contains(line), "{line}\n{project}");
        }
        assert!(text("3D/3dmodel.model").contains("BambuStudio-"));
        assert!(text("Metadata/filament_sequence.json").contains("plate_1"));
        // The lists Connect maps over: the plate's objects and outline, the layers' filament.
        let plate = text("Metadata/plate_1.json");
        for key in [
            r#""bbox_all":[100.000,110.000,150.000,140.000]"#,
            r#""bbox_objects":[{"area":1500.000"#,
            r#""name":"Vase""#,
            r#""filament_ids":[0]"#,
            r#""nozzle_diameter":0.4"#,
        ] {
            assert!(plate.contains(key), "{key}\n{plate}");
        }
        assert!(slice.contains(r#"<object identify_id="1" name="Vase" skipped="false" />"#));
        assert!(slice.contains(r#"filament_list="0" layer_ranges="0 49""#));
        let png = get("Metadata/plate_1.png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(png, get("Metadata/plate_no_light_1.png"));
    }

    /// The thumbnail is a well-formed PNG of the right size, and shows the print: a ring of
    /// moves draws dark pixels, a travel draws none.
    #[test]
    fn the_thumbnail_is_a_png_of_the_print() {
        let mut path = Toolpath::empty(Vec::new(), 0);
        for k in 0..=64 {
            let a = k as f64 / 64.0 * std::f64::consts::TAU;
            path.points
                .push([50.0 * a.cos(), 50.0 * a.sin(), 0.2 + k as f64 * 0.01]);
            path.travel.push(k == 0);
        }
        let png = thumbnail(&path);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // IHDR: width, height, 8 bits, grey and alpha.
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(
            u32::from_be_bytes([png[16], png[17], png[18], png[19]]),
            256
        );
        assert_eq!(
            u32::from_be_bytes([png[20], png[21], png[22], png[23]]),
            256
        );
        assert_eq!(&png[24..26], &[8, 4]);
        // Every chunk's CRC checks out, and the stored image data holds opaque pixels.
        let mut i = 8;
        let mut opaque = 0;
        while i < png.len() {
            let len = u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
            let body = &png[i + 4..i + 8 + len];
            let crc = &png[i + 8 + len..i + 12 + len];
            assert_eq!(zip::crc32(body).to_be_bytes(), crc);
            if &body[..4] == b"IDAT" {
                opaque = body[4..].windows(2).filter(|w| w == &[70, 255]).count();
            }
            i += 12 + len;
        }
        assert!(opaque > 300, "{opaque}");
        // Nothing to draw: still a PNG.
        assert_eq!(&thumbnail(&Toolpath::empty(Vec::new(), 0))[..4], b"\x89PNG");
    }

    #[test]
    fn a_title_cant_break_the_xml() {
        let files = zip::read_stored(&package("G28\n", "Tom & Jerry's <vase>\"", P1P, &info()));
        let model = files
            .iter()
            .find(|(n, _)| n == "3D/3dmodel.model")
            .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();
        assert!(model.contains("Tom &amp; Jerry&apos;s &lt;vase&gt;&quot;"));
    }

    #[test]
    fn the_same_gcode_makes_the_same_file() {
        assert_eq!(
            package("G28\n", "a", P1P, &info()),
            package("G28\n", "a", P1P, &info())
        );
    }
}
