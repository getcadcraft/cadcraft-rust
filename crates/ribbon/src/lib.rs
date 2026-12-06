//! CadCraft L0: the command data the two frontends share — CadCraft's `COMMANDS` (input-cadcraft.js, ids never
//! renamed) and the classic toolbar's groups (`ui.inc`'s toolbar, moves and More menus), plus the three input styles'
//! tabs and menus (`STYLES`), with no toolkit attached.
//!
//! The desktop window (`cc-ui-egui::ribbon`) draws these and the SerenityOS window (`cc-serenity-gui` +
//! `apps/cadcraft-serenity`) builds its classic toolbar rows and text menu bar from the same tables, so a command
//! cannot exist in one frontend and be missing from the other. Labels are keys: each frontend resolves them in its
//! own language catalog (`input.cmd.<id>`, `toolbar.group.<key>`, `input.m.<tab>`, `ui.*`).

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable,
    clippy::indexing_slicing
)]

/// One command of the registry.
#[derive(Clone, Copy, Debug)]
pub struct Cmd {
    pub id: &'static str,
    pub group: &'static str,
    /// the icon's name (0.5's Bootstrap icon name without `bi-`; drawn in code here, [`paint_icon`])
    pub icon: &'static str,
    /// what the app's button runs (see the module docs)
    pub cmd: &'static str,
    /// works on the Model tab and the sheets
    pub tab: bool,
    /// the 3D group's button (runs on the 3D tab)
    pub in3d: bool,
    /// the button exists only sometimes (the 3D group, Open in 3D)
    pub optional: bool,
    /// CadCraft's own keys
    pub keys: &'static [&'static str],
    /// a key that never moves (Delete, Esc)
    pub fixed: bool,
    /// only a key (no button)
    pub key_only: bool,
}

const fn c(id: &'static str, group: &'static str, icon: &'static str, cmd: &'static str) -> Cmd {
    Cmd { id, group, icon, cmd, tab: false, in3d: false, optional: false, keys: &[], fixed: false, key_only: false }
}
/// A command that also sits on the ribbon's tabs (named `tb`, not `t`: the § 7 key scan reads `t("…")` as a catalog call).
const fn tb(id: &'static str, group: &'static str, icon: &'static str, cmd: &'static str) -> Cmd {
    Cmd { tab: true, ..c(id, group, icon, cmd) }
}
const fn k(id: &'static str, group: &'static str, icon: &'static str, cmd: &'static str, keys: &'static [&'static str]) -> Cmd {
    Cmd { keys, ..c(id, group, icon, cmd) }
}
const fn d3(id: &'static str, icon: &'static str, cmd: &'static str) -> Cmd {
    Cmd { in3d: true, optional: true, ..c(id, "3d", icon, cmd) }
}

