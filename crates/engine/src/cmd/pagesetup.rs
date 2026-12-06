//! PAGESETUP (PSETUP), CadCraft 0.12.1 ORS3.1: the named page setups kept in the drawing. The reference's command only
//! opens the dialog (`c.host.pageSetup`), so this one hands the request to the host and says it is not available where
//! there is no window; the record itself is `cc_io_cad::pagesetup` and travels in the drawing by itself.

use crate::engine::{Ctx, R};

/// `PAGESETUP` (PSETUP).
pub async fn pagesetup(c: Ctx) -> R {
    if !c.sh().host.borrow_mut().page_setup() {
        c.print(&c.t("pagesetup.absent"));
    }
    Ok(())
}
