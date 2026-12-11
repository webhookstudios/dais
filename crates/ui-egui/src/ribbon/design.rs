use super::{
    Align2, Color32, CornerRadius, Icon, Rect, Sense, SlideApp, Stroke, Tokens, Ui, big, big_button, enabled, group, json, pos2, run, scheme,
    small_button, theme, vec2, widgets,
};

// ---------- Design ----------

/// Render the Design tab's themes, variants, colours, fonts, effects, background, and slide
/// size controls.
pub(super) fn design(app: &mut SlideApp, ui: &mut Ui) {
    let themes = dais_model::theme::builtin_themes();
    let cur = app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.theme.name.clone())).unwrap_or_default();
    group(ui, |ui| {
        let sel = themes.iter().position(|th| th.name == cur);
        let names: Vec<String> = themes.iter().map(|t| t.name.clone()).collect();
        // A row of designs (the current one always among them), the rest under More Designs, so
        // the gallery never pushes the Variants, Colors and Effects off the toolbar.
        const INLINE: usize = 6;
        let mut shown: Vec<usize> = (0..themes.len().min(INLINE)).collect();
        if let Some(c) = sel.filter(|c| *c >= INLINE) {
            shown[INLINE - 1] = c;
        }
        let mut picked = widgets::gallery(
            ui,
            shown.len(),
            vec2(84.0, 56.0),
            sel.and_then(|c| shown.iter().position(|&i| i == c)),
            |p, r, k| {
                if let Some(th) = shown.get(k).and_then(|&i| themes.get(i)) {
                    paint_theme_tile(p, r, th);
                }
            },
            |k| shown.get(k).and_then(|&i| names.get(i)).cloned().unwrap_or_default(),
        )
        .and_then(|k| shown.get(k).copied());
        if themes.len() > INLINE {
            ui.menu_button("More Designs", |ui| {
                for row in (0..themes.len()).collect::<Vec<_>>().chunks(4) {
                    ui.horizontal(|ui| {
                        for &i in row {
                            ui.vertical(|ui| {
                                ui.set_width(110.0);
                                if widgets::gallery(
                                    ui,
                                    1,
                                    vec2(108.0, 66.0),
                                    (sel == Some(i)).then_some(0),
                                    |p, r, _| {
                                        if let Some(th) = themes.get(i) {
                                            paint_theme_tile(p, r, th);
                                        }
                                    },
                                    |_| names.get(i).cloned().unwrap_or_default(),
                                )
                                .is_some()
                                {
                                    picked = Some(i);
                                    ui.close();
                                }
                                ui.add(egui::Label::new(egui::RichText::new(names.get(i).cloned().unwrap_or_default()).small()).selectable(false));
                            });
                        }
                    });
                }
            });
        }
        if let Some(n) = picked.and_then(|i| names.get(i)) {
            run(app, "design.theme", json!({"name": n}));
        }
        if small_button(ui, Icon::Themes, "Browse for Themes…", enabled(app, "design.browseTheme"), false).clicked() {
            run(app, "app.browseThemeDialog", json!({}));
        }
    });
    // Variants: the current theme in its four colour variations.
    if let Some(th) = app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.theme.clone())) {
        let variants = dais_model::theme::theme_variants(&th);
        let tiles: Vec<dais_model::Theme> = variants.iter().map(|c| dais_model::Theme { colors: c.clone(), ..th.clone() }).collect();
        let names: Vec<String> = variants.iter().map(|c| c.name.clone()).collect();
        let sel = variants.iter().position(|c| c.colors == th.colors.colors);
        group(ui, |ui| {
            if let Some(i) = widgets::gallery(
                ui,
                tiles.len(),
                vec2(84.0, 56.0),
                sel,
                |p, r, i| {
                    if let Some(t) = tiles.get(i) {
                        paint_theme_tile(p, r, t);
                    }
                },
                |i| names.get(i).cloned().unwrap_or_default(),
            ) {
                run(app, "design.variant", json!({"index": i}));
            }
        });
    }
    group(ui, |ui| {
        let r = big_button(ui, Icon::Colors, "Colors", true);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Colors"));
        egui::Popup::menu(&r).width(240.0).show(|ui| {
            for cs in dais_model::theme::builtin_color_schemes() {
                ui.horizontal(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(vec2(220.0, 20.0), Sense::click());
                    let p = ui.painter();
                    for (k, c) in cs.colors.iter().take(10).skip(2).enumerate() {
                        p.rect_filled(
                            Rect::from_min_size(rect.min + vec2(k as f32 * 12.0, 3.0), vec2(11.0, 14.0)),
                            CornerRadius::ZERO,
                            theme::to_color32(*c),
                        );
                    }
                    p.text(rect.min + vec2(104.0, 10.0), Align2::LEFT_CENTER, &cs.name, theme::font(12.0), Tokens::get(ui.ctx()).text);
                    if resp.clicked() {
                        run(app, "design.colors", json!({"name": cs.name}));
                        ui.close();
                    }
                });
            }
            ui.separator();
            if ui.button("Customize Colors…").clicked() {
                run(app, "design.colors", json!({}));
                ui.close();
            }
        });
        let r = big_button(ui, Icon::Fonts, "Fonts", true);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Fonts"));
        egui::Popup::menu(&r).width(220.0).show(|ui| {
            for fs in dais_model::theme::builtin_font_schemes() {
                if ui.button(format!("{}\n   {} / {}", fs.name, fs.major.latin, fs.minor.latin)).clicked() {
                    run(app, "design.fonts", json!({"name": fs.name}));
                }
            }
            ui.separator();
            if ui.button("Customize Fonts…").clicked() {
                run(app, "design.fonts", json!({}));
                ui.close();
            }
        });
        let r = big_button(ui, Icon::ShapeEffects, "Effects", true);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Effects"));
        egui::Popup::menu(&r).width(180.0).show(|ui| {
            for fs in dais_model::theme::builtin_format_schemes() {
                if ui.button(&fs.name).clicked() {
                    run(app, "design.effects", json!({"name": fs.name}));
                    ui.close();
                }
            }
        });
        let r = big_button(ui, Icon::BackgroundStyles, "Background\nStyles", true);
        egui::Popup::menu(&r).show(|ui| {
            egui::Grid::new("bgstyles").show(ui, |ui| {
                let sc = scheme(app);
                for i in 1..=12 {
                    let slots = [dais_color::SchemeSlot::Lt1, dais_color::SchemeSlot::Lt2, dais_color::SchemeSlot::Dk2, dais_color::SchemeSlot::Dk1];
                    let base = theme::to_color32(sc.get(slots[(i - 1) % 4]));
                    let shade = match (i - 1) / 4 {
                        0 => base,
                        1 => base.lerp_to_gamma(Color32::GRAY, 0.15),
                        _ => base.lerp_to_gamma(Color32::BLACK, 0.12),
                    };
                    let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::click());
                    ui.painter().rect(rect, CornerRadius::same(2), shade, Stroke::new(1.0, Tokens::get(ui.ctx()).border), egui::StrokeKind::Inside);
                    if resp.on_hover_text(format!("Style {i}")).clicked() {
                        run(app, "design.background", json!({"style": i, "all": true}));
                        ui.close();
                    }
                    if i % 4 == 0 {
                        ui.end_row();
                    }
                }
            });
            if ui.button("Reset Slide Background").clicked() {
                run(app, "design.background", json!({"reset": true}));
            }
        });
    });
    group(ui, |ui| {
        let r = big_button(ui, Icon::SlideSize, "Slide\nSize", true);
        egui::Popup::menu(&r).show(|ui| {
            if ui.button("Standard (4:3)").clicked() {
                run(app, "design.slideSize", json!({"preset": "standard"}));
            }
            if ui.button("Widescreen (16:9)").clicked() {
                run(app, "design.slideSize", json!({"preset": "widescreen"}));
            }
            if ui.button("Page Setup…").clicked() {
                app.dialog = Some(crate::dialogs::Dialog::new("slideSize"));
            }
        });
        big(app, ui, Icon::FormatBackground, "Format\nBackground", "view.pane", json!({"pane": "background"}));
    });
    group(ui, |ui| {
        big(app, ui, Icon::DesignIdeas, "Design\nIdeas", "view.pane", json!({"pane": "designer"}));
    });
}