/// input-cadcraft.js `COMMANDS`, in its order.
pub const COMMANDS: &[Cmd] = &[
    c("file.new", "file", "file-earmark-plus", "NEW"),
    k("file.open", "file", "folder2-open", "OPEN", &["Ctrl+O"]),
    k("file.save", "file", "download", "SAVE", &["Ctrl+S"]),
    k("file.saveas", "file", "file-earmark-arrow-down", "SAVEAS", &["Ctrl+Shift+S"]),
    k("file.plot", "file", "printer", "PLOT", &["Ctrl+P"]),
    tb("draw.line", "draw", "slash-lg", "LINE"),
    tb("draw.pline", "draw", "vector-pen", "PLINE"),
    tb("draw.circle", "draw", "circle", "CIRCLE"),
    tb("draw.arc", "draw", "bezier2", "ARC"),
    tb("draw.rectang", "draw", "square", "RECTANG"),
    tb("draw.polygon", "draw", "hexagon", "POLYGON"),
    tb("draw.ellipse", "draw", "egg", "ELLIPSE"),
    tb("draw.text", "draw", "type", "TEXT"),
    tb("draw.mtext", "draw", "text-paragraph", "MTEXT"),
    tb("draw.hatch", "draw", "grid-3x3", "HATCH"),
    tb("draw.point", "draw", "dot", "POINT"),
    tb("draw.circle-ttr", "draw", "circle", "CIRCLE T"),
    tb("draw.circle-ttt", "draw", "circle", "CIRCLE TTT"),
    tb("draw.xline", "draw", "arrows", "XLINE"),
    tb("draw.ray", "draw", "arrow-up-right", "RAY"),
    tb("modify.move", "modify", "arrows-move", "MOVE"),
    tb("modify.copy", "modify", "copy", "COPY"),
    tb("modify.rotate", "modify", "arrow-repeat", "ROTATE"),
    tb("modify.scale", "modify", "arrows-angle-expand", "SCALE"),
    tb("modify.mirror", "modify", "symmetry-vertical", "MIRROR"),
    tb("modify.stretch", "modify", "arrows-expand-vertical", "STRETCH"),
    tb("modify.offset", "modify", "distribute-vertical", "OFFSET"),
    tb("modify.trim", "modify", "scissors", "TRIM"),
    tb("modify.extend", "modify", "arrow-up-right", "EXTEND"),
    tb("modify.fillet", "modify", "bezier", "FILLET"),
    tb("modify.chamfer", "modify", "triangle-half", "CHAMFER"),
    tb("modify.explode", "modify", "asterisk", "EXPLODE"),
    tb("modify.erase", "modify", "eraser", "ERASE"),
    tb("modify.array", "modify", "grid-3x2", "ARRAY"),
    tb("modify.join", "modify", "link", "JOIN"),
    tb("modify.matchprop", "modify", "brush", "MATCHPROP"),
    tb("modify.break", "modify", "scissors", "BREAK"),
    tb("modify.lengthen", "modify", "arrows", "LENGTHEN"),
    tb("annotate.dimlinear", "annotate", "arrow-left-right", "DIMLINEAR"),
    tb("annotate.dimaligned", "annotate", "arrows-angle-contract", "DIMALIGNED"),
    tb("annotate.dimangular", "annotate", "triangle", "DIMANGULAR"),
    tb("annotate.dimradius", "annotate", "record-circle", "DIMRADIUS"),
    tb("annotate.dimdiameter", "annotate", "slash-circle", "DIMDIAMETER"),
    tb("annotate.mleader", "annotate", "arrow-up-left", "MLEADER"),
    tb("annotate.dimcontinue", "annotate", "arrow-left-right", "DIMCONTINUE"),
    tb("annotate.dimbaseline", "annotate", "arrow-left-right", "DIMBASELINE"),
    tb("annotate.revcloud", "annotate", "cloud", "REVCLOUD"),
    tb("param.auto", "parametric", "magic", "AUTOCONSTRAIN"),
    tb("param.geom", "parametric", "bounding-box", "GEOMCONSTRAINT"),
    tb("param.dim", "parametric", "bounding-box-circles", "DIMCONSTRAINT"),
    tb("param.parameters", "parametric", "sliders", "PARAMETERS"),
    tb("param.horizontal", "parametric", "dash-lg", "GCHORIZONTAL"),
    tb("param.vertical", "parametric", "grip-vertical", "GCVERTICAL"),
    tb("param.parallel", "parametric", "pause", "GCPARALLEL"),
    tb("param.perpendicular", "parametric", "plus-lg", "GCPERPENDICULAR"),
    tb("param.coincident", "parametric", "record", "GCCOINCIDENT"),
    tb("param.tangent", "parametric", "circle", "GCTANGENT"),
    tb("param.equal", "parametric", "distribute-horizontal", "GCEQUAL"),
    tb("param.fix", "parametric", "lock", "GCFIX"),
    tb("param.collinear", "parametric", "three-dots", "GCCOLLINEAR"),
    tb("param.concentric", "parametric", "bullseye", "GCCONCENTRIC"),
    tb("param.symmetric", "parametric", "symmetry-vertical", "GCSYMMETRIC"),
    tb("param.dclinear", "parametric", "arrow-left-right", "DCLINEAR"),
    tb("param.dcaligned", "parametric", "arrows-angle-contract", "DCALIGNED"),
    tb("param.dcangular", "parametric", "triangle", "DCANGULAR"),
    tb("param.dcradius", "parametric", "record-circle", "DCRADIUS"),
    tb("param.dcdiameter", "parametric", "slash-circle", "DCDIAMETER"),
    tb("param.dcconvert", "parametric", "arrow-left-right", "DCCONVERT"),
    tb("param.delete", "parametric", "x-octagon", "DELCONSTRAINT"),
    tb("param.bars-show", "parametric", "eye", "CONSTRAINTBAR S"),
    tb("param.bars-hide", "parametric", "eye-slash", "CONSTRAINTBAR H"),
    tb("param.dcdisplay", "parametric", "eye", "DCDISPLAY"),
    tb("param.swbout", "parametric", "file-earmark-code", "SWBOUT"),
    tb("blocks.make", "blocks", "box", "BLOCK"),
    tb("blocks.insert", "blocks", "box-arrow-in-down", "INSERT"),
    tb("blocks.library", "blocks", "collection", "LIBRARY"),
    tb("blocks.bedit", "blocks", "pencil-square", "BEDIT"),
    tb("blocks.attdef", "blocks", "tag", "ATTDEF"),
    tb("blocks.count", "blocks", "123", "COUNT"),
    tb("blocks.xattach", "blocks", "paperclip", "XATTACH"),
    tb("blocks.xref", "blocks", "link-45deg", "XREF"),
    tb("blocks.delblocks", "blocks", "trash", "DELBLOCKS"),
    tb("layers.iso", "layers", "layers", "LAYISO"),
    tb("layers.uniso", "layers", "layers-fill", "LAYUNISO"),
    tb("layers.off", "layers", "eye-slash", "LAYOFF"),
    tb("layers.frz", "layers", "snow", "LAYFRZ"),
    tb("layers.mcur", "layers", "check2-circle", "LAYMCUR"),
    tb("layers.on", "layers", "eye", "LAYON"),
    tb("layers.thw", "layers", "sun", "LAYTHW"),
    tb("layers.mrg", "layers", "intersect", "LAYMRG"),
    tb("layers.del", "layers", "trash", "LAYDEL"),
    tb("layers.rename", "layers", "input-cursor-text", "RENAME"),
    tb("sheets.layout", "sheets", "layout-text-window", "LAYOUT"),
    tb("sheets.mview", "sheets", "window", "MVIEW"),
    k("edit.undo", "edit", "arrow-counterclockwise", "UNDO", &["Ctrl+Z"]),
    k("edit.redo", "edit", "arrow-clockwise", "REDO", &["Ctrl+Y", "Ctrl+Shift+Z"]),
    k("edit.copy", "edit", "clipboard", "COPYCLIP", &["Ctrl+C"]),
    k("edit.paste", "edit", "clipboard-plus", "PASTECLIP", &["Ctrl+V"]),
    k("edit.cut", "edit", "scissors", "CUTCLIP", &["Ctrl+X"]),
    k("edit.paste-in-place", "edit", "clipboard-check", "PASTEORIG", &["Ctrl+Shift+V"]),
    k("edit.duplicate", "edit", "files", "DUPLICATE", &["Ctrl+D"]),
    Cmd { fixed: true, ..k("edit.delete", "edit", "trash", "ERASE", &["Delete"]) },
    k("edit.select-all", "edit", "check2-all", "SELECTALL", &["Ctrl+A"]),
    Cmd { fixed: true, ..k("edit.select-none", "edit", "x-square", "DESELECT", &["Escape"]) },
    tb("edit.qselect", "edit", "funnel", "QSELECT"),
    tb("edit.similar", "edit", "ui-checks", "SELECTSIMILAR"),
    tb("edit.find", "edit", "search", "FIND"),
    tb("view.extents", "view", "arrows-fullscreen", "ZOOM E"),
    tb("view.window", "view", "zoom-in", "ZOOM W"),
    tb("view.previous", "view", "skip-backward", "ZOOM P"),
    tb("view.split-2v", "view", "layout-split", "SPLIT 2V"),
    tb("view.split-2h", "view", "distribute-vertical", "SPLIT 2H"),
    tb("view.split-4", "view", "grid", "SPLIT 4"),
    tb("view.split-1", "view", "square", "SPLIT SI"),
    tb("view.linkviews", "view", "link", "LINKVIEWS"),
    tb("view.turn-left", "view", "arrow-counterclockwise", "TURNLEFT"),
    tb("view.turn-right", "view", "arrow-clockwise", "TURNRIGHT"),
    tb("view.turn-world", "view", "compass", "TURNWORLD"),
    tb("view.maplayers", "view", "map", "MAPLAYERS"),
    tb("view.pcattach", "view", "cloud-plus", "POINTCLOUDATTACH"),
    tb("view.pointcloud", "view", "cloud-haze2", "POINTCLOUD"),
    Cmd { optional: true, ..c("view.open3d", "view", "box-arrow-up-right", "OPENIN3D") },
    c("view.model", "view", "square", "tab:1"),
    c("view.3d", "view", "box", "tab:2"),
    tb("tools.dist", "tools", "rulers", "DIST"),
    tb("tools.area", "tools", "bounding-box", "AREA"),
    tb("tools.measuregeom", "tools", "rulers", "MEASUREGEOM"),
    tb("tools.compare", "tools", "layout-split", "COMPARESETTINGS"),
    tb("tools.appload", "tools", "filetype-js", "APPLOAD"),
    tb("tools.aliasedit", "tools", "card-text", "ALIASEDIT"),
    tb("tools.shortcuts", "tools", "keyboard", "SHORTCUTS"),
    k("aids.osnap", "aids", "magnet", "toggle:osnap", &["F3"]),
    k("aids.grid", "aids", "grid-3x3-gap", "toggle:grid", &["F7"]),
    k("aids.ortho", "aids", "plus-lg", "toggle:ortho", &["F8"]),
    k("aids.polar", "aids", "compass", "toggle:polar", &["F10"]),
    k("aids.otrack", "aids", "bullseye", "toggle:otrack", &["F11"]),
    k("aids.dyn", "aids", "input-cursor", "toggle:dyn", &["F12"]),
    c("aids.lwt", "aids", "border-width", "toggle:lwt"),
    d3("3d.extrude", "box-arrow-up", "EXTRUDE"),
    d3("3d.presspull", "arrows-vertical", "PRESSPULL"),
    d3("3d.box", "box", "BOX"),
    d3("3d.cylinder", "database", "CYLINDER"),
    d3("3d.wedge", "triangle-half", "WEDGE"),
    d3("3d.move", "arrows-move", "MOVE"),
    d3("3d.copy", "copy", "COPY"),
    d3("3d.rotate", "arrow-repeat", "ROTATE"),
    d3("3d.erase", "eraser", "ERASE"),
    d3("3d.orbit", "globe", "3DORBIT"),
    d3("3d.revolve", "arrow-clockwise", "REVOLVE"),
    d3("3d.sweep", "bezier2", "SWEEP"),
    d3("3d.union", "union", "UNION"),
    d3("3d.subtract", "subtract", "SUBTRACT"),
    d3("3d.intersect", "intersect", "INTERSECT"),
    d3("3d.view-iso", "badge-3d", "VIEW I"),
    d3("3d.view-top", "square", "VIEW T"),
    d3("3d.view-bottom", "square", "VIEW BO"),
    d3("3d.view-front", "layout-sidebar-inset", "VIEW F"),
    d3("3d.view-back", "layout-sidebar", "VIEW BA"),
    d3("3d.view-left", "layout-sidebar", "VIEW L"),
    d3("3d.view-right", "layout-sidebar-inset-reverse", "VIEW R"),
    d3("3d.persp", "camera", "VIEW P"),
    d3("3d.parallel", "camera-video", "VIEW PA"),
    d3("3d.view-all", "arrows-fullscreen", "VIEW E"),
    d3("3d.shaded", "circle-fill", "VSCURRENT S"),
    d3("3d.edges", "circle-half", "VSCURRENT E"),
    d3("3d.hidden", "circle", "VSCURRENT H"),
    d3("3d.wire", "bounding-box", "VSCURRENT W"),
    d3("3d.xray", "transparency", "VSCURRENT X"),
    d3("3d.glbout", "box-arrow-up-right", "GLBOUT"),
    d3("3d.objout", "box-arrow-up-right", "OBJOUT"),
    d3("3d.stlout", "printer", "STLOUT"),
    Cmd { key_only: true, ..k("app.settings", "app", "gear", "app:settings", &["Ctrl+,"]) },
    Cmd { key_only: true, ..k("app.palette", "app", "search", "app:palette", &["Ctrl+K"]) },
    Cmd { key_only: true, ..k("app.help", "app", "question-circle", "app:help", &["F1"]) },
];

