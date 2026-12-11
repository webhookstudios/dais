use super::{Icon, SlideApp, Ui, big, big_button, big_button_ex, group, json, rows, run};

// ---------- Slide Show / Record / Review / View ----------

pub(super) fn slide_show(app: &mut SlideApp, ui: &mut Ui) {
    group(ui, |ui| {
        if big_button(ui, Icon::PlayFromStart, "Play from\nStart", true).clicked() {
            app.start_show(app.show_start_index(), false);
        }
        if big_button(ui, Icon::PlayFromCurrent, "Play from\nCurrent Slide", true).clicked() {
            let i = app.session.active().map(|d| d.selection.slide).unwrap_or(0);
            app.start_show(i, false);
        }
        let on = app.ui.presenter_view;
        if big_button_ex(ui, Icon::PresenterView, "Presenter\nView", true, false, on).0.clicked() {
            app.ui.presenter_view = !on;
        }
        big(app, ui, Icon::CustomShow, "Custom\nShow", "app.dialog", json!({"id": "customShow"}));
    });
    group(ui, |ui| {
        big(app, ui, Icon::SetUpShow, "Set Up\nSlide Show", "app.dialog", json!({"id": "setupShow"}));
        let hidden = app.session.active().and_then(|d| d.current_slide().map(|s| s.hidden)).unwrap_or(false);
        if big_button_ex(ui, Icon::HideSlide, "Hide\nSlide", true, false, hidden).0.clicked() {
            run(app, "slide.hide", json!({}));
        }
    });
    group(ui, |ui| {
        if big_button(ui, Icon::RehearseTimings, "Rehearse\nTimings", true).clicked() {
            app.start_show(app.show_start_index(), false);
            if let Some(s) = app.show.as_mut() {
                s.rehearse = true;
            }
        }
        let can = app.can_record();
        let r = big_button(ui, Icon::Record, "Record", can);
        let r = r.on_hover_text(if can {
            "Present from this slide while your camera and microphone record; each slide gets its clip"
        } else {
            "Recording needs the desktop app"
        });
        if r.clicked() {
            run(app, "app.record", json!({"from": "current"}));
        }
    });
    group(ui, |ui| {
        rows(ui, |ui| {
            let mut use_t = app.session.active().is_none_or(|d| d.doc.show.use_timings);
            if ui.checkbox(&mut use_t, "Use Timings").changed() {
                run(app, "show.setup", json!({"useTimings": use_t}));
            }
            let mut narr = app.session.active().is_none_or(|d| !d.doc.show.without_narration);
            if ui.checkbox(&mut narr, "Play Narrations").changed() {
                run(app, "show.setup", json!({"noNarration": !narr}));
            }
            let mut mc = app.session.active().is_none_or(|d| d.doc.show.show_media_controls);
            if ui.checkbox(&mut mc, "Show Media Controls").changed() {
                run(app, "show.setup", json!({"showMediaControls": mc}));
            }
        });
    });
}

pub(super) fn record(app: &mut SlideApp, ui: &mut Ui) {
    let can = app.can_record();
    let why = "Recording needs the desktop app";
    group(ui, |ui| {
        // Camera and Microphone: switches that stay lit while on.
        for (icon, label, on_tip, off_tip, camera) in [
            (
                Icon::Cameo,
                "Camera",
                "Camera on: your picture is recorded with each slide (click to turn it off)",
                "Camera off: no picture is recorded (click to turn it on)",
                true,
            ),
            (
                Icon::Audio,
                "Microphone",
                "Microphone on: your voice is recorded with each slide (click to turn it off)",
                "Microphone off: no sound is recorded (click to turn it on)",
                false,
            ),
        ] {
            let on = if camera { app.ui.record_camera } else { app.ui.record_microphone };
            let r = big_button(ui, icon, label, can);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, can, on, label));
            if on && can {
                let t = crate::theme::Tokens::get(ui.ctx());
                ui.painter().rect_stroke(r.rect.shrink(1.0), egui::CornerRadius::same(4), egui::Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
            }
            let r = r.on_hover_text(if !can {
                why
            } else if on {
                on_tip
            } else {
                off_tip
            });
            if r.clicked() {
                if camera {
                    app.ui.record_camera = !on;
                } else {
                    app.ui.record_microphone = !on;
                }
            }
        }
    });
    group(ui, |ui| {
        let both_off = !app.ui.record_camera && !app.ui.record_microphone;
        let r = big_button(ui, Icon::PlayFromStart, "From\nBeginning", can && !both_off);
        let r = r.on_hover_text(if can { "Record the slide show from the first slide" } else { why });
        if r.clicked() {
            run(app, "app.record", json!({"from": "beginning"}));
        }
        let r = big_button(ui, Icon::PlayFromCurrent, "From\nCurrent Slide", can && !both_off);
        let r = r.on_hover_text(if can { "Record the slide show from this slide" } else { why });
        if r.clicked() {
            run(app, "app.record", json!({"from": "current"}));
        }
    });
    group(ui, |ui| {
        if big_button(ui, Icon::Help, "Learn\nMore", true).clicked() {
            app.open_url(dais_engine::links::APP_PAGE);
        }
    });
}
