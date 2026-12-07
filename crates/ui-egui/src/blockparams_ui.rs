//! The block Parameters manager (0.12.1 `blockparams-ui.js`, command `BPARAMS`): one block at a time — its parameters
//! (name, type, formula, value), its visibility parameters and states, and the parameter-driven lists (`PBLOCK`'s
//! actions, grips and size tables) as counts. `BPARAMS` in the engine hands the block to `Host::block_params`; a
//! selected reference's own values are shown when one was handed over.
//!
//! The rules and the values are [`cc_cad::blockparams`]'s; this file only shows them and sends an edit back through
//! `set_param`/`remove_param`/`set_vis_expr`/`add_vis`/`add_state`/`rename_state`/`remove_state`/`set_state_when`. A
//! refused edit says why and changes nothing (the reference's `blockparams.say.error`).

use std::collections::BTreeMap;

use egui::RichText;

use cc_cad::blockparams as B;

/// The manager's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BpUi {
    /// the block and the selected reference `BPARAMS` named (None = no block editor)
    pub open: Option<(String, Option<u64>)>,
    /// the fields being typed, by key (`p:<name>`, `v:<name>`, `new.name`, …)
    pub edits: BTreeMap<String, String>,
    /// the last answer or refusal
    pub note: String,
}

impl BpUi {
    fn edit(&mut self, key: &str, fallback: &str) -> &mut String {
        self.edits.entry(key.to_string()).or_insert_with(|| fallback.to_string())
    }
}

/// What a button asked for.
enum Act {
    SetParam(String, String),
    RemoveParam(String),
    SetVis(String, String),
    AddVis(String),
    AddState(String, String),
    RemoveState(String, String),
    Close,
}

fn t(k: &str, vars: &[(&str, String)]) -> String {
    crate::edit::lang_text(k, vars)
}