pub const GROUPS: &[&str] =
    &["file", "draw", "modify", "annotate", "parametric", "blocks", "layers", "sheets", "edit", "view", "tools", "aids", "3d", "app"];

/// The command of an id.
pub fn cmd(id: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.id == id)
}

// ---------------------------------------------------------------------------------------------- the toolbar (ui.inc)

/// A toolbar button: (command, icon, label key, tooltip key).
pub type Tool = (&'static str, &'static str, &'static str, &'static str);
/// A menu item: (command, label key, the key shown) or a separator (`"-"`, "", "").
pub type Item = (&'static str, &'static str, &'static str);

/// One group of the toolbar.
pub struct Group {
    /// `data-tb-key`; its label is `toolbar.group.<key in lower case>`
    pub key: &'static str,
    pub tools: &'static [Tool],
    /// the group's "More" menu (`$__more`): label `toolbar.more`, tooltip `toolbar.more.title` with {group}
    pub more: &'static [Item],
    /// the Edit / Parametric menu: (summary label key, tooltip key, list label key, items)
    pub menu: Option<(&'static str, &'static str, &'static str, &'static [Item])>,
}

pub const SEP: Item = ("-", "", "");

/// ui.inc `$__tools`, `$__more` and the Edit and Parametric menus. (OPENIN3D in View › More shows only where ModelCraft
/// takes a handed-over drawing: not in this build.)
pub const TOOLBAR: &[Group] = &[
    Group {
        key: "File",
        tools: &[
            ("NEW", "file-earmark-plus", "ui.new", "ui.new_drawing"),
            ("OPEN", "folder2-open", "ui.open", "ui.open_dwg_dxf_ctrl"),
            ("SAVE", "download", "ui.save", "ui.save_copy_drawing_s"),
            ("SAVEAS", "file-earmark-arrow-down", "ui.save_as", "ui.save_copy_dwg_dxf"),
            ("PLOT", "printer", "ui.plot", "ui.plot_pdf_ctrl_p"),
        ],
        more: &[],
        menu: None,
    },
    Group {
        key: "Draw",
        tools: &[
            ("LINE", "slash-lg", "ui.line", "ui.line.title"),
            ("PLINE", "vector-pen", "ui.polyline", "ui.polyline_pl"),
            ("CIRCLE", "circle", "ui.circle", "ui.circle.title"),
            ("ARC", "bezier2", "ui.arc", "ui.arc.title"),
            ("RECTANG", "square", "ui.rectangle", "ui.rectangle_rec"),
            ("POLYGON", "hexagon", "ui.polygon", "ui.polygon_pol"),
            ("ELLIPSE", "egg", "ui.ellipse", "ui.ellipse_el"),
            ("TEXT", "type", "ui.text", "toolbar.text.title"),
            ("MTEXT", "text-paragraph", "toolbar.mtext", "toolbar.mtext.title"),
            ("HATCH", "grid-3x3", "toolbar.hatch", "toolbar.hatch.title"),
        ],
        more: &[
            ("POINT", "toolbar.point", "PO"),
            ("CIRCLE T", "toolbar.circle.ttr", "C T"),
            ("CIRCLE TTT", "toolbar.circle.ttt", "C TTT"),
            ("XLINE", "toolbar.xline", "XL"),
            ("RAY", "toolbar.ray", "RAY"),
        ],
        menu: None,
    },
    Group {
        key: "Modify",
        tools: &[
            ("MOVE", "arrows-move", "ui.move", "ui.move.title"),
            ("COPY", "copy", "ui.copy", "ui.copy_objects_base_point"),
            ("ROTATE", "arrow-repeat", "ui.rotate", "ui.rotate_ro"),
            ("SCALE", "arrows-angle-expand", "ui.scale", "ui.scale_sc"),
            ("MIRROR", "symmetry-vertical", "ui.mirror", "ui.mirror_mi"),
            ("STRETCH", "arrows-expand-vertical", "toolbar.stretch", "toolbar.stretch.title"),
            ("OFFSET", "distribute-vertical", "ui.offset", "ui.offset.title"),
            ("TRIM", "scissors", "ui.trim", "ui.trim_tr"),
            ("EXTEND", "arrow-up-right", "ui.extend", "ui.extend_ex"),
            ("FILLET", "bezier", "ui.fillet", "ui.fillet.title"),
            ("CHAMFER", "triangle-half", "toolbar.chamfer", "toolbar.chamfer.title"),
            ("EXPLODE", "asterisk", "ui.explode", "ui.explode.title"),
            ("ERASE", "eraser", "ui.erase", "ui.erase_e_delete"),
        ],
        more: &[
            ("ARRAY", "toolbar.array", "AR"),
            ("JOIN", "toolbar.join", "J"),
            ("MATCHPROP", "toolbar.matchprop.long", "MA"),
            ("BREAK", "toolbar.break", "BR"),
            ("LENGTHEN", "toolbar.lengthen", "LEN"),
        ],
        menu: None,
    },
    Group {
        key: "Annotate",
        tools: &[
            ("DIMLINEAR", "arrow-left-right", "ui.linear", "ui.linear_dimension_horizontal_vertical"),
            ("DIMALIGNED", "arrows-angle-contract", "ui.aligned", "ui.aligned_dimension_dal"),
            ("DIMANGULAR", "triangle", "ui.angle", "ui.angular_dimension_dan"),
            ("DIMRADIUS", "record-circle", "ui.radius", "ui.radius_dimension_dra"),
            ("DIMDIAMETER", "slash-circle", "ui.diameter", "ui.diameter_dimension_ddi"),
            ("MLEADER", "arrow-up-left", "toolbar.mleader", "toolbar.mleader.title"),
        ],
        more: &[
            ("DIMCONTINUE", "toolbar.dimcontinue", "DCO"),
            ("DIMBASELINE", "toolbar.dimbaseline", "DBA"),
            ("REVCLOUD", "toolbar.revcloud", "RC"),
        ],
        menu: None,
    },
    Group {
        key: "Parametric",
        tools: &[
            ("AUTOCONSTRAIN", "magic", "ui.auto", "ui.add_coincident_horizontal_vertical"),
            ("GEOMCONSTRAINT", "bounding-box", "ui.constrain", "ui.geomconstraint.title"),
            ("DIMCONSTRAINT", "bounding-box-circles", "ui.dimension", "ui.dimensional_constraint_linear_aligned"),
            ("PARAMETERS", "sliders", "ui.parameters", "ui.parameters_panel_user_parameters"),
        ],
        more: &[],
        menu: Some(("ui.more", "ui.more_constraints_dimensional_constraints", "ui.more_constraints", PARAM_MENU)),
    },
    Group {
        key: "Blocks",
        tools: &[
            ("BLOCK", "box", "ui.make", "ui.make_block_objects_b"),
            ("INSERT", "box-arrow-in-down", "ui.insert", "ui.insert.title"),
            ("LIBRARY", "collection", "ui.library", "ui.library_place_items_check"),
        ],
        more: &[
            ("BEDIT", "toolbar.bedit", "BE"),
            ("ATTDEF", "toolbar.attdef", "ATT"),
            ("COUNT", "toolbar.count", "COUNT"),
            ("XATTACH", "toolbar.xattach", "XA"),
            ("XREF", "toolbar.xref", "XR"),
            ("DELBLOCKS", "toolbar.delblocks", "DELBLOCKS"),
        ],
        menu: None,
    },
    Group {
        key: "Sheets",
        tools: &[
            ("LAYOUT", "layout-text-window", "ui.new_sheet", "ui.new_layout_title_block"),
            ("MVIEW", "window", "ui.viewport", "ui.add_viewport_onto_model"),
        ],
        more: &[],
        menu: None,
    },
    Group {
        key: "Edit",
        tools: &[
            ("UNDO", "arrow-counterclockwise", "ui.undo", "ui.undo_ctrl_z"),
            ("REDO", "arrow-clockwise", "ui.redo", "ui.redo_ctrl_y"),
            ("COPYCLIP", "clipboard", "ui.copy", "ui.copy_selection_clipboard_ctrl"),
            ("PASTECLIP", "clipboard-plus", "ui.paste", "ui.paste_copy_follows_cursor"),
        ],
        more: &[],
        menu: Some(("ui.more", "ui.more_editing_cut_paste", "ui.more_editing", EDIT_MENU)),
    },
    Group {
        key: "View",
        tools: &[
            ("ZOOM E", "arrows-fullscreen", "ui.extents", "ui.zoom_whole_drawing_double"),
            ("ZOOM W", "zoom-in", "ui.window", "ui.zoom_window_z_w"),
            ("ZOOM P", "skip-backward", "toolbar.zoomprev", "toolbar.zoomprev.title"),
        ],
        more: &[
            ("DIST", "toolbar.measure", "DI"),
            ("AREA", "toolbar.area", "AA"),
            ("MEASUREGEOM", "toolbar.measuregeom", "MEA"),
            ("SPLIT 2V", "toolbar.split.2v", "SPLIT"),
            ("SPLIT 2H", "toolbar.split.2h", "SPLIT"),
            ("SPLIT 4", "toolbar.split.4", "SPLIT"),
            ("SPLIT SI", "toolbar.split.1", "SPLIT"),
            ("TURNLEFT", "toolbar.turn.left", "TURNLEFT"),
            ("TURNRIGHT", "toolbar.turn.right", "TURNRIGHT"),
            ("TURNWORLD", "toolbar.turn.world", "TURNWORLD"),
            ("COMPARESETTINGS", "toolbar.compare", "CMPSET"),
            ("MAPLAYERS", "toolbar.maplayers", "ML"),
            ("POINTCLOUDATTACH", "toolbar.pcattach", "PCATTACH"),
            ("POINTCLOUD", "toolbar.pointcloud", "PC"),
            ("LINKVIEWS", "toolbar.linkviews", "LINKVIEWS"),
            ("APPLOAD", "toolbar.appload", "AP"),
            ("ALIASEDIT", "toolbar.aliasedit", "ALIASEDIT"),
            ("SHORTCUTS", "toolbar.shortcuts", "KEYS"),
        ],
        menu: None,
    },
];

pub const EDIT_MENU: &[Item] = &[
    ("CUTCLIP", "ui.cut", "Ctrl+X"),
    ("COPYCLIP", "ui.copy", "Ctrl+C"),
    ("PASTECLIP", "ui.paste", "Ctrl+V"),
    ("PASTEORIG", "ui.paste_place", "Ctrl+Shift+V"),
    ("DUPLICATE", "ui.duplicate_move", "Ctrl+D"),
    ("ERASE", "ui.delete", "Delete"),
    SEP,
    ("SELECTALL", "ui.select_all", "Ctrl+A"),
    ("DESELECT", "ui.select_none", "Esc"),
    ("QSELECT", "toolbar.qselect", "QS"),
    ("SELECTSIMILAR", "toolbar.similar", "SIM"),
    ("FIND", "toolbar.find", "FIND"),
];

const PARAM_MENU: &[Item] = &[
    ("GCHORIZONTAL", "ui.horizontal", ""),
    ("GCVERTICAL", "ui.vertical", ""),
    ("GCPARALLEL", "ui.parallel", ""),
    ("GCPERPENDICULAR", "ui.perpendicular", ""),
    ("GCCOINCIDENT", "ui.coincident", ""),
    ("GCTANGENT", "ui.tangent", ""),
    ("GCEQUAL", "ui.equal", ""),
    ("GCFIX", "ui.fix", ""),
    ("GCCOLLINEAR", "ui.collinear", ""),
    ("GCCONCENTRIC", "ui.concentric", ""),
    ("GCSYMMETRIC", "ui.symmetric", ""),
    SEP,
    ("DCLINEAR", "ui.linear_dimensional", ""),
    ("DCALIGNED", "ui.aligned_dimensional", ""),
    ("DCANGULAR", "ui.angular_dimensional", ""),
    ("DCRADIUS", "ui.radius_dimensional", ""),
    ("DCDIAMETER", "ui.diameter_dimensional", ""),
    ("DCCONVERT", "ui.convert_dimensions", ""),
    SEP,
    ("DELCONSTRAINT", "ui.delete_constraints", ""),
    ("CONSTRAINTBAR S", "ui.show_constraint_bars", ""),
    ("CONSTRAINTBAR H", "ui.hide_constraint_bars", ""),
    ("DCDISPLAY", "ui.show_hide_dimensional_constraints", ""),
    SEP,
    ("SWBOUT", "ui.macro_solidworks_swb", ""),
];

// ---------------------------------------------------------------------------------------------- the styles

/// A ribbon panel: (label key `input.m.<label>`, command ids).
pub type Panel = (&'static str, &'static [&'static str]);
/// A ribbon tab: (label, panels).
pub type Tab = (&'static str, &'static [Panel]);

/// One input style (input-cadcraft.js `STYLES`).
pub struct Style {
    pub id: &'static str,
    /// "toolbar" | "ribbon"
    pub layout: &'static str,
    pub command_line: bool,
    /// menus: (label, items; "-" = a separator)
    pub menus: &'static [(&'static str, &'static [&'static str])],
    pub quick: &'static [&'static str],
    pub tabs: &'static [Tab],
    /// label overrides: (command id, label key)
    pub labels: &'static [(&'static str, &'static str)],
    /// the mouse: (wheel, zoom speed, buttons that pan in 2D)
    pub pan2d: &'static [&'static str],
}

