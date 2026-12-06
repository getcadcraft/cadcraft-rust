//! GISIMPORT (0.12.1 ORS2.3, lane pack): bring a shapefile (.shp + .dbf, optional .prj) or a GeoJSON file in as points,
//! polylines and closed polylines. The readers and the plan/apply rules are `cc_io_cad::gis_import`; the file picker and
//! the one dialog are the host's (`host.gisImport` in the reference).

use crate::engine::{Ctx, R};

/// `GISIMPORT` (GIS, SHPIN).
pub async fn gisimport(c: Ctx) -> R {
    if !c.sh().host.borrow_mut().open_gis_import() {
        c.print(&c.t("gisimp.absent"));
    }
    Ok(())
}
