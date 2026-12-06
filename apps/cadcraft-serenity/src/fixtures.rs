//! The repository's test fixtures, embedded.
//!
//! The app's tests read four files from the checkout: `sample/plan.dxf`, the two loader fixtures under
//! `crates/io-cad/tests/data/`, and the launcher entry and icons under `ports/serenity/appicons/`. That works on a
//! developer machine and not where the checkout is absent — and the suite is also built for x86_64-unknown-serenity and
//! run *inside* SerenityOS (SER157), where `env!("CARGO_MANIFEST_DIR")` names a path that does not exist there.
//!
//! So the files are `include_bytes!`d, and a test that needs a *path* (the engine's open path, the picker's result)
//! gets one materialised in the target's temp directory. The loading code still runs for real: the bytes are the
//! repository's, byte for byte.

pub(crate) const PLAN_DXF: &[u8] = include_bytes!("../sample/plan.dxf");
pub(crate) const SAVE_FIXTURE: &[u8] = include_bytes!("../../../crates/io-cad/tests/data/save-fixture.json");
pub(crate) const BASE_PLAN: &[u8] = include_bytes!("../../../crates/io-cad/tests/data/base-plan.dxf");
pub(crate) const LAUNCHER_AF: &str = include_str!("../../../ports/serenity/appicons/CadCraft.af");
pub(crate) const ICON_16: &[u8] = include_bytes!("../../../ports/serenity/appicons/app-cadcraft-16.png");
pub(crate) const ICON_32: &[u8] = include_bytes!("../../../ports/serenity/appicons/app-cadcraft-32.png");

/// A path to `bytes` under the temp directory, written on first use. The name says which fixture, so a second call
/// with different bytes for the same name is a mistake the test would see as a stale file, not silently pass.
pub(crate) fn path(name: &str, bytes: &[u8]) -> String {
    let dir = std::env::temp_dir().join("cadcraft-fixtures");
    if std::fs::create_dir_all(&dir).is_err() {
        // the caller's `expect` reports it: a fixture that cannot be written is a broken test environment
        return dir.join(name).to_string_lossy().into_owned();
    }
    let file = dir.join(name);
    if std::fs::read(&file).map(|have| have != bytes).unwrap_or(true) {
        let _ = std::fs::write(&file, bytes);
    }
    file.to_string_lossy().into_owned()
}

/// `sample/plan.dxf` as a path.
pub(crate) fn plan_dxf() -> String {
    path("plan.dxf", PLAN_DXF)
}

/// The fixture with two sheets and their viewports, as a path.
pub(crate) fn save_fixture() -> String {
    path("save-fixture.json", SAVE_FIXTURE)
}

/// The plan the loader's own tests open, as a path.
pub(crate) fn base_plan() -> String {
    path("base-plan.dxf", BASE_PLAN)
}
