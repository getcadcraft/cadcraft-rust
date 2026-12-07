//! `dxfver.js`: what differs between the DXF versions CadCraft saves — 2000, 2004, 2007, 2010, 2013, 2018.
//! Written from the public DXF reference (header variables with the release that added them, the code page rule).
//!
//! What really differs (the DXF reference, "HEADER section group codes", "Group codes in numerical order"):
//!   2000 (AC1015)  one code page for the text of the file: `$DWGCODEPAGE`, anything outside it as `\U+XXXX`.
//!   2004 (AC1018)  true colour (420) and transparency (440) in objects; gradient hatches (450-470); `$LASTSAVEDBY`,
//!                  `$SORTENTS`, `$HIDETEXT`, `$XCLIPFRAME`, `$HALOGAP`, `$OBSCOLOR`, `$OBSLTYPE`, `$INTERSECTION*`,
//!                  `$DIMASSOC`, `$PROJECTNAME`, `$INDEXCTL`.
//!   2007 (AC1021)  UTF-8 text (no `\U+` escapes: the bytes are UTF-8 whatever `$DWGCODEPAGE` says); block records carry
//!                  280/281; the 3D / camera / loft / lighting variables; DIMSTYLE gains DIMTFILL and DIMFXL families.
//!   2010 (AC1024)  `$DIMTXTDIRECTION`.
//!   2013 (AC1027)  `$REQUIREDVERSIONS`.
//!   2018 (AC1032)  no new variables in the header; the file is the same as 2013 in everything this program writes.

/// One row of the version table (`DXF_VERSIONS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DxfVersion {
    /// the Save as version id: `"2018"`
    pub key: &'static str,
    /// the `$ACADVER` tag: `"AC1032"`
    pub ac: &'static str,
    /// the numeric tag without the `AC`: 1032
    pub num: u32,
    /// 2007 and later: the text of the file is UTF-8
    pub utf8: bool,
    /// 2004 and later: gradient hatches
    pub gradient: bool,
    /// 2007 and later: BLOCK_RECORD carries 280/281
    pub block_flags: bool,
}

/// [`DXF_VERSIONS`], newest first.
pub const DXF_VERSIONS: [DxfVersion; 6] = [
    DxfVersion { key: "2018", ac: "AC1032", num: 1032, utf8: true, gradient: true, block_flags: true },
    DxfVersion { key: "2013", ac: "AC1027", num: 1027, utf8: true, gradient: true, block_flags: true },
    DxfVersion { key: "2010", ac: "AC1024", num: 1024, utf8: true, gradient: true, block_flags: true },
    DxfVersion { key: "2007", ac: "AC1021", num: 1021, utf8: true, gradient: true, block_flags: true },
    DxfVersion { key: "2004", ac: "AC1018", num: 1018, utf8: false, gradient: true, block_flags: false },
    DxfVersion { key: "2000", ac: "AC1015", num: 1015, utf8: false, gradient: false, block_flags: false },
];

/// `dxfVersion(v)`: `'2018' | 'AC1032' | 'R2018' | 'dxf2018'` → the row, else `None`.
pub fn dxf_version(v: &str) -> Option<DxfVersion> {
    let s = v.trim().to_uppercase();
    let s = s.strip_prefix("DXF").unwrap_or(&s);
    let s = s.strip_prefix('R').unwrap_or(s);
    let s = s.strip_suffix('B').unwrap_or(s);
    DXF_VERSIONS.iter().copied().find(|x| x.key == s || x.ac == s)
}

/// The Save as id: `dxf2013`, and `dxf2013b` for binary.
pub fn dxf_format_key(version: &str, binary: bool) -> String {
    let key = dxf_version(version).map_or("2000", |v| v.key);
    format!("dxf{key}{}", if binary { "b" } else { "" })
}

/// `parseDxfFormat(id)`: `'dxf2013b'` → `("2013", true)`; none → `None`.
pub fn parse_dxf_format(id: &str) -> Option<(&'static str, bool)> {
    let rest = id.strip_prefix("dxf")?;
    let (version, binary) = match rest.strip_suffix('b') {
        Some(v) => (v, true),
        None => (rest, false),
    };
    let row = DXF_VERSIONS.iter().find(|x| x.key == version)?;
    Some((row.key, binary))
}