/// Draw the manager when `BPARAMS` opened it.
pub fn window(app: &mut crate::UiApp, ctx: &egui::Context) {
    // the engine's hand-off: `Host::block_params` sets this on the frame the command runs
    if app.bp.open.is_none()
        && let Some(ed) = app.editor.as_mut()
    {
        let handed = ed.hs.borrow_mut().bp_open.take();
        app.bp.open = handed;
        if app.bp.open.is_some() {
            app.bp.edits.clear();
            app.bp.note.clear();
        }
    }
    let Some((name, reference)) = app.bp.open.clone() else { return };
    let Some(ed) = app.editor.as_mut() else {
        app.bp.open = None;
        return;
    };
    let doc = ed.eng.doc().clone();
    let Some(blk) = doc.blocks.get(&name).cloned() else {
        app.bp.open = None;
        return;
    };
    let bp = blk.bp.clone().unwrap_or_default();
    let refbp: Option<B::RefBp> = reference.and_then(|id| doc.get(id)).and_then(|e| e.get("bp")).map(|v| B::RefBp {
        vals: v.get("vals").and_then(serde_json::Value::as_object).cloned().unwrap_or_default(),
        vis: v.get("vis").and_then(serde_json::Value::as_object).cloned().unwrap_or_default(),
    });
    let resolved = B::resolve_bp(&bp, refbp.as_ref());
    let tk = app.tokens;
    let mut open = true;
    let mut act: Option<Act> = None;
    egui::Window::new(t("bpm.title", &[("name", name.clone())]))
        .id(egui::Id::unique("cc_bp_manager"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .default_height(420.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // ---- parameters
                ui.label(RichText::new(t("bpm.params", &[])).strong());
                if bp.params.is_empty() {
                    ui.label(RichText::new(t("bpm.params.none", &[])).small().color(tk.text_dim));
                }
                egui::Grid::new("bpm_params").striped(true).num_columns(5).show(ui, |ui| {
                    for p in &bp.params {
                        ui.label(&p.name);
                        ui.label(p.kind_str());
                        let sk = format!("p:{}", p.name);
                        let mut v = app.bp.edits.get(&sk).cloned().unwrap_or_else(|| p.expr.clone());
                        if ui.add(egui::TextEdit::singleline(&mut v).desired_width(140.0)).changed() {
                            app.bp.edits.insert(sk.clone(), v.clone());
                        }
                        let val = resolved.value(&p.name);
                        let err = resolved.errors.iter().find(|(n, _)| n == &p.name).map(|(_, e)| e.clone());
                        if let Some(e) = err {
                            ui.label(RichText::new(e).small().color(egui::Color32::from_rgb(0xc0, 0x30, 0x30)));
                        } else {
                            ui.label(val.map_or_else(String::new, |x| {
                                let mut s = format!("{x:.4}");
                                while s.ends_with('0') {
                                    s.pop();
                                }
                                if s.ends_with('.') {
                                    s.pop();
                                }
                                s
                            }));
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button(t("bpm.apply", &[])).clicked() {
                                act = Some(Act::SetParam(p.name.clone(), v.clone()));
                            }
                            if ui.small_button(t("bpm.remove", &[("name", p.name.clone())])).clicked() {
                                act = Some(Act::RemoveParam(p.name.clone()));
                            }
                        });
                        ui.end_row();
                    }
                });
                // add a parameter
                ui.horizontal(|ui| {
                    let n = app.bp.edit("new.name", "").clone();
                    let e = app.bp.edit("new.expr", "").clone();
                    let mut n2 = n;
                    let mut e2 = e;
                    ui.label(t("bpm.new.name", &[]));
                    if ui.add(egui::TextEdit::singleline(&mut n2).desired_width(100.0)).changed() {
                        app.bp.edits.insert("new.name".into(), n2.clone());
                    }
                    ui.label(t("bpm.new.expr", &[]));
                    if ui.add(egui::TextEdit::singleline(&mut e2).desired_width(140.0)).changed() {
                        app.bp.edits.insert("new.expr".into(), e2.clone());
                    }
                    if ui.small_button(t("bpm.add", &[])).clicked() && !n2.trim().is_empty() && !e2.trim().is_empty() {
                        act = Some(Act::SetParam(n2.trim().to_string(), e2.trim().to_string()));
                        app.bp.edits.remove("new.name");
                        app.bp.edits.remove("new.expr");
                    }
                });
                // ---- visibility parameters
                ui.add_space(8.0);
                ui.label(RichText::new(t("bpm.vis", &[])).strong());
                for v in &bp.vis {
                    let state = resolved.state(&v.name).unwrap_or("");
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&v.name).strong());
                        ui.label(RichText::new(t("bpm.vis.now", &[("state", state.to_string())])).small().color(tk.text_dim));
                    });
                    let sk = format!("v:{}", v.name);
                    let mut ex = app.bp.edits.get(&sk).cloned().unwrap_or_else(|| v.expr.clone().unwrap_or_default());
                    ui.horizontal(|ui| {
                        ui.label(t("bpm.vexpr", &[]));
                        if ui.add(egui::TextEdit::singleline(&mut ex).desired_width(180.0)).changed() {
                            app.bp.edits.insert(sk.clone(), ex.clone());
                        }
                        if ui.small_button(t("bpm.apply", &[])).clicked() {
                            act = Some(Act::SetVis(v.name.clone(), ex.clone()));
                        }
                    });
                    for st in &v.states {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("• {} ({})", st.name, st.show.len())).small());
                            if ui.small_button("×").clicked() {
                                act = Some(Act::RemoveState(v.name.clone(), st.name.clone()));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        let sk = format!("newstate:{}", v.name);
                        let mut ns = app.bp.edits.get(&sk).cloned().unwrap_or_default();
                        if ui.add(egui::TextEdit::singleline(&mut ns).desired_width(100.0)).changed() {
                            app.bp.edits.insert(sk.clone(), ns.clone());
                        }
                        if ui.small_button(t("bpm.addstate", &[])).clicked() && !ns.trim().is_empty() {
                            act = Some(Act::AddState(v.name.clone(), ns.trim().to_string()));
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let mut nv = app.bp.edits.get("new.vis").cloned().unwrap_or_default();
                    if ui.add(egui::TextEdit::singleline(&mut nv).desired_width(120.0)).changed() {
                        app.bp.edits.insert("new.vis".into(), nv.clone());
                    }
                    if ui.small_button(t("bpm.addvis", &[])).clicked() && !nv.trim().is_empty() {
                        act = Some(Act::AddVis(nv.trim().to_string()));
                    }
                });
                // ---- the driven lists
                ui.add_space(8.0);
                ui.label(RichText::new(t("pb.bpm.title", &[])).strong());
                ui.label(
                    RichText::new(
                        t("pb.bpm.none", &[])
                            + &format!("  actions {} · grips {} · tables {}", bp.acts.len(), bp.grips.len(), bp.tables.len()),
                    )
                    .small()
                    .color(tk.text_dim),
                );
                if let Some(r) = reference {
                    ui.add_space(6.0);
                    ui.label(RichText::new(t("bpm.ref", &[])).strong());
                    ui.label(RichText::new(format!("#{r}")).small().color(tk.text_dim));
                }
                if !app.bp.note.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&app.bp.note).small().color(tk.text_dim));
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(crate::shell::Btn::new(t("bpm.close", &[]))).clicked() {
                    act = Some(Act::Close);
                }
            });
        });
    if !open {
        act = Some(Act::Close);
    }
    let Some(act) = act else { return };
    let mut save = false;
    match act {
        Act::Close => app.bp.open = None,
        Act::SetParam(n, e) => {
            let mut b = bp.clone();
            let r = B::set_param(&mut b, &n, &e, None);
            if r.ok {
                save = true;
                app.bp.note = t("bpm.said.changed", &[("name", n)]);
            } else {
                app.bp.note = t("blockparams.say.error", &[("why", r.error.unwrap_or_default())]);
            }
            if save {
                app.bp.open = Some((name.clone(), reference));
                define(&mut app.editor, &blk, b);
            }
        }
        Act::RemoveParam(n) => {
            let mut b = bp.clone();
            if B::remove_param(&mut b, &n).ok {
                define(&mut app.editor, &blk, b);
                app.bp.note = t("bpm.said.removed", &[("name", n)]);
            }
        }
        Act::SetVis(n, e) => {
            let mut b = bp.clone();
            if B::set_vis_expr(&mut b, &n, &e).ok {
                define(&mut app.editor, &blk, b);
                app.bp.note = t("bpm.said.changed", &[("name", n)]);
            }
        }
        Act::AddVis(n) => {
            let mut b = bp.clone();
            if B::add_vis(&mut b, &n, t("bpm.state.first", &[]).as_str()).ok {
                define(&mut app.editor, &blk, b);
                app.bp.note = t("bpm.said.added", &[("name", n)]);
            }
        }
        Act::AddState(v, n) => {
            let mut b = bp.clone();
            let from = b.vis.iter().find(|x| x.name == v).and_then(|x| x.def.clone());
            if B::add_state(&mut b, &v, &n, B::StateFill::Copy, from.as_deref(), None).ok {
                define(&mut app.editor, &blk, b);
                app.bp.note = t("bpm.said.added", &[("name", n)]);
            }
        }
        Act::RemoveState(v, n) => {
            let mut b = bp.clone();
            if B::remove_state(&mut b, &v, &n).ok {
                define(&mut app.editor, &blk, b);
                app.bp.note = t("bpm.said.removed", &[("name", n)]);
            }
        }
    }
}

fn define(editor: &mut Option<crate::edit::Editor>, blk: &cc_cad::Block, bp: B::BlockParams) {
    let Some(ed) = editor.as_mut() else { return };
    let mut b = blk.clone();
    b.bp = B::has_bp(Some(&bp)).then_some(bp);
    let mut doc = ed.eng.doc_mut();
    let _ = doc.define_block(&b);
}