pub const FILE_MENU: &[&str] =
    &["file.new", "file.open", "-", "file.save", "file.saveas", "-", "file.plot", "-", "app.settings", "app.palette", "app.help"];
const LAYERS: &[&str] = &[
    "layers.iso",
    "layers.uniso",
    "layers.off",
    "layers.frz",
    "layers.mcur",
    "layers.on",
    "layers.thw",
    "layers.mrg",
    "layers.del",
    "layers.rename",
];
pub const AIDS: &[&str] = &["aids.osnap", "aids.grid", "aids.ortho", "aids.polar", "aids.otrack", "aids.dyn", "aids.lwt"];
const GEOM: &[&str] = &[
    "param.horizontal",
    "param.vertical",
    "param.parallel",
    "param.perpendicular",
    "param.coincident",
    "param.tangent",
    "param.equal",
    "param.fix",
    "param.collinear",
    "param.concentric",
    "param.symmetric",
];
const TAB_3D: Tab = (
    "3d",
    &[
        ("modeling", &["3d.extrude", "3d.presspull", "3d.box", "3d.cylinder", "3d.wedge", "3d.revolve", "3d.sweep"]),
        ("solidedit", &["3d.union", "3d.subtract", "3d.intersect"]),
        ("modify", &["3d.move", "3d.copy", "3d.rotate", "3d.erase"]),
        (
            "views",
            &[
                "3d.orbit",
                "3d.view-iso",
                "3d.view-top",
                "3d.view-bottom",
                "3d.view-front",
                "3d.view-back",
                "3d.view-left",
                "3d.view-right",
                "3d.persp",
                "3d.parallel",
                "3d.view-all",
            ],
        ),
        ("visual", &["3d.shaded", "3d.edges", "3d.hidden", "3d.wire", "3d.xray"]),
        ("export", &["3d.glbout", "3d.objout", "3d.stlout"]),
    ],
);