/// `[name, [[code, value]…]]`: the value a program gives a header variable when nothing was set; all of them exist in
/// every version from `min` on. Values that name an object by handle and the ones that say where on Earth are left out.
type Var = (u32, &'static str, &'static [(i32, &'static str)], Option<&'static [(i32, &'static str)]>);

const VARS: &[Var] = &[
    (1015, "$ACADMAINTVER", &[(70, "4")], None),
    (1015, "$CELTSCALE", &[(40, "1.0")], None),
    (1015, "$DISPSILH", &[(70, "0")], None),
    (1015, "$TREEDEPTH", &[(70, "3020")], None),
    (1015, "$PROXYGRAPHICS", &[(70, "1")], None),
    (1015, "$CELWEIGHT", &[(370, "-1")], None),
    (1015, "$ENDCAPS", &[(280, "0")], None),
    (1015, "$JOINSTYLE", &[(280, "0")], None),
    (1015, "$LWDISPLAY", &[(290, "0")], None),
    (1015, "$HYPERLINKBASE", &[(1, "")], None),
    (1015, "$STYLESHEET", &[(1, "")], None),
    (1015, "$XEDIT", &[(290, "1")], None),
    (1015, "$CEPSNTYPE", &[(380, "0")], None),
    (1015, "$PSTYLEMODE", &[(290, "1")], None),
    (1015, "$FINGERPRINTGUID", &[(2, "{00000000-0000-0000-0000-000000000000}")], None),
    (1015, "$VERSIONGUID", &[(2, "{00000000-0000-0000-0000-000000000000}")], None),
    (1015, "$EXTNAMES", &[(290, "1")], None),
    (1015, "$PSVPSCALE", &[(40, "0.0")], None),
    (1015, "$OLESTARTUP", &[(290, "0")], None),
    (1018, "$LASTSAVEDBY", &[(1, "CadCraft")], None),
    (1018, "$SORTENTS", &[(280, "127")], None),
    (1018, "$INDEXCTL", &[(280, "0")], None),
    (1018, "$HIDETEXT", &[(280, "1")], None),
    // a true/false group (290) until 2007, a 0-2 group (280) from 2010: the binary form stores them differently, and the
    // ODA File Converter refuses a file with the wrong one
    (1018, "$XCLIPFRAME", &[(290, "1")], Some(&[(280, "1")])),
    (1018, "$HALOGAP", &[(280, "0")], None),
    (1018, "$OBSCOLOR", &[(70, "257")], None),
    (1018, "$OBSLTYPE", &[(280, "0")], None),
    (1018, "$INTERSECTIONDISPLAY", &[(280, "0")], None),
    (1018, "$INTERSECTIONCOLOR", &[(70, "257")], None),
    (1018, "$DIMASSOC", &[(280, "2")], None),
    (1018, "$PROJECTNAME", &[(1, "")], None),
    (1021, "$CAMERADISPLAY", &[(290, "0")], None),
    (1021, "$LENSLENGTH", &[(40, "50.0")], None),
    (1021, "$CAMERAHEIGHT", &[(40, "0.0")], None),
    (1021, "$STEPSPERSEC", &[(40, "24.0")], None),
    (1021, "$STEPSIZE", &[(40, "100.0")], None),
    (1021, "$3DDWFPREC", &[(40, "2.0")], None),
    (1021, "$PSOLWIDTH", &[(40, "0.005")], None),
    (1021, "$PSOLHEIGHT", &[(40, "0.08")], None),
    (1021, "$LOFTANG1", &[(40, "1.570796326795")], None),
    (1021, "$LOFTANG2", &[(40, "1.570796326795")], None),
    (1021, "$LOFTMAG1", &[(40, "0.0")], None),
    (1021, "$LOFTMAG2", &[(40, "0.0")], None),
    (1021, "$LOFTPARAM", &[(70, "7")], None),
    (1021, "$LOFTNORMALS", &[(280, "1")], None),
    (1021, "$LIGHTGLYPHDISPLAY", &[(280, "1")], None),
    (1021, "$TILEMODELIGHTSYNCH", &[(280, "1")], None),
    (1021, "$SOLIDHIST", &[(280, "0")], None),
    (1021, "$SHOWHIST", &[(280, "1")], None),
    (1021, "$DWFFRAME", &[(280, "2")], None),
    (1021, "$DGNFRAME", &[(280, "2")], None),
    (1021, "$REALWORLDSCALE", &[(290, "1")], None),
    (1021, "$INTERFERECOLOR", &[(62, "256")], None),
    (1021, "$CSHADOW", &[(280, "0")], None),
    (1021, "$SHADOWPLANELOCATION", &[(40, "0.0")], None),
    (1024, "$DIMTXTDIRECTION", &[(70, "0")], None),
    (1027, "$REQUIREDVERSIONS", &[(160, "0")], None),
];

/// Variables that exist from 2007 on and are not in [`VARS`] (they name objects or places): a file saved in an older
/// version must not carry them over.
const MIN_1021: [&str; 14] = [
    "$CMATERIAL",
    "$INTERFEREOBJVS",
    "$INTERFEREVPVS",
    "$LATITUDE",
    "$LONGITUDE",
    "$NORTHDIRECTION",
    "$TIMEZONE",
    "$DIMFXL",
    "$DIMFXLON",
    "$DIMJOGANG",
    "$DIMTFILL",
    "$DIMTFILLCLR",
    "$DIMARCSYM",
    "$DIMLTYPE",
];
const MIN_1021_REST: [&str; 2] = ["$DIMLTEX1", "$DIMLTEX2"];

/// Variables that exist in R12 files only.
const R12_ONLY: [&str; 6] = ["$DRAGMODE", "$OSMODE", "$COORDS", "$ATTDIA", "$ATTREQ", "$HANDLING"];

/// `headerMinVersion(name)`: the first AC10nn a header variable exists in (1018 for `$SORTENTS`), or 0 (always there).
pub fn header_min_version(name: &str) -> u32 {
    let n = name.to_uppercase();
    if R12_ONLY.contains(&n.as_str()) {
        return 99999;
    }
    if let Some(v) = VARS.iter().find(|v| v.1 == n) {
        return v.0;
    }
    if MIN_1021.contains(&n.as_str()) || MIN_1021_REST.contains(&n.as_str()) {
        return 1021;
    }
    0
}

/// `versionHeader(w, V, skip)`: the header variables this version has beyond what the 2000 writer writes itself (2000
/// stays as it was). `skip` holds the names already written.
pub fn version_header(v: DxfVersion, skip: &dyn Fn(&str) -> bool, mut w: impl FnMut(i32, &str)) {
    if v.num <= 1015 {
        return;
    }
    for (min, name, groups, from2010) in VARS {
        if *min > v.num || skip(name) {
            continue;
        }
        w(9, name);
        let use2010 = from2010.is_some() && v.num >= 1024;
        let list = if use2010 { from2010.unwrap_or(&[]) } else { *groups };
        for (c, x) in list {
            w(*c, x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_ids() {
        assert_eq!(dxf_version("2018").map(|v| v.ac), Some("AC1032"));
        assert_eq!(dxf_version("AC1018").map(|v| v.key), Some("2004"));
        assert_eq!(dxf_version("R2007").map(|v| v.num), Some(1021));
        assert_eq!(dxf_version("dxf2010").map(|v| v.key), Some("2010"));
        assert_eq!(dxf_version("dxf2013b").map(|v| v.key), Some("2013"));
        assert_eq!(dxf_version("nonsense"), None);
        assert_eq!(dxf_format_key("2013", true), "dxf2013b");
        assert_eq!(dxf_format_key("ac1021", false), "dxf2007");
        assert_eq!(dxf_format_key("2000", false), "dxf2000");
        assert_eq!(parse_dxf_format("dxf2018b"), Some(("2018", true)));
        assert_eq!(parse_dxf_format("dxf12"), None);
        assert_eq!(parse_dxf_format("nope"), None);
    }

    #[test]
    fn header_minimums() {
        assert_eq!(header_min_version("$SORTENTS"), 1018);
        assert_eq!(header_min_version("$DIMTXTDIRECTION"), 1024);
        assert_eq!(header_min_version("$REQUIREDVERSIONS"), 1027);
        assert_eq!(header_min_version("$ACADVER"), 0);
        assert_eq!(header_min_version("$CMATERIAL"), 1021);
        assert_eq!(header_min_version("$DIMLTEX2"), 1021);
        assert_eq!(header_min_version("$OSMODE"), 99999);
    }

    #[test]
    fn header_by_version() {
        // the counts the reference's own versionHeader produces (checked against dxfver.js at tag cadcraft-v0.12.1)
        for (i, want) in [(4, 62), (3, 110), (2, 112), (1, 114), (0, 114)] {
            let mut n = 0usize;
            version_header(DXF_VERSIONS[i], &|_| false, |_, _| n = n.saturating_add(1));
            assert_eq!(n, want, "{} has {want} header groups", DXF_VERSIONS[i].key);
        }
        let mut got: Vec<(i32, String)> = Vec::new();
        version_header(DXF_VERSIONS[5], &|_| false, |c, v| got.push((c, v.to_string())));
        assert!(got.is_empty(), "2000 writes no extra variables");
        got.clear();
        // 2004: the 1015 and 1018 families, XCLIPFRAME as a 290 group
        version_header(DXF_VERSIONS[4], &|_| false, |c, v| got.push((c, v.to_string())));
        assert!(got.iter().any(|(c, v)| *c == 9 && v == "$LASTSAVEDBY"));
        assert!(got.iter().any(|(c, v)| *c == 9 && v == "$SORTENTS"));
        assert!(!got.iter().any(|(c, v)| *c == 9 && v == "$CAMERADISPLAY"));
        let i = got.iter().position(|(_, v)| v == "$XCLIPFRAME").unwrap_or(usize::MAX);
        assert_eq!(got.get(i.saturating_add(1)), Some(&(290, "1".to_string())));
        // 2010: XCLIPFRAME is a 280 group
        got.clear();
        version_header(DXF_VERSIONS[2], &|_| false, |c, v| got.push((c, v.to_string())));
        let i = got.iter().position(|(_, v)| v == "$XCLIPFRAME").unwrap_or(usize::MAX);
        assert_eq!(got.get(i.saturating_add(1)), Some(&(280, "1".to_string())));
        assert!(got.iter().any(|(c, v)| *c == 9 && v == "$DIMTXTDIRECTION"));
        assert!(!got.iter().any(|(c, v)| *c == 9 && v == "$REQUIREDVERSIONS"));
        // 2013 and 2018: $REQUIREDVERSIONS
        got.clear();
        version_header(DXF_VERSIONS[0], &|_| false, |c, v| got.push((c, v.to_string())));
        assert!(got.iter().any(|(c, v)| *c == 9 && v == "$REQUIREDVERSIONS"));
        assert_eq!(got.last(), Some(&(160, "0".to_string())));
    }
}
