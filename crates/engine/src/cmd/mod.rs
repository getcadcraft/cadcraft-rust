//! The drafting commands (commands.js `def(...)`): the registry, lookup by name or alias.

pub mod arrange;
pub mod block;
pub mod blockcopy;
pub mod blockparams;
pub mod clipcmd;
pub mod cloud;
pub mod corner;
pub mod dim;
pub mod dimassoc;
pub mod dimsors;
pub mod draw;
pub mod draw2;
pub mod flatview;
pub mod gisimport;
pub mod hatch;
pub mod inquiry;
mod layerfilters;
pub mod layers;
mod layerstates;
pub mod layout;
pub mod libplace;
pub mod livecmd;
pub mod modify;
pub mod pack;
pub mod pagesetup;
pub mod param;
pub mod pictures;
pub mod plotstyles;
pub mod publish;
pub mod qselect;
pub mod solid3d;
pub mod trim;
pub mod ucscmd;
pub mod units;
pub mod view;
pub mod visedit;
pub mod winset;
pub mod xdata;
pub mod xref;

use crate::engine::Ctx;
use crate::prompt::CmdFuture;

/// HATCH's settings (`E.hatch`).
#[derive(Clone, Debug, PartialEq)]
pub struct HatchMemo {
    pub pattern: String,
    pub scale: f64,
    pub angle: f64,
}

/// What commands remember for the session (commands.js keeps these on the engine: `E.hatch`, …).
#[derive(Clone, Debug, Default)]
pub struct Memo {
    pub hatch: Option<HatchMemo>,
    /// the last dimension made (DIMCONTINUE / DIMBASELINE start from it)
    pub last_dim: Option<u64>,
    /// FILLET's radius (`E.filletR`)
    pub fillet_r: Option<f64>,
    /// FILLET / CHAMFER trim mode (`E.cornerTrim`; None = trim)
    pub corner_trim: Option<bool>,
    pub chamfer: Option<corner::ChamferMemo>,
    pub lengthen: Option<arrange::LengthenMemo>,
    pub match_on: Option<arrange::MatchOn>,
    /// XLINE Offset's distance (`E.xlineOffset`)
    pub xline_offset: Option<crate::engine::OffsetMemo>,
    pub mtext_ls: Option<f64>,
    pub mtext_just: Option<String>,
    pub revcloud: Option<draw2::CloudMemo>,
    pub mleader_asz: Option<f64>,
    pub mleader_dogleg: Option<f64>,
    /// the block BLOCK made or INSERT placed last (`E.lastBlock`)
    pub last_block: Option<String>,
    pub last_insert_scale: Option<f64>,
    pub last_insert_rot: Option<f64>,
    pub att_modes: block::AttModes,
    /// the block editor while it is open (doc.js `blockEdit`)
    pub block_edit: Option<block::BlockEdit>,
    /// what the last LAYISO did (`doc.layIso`)
    pub lay_iso: Option<layers::LayIso>,
    /// SELECTSIMILAR's switches (`E.similarOn`: layer, color, name, pattern, height)
    pub similar_on: Option<[bool; 5]>,
    /// UCS Previous (doc.js `ucsPrev`, this session; None = the world)
    pub ucs_prev: Vec<Option<crate::ucs::Ucs>>,
    /// the parametric commands' memory and the constraint display (pcommands.js)
    pub param: param::ParamMemo,
}

/// One command.
#[derive(Clone, Copy)]
pub struct CmdDef {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    /// Enter at an empty command line does not repeat it
    pub no_repeat: bool,
    /// it leaves the selection as it was
    pub keep_selection: bool,
    pub run: fn(Ctx) -> CmdFuture,
}