/// CadCraft's own style: the toolbar.
const CADCRAFT_STYLE: Style = Style {
    id: "cadcraft",
    layout: "toolbar",
    command_line: false,
    menus: &[],
    quick: &[],
    tabs: &[],
    labels: &[],
    pan2d: &["middle", "right"],
};

pub const STYLES: &[Style] = &[
    CADCRAFT_STYLE,
    Style {
        id: "drafting",
        layout: "ribbon",
        command_line: true,
        menus: &[("file", FILE_MENU)],
        quick: &["file.new", "file.open", "file.save", "file.saveas", "file.plot", "edit.undo", "edit.redo"],
        tabs: &[
            (
                "home",
                &[
                    (
                        "draw",
                        &[
                            "draw.line",
                            "draw.pline",
                            "draw.circle",
                            "draw.arc",
                            "draw.rectang",
                            "draw.polygon",
                            "draw.ellipse",
                            "draw.hatch",
                            "draw.point",
                            "draw.circle-ttr",
                            "draw.circle-ttt",
                            "draw.xline",
                            "draw.ray",
                        ],
                    ),
                    (
                        "modify",
                        &[
                            "modify.move",
                            "modify.rotate",
                            "modify.trim",
                            "modify.extend",
                            "modify.erase",
                            "modify.copy",
                            "modify.mirror",
                            "modify.fillet",
                            "modify.chamfer",
                            "modify.explode",
                            "modify.stretch",
                            "modify.scale",
                            "modify.array",
                            "modify.offset",
                            "modify.join",
                            "modify.break",
                            "modify.lengthen",
                        ],
                    ),
                    ("annotation", &["draw.mtext", "annotate.dimlinear", "annotate.mleader"]),
                    ("layers", LAYERS),
                    ("block", &["blocks.insert", "blocks.make"]),
                    ("properties", &["modify.matchprop"]),
                    (
                        "utilities",
                        &[
                            "tools.dist",
                            "tools.area",
                            "tools.measuregeom",
                            "edit.qselect",
                            "edit.select-all",
                            "edit.similar",
                            "edit.select-none",
                        ],
                    ),
                    ("clipboard", &["edit.paste", "edit.copy", "edit.cut", "edit.paste-in-place", "edit.duplicate", "edit.delete"]),
                ],
            ),
            (
                "insert",
                &[
                    ("block", &["blocks.bedit", "blocks.attdef"]),
                    ("reference", &["blocks.xattach", "blocks.xref"]),
                    ("library", &["blocks.library"]),
                    ("pointcloud", &["view.pcattach", "view.pointcloud"]),
                    ("data", &["blocks.count", "blocks.delblocks"]),
                    ("map", &["view.maplayers"]),
                ],
            ),
            (
                "annotate",
                &[
                    ("text", &["draw.text", "edit.find"]),
                    (
                        "dimensions",
                        &[
                            "annotate.dimaligned",
                            "annotate.dimangular",
                            "annotate.dimradius",
                            "annotate.dimdiameter",
                            "annotate.dimcontinue",
                            "annotate.dimbaseline",
                        ],
                    ),
                    ("markup", &["annotate.revcloud"]),
                ],
            ),
            (
                "parametric",
                &[
                    (
                        "geometric",
                        &[
                            "param.auto",
                            "param.geom",
                            "param.horizontal",
                            "param.vertical",
                            "param.parallel",
                            "param.perpendicular",
                            "param.coincident",
                            "param.tangent",
                            "param.equal",
                            "param.fix",
                            "param.collinear",
                            "param.concentric",
                            "param.symmetric",
                            "param.bars-show",
                            "param.bars-hide",
                        ],
                    ),
                    (
                        "dimensional",
                        &[
                            "param.dim",
                            "param.dclinear",
                            "param.dcaligned",
                            "param.dcangular",
                            "param.dcradius",
                            "param.dcdiameter",
                            "param.dcconvert",
                            "param.dcdisplay",
                        ],
                    ),
                    ("manage", &["param.delete", "param.parameters", "param.swbout"]),
                ],
            ),
            (
                "view",
                &[
                    ("navigate", &["view.extents", "view.window", "view.previous"]),
                    ("viewports", &["view.split-2v", "view.split-2h", "view.split-4", "view.split-1", "view.linkviews"]),
                    ("coordinates", &["view.turn-left", "view.turn-right", "view.turn-world"]),
                    ("model", &["view.model", "view.3d", "view.open3d"]),
                    ("aids", AIDS),
                ],
            ),
            ("manage", &[("customization", &["tools.appload", "tools.aliasedit", "tools.shortcuts"]), ("compare", &["tools.compare"])]),
            ("output", &[("plot", &["file.plot"]), ("sheets", &["sheets.layout", "sheets.mview"])]),
            TAB_3D,
        ],
        labels: &[
            ("file.plot", "input.lbl.drafting.plot"),
            ("draw.mtext", "input.lbl.drafting.mtext"),
            ("annotate.dimlinear", "input.lbl.drafting.dim"),
            ("modify.matchprop", "input.lbl.drafting.matchprop"),
        ],
        pan2d: &["middle"],
    },
    Style {
        id: "ribbon",
        layout: "ribbon",
        command_line: false,
        menus: &[("file", FILE_MENU)],
        quick: &["file.open", "file.save", "edit.undo", "edit.redo"],
        tabs: &[
            (
                "draw",
                &[
                    ("lines", &["draw.line", "draw.pline", "draw.xline", "draw.ray", "draw.point"]),
                    (
                        "shapes",
                        &["draw.circle", "draw.circle-ttr", "draw.circle-ttt", "draw.arc", "draw.rectang", "draw.polygon", "draw.ellipse"],
                    ),
                    ("text", &["draw.text", "draw.mtext"]),
                    ("fill", &["draw.hatch"]),
                ],
            ),
            (
                "modify",
                &[
                    ("clipboard", &["edit.cut", "edit.copy", "edit.paste", "edit.paste-in-place", "edit.duplicate", "edit.delete"]),
                    (
                        "arrange",
                        &["modify.move", "modify.copy", "modify.rotate", "modify.scale", "modify.mirror", "modify.stretch", "modify.array"],
                    ),
                    (
                        "shape",
                        &[
                            "modify.offset",
                            "modify.trim",
                            "modify.extend",
                            "modify.fillet",
                            "modify.chamfer",
                            "modify.break",
                            "modify.lengthen",
                            "modify.join",
                            "modify.explode",
                            "modify.erase",
                            "modify.matchprop",
                        ],
                    ),
                    ("select", &["edit.select-all", "edit.select-none", "edit.qselect", "edit.similar", "edit.find"]),
                ],
            ),
            (
                "annotate",
                &[
                    (
                        "dimensions",
                        &[
                            "annotate.dimlinear",
                            "annotate.dimaligned",
                            "annotate.dimangular",
                            "annotate.dimradius",
                            "annotate.dimdiameter",
                            "annotate.dimcontinue",
                            "annotate.dimbaseline",
                        ],
                    ),
                    ("notes", &["annotate.mleader", "annotate.revcloud"]),
                ],
            ),
            (
                "parametric",
                &[
                    ("constraints", &["param.auto", "param.geom", "param.dim", "param.parameters"]),
                    ("geometric", GEOM),
                    (
                        "dimensional",
                        &[
                            "param.dclinear",
                            "param.dcaligned",
                            "param.dcangular",
                            "param.dcradius",
                            "param.dcdiameter",
                            "param.dcconvert",
                            "param.dcdisplay",
                        ],
                    ),
                    ("manage", &["param.delete", "param.bars-show", "param.bars-hide", "param.swbout"]),
                ],
            ),
            (
                "blocks",
                &[
                    ("blocks", &["blocks.make", "blocks.insert", "blocks.bedit", "blocks.attdef", "blocks.count", "blocks.delblocks"]),
                    ("links", &["blocks.xattach", "blocks.xref", "blocks.library"]),
                    ("layers", LAYERS),
                ],
            ),
            ("sheets", &[("sheets", &["sheets.layout", "sheets.mview"]), ("plot", &["file.plot"])]),
            (
                "view",
                &[
                    ("zoom", &["view.extents", "view.window", "view.previous"]),
                    ("panes", &["view.split-2v", "view.split-2h", "view.split-4", "view.split-1", "view.linkviews"]),
                    ("turn", &["view.turn-left", "view.turn-right", "view.turn-world"]),
                    ("show", &["view.model", "view.3d", "view.open3d", "view.maplayers", "view.pcattach", "view.pointcloud"]),
                    ("aids", AIDS),
                ],
            ),
            TAB_3D,
            (
                "tools",
                &[
                    ("measure", &["tools.dist", "tools.area", "tools.measuregeom"]),
                    ("customize", &["tools.appload", "tools.aliasedit", "tools.shortcuts", "tools.compare"]),
                ],
            ),
        ],
        labels: &[],
        pan2d: &["middle", "right"],
    },
];

pub const STYLE_ORDER: &[&str] = &["cadcraft", "drafting", "ribbon"];
