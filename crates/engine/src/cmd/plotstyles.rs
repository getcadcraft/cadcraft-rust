//! PLOTSTYLES (STYLESMANAGER, PSTABLES), CadCraft 0.6 DC.14 / 0.12.1 ORS3.2: the plot style table editor. The
//! reference's command only opens the dialog (`c.host.plotStyles(current)` and then says it closed when a table was
//! chosen), so this one hands the request to the host; the tables themselves are `cc_io_cad::plotstyle` and ride the
//! drawing in its own block.

use cc_io_cad::plotstyle;

use crate::engine::{Ctx, Pick, R};

/// `PLOTSTYLES` (STYLESMANAGER, PSTABLES).
pub async fn plotstyles(c: Ctx) -> R {
    let current = {
        let sh = c.sh();
        let d = sh.doc.borrow();
        let ps = plotstyle::clean_plot_styles(d.meta.get("plotStyles"));
        let sheet = d.layouts.iter().find(|l| l.space == d.space).map(|l| l.name.clone());
        plotstyle::style_name_for(&ps, sheet.as_deref())
    };
    let picked = c.sh().host.borrow_mut().plot_styles(&current);
    match picked {
        Pick::Unsupported => c.print(&c.t("plotstyle.cmd.browser")),
        Pick::Now(Some(_)) => c.print(&c.t("plotstyle.cmd.done")),
        Pick::Now(None) | Pick::Later => {}
    }
    Ok(())
}
