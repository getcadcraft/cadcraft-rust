//! Pack round 2 (`etransmit.js`): a drawing with a picture and an xref packs, unpacks and opens with the same
//! references; a missing file is reported, not dropped; a zip-slip or size-bomb archive is refused.

use std::collections::BTreeMap;

use cc_io_cad::etransmit::{Folder, MapFolder, PackOpts, pack_drawing, scan_dxf_text, scan_links};
use cc_io_cad::zip;

const ROOT: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nSTYLE\n70\n1\n0\nSTYLE\n2\nStandard\n3\narial.ttf\n4\nbig.shx\n0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nSite\n70\n4\n1\n..\\XRefs\\Site.dxf\n10\n0\n20\n0\n30\n0\n0\nENDBLK\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n10\n0\nENDSEC\n\
0\nSECTION\n2\nOBJECTS\n0\nIMAGEDEF\n5\n100\n100\nAcDbRasterImageDef\n1\nImages/photo.png\n0\nENDSEC\n0\nEOF\n";

const CHILD: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n5\n21\n5\n0\nENDSEC\n0\nEOF\n";

fn folder() -> MapFolder {
    let mut files = BTreeMap::new();
    files.insert("Plan.dxf".to_string(), ROOT.as_bytes().to_vec());
    files.insert("XRefs/Site.dxf".to_string(), CHILD.as_bytes().to_vec());
    files.insert("Images/photo.png".to_string(), vec![137, 80, 78, 71, 1, 2, 3]);
    files.insert("Fonts/arial.ttf".to_string(), vec![0, 1, 0, 0, 0x4d, 0x53]);
    MapFolder { files }
}

fn opts<'a>(name: &'a str, bytes: &'a [u8], f: &'a dyn Folder) -> PackOpts<'a> {
    let mut o = PackOpts::new(name, bytes, "2026-12-05");
    o.root_path = Some("Plan.dxf");
    o.folder = Some(f);
    o
}

#[test]
fn a_drawing_with_a_picture_and_an_xref_packs_unpacks_and_opens_with_the_same_references() {
    let f = folder();
    let p = pack_drawing(&opts("Plan.dxf", ROOT.as_bytes(), &f)).expect("pack");
    let names: Vec<&str> = p.files.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(names, ["Plan.dxf", "Fonts/arial.ttf", "Images/photo.png", "XRefs/Site.dxf"]);
    assert_eq!(p.report_name, "Plan pack report.txt");
    assert_eq!(p.rewritten, ["Plan.dxf"]);
    assert!(p.missing.iter().any(|m| m.ref_ == "big.shx" && m.soft), "the bare font is reported as a soft miss");
    assert!(p.report.contains("Not found") || p.report.contains("fonts"), "{}", p.report);
    assert!(p.report.contains("Every file the drawings name was found") || p.report.contains("Not found"));

    let entries = zip::unzip(&p.bytes).expect("unzip");
    let by_name: BTreeMap<&str, &[u8]> = entries.iter().map(|e| (e.name.as_str(), e.data.as_slice())).collect();
    for n in ["Plan.dxf", "XRefs/Site.dxf", "Images/photo.png", "Fonts/arial.ttf", "Plan pack report.txt"] {
        assert!(by_name.contains_key(n), "the zip lacks {n}");
    }
    let root = String::from_utf8(by_name.get("Plan.dxf").expect("root").to_vec()).expect("utf8");
    let links: Vec<(String, String)> = scan_dxf_text(&root).into_iter().map(|l| (l.type_, l.ref_)).collect();
    assert_eq!(
        links,
        vec![
            ("font".to_string(), "arial.ttf".to_string()),
            ("font".to_string(), "big.shx".to_string()),
            ("xref".to_string(), ".\\XRefs\\Site.dxf".to_string()),
            ("image".to_string(), "Images/photo.png".to_string()),
        ]
    );
    // the packed drawing opens (the reader keeps the IMAGEDEF it does not model)
    let doc = cc_io_cad::import_bytes("Plan.dxf", by_name.get("Plan.dxf").copied().unwrap_or_default()).expect("open");
    assert_eq!(doc["blocks"][0]["name"], "Site");
    let site = cc_io_cad::import_bytes("Site.dxf", by_name.get("XRefs/Site.dxf").copied().unwrap_or_default()).expect("open xref");
    assert_eq!(site["entities"][0]["type"], "line");
    // the original on disk is untouched
    let original = String::from_utf8(f.files.get("Plan.dxf").cloned().unwrap_or_default()).expect("utf8");
    assert!(original.contains("..\\XRefs\\Site.dxf"));
}