pub fn paint_theme_tile(p: &egui::Painter, r: Rect, th: &dais_model::Theme) {
    // The design itself: its title slide rendered once per theme (colors, fonts and art), with
    // the theme's name as the title.
    let key = format!("{}|{:?}|{}|{}", th.name, th.colors.colors, th.fonts.major.latin, th.fonts.minor.latin);
    let id = egui::Id::unique(("theme-tile", key.as_str()));
    let ctx = p.ctx().clone();
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).or_else(|| {
        let mut deck = dais_model::defaults::blank_presentation(dais_model::defaults::WIDE, th.clone(), true);
        let slide = std::sync::Arc::make_mut(deck.slides.first_mut()?);
        for (i, shape) in slide.shapes.iter_mut().enumerate() {
            let text = if i == 0 { th.name.as_str() } else { "Subtitle" };
            if let Some(body) = shape.text.as_mut() {
                body.paragraphs = vec![dais_model::text::Paragraph::new(text)];
            }
        }
        let opts = dais_render::RenderOpts { scale: 400.0 / 960.0, size: Some((400, 225)), threads: 0, ..Default::default() };
        let img = dais_render::render_slide(&deck, 0, &opts);
        let tex = ctx.load_texture(format!("theme-tile-{}", th.name), crate::textures::to_color_image(&img, false), egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    });
    match tex {
        Some(tex) => {
            p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, Color32::from_black_alpha(40)), egui::StrokeKind::Inside);
        }
        None => {
            let bg = theme::to_color32(th.colors.get(dais_color::SchemeSlot::Lt1));
            let fg = theme::to_color32(th.colors.get(dais_color::SchemeSlot::Dk1));
            p.rect(r, CornerRadius::same(2), bg, Stroke::new(1.0, Color32::from_gray(200)), egui::StrokeKind::Inside);
            p.text(r.min + vec2(8.0, r.height() * 0.42), Align2::LEFT_CENTER, "Aa", theme::font(r.height() * 0.38), fg);
        }
    }
}
