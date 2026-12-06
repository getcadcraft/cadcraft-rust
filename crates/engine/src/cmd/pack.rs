//! ETRANSMIT (0.12.1 ORS2.1, lane pack): pack the open drawing with its linked drawings, pictures, PDF underlays, fonts
//! and plot style table into one zip, paths made relative, the original untouched. The rules are `cc_io_cad::etransmit`;
//! the dialog and the folder are the host's (`host.etransmit` in the reference), so the command says it is not available
//! where the window has no such hook.

use crate::engine::{Ctx, R};

/// `ETRANSMIT` (ARCHIVE, ETR).
pub async fn etransmit(c: Ctx) -> R {
    if !c.sh().host.borrow_mut().open_etransmit() {
        c.print(&c.t("etransmit.absent"));
    }
    Ok(())
}