#[test]
fn a_missing_file_is_reported_not_silently_dropped() {
    let mut files = BTreeMap::new();
    files.insert("Plan.dxf".to_string(), ROOT.as_bytes().to_vec());
    files.insert("Images/photo.png".to_string(), vec![1, 2, 3]);
    let f = MapFolder { files };
    let p = pack_drawing(&opts("Plan.dxf", ROOT.as_bytes(), &f)).expect("pack");
    let hard: Vec<&str> = p.missing.iter().filter(|m| !m.soft).map(|m| m.ref_.as_str()).collect();
    assert_eq!(hard, ["..\\XRefs\\Site.dxf"], "the missing linked drawing is named");
    assert!(p.report.contains("Not found, not in this zip"), "{}", p.report);
    assert!(p.report.contains("..\\XRefs\\Site.dxf"), "{}", p.report);
    assert!(!p.files.iter().any(|x| x.path.contains("Site")), "nothing invents the missing drawing");

    // a picked file fills the hole; it is packed under the folder of its kind
    let mut o = opts("Plan.dxf", ROOT.as_bytes(), &f);
    o.extra.insert("site.dxf".into(), CHILD.as_bytes().to_vec());
    let p2 = pack_drawing(&o).expect("pack with a picked file");
    assert!(p2.files.iter().any(|x| x.path == "XRefs/Site.dxf"), "{:?}", p2.files);
    assert!(p2.report.contains("picked by hand"), "{}", p2.report);
    let root = zip::unzip(&p2.bytes).expect("unzip");
    let root = root.iter().find(|e| e.name == "Plan.dxf").expect("root");
    assert!(String::from_utf8_lossy(&root.data).contains(".\\XRefs\\Site.dxf"));
}

#[test]
fn a_zip_slip_or_a_size_bomb_input_is_refused() {
    // the writer refuses a name that is a path before it writes anything
    assert!(zip::zip(&[("../escape.dwg".to_string(), vec![1])], zip::DosDate::EPOCH).is_err());
    assert!(zip::check_name("C:/Windows/evil.dwg").is_err());
    assert!(zip::check_name("a\\b.dwg").is_err());

    // a stored entry claiming 300 MB is refused from its directory
    let mut z = zip::zip(&[("ok.txt".to_string(), b"hello".to_vec())], zip::DosDate::EPOCH).expect("zip");
    let eocd = z.len().saturating_sub(22);
    let cd = u32::from_le_bytes([z[eocd + 16], z[eocd + 17], z[eocd + 18], z[eocd + 19]]) as usize;
    for at in [18usize, cd + 24] {
        z[at..at + 4].copy_from_slice(&(300u32 * 1024 * 1024).to_le_bytes());
    }
    assert!(zip::unzip(&z).is_err());
}

#[test]
fn the_pack_never_uses_a_backslash_name_inside_the_zip() {
    let f = folder();
    let p = pack_drawing(&opts("Plan.dxf", ROOT.as_bytes(), &f)).expect("pack");
    for e in zip::unzip(&p.bytes).expect("unzip") {
        assert!(!e.name.contains('\\'), "{}", e.name);
        assert!(!e.name.starts_with('/'), "{}", e.name);
    }
}

#[test]
fn a_drawing_whose_paths_already_fit_is_copied_byte_for_byte() {
    let mut files = BTreeMap::new();
    files.insert("Plan.dxf".to_string(), ROOT.as_bytes().to_vec());
    files.insert("XRefs/Site.dxf".to_string(), CHILD.as_bytes().to_vec());
    files.insert("Images/photo.png".to_string(), vec![1]);
    files.insert("Fonts/arial.ttf".to_string(), vec![2]);
    let f = MapFolder { files };
    let p = pack_drawing(&opts("Plan.dxf", ROOT.as_bytes(), &f)).expect("pack");
    // the ref "..\XRefs\Site.dxf" does not fit where the file sits, so it is rewritten; a second pack of the output
    // with the same tree does not move it again
    let entries = zip::unzip(&p.bytes).expect("unzip");
    let root = entries.iter().find(|e| e.name == "Plan.dxf").expect("root").data.clone();
    let mut files2 = BTreeMap::new();
    files2.insert("Plan.dxf".to_string(), root.clone());
    files2.insert("XRefs/Site.dxf".to_string(), CHILD.as_bytes().to_vec());
    files2.insert("Images/photo.png".to_string(), vec![1]);
    files2.insert("Fonts/arial.ttf".to_string(), vec![2]);
    let f2 = MapFolder { files: files2 };
    let p2 = pack_drawing(&opts("Plan.dxf", &root, &f2)).expect("pack again");
    assert!(p2.rewritten.is_empty(), "{:?}", p2.rewritten);
    let root2 = zip::unzip(&p2.bytes).expect("unzip").into_iter().find(|e| e.name == "Plan.dxf").expect("root2");
    assert_eq!(root, root2.data);
}

#[test]
fn a_scan_reports_the_format_of_a_dxf() {
    match scan_links(ROOT.as_bytes(), "Plan.dxf").expect("scan") {
        cc_io_cad::etransmit::Scan::Dxf { binary, links, .. } => {
            assert!(!binary);
            assert_eq!(links.len(), 4);
        }
        cc_io_cad::etransmit::Scan::Dwg { .. } => panic!("a DXF was read as a DWG"),
    }
}
