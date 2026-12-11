//! Built-in Help: short, searchable articles and step-by-step guides, opened from the rail or the
//! main menu.

use egui::{CornerRadius, RichText, Sense, Ui, vec2};

use crate::SlideApp;
use crate::theme::{self, Tokens};

/// The Help window's state.
#[derive(Default)]
pub struct Help {
    pub open: bool,
    pub query: String,
    pub topic: usize,
}

enum Part {
    Text(&'static str),
    Steps(&'static [&'static str]),
    Tip(&'static str),
}
use Part::{Steps, Text, Tip};

struct Topic {
    group: &'static str,
    title: &'static str,
    body: &'static [Part],
}

const TOPICS: &[Topic] = &[
    Topic {
        group: "Basics",
        title: "Start a presentation",
        body: &[
            Text("The start screen offers a blank presentation, designs, starter decks, your own templates and your recent presentations."),
            Steps(&[
                "Click New presentation, or choose New presentation from the main menu (the three lines at the top left).",
                "Pick Blank, a design, a starter deck, or one of your templates.",
                "Press Ctrl+S to save. A new presentation shows Not saved beside its name until you do.",
            ]),
            Tip("Change defaults… in the main menu sets the design, slide shape and author every blank presentation starts with."),
        ],
    },
    Topic {
        group: "Basics",
        title: "The header, rail and format bar",
        body: &[
            Text(
                "Dais keeps its tools in three places. The header holds the main menu, the presentation's name and save state, Undo, Redo and Find, then Comments, Format, the theme, Export and Present.",
            ),
            Text(
                "The rail down the left edge opens a panel for each kind of tool: Insert, Draw, Design, Transitions, Animations, Slide Show, Record, Review and View. When you select a shape, picture, table, chart, diagram or video, its own button appears below the line.",
            ),
            Text(
                "The format bar under the header has the tools you use most: new slide, text style, size, bold, italic, color, alignment, lists and arranging.",
            ),
            Tip("Hover any button to see what it does. A greyed-out button's tip says what to do first."),
        ],
    },
    Topic {
        group: "Basics",
        title: "Save, export and share",
        body: &[Steps(&[
            "Ctrl+S saves. The first save asks where and in which format: PowerPoint (.pptx) works with other presentation apps.",
            "Export in the header saves a copy as PDF, PowerPoint, pictures (PNG or JPEG), an outline or an animated GIF.",
            "Print is in the main menu, with handouts and notes pages.",
        ])],
    },
    Topic {
        group: "Slides",
        title: "Add, reorder and hide slides",
        body: &[Steps(&[
            "Click New slide in the format bar, or press Ctrl+M. Its arrow picks a layout.",
            "Drag a slide in the strip on the left to move it. Right-click it to duplicate, hide or delete it.",
            "Group slides into sections from the right-click menu, so long decks stay tidy.",
        ])],
    },
    Topic {
        group: "Slides",
        title: "Text, shapes and pictures",
        body: &[
            Text("Open Insert on the rail for text boxes, shapes, pictures, tables, charts, diagrams, icons, symbols, equations, audio and video."),
            Steps(&[
                "Choose a tool, then drag on the slide to place it.",
                "Select it to see its own tools: Shape, Picture, Table, Chart or Diagram appear on the rail.",
                "The Format button in the header opens fill, outline, effects, size and text settings for the selection.",
            ]),
        ],
    },
    Topic {
        group: "Design",
        title: "Designs, colors and backgrounds",
        body: &[
            Text("Open Design on the rail to change the whole presentation's look: its design, color variants, fonts, slide size and background."),
            Tip("The Sedge design uses Young Serif headings and Public Sans text, like Dais itself."),
        ],
    },
    Topic {
        group: "Design",
        title: "Your own templates",
        body: &[
            Text(
                "Dais lists every presentation file in your templates folder. Save a .pptx file there and it shows in Templates; delete the file and it goes away.",
            ),
            Steps(&[
                "Open Templates on the rail (or Add a template… in the main menu).",
                "Click Add a template. The window shows the folder; Open folder opens it.",
                "Download a template as a PowerPoint file from a site you trust and save it into that folder.",
                "Rest the pointer on a template to flip through its slides; click it to start a new presentation from a copy.",
            ]),
            Tip("Template sites have their own terms. Many free templates ask you to credit the author."),
        ],
    },
    Topic {
        group: "Motion",
        title: "Transitions and animations",
        body: &[Steps(&[
            "Open Transitions on the rail and pick how the slide arrives. Apply to all sets it for every slide.",
            "Select a shape, open Animations and choose an entrance, emphasis, exit or motion path.",
            "The Animation pane lists every effect in order; drag to reorder and set timing.",
        ])],
    },
    Topic {
        group: "Presenting",
        title: "Present a slide show",
        body: &[
            Steps(&[
                "Click Present in the header to play from this slide, or press F5 to play from the start.",
                "With two displays, the presenter view shows your notes, the next slide and a timer.",
                "During the show: arrows move, G shows all slides, B blacks the screen, Esc ends.",
            ]),
            Tip("Slide Show on the rail sets up custom shows and rehearses timings."),
        ],
    },
    Topic {
        group: "Presenting",
        title: "Record yourself presenting",
        body: &[
            Text(
                "Record plays the slide show while your camera and microphone record you. Each slide gets its own clip, which plays by itself when the slide shows and moves on when it ends.",
            ),
            Steps(&[
                "Open Record on the rail. Camera and Microphone are on; click either to turn it off.",
                "Click From Beginning or From Current Slide. Your camera shows in the lower right while you present.",
                "Move through the slides as usual and press Esc when you're done.",
                "The clips go onto their slides; Undo takes the whole recording back off.",
            ]),
            Tip("Recording a slide again replaces its clip. Move or resize a clip like any video."),
        ],
    },
    Topic {
        group: "Presenting",
        title: "Speaker notes",
        body: &[Text(
            "Type notes in the strip below the slide. Drag its edge to make it taller. Notes print on notes pages and show in the presenter view.",
        )],
    },
    Topic {
        group: "Working together",
        title: "Comments and review",
        body: &[Steps(&[
            "Click Comments in the header to open the comments pane.",
            "Review on the rail checks spelling, accessibility and compares two versions.",
            "Your name on comments comes from Change defaults… in the main menu.",
        ])],
    },
    Topic {
        group: "Assistant",
        title: "Work with the AI Assistant",
        body: &[
            Text(
                "The Assistant reads your deck and helps you plan, write, design and review it: an agenda slide, speaker notes for every slide, tighter wording, a new layout or an accessibility check. It works with your own key for Claude, ChatGPT, Gemini or Kimi, or with a model on this computer.",
            ),
            Steps(&[
                "Click the speech bubble at the top of the rail to open the Assistant.",
                "Open AI service and key, pick a service and a model, then paste your API key and click Save key. For a model on this computer, pick Other and click Use a model on this computer.",
                "Type what you would like and click Send.",
                "When the Assistant proposes changes, read each explanation, then click Apply or Reject. Applied changes come back with one Undo (Ctrl+Z).",
            ]),
            Text(
                "Turn on Apply changes without asking to let it change the deck straight away; each set of changes is still one Undo step. The Assistant can't open, save or export files, start a slide show or change Dais's own settings.",
            ),
            Text(
                "The footer shows what this session has cost so far, estimated from list prices, with the tokens sent, received and read from the cache. Rest the pointer on it for this chat's share. A model on this computer always shows $0.00.",
            ),
            Tip(
                "Your key is kept only in Dais's settings folder, readable by your user account alone. Remove it from AI service and key at any time. Your questions and the deck's text go to the service you pick.",
            ),
        ],
    },
    Topic {
        group: "Look and feel",
        title: "Theme, light and dark",
        body: &[
            Text(
                "Click the round color button in the header, or Theme in the main menu, to pick one of the twelve Sedge themes and light or dark mode. Rest the pointer on a theme to preview it.",
            ),
            Tip("The theme changes Dais's own colors, not your slides. Your slides' look is under Design on the rail."),
        ],
    },
];

fn matches(t: &Topic, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let mut hay = format!("{} {}", t.group, t.title).to_lowercase();
    for p in t.body {
        match p {
            Text(s) | Tip(s) => hay.push_str(&s.to_lowercase()),
            Steps(list) => list.iter().for_each(|s| hay.push_str(&s.to_lowercase())),
        }
    }
    q.split_whitespace().all(|w| hay.contains(w))
}

/// Topics matching `query` (every word somewhere in the article).
pub fn matching(query: &str) -> Vec<usize> {
    (0..TOPICS.len()).filter(|i| matches(&TOPICS[*i], query)).collect()
}

fn article(ui: &mut Ui, t: &Tokens, topic: &Topic) {
    ui.label(RichText::new(topic.title).font(theme::display(20.0)).color(t.text));
    ui.add_space(6.0);
    for part in topic.body {
        match part {
            Text(s) => {
                ui.label(RichText::new(*s).font(theme::font(13.0)).color(t.text));
            }
            Steps(list) => {
                for (i, s) in list.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(format!("{}.", i + 1)).font(theme::bold(13.0)).color(t.accent));
                        ui.label(RichText::new(*s).font(theme::font(13.0)).color(t.text));
                    });
                }
            }
            Tip(s) => {
                egui::Frame::NONE.fill(t.selected).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(*s).font(theme::font(12.5)).color(t.text));
                });
            }
        }
        ui.add_space(6.0);
    }
}

