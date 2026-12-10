use super::arrange::arrange_group;
use super::{Icon, SlideApp, Ui, big, big_button, group, json};

pub(super) fn chart_design(app: &mut SlideApp, ui: &mut Ui) {
    group(ui, |ui| {
        let r = big_button(ui, Icon::ChangeChartType, "Change\nChart Type", true);
        // Each type as a picture; a click replaces the chart's type, keeping its data.
        egui::Popup::menu(&r).show(|ui| {
            let id = app.session.active().and_then(|d| d.selection.shapes.first().copied());
            if id.is_some() {
                crate::sedge::chart_data::gallery(app, ui, id);
            }
        });
        big(app, ui, Icon::EditData, "Edit\nData", "app.dialog", json!({"id": "chartData"}));
    });
    arrange_group(app, ui);
}