const fn def(name: &'static str, aliases: &'static [&'static str], run: fn(Ctx) -> CmdFuture) -> CmdDef {
    CmdDef { name, aliases, no_repeat: false, keep_selection: false, run }
}

/// `{ noRepeat: true, keepSelection: true }`
const fn quiet(d: CmdDef) -> CmdDef {
    CmdDef { no_repeat: true, keep_selection: true, ..d }
}

pub static COMMANDS: &[CmdDef] = &[
    def("LINE", &["L"], |c| Box::pin(draw::line(c))),
    def("PLINE", &["PL"], |c| Box::pin(draw::pline(c))),
    def("TTR", &[], |c| Box::pin(draw::circle_ttr_cmd(c))),
    def("CIRCLE", &["C"], |c| Box::pin(draw::circle(c))),
    def("ARC", &["A"], |c| Box::pin(draw::arc(c))),
    def("RECTANG", &["REC", "RECTANGLE"], |c| Box::pin(draw::rectang(c))),
    def("POLYGON", &["POL"], |c| Box::pin(draw::polygon(c))),
    def("ELLIPSE", &["EL"], |c| Box::pin(draw::ellipse(c))),
    def("POINT", &["PO"], |c| Box::pin(draw::point(c))),
    def("TEXT", &["DT", "DTEXT"], |c| Box::pin(draw::text(c))),
    def("XLINE", &["XL"], |c| Box::pin(draw2::xline(c))),
    def("RAY", &[], |c| Box::pin(draw2::ray(c))),
    def("HATCH", &["H", "BH", "BHATCH", "-HATCH"], |c| Box::pin(hatch::hatch(c))),
    def("MTEXT", &["MT", "T"], |c| Box::pin(draw2::mtext(c))),
    def("REVCLOUD", &["RC"], |c| Box::pin(draw2::revcloud_cmd(c))),
    def("MLEADER", &["MLD", "MLEAD"], |c| Box::pin(draw2::mleader(c))),
    def("TEXTEDIT", &["ED", "DDEDIT"], |c| Box::pin(draw2::textedit(c))),
    def("ERASE", &["E", "DELETE"], |c| Box::pin(modify::erase(c))),
    def("MOVE", &["M"], |c| Box::pin(modify::move_like(c, false))),
    def("COPY", &["CO", "CP"], |c| Box::pin(modify::move_like(c, true))),
    def("ROTATE", &["RO"], |c| Box::pin(modify::rotate(c))),
    def("SCALE", &["SC"], |c| Box::pin(modify::scale(c))),
    def("MIRROR", &["MI"], |c| Box::pin(modify::mirror(c))),
    def("OFFSET", &["O"], |c| Box::pin(modify::offset(c))),
    def("TRIM", &["TR"], |c| Box::pin(trim::trim_or_extend(c, true))),
    def("EXTEND", &["EX"], |c| Box::pin(trim::trim_or_extend(c, false))),
    def("STRETCH", &["S"], |c| Box::pin(arrange::stretch(c))),
    def("ARRAY", &["AR"], |c| Box::pin(arrange::array_cmd(c, None))),
    def("ARRAYRECT", &[], |c| Box::pin(arrange::array_cmd(c, Some("rect")))),
    def("ARRAYPOLAR", &[], |c| Box::pin(arrange::array_cmd(c, Some("polar")))),
    def("BREAK", &["BR"], |c| Box::pin(arrange::break_cmd(c, false))),
    def("BREAKATPOINT", &[], |c| Box::pin(arrange::break_cmd(c, true))),
    def("LENGTHEN", &["LEN"], |c| Box::pin(arrange::lengthen(c))),
    def("JOIN", &["J"], |c| Box::pin(arrange::join(c))),
    def("MATCHPROP", &["MA", "PAINTER"], |c| Box::pin(arrange::matchprop(c))),
    def("FILLET", &["F"], |c| Box::pin(corner::fillet(c))),
    def("CHAMFER", &["CHA"], |c| Box::pin(corner::chamfer(c))),
    def("EXPLODE", &["X"], |c| Box::pin(corner::explode(c))),
    def("DIMLINEAR", &["DLI", "DIMLIN"], |c| Box::pin(dim::dimlinear(c))),
    def("DIMALIGNED", &["DAL", "DIMALI"], |c| Box::pin(dim::dimaligned(c))),
    def("DIMRADIUS", &["DRA", "DIMRAD"], |c| Box::pin(dim::radial(c, "radius"))),
    def("DIMDIAMETER", &["DDI", "DIMDIA"], |c| Box::pin(dim::radial(c, "diameter"))),
    def("DIMANGULAR", &["DAN", "DIMANG"], |c| Box::pin(dim::dimangular(c))),
    def("DIMCONTINUE", &["DCO", "DIMCONT"], |c| Box::pin(dim::chain(c, false))),
    def("DIMBASELINE", &["DBA", "DIMBASE"], |c| Box::pin(dim::chain(c, true))),
    def("DIMREASSOCIATE", &["DRE", "DIMREASSOC"], |c| Box::pin(dimassoc::dimreassociate(c))),
    def("DIMDISASSOCIATE", &["DDA", "DIMDISASSOC"], |c| Box::pin(dimassoc::dimdisassociate(c))),
    def("DIMTEDIT", &["DIMTED"], |c| Box::pin(dim::dimtedit(c))),
    def("DIMSPACE", &[], |c| Box::pin(dimsors::dimspace(c))),
    def("DIMJOGGED", &["DJO", "JOG"], |c| Box::pin(dimsors::dimjogged(c))),
    def("DIMBREAK", &["DBREAK"], |c| Box::pin(dimsors::dimbreak(c))),
    quiet(def("DIMSCALE", &[], |c| Box::pin(dim::dimvar(c, "DIMSCALE")))),
    quiet(def("DIMTXT", &[], |c| Box::pin(dim::dimvar(c, "DIMTXT")))),
    quiet(def("DIMASZ", &[], |c| Box::pin(dim::dimvar(c, "DIMASZ")))),
    quiet(def("DIMDEC", &[], |c| Box::pin(dim::dimvar(c, "DIMDEC")))),
    quiet(def("DIMGAP", &[], |c| Box::pin(dim::dimvar(c, "DIMGAP")))),
    quiet(def("DIMEXE", &[], |c| Box::pin(dim::dimvar(c, "DIMEXE")))),
    quiet(def("DIMEXO", &[], |c| Box::pin(dim::dimvar(c, "DIMEXO")))),
    quiet(def("DIMLUNIT", &[], |c| Box::pin(dim::dimlunit(c)))),
    CmdDef { keep_selection: true, ..def("COPYCLIP", &[], |c| Box::pin(clipcmd::copyclip(c))) },
    def("CUTCLIP", &[], |c| Box::pin(clipcmd::cutclip(c))),
    CmdDef { keep_selection: true, ..def("COPYBASE", &[], |c| Box::pin(clipcmd::copybase(c))) },
    CmdDef { keep_selection: true, ..def("PASTECLIP", &[], |c| Box::pin(clipcmd::pasteclip(c))) },
    CmdDef { keep_selection: true, ..def("PASTEORIG", &[], |c| Box::pin(clipcmd::pasteorig(c))) },
    CmdDef { keep_selection: true, ..def("DUPLICATE", &["DUP"], |c| Box::pin(inquiry::duplicate(c))) },
    quiet(def("SELECTALL", &["AI_SELALL"], |c| Box::pin(inquiry::selectall(c)))),
    CmdDef { no_repeat: true, ..def("DESELECT", &["AI_DESELECT", "SELECTNONE"], |c| Box::pin(inquiry::deselect(c))) },
    quiet(def("SELECT", &[], |c| Box::pin(inquiry::select_cmd(c)))),
    quiet(def("QSELECT", &["QS"], |c| Box::pin(qselect::qselect(c)))),
    CmdDef { keep_selection: true, ..def("SELECTSIMILAR", &["SIM"], |c| Box::pin(qselect::selectsimilar(c))) },
    quiet(def("FIND", &[], |c| Box::pin(qselect::find(c)))),
    quiet(def("UNITS", &["UN", "DDUNITS"], |c| Box::pin(units::units(c)))),
    def("DIST", &["DI"], |c| Box::pin(inquiry::dist_cmd(c))),
    def("AREA", &["AA"], |c| Box::pin(inquiry::area(c))),
    def("MEASUREGEOM", &["MEA"], |c| Box::pin(inquiry::measuregeom(c))),
    def("ID", &[], |c| Box::pin(inquiry::id_cmd(c))),
    def("LIST", &["LI", "LS"], |c| Box::pin(inquiry::list(c))),
    def("BLOCK", &["B", "BMAKE"], |c| Box::pin(block::block(c))),
    def("ATTDEF", &["ATT", "DDATTDEF", "-ATTDEF"], |c| Box::pin(block::attdef(c))),
    CmdDef { no_repeat: true, ..def("BEDIT", &["BE"], |c| Box::pin(block::bedit(c))) },
    CmdDef { no_repeat: true, ..def("BCLOSE", &[], |c| Box::pin(block::bclose(c))) },
    CmdDef { no_repeat: true, ..def("BVSTATE", &["BVS"], |c| Box::pin(visedit::bvstate(c))) },
    def("BVHIDE", &["BVH"], |c| Box::pin(visedit::bvhide(c))),
    def("BVSHOW", &["BVSH"], |c| Box::pin(visedit::bvshow(c))),
    quiet(def("BPARAMS", &["BPM", "BLOCKPARAMS"], |c| Box::pin(blockparams::bparams_cmd(c)))),
    quiet(def("-BPARAMS", &[], |c| Box::pin(blockparams::bparams_line(c)))),
    quiet(def("PBLOCK", &["PARAMBLOCK", "PBK"], |c| Box::pin(blockparams::pblock(c)))),
    def("INSERT", &["I", "DDINSERT"], |c| Box::pin(block::insert(c))),
    // ---- pcommands.js: constraints and parameters (M4.23)
    def("GCHORIZONTAL", &[], |c| Box::pin(param::gc(c, "GCHORIZONTAL"))),
    def("GCVERTICAL", &[], |c| Box::pin(param::gc(c, "GCVERTICAL"))),
    def("GCPERPENDICULAR", &[], |c| Box::pin(param::gc(c, "GCPERPENDICULAR"))),
    def("GCPARALLEL", &[], |c| Box::pin(param::gc(c, "GCPARALLEL"))),
    def("GCTANGENT", &[], |c| Box::pin(param::gc(c, "GCTANGENT"))),
    def("GCCOINCIDENT", &[], |c| Box::pin(param::gc(c, "GCCOINCIDENT"))),
    def("GCCONCENTRIC", &[], |c| Box::pin(param::gc(c, "GCCONCENTRIC"))),
    def("GCCOLLINEAR", &[], |c| Box::pin(param::gc(c, "GCCOLLINEAR"))),
    def("GCSYMMETRIC", &[], |c| Box::pin(param::gc(c, "GCSYMMETRIC"))),
    def("GCEQUAL", &[], |c| Box::pin(param::gc(c, "GCEQUAL"))),
    def("GCFIX", &[], |c| Box::pin(param::gc(c, "GCFIX"))),
    def("GEOMCONSTRAINT", &["GCON"], |c| Box::pin(param::geomconstraint(c))),
    def("DCLINEAR", &["DCLIN"], |c| Box::pin(param::dc(c, "DCLINEAR"))),
    def("DCHORIZONTAL", &["DCHOR"], |c| Box::pin(param::dc(c, "DCHORIZONTAL"))),
    def("DCVERTICAL", &["DCVER"], |c| Box::pin(param::dc(c, "DCVERTICAL"))),
    def("DCALIGNED", &["DCALI"], |c| Box::pin(param::dc(c, "DCALIGNED"))),
    def("DCRADIUS", &["DCRAD"], |c| Box::pin(param::dc(c, "DCRADIUS"))),
    def("DCDIAMETER", &["DCDIA"], |c| Box::pin(param::dc(c, "DCDIAMETER"))),
    def("DCANGULAR", &["DCANG"], |c| Box::pin(param::dc(c, "DCANGULAR"))),
    def("DCCONVERT", &[], |c| Box::pin(param::dc(c, "DCCONVERT"))),
    def("DIMCONSTRAINT", &["DCON"], |c| Box::pin(param::dimconstraint(c))),
    def("DELCONSTRAINT", &["DELCON"], |c| Box::pin(param::delconstraint(c))),
    def("AUTOCONSTRAIN", &[], |c| Box::pin(param::autoconstrain_cmd(c))),
    quiet(def("PARAMETERS", &["PAR", "PARAMETERSMANAGER", "PARAM"], |c| Box::pin(param::parameters(c)))),
    def("-PARAMETERS", &[], |c| Box::pin(param::parameters_cl(c))),
    def("CONSTRAINTBAR", &["CBAR"], |c| Box::pin(param::constraintbar(c))),
    quiet(def("DCDISPLAY", &[], |c| Box::pin(param::dcdisplay(c)))),
    quiet(def("SWBOUT", &["SWMACRO"], |c| Box::pin(param::swbout(c)))),
    quiet(def("LIBRARY", &["LIB"], |c| Box::pin(block::library(c)))),
    def("LAYISO", &[], |c| Box::pin(layers::layiso(c))),
    quiet(def("LAYERSTATE", &["LAS"], |c| Box::pin(layerstates::layerstate(c)))),
    quiet(def("PAGESETUP", &["PSETUP"], |c| Box::pin(pagesetup::pagesetup(c)))),
    quiet(def("PLOTSTYLES", &["STYLESMANAGER", "PSTABLES"], |c| Box::pin(plotstyles::plotstyles(c)))),
    def("LAYERFILTER", &["LF"], |c| Box::pin(layerfilters::layerfilter(c))),
    quiet(def("-LAYERSTATE", &[], |c| Box::pin(layerstates::layerstate_line(c)))),
    quiet(def("XDLIST", &["XDL"], |c| Box::pin(xdata::xdlist(c)))),
    CmdDef { no_repeat: true, ..def("XDATA", &[], |c| Box::pin(xdata::xdata(c))) },
    quiet(def("REGAPP", &[], |c| Box::pin(xdata::regapp(c)))),
    quiet(def("LAYUNISO", &[], |c| Box::pin(layers::layuniso(c)))),
    def("LAYOFF", &[], |c| Box::pin(layers::by_pick(c, "LAYOFF", false, "layoff"))),
    def("LAYFRZ", &[], |c| Box::pin(layers::by_pick(c, "LAYFRZ", true, "layfrz"))),
    def("LAYMCUR", &[], |c| Box::pin(layers::laymcur(c))),
    quiet(def("LAYON", &[], |c| Box::pin(layers::all_layers(c, "LAYON", true, "layon")))),
    quiet(def("LAYTHW", &[], |c| Box::pin(layers::all_layers(c, "LAYTHW", false, "laythw")))),
    def("LAYMRG", &[], |c| Box::pin(layers::laymrg(c))),
    def("LAYDEL", &[], |c| Box::pin(layers::laydel(c))),
    def("RENAME", &["-RENAME", "REN"], |c| Box::pin(layers::rename(c))),
    quiet(def("LINETYPE", &["LT", "CELTYPE"], |c| Box::pin(layers::linetype(c)))),
    quiet(def("LTSCALE", &["LTS"], |c| Box::pin(layers::ltscale(c)))),
    quiet(def("LWEIGHT", &["LW", "LINEWEIGHT"], |c| Box::pin(layers::lweight(c)))),
    quiet(def("PURGE", &["PU"], |c| Box::pin(inquiry::purge(c)))),
    CmdDef { no_repeat: true, ..def("LAYOUT", &["LO", "NEWLAYOUT"], |c| Box::pin(layout::layout(c))) },
    def("MVIEW", &["MV"], |c| Box::pin(layout::mview(c))),
    quiet(def("VPORTS", &["VIEWPORTS"], |c| Box::pin(layout::vports(c)))),
    def("VIEWBASE", &["FLATSHOT"], |c| Box::pin(flatview::viewbase(c))),
    def("SHEETSET", &["SSM", "SHEETSETMANAGER"], |c| Box::pin(winset::sheetset(c))),
    quiet(def("SPLIT", &[], |c| Box::pin(winset::split(c)))),
    quiet(def("LINKVIEWS", &["SYNCVIEWS"], |c| Box::pin(winset::linkviews(c)))),
    quiet(def("OPENIN3D", &[], |c| Box::pin(winset::openin3d(c)))),
    quiet(def("LASSOMODE", &[], |c| Box::pin(winset::lassomode(c)))),
    quiet(def("SHORTCUTS", &["KEYS"], |c| Box::pin(winset::shortcuts(c)))),
    quiet(def("COMPARESETTINGS", &["CMPSET"], |c| Box::pin(winset::comparesettings(c)))),
    CmdDef { no_repeat: true, ..def("MSPACE", &["MS"], |c| Box::pin(layout::mspace(c))) },
    CmdDef { no_repeat: true, ..def("PSPACE", &["PS"], |c| Box::pin(layout::pspace(c))) },
    def("VPLAYER", &[], |c| Box::pin(layout::vplayer(c))),
    def("VIEWLABEL", &["VL"], |c| Box::pin(layout::viewlabel(c))),
    quiet(def("NAMEDVIEW", &["NV", "VIEWS"], |c| Box::pin(layout::namedview(c)))),
    quiet(def("UCS", &[], |c| Box::pin(ucscmd::ucs(c)))),
    quiet(def("TURNLEFT", &[], |c| Box::pin(ucscmd::quarter_turn(c, -1.0)))),
    quiet(def("TURNRIGHT", &[], |c| Box::pin(ucscmd::quarter_turn(c, 1.0)))),
    quiet(def("TURNWORLD", &[], |c| Box::pin(ucscmd::quarter_turn(c, 0.0)))),
    quiet(def("PLAN", &[], |c| Box::pin(ucscmd::plan(c)))),
    quiet(def("LWDISPLAY", &["LWT"], |c| Box::pin(ucscmd::lwdisplay(c)))),
    quiet(def("POLARANG", &[], |c| Box::pin(ucscmd::polarang(c)))),
    CmdDef { keep_selection: true, ..def("COUNT", &["BCOUNT"], |c| Box::pin(ucscmd::count(c))) },
    def("XATTACH", &["XA"], |c| Box::pin(xref::xattach(c))),
    def("XREF", &["XR", "-XREF"], |c| Box::pin(xref::xref(c))),
    def("XCLIP", &["XC"], |c| Box::pin(xref::xclip(c))),
    def("IMAGEATTACH", &["IAT", "IMAGEATT"], |c| Box::pin(pictures::imageattach(c))),
    CmdDef { no_repeat: true, ..def("IMAGE", &["IM"], |c| Box::pin(pictures::image(c))) },
    def("IMAGECLIP", &["ICL"], |c| Box::pin(pictures::imageclip(c))),
    // PUBLISH is its own command in 0.5 (layertools.js, several sheets in one PDF): not an alias of PLOT here
    def("PUBLISH", &["-PUBLISH"], |c| Box::pin(publish::publish(c))),
    quiet(def("PLOT", &["PRINT", "EXPORTPDF"], |c| Box::pin(view::plot(c)))),
    quiet(def("_PLOTWIN", &[], |c| Box::pin(view::plot_window(c)))),
    quiet(def("_PROPPICK", &[], |c| Box::pin(view::prop_pick(c)))),
    quiet(def("PROPERTIES", &["PR", "PROPS", "CH", "MO", "DDMODIFY"], |c| Box::pin(view::properties(c)))),
    quiet(def("PROPERTIESCLOSE", &["PRCLOSE"], |c| Box::pin(view::properties_close(c)))),
    quiet(def("QPMODE", &["QP"], |c| Box::pin(view::qpmode(c)))),
    CmdDef { no_repeat: true, keep_selection: true, ..def("ZOOM", &["Z"], |c| Box::pin(view::zoom(c))) },
    CmdDef { no_repeat: true, ..def("UNDO", &["U"], |c| Box::pin(view::undo(c))) },
    CmdDef { no_repeat: true, ..def("REDO", &[], |c| Box::pin(view::redo(c))) },
    // Studio Live (live.js attachUi, LV.9): holds of layers and areas, the host's padlocks
    CmdDef { keep_selection: true, ..def("LIVEHOLD", &[], |c| Box::pin(livecmd::livehold(c))) },
    CmdDef { keep_selection: true, ..def("LIVELOCK", &[], |c| Box::pin(livecmd::livelock(c, true))) },
    CmdDef { keep_selection: true, ..def("LIVEUNLOCK", &[], |c| Box::pin(livecmd::livelock(c, false))) },
    // a point cloud under the drawing (cloud-cad.js, 0.5 SG.1)
    quiet(def("POINTCLOUDATTACH", &["PCATTACH", "POINTCLOUDATT"], |c| Box::pin(cloud::pointcloudattach(c)))),
    quiet(def("POINTCLOUD", &["PC"], |c| Box::pin(cloud::pointcloud(c)))),
    // the 3D commands (commands3d.js install3d, installed last as in 0.5)
    def("EXTRUDE", &["EXT"], |c| Box::pin(solid3d::extrude(c))),
    def("SWEEP", &[], |c| Box::pin(solid3d::sweep(c))),
    def("REVOLVE", &["REV"], |c| Box::pin(solid3d::revolve(c))),
    def("BOX", &[], |c| Box::pin(solid3d::box3d(c))),
    def("WEDGE", &["WE"], |c| Box::pin(solid3d::wedge(c))),
    def("CYLINDER", &["CYL"], |c| Box::pin(solid3d::cylinder(c))),
    def("PRESSPULL", &[], |c| Box::pin(solid3d::presspull(c))),
    def("3DORBIT", &["3DO", "ORBIT"], |c| Box::pin(solid3d::orbit3d(c))),
    def("VIEW", &["-VIEW", "V"], |c| Box::pin(solid3d::view(c))),
    def("VSCURRENT", &["VS", "SHADEMODE"], |c| Box::pin(solid3d::vscurrent(c))),
    def("UNION", &["UNI"], |c| Box::pin(solid3d::union(c))),
    def("INTERSECT", &["IN"], |c| Box::pin(solid3d::intersect(c))),
    def("SUBTRACT", &["SU"], |c| Box::pin(solid3d::subtract(c))),
    def("EXPORT3D", &["3DEXPORT"], |c| Box::pin(solid3d::export3d_cmd(c))),
    def("STLOUT", &[], |c| Box::pin(solid3d::stlout(c))),
    def("OBJOUT", &[], |c| Box::pin(solid3d::objout(c))),
    def("GLBOUT", &[], |c| Box::pin(solid3d::glbout(c))),
    // lisp/install.js: APPLOAD, the hidden _LISPLOAD / _LISPEVAL, ALIASEDIT, REINIT, DELBLOCKS (the routines' own commands
    // are added while the session runs: crate::lisp)
    quiet(def("APPLOAD", &["AP"], |c| Box::pin(crate::lisp::appload(c)))),
    quiet(def("_LISPLOAD", &[], |c| Box::pin(crate::lisp::lispload(c)))),
    quiet(def("_LISPEVAL", &[], |c| Box::pin(crate::lisp::lispeval(c)))),
    quiet(def("ETRANSMIT", &["ARCHIVE", "ETR"], |c| Box::pin(pack::etransmit(c)))),
    quiet(def("GISIMPORT", &["GIS", "SHPIN"], |c| Box::pin(gisimport::gisimport(c)))),
    quiet(def("ALIASEDIT", &[], |c| Box::pin(crate::lisp::aliasedit(c)))),
    quiet(def("REINIT", &[], |c| Box::pin(crate::lisp::reinit(c)))),
    def("DELBLOCKS", &[], |c| Box::pin(crate::lisp::delblocks::delblocks(c))),
];

/// A command by name or alias with the routines' commands and the person's aliases (lisp/install.js puts them in
/// commands.js's maps): a name first (the built-in ones, then the routines'), then an alias (the person's over the
/// built-in ones).
pub fn lookup_with(name: &str, lisp: &[CmdDef], user: &[(String, String)]) -> Option<CmdDef> {
    let raw = cc_cad::js::trim(name).to_uppercase();
    if raw.starts_with(['-', '_']) {
        if let Some(c) = COMMANDS.iter().find(|c| c.name == raw) {
            return Some(*c);
        }
        if let Some(c) = lisp.iter().find(|c| c.name == raw) {
            return Some(*c);
        }
    }
    let u = raw.trim_start_matches(['_', '.', '\'', '-']);
    let by_name = |n: &str| COMMANDS.iter().find(|c| c.name == n).or_else(|| lisp.iter().find(|c| c.name == n)).copied();
    if let Some(c) = by_name(u) {
        return Some(c);
    }
    if let Some((_, target)) = user.iter().find(|(a, _)| a == u) {
        return by_name(target);
    }
    COMMANDS.iter().find(|c| c.aliases.contains(&u)).copied()
}

/// A command by name or alias (case-insensitive; a leading `_ . ' -` is ignored).
pub fn lookup(name: &str) -> Option<&'static CmdDef> {
    let raw = cc_cad::js::trim(name).to_uppercase();
    if raw.starts_with(['-', '_'])
        && let Some(c) = COMMANDS.iter().find(|c| c.name == raw)
    {
        return Some(c);
    }
    let u = raw.trim_start_matches(['_', '.', '\'', '-']);
    COMMANDS.iter().find(|c| c.name == u).or_else(|| COMMANDS.iter().find(|c| c.aliases.contains(&u)))
}