/// The Help window.
pub fn window(app: &mut SlideApp, ctx: &egui::Context) {
    if !app.sedge.help.open {
        return;
    }
    let t = Tokens::get(ctx);
    let mut open = true;
    egui::Window::new("Help").id(egui::Id::unique("sedge.help")).collapsible(false).default_size(vec2(720.0, 480.0)).open(&mut open).show(
        ctx,
        |ui| {
            let st = &mut app.sedge.help;
            ui.add(egui::TextEdit::singleline(&mut st.query).hint_text("Search help").desired_width(f32::INFINITY));
            ui.add_space(6.0);
            let list = matching(&st.query);
            if !list.contains(&st.topic)
                && let Some(first) = list.first()
            {
                st.topic = *first;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(220.0);
                    egui::ScrollArea::vertical().id_salt("sedge.help.list").max_height(420.0).show(ui, |ui| {
                        let mut group = "";
                        for i in &list {
                            let topic = &TOPICS[*i];
                            if topic.group != group {
                                group = topic.group;
                                ui.add_space(4.0);
                                ui.label(RichText::new(group).font(theme::bold(11.5)).color(t.text_dim));
                            }
                            let on = st.topic == *i;
                            let (r, resp) = ui.allocate_exact_size(vec2(214.0, 26.0), Sense::click());
                            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, topic.title));
                            if on || resp.hovered() {
                                ui.painter().rect_filled(r, CornerRadius::same(6), if on { t.selected } else { t.hover });
                            }
                            ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, topic.title, theme::font(12.5), t.text);
                            if resp.clicked() {
                                st.topic = *i;
                            }
                        }
                        if list.is_empty() {
                            ui.label(RichText::new("Nothing matches. Try fewer words.").color(t.text_dim));
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("sedge.help.article").max_height(420.0).show(ui, |ui| {
                        if let Some(topic) = list.contains(&st.topic).then(|| &TOPICS[st.topic]) {
                            article(ui, &t, topic);
                        }
                    });
                });
            });
        },
    );
    if !open {
        app.sedge.help.open = false;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_needs_every_word_somewhere_in_the_article() {
        let all = super::matching("");
        let some = super::matching("template folder");
        assert!(!some.is_empty() && some.len() < all.len());
        assert!(super::matching("zzzz nothing").is_empty());
    }
}
