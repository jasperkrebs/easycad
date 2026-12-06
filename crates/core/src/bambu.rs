//! Bambu Lab's sliced project file (`.gcode.3mf`): the G-code as one plate, packaged as Bambu
//! Studio packages it, so Bambu Connect (and Bambu Studio) take it and send it to the printer.
//! Since Bambu's authorization firmware (2025) a plain `.gcode` can't be sent from either.
//!
//! The package is a 3MF (a ZIP): the G-code at `Metadata/plate_1.gcode` and its MD5 (upper-case
//! hex, Studio's), the plate's settings (`model_settings.config`), what the slicer would report
//! (`slice_info.config`: printer, nozzle, time, weight, the filament used), and an empty model
//! (there's nothing to slice). The G-code is EasyCAD's, byte for byte.

use crate::toolpath::ToolpathStats;
use crate::zip;

/// The printer a package is for: Bambu's model id and nozzle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Printer {
    /// Bambu's printer model id (P1P: `C11`).
    pub model_id: &'static str,
    /// Nozzle diameter, mm.
    pub nozzle: f64,
}

/// The Bambu P1P with its standard 0.4 mm nozzle (EasyCAD's filament printer).
pub const P1P: Printer = Printer {
    model_id: "C11",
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
        }
    }
}

/// The `.gcode.3mf` for G-code `gcode` (one plate), `title` the project.
pub fn package(gcode: &str, title: &str, printer: Printer, info: &Info) -> Vec<u8> {
    let md5 = hex_upper(&md5(gcode.as_bytes()));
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
    let model = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021">
 <metadata name="Application">EasyCAD</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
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
    <metadata key="gcode_file" value="Metadata/plate_1.gcode"/>
  </plate>
</config>
"#;
    let n = |v: f64, d: usize| format!("{v:.d$}");
    let slice_info = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <header>
    <header_item key="X-BBL-Client-Type" value="slicer"/>
    <header_item key="X-BBL-Client-Version" value="01.10.02.64"/>
  </header>
  <plate>
    <metadata key="index" value="1"/>
    <metadata key="printer_model_id" value="{model}"/>
    <metadata key="nozzle_diameters" value="{nozzle}"/>
    <metadata key="timelapse_type" value="0"/>
    <metadata key="prediction" value="{seconds}"/>
    <metadata key="weight" value="{grams}"/>
    <metadata key="outside" value="false"/>
    <metadata key="support_used" value="false"/>
    <metadata key="label_object_enabled" value="false"/>
    <filament id="1" tray_info_idx="GFL99" type="{material}" color="#FFFFFF" used_m="{metres}" used_g="{grams}"/>
  </plate>
</config>
"##,
        model = xml(printer.model_id),
        nozzle = n(printer.nozzle, 1),
        seconds = info.seconds.round().max(0.0) as u64,
        grams = n(info.grams, 2),
        metres = n(info.metres, 2),
        material = xml(&info.material),
    );
    zip::stored(&[
        ("[Content_Types].xml".into(), content_types.as_bytes()),
        ("_rels/.rels".into(), rels.as_bytes()),
        ("3D/3dmodel.model".into(), model.as_bytes()),
        (
            "Metadata/model_settings.config".into(),
            model_settings.as_bytes(),
        ),
        ("Metadata/slice_info.config".into(), slice_info.as_bytes()),
        ("Metadata/plate_1.gcode".into(), gcode.as_bytes()),
        ("Metadata/plate_1.gcode.md5".into(), md5.as_bytes()),
    ])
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
