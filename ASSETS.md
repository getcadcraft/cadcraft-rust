# Assets

Every file under `assets/` has a row here (author, source, licence). `cargo xtask assets` fails otherwise.
Prefer art generated in code.

| File | Author | Source | Licence |
|---|---|---|---|
| assets/samples/base-plan.dwg | CadCraft | CadCraft's own public test fixture (getcadcraft.com `fixtures/dwg/base-plan.dwg`, also in the public app repos) | Apache-2.0 |
| assets/fonts/Inter-Regular.ttf | The Inter Project Authors (rsms) | https://github.com/rsms/inter v4.1 release | OFL-1.1 (assets/fonts/Inter-OFL.txt) |
| assets/fonts/Inter-OFL.txt | The Inter Project Authors | Inter v4.1 release | OFL-1.1 text |
| assets/fonts/Archivo-Variable.ttf | The Archivo Project Authors (Omnibus-Type) | https://github.com/Omnibus-Type/Archivo `fonts/variable/Archivo[wdth,wght].ttf` at 211127690e8f (sha256 664bbeb1…ec556d); CadCraft 0.7's UI face | OFL-1.1 (assets/fonts/Archivo-OFL.txt) |
| assets/fonts/Archivo-OFL.txt | The Archivo Project Authors | Archivo repository OFL.txt at 211127690e8f | OFL-1.1 text |
| assets/fonts/JetBrainsMono-Regular.ttf | JetBrains | https://github.com/JetBrains/JetBrainsMono v2.304 release | OFL-1.1 (assets/fonts/JetBrainsMono-OFL.txt) |
| assets/fonts/JetBrainsMono-OFL.txt | JetBrains | JetBrains Mono v2.304 release | OFL-1.1 text |
| assets/samples/kitchen-equipment.dwg | CadCraft | CadCraft's own public test fixture (getcadcraft.com `fixtures/dwg/kitchen-equipment.dwg`, also in the public app repos; links base-plan.dwg) | Apache-2.0 |
| assets/samples/bimcraft-house.ifc | CadCraft | CadCraft's own public showcase model (getcadcraft.com `fixtures/showcase/bimcraft-house.ifc`), the 3D IFC sample | Apache-2.0 |
| assets/samples/civilcraft-sample-site.csv | CadCraft | CivilCraft 0.5's own sample site (`public_html/assets/apps/civilcraft/dev/sample-site.csv`, frozen at 594ab3e: 276 synthetic survey points at state-plane coordinates), unchanged | Apache-2.0 |
| assets/samples/partcraft-bracket.pcscript | CadCraft | The PartCraft sample part, written for the Rust test version in PartCraft's own script form (.pcscript 1): a bracket with parameters, a fillet, chamfers, a bolt-hole pattern and a slot | Apache-2.0 |
| apps/cadcraft-web/favicon.svg | CadCraft | drawn for this repo (a pick box on the brand blue) | Apache-2.0 |
| assets/lang/bimcraft/en.json | CadCraft | BimCraft 0.5's own language catalog (`public_html/assets/apps/bimcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/bimcraft/es-MX.json | CadCraft | BimCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/cadcraft/en.json | CadCraft | CadCraft 0.5's own language catalog (`public_html/assets/apps/cadcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/cadcraft/es-MX.json | CadCraft | CadCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/cadcraft/0.12.1/en.json | CadCraft | the `layerstate.*` strings of CadCraft 0.12.1's English catalog (`app/lang/en.json` at `cadcraft-v0.12.1`), laid over the frozen 0.5 catalog at run time | Apache-2.0 |
| assets/lang/cadcraft/ws/en.json | CadCraft | the `ws.*` strings (the interface styles' words: options bar, palettes, view bar) of the CadCraft app's English catalog (`app/lang/en.json` at 1f6e958), laid over the frozen 0.5 catalog at run time | Apache-2.0 |
| assets/workspaces/pro-cad1.ccworkspace.json | CadCraft | the web shell's PRO-cad1 Ribbon interface style (`public_html/assets/workspaces/pro-cad1.ccworkspace.json` at 58dd631), unchanged | Apache-2.0 |
| assets/lang/modelcraft/en.json | CadCraft | ModelCraft 0.5's own language catalog (`public_html/assets/apps/modelcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/modelcraft/es-MX.json | CadCraft | ModelCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/takeoffcraft/en.json | CadCraft | TakeoffCraft 0.5's own language catalog (`public_html/assets/apps/takeoffcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/takeoffcraft/es-MX.json | CadCraft | TakeoffCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/civilcraft/en.json | CadCraft | CivilCraft 0.5's own language catalog (`public_html/assets/apps/civilcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/civilcraft/es-MX.json | CadCraft | CivilCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/markupcraft/en.json | CadCraft | MarkupCraft 0.5's own language catalog (`public_html/assets/apps/markupcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/markupcraft/es-MX.json | CadCraft | MarkupCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/shell/en.json | CadCraft | the 0.5 app shell's language catalog (`public_html/assets/lang/shell/en.json`, frozen at 594ab3e: Settings, Help, Recent files), unchanged | Apache-2.0 |
| assets/lang/shell/es-MX.json | CadCraft | the 0.5 app shell's language catalog (`…/lang/shell/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |

Test data and fuzz seeds (outside `assets/`, listed for the record):

| File | Author | Source | Licence |
|---|---|---|---|
| crates/ui-egui/help/<app>/*.md, crates/ui-egui/help/common/*.md | CadCraft | the 0.5 Markdown help of the eight apps (`public_html/assets/apps/<app>/dev/help/*.md`) and the basics every app shares (`public_html/assets/help/common/*.md`), frozen at 594ab3e, unchanged; compiled into the help panel (help_files.rs) | Apache-2.0 |
| crates/io-cad/tests/data/base-plan.dxf | CadCraft | CadCraft's own public test fixture (getcadcraft.com `fixtures/dwg/base-plan.dxf`); also the `cad_dxf_read` fuzz seed `fuzz/seeds/cad_dxf_read/base-plan.dxf` | Apache-2.0 |
| crates/io-cad/tests/data/save-fixture.json | CadCraft | generated from the synthetic drawing in CadCraft's `tools/cadcraft-test/dwg-save-check.mjs` (no client data) | Apache-2.0 |
| fuzz/seeds/cad_dxf_read/save-fixture-2000.dxf | CadCraft | that fixture saved as DXF 2000 by cc-io-cad | Apache-2.0 |
| fuzz/seeds/dwg_roundtrip/sink-AC10{15,21,32}.dwg | CadCraft | written by cc-io-dwg's writer from public fixture content | Apache-2.0 |
| fuzz/seeds/cad_raster/{png4x4,png3x2}.png, jpeg-header.jpg | CadCraft | 4 × 4 and 3 × 2 RGBA PNGs and a 23-byte JPEG frame header, generated in code for the picture decoder | Apache-2.0 |
| assets/data/civilcraft/crs-db.json | CadCraft | CivilCraft 0.5's coordinate system catalog (`civilcraft/dev/crs-db.json`, frozen at 594ab3e), unchanged; generated by CadCraft's make-crs-db.py from the EPSG registry through PROJ 9.5.1 — EPSG Geodetic Parameter Dataset terms of use (free to use and redistribute, attribution to the IOGP EPSG dataset) | Apache-2.0 (our file) / EPSG terms (its data) |
| assets/data/civilcraft/crs-wkt.json | CadCraft | CivilCraft 0.5's ESRI WKT per EPSG code for .prj files (`civilcraft/dev/crs-wkt.json`, frozen at 594ab3e), unchanged; generated from the EPSG registry through PROJ 9.5.1 — EPSG Geodetic Parameter Dataset terms of use | Apache-2.0 (our file) / EPSG terms (its data) |
| assets/lang/studio/en.json | CadCraft | CadCraft Studio 0.5's hub language catalog (`studio` repo `hub/lang/en.json` at 57640c4), unchanged | Apache-2.0 |
| assets/lang/studio/es-MX.json | CadCraft | CadCraft Studio 0.5's hub language catalog (`hub/lang/es-MX.json` at 57640c4; ships as draft), unchanged | Apache-2.0 |
| assets/lang/catalog/en.json | CadCraft | The site catalog's app words (`public_html/assets/lang/catalog/en.json`, frozen at 594ab3e: role, tagline, short), unchanged | Apache-2.0 |
| assets/lang/catalog/es-MX.json | CadCraft | The site catalog's app words (`…/catalog/es-MX.json`, frozen at 594ab3e; draft), unchanged | Apache-2.0 |
| assets/lang/shell/en.json | CadCraft | The 0.5 shell's language catalog (`public_html/assets/lang/shell/en.json`, frozen at 594ab3e: the recovery dialog's words), unchanged | Apache-2.0 |
| assets/lang/shell/es-MX.json | CadCraft | The 0.5 shell's language catalog (`…/shell/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |

Test fixtures outside `assets/` that came from CadCraft's own repositories:

| File | Author | Source | Licence |
|---|---|---|---|
| crates/live/tests/vectors.json | CadCraft | Studio Live's shared test vectors, getcadcraft.com `tools/live-test/vectors.json` (protocol 1, frozen at 594ab3e; 40 KB), unchanged; `the_copy_is_the_sites` checks it against the site's file when present | Apache-2.0 |