/// The names (for the CLI and tests).
pub fn names() -> Vec<&'static str> {
    COMMANDS.iter().map(|c| c.name).collect()
}

/// How a command matched a typed prefix, best first. The order is what a pick-list should show: an exact name,
/// then an exact alias (the letters the person typed *are* the command), then a name that starts with the prefix,
/// then an alias that does, then anywhere in the name, then anywhere in an alias.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Match {
    Name,
    Alias,
    NameStart,
    AliasStart,
    NameAnywhere,
    AliasAnywhere,
}

/// The commands a typed prefix could mean, best match first (`SER122`: the command line's suggestions). The prefix
/// is normalised as [`lookup`] normalises a name - trimmed, upper-cased, a leading `- . ' _` ignored - so what the list
/// offers is what the line would accept. A name starting with `_` is hidden unless the prefix does too, the same way
/// `lookup` only finds it by its exact name.
///
/// Empty prefix: nothing (a suggestion list under an empty line would be the whole catalogue).
pub fn suggest(prefix: &str, limit: usize) -> Vec<(&'static CmdDef, Match)> {
    let raw = cc_cad::js::trim(prefix);
    if raw.is_empty() {
        return Vec::new();
    }
    let upper = raw.to_uppercase();
    let hidden = upper.starts_with('_');
    let u = upper.trim_start_matches(['_', '.', '\'', '-']);
    if u.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(&'static CmdDef, Match)> = Vec::new();
    for c in COMMANDS {
        if c.name.starts_with('_') && !hidden {
            continue;
        }
        let m = if c.name == u {
            Match::Name
        } else if c.aliases.contains(&u) {
            Match::Alias
        } else if c.name.starts_with(u) {
            Match::NameStart
        } else if c.aliases.iter().any(|a| a.starts_with(u)) {
            Match::AliasStart
        } else if u.len() >= 2 && c.name.contains(u) {
            Match::NameAnywhere
        } else if u.len() >= 2 && c.aliases.iter().any(|a| a.contains(u)) {
            Match::AliasAnywhere
        } else {
            continue;
        };
        out.push((c, m));
    }
    // a stable sort by (match kind, name): the exact ones first, then alphabetical, which is a list a person can
    // learn rather than one that moves with the table's order
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.name.cmp(b.0.name)));
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The suggestions' names, for a failure message (`CmdDef` has no `Debug`).
    fn names_of(v: &[(&'static CmdDef, Match)]) -> Vec<&'static str> {
        v.iter().map(|(c, _)| c.name).collect()
    }

    /// The list offers what the line would accept, best first: an exact alias first (it *is* the command), then names
    /// that start with the prefix, then the rest.
    #[test]
    fn a_prefix_suggests_the_commands_the_line_would_accept_best_first() {
        let co = suggest("co", 8);
        assert_eq!(co.first().map(|(c, _)| c.name), Some("COPY"), "CO is COPY's alias: {:?}", names_of(&co));
        assert_eq!(co.first().map(|(_, m)| *m), Some(Match::Alias));
        // LI is LIST's own alias, so the letters typed *are* that command and it comes before LINE, which only
        // starts with them - the rule the dialog shows a person
        let li = suggest("li", 8);
        assert_eq!(li.first().map(|(c, m)| (c.name, *m)), Some(("LIST", Match::Alias)), "{:?}", names_of(&li));
        assert!(li.iter().any(|(c, m)| c.name == "LINE" && *m == Match::NameStart), "{:?}", names_of(&li));
        // every suggestion is a command `lookup` resolves by its own name
        for (c, _) in &co {
            assert_eq!(lookup(c.name).map(|l| l.name), Some(c.name));
        }
    }

    /// Case, spaces and the `-` prefix are the line's own normalisation, so "  qse " suggests QSELECT.
    #[test]
    fn a_prefix_is_normalised_the_way_a_name_is() {
        let s = suggest("  qse ", 5);
        assert_eq!(s.first().map(|(c, _)| c.name), Some("QSELECT"), "{:?}", names_of(&s));
        // the leading `-` is the line's own prefix, so the LAY* family it names is offered under it
        // 20: the family is nine commands now (LAYERSTATE joined it), so a screenful is not the whole list
        assert!(suggest("-lay", 20).iter().any(|(c, _)| c.name == "LAYOUT"), "{:?}", names_of(&suggest("-lay", 20)));
        // an empty prefix has no list, and a hidden `_NAME` is not offered unasked
        assert!(suggest("", 5).is_empty());
        assert!(suggest("   ", 5).is_empty());
        assert!(!suggest("lispl", 20).iter().any(|(c, _)| c.name.starts_with('_')), "a hidden name was offered");
        assert!(suggest("_lis", 20).iter().any(|(c, _)| c.name == "_LISPLOAD"), "typing the underscore must find it");
    }

    /// The limit is a limit, and short prefixes cannot flood the list with a one-letter "anywhere" match.
    #[test]
    fn the_list_is_bounded_and_short_prefixes_only_match_the_start() {
        assert_eq!(suggest("d", 100).len().min(100), suggest("d", 100).len());
        assert!(suggest("dim", 4).len() <= 4);
        // "e" only matches names and aliases that start with it, not every command with an e inside
        assert!(suggest("e", 100).iter().all(|(_, m)| *m <= Match::AliasStart), "{:?}", names_of(&suggest("e", 100)));
    }
}
