// src/widgets.rs
use eframe::egui;
use egui::Window;
use crate::ActionButtonId;

// pub fn icon_button(ui: &mut egui::Ui, id: ActionButtonId, icon: &str, icon_vert_offset :f32, text: &str, tooltip: Option<&str>, enabled: bool) -> egui::Response {
//     let sense = if enabled {
//         egui::Sense::click()
//     } else {
//         egui::Sense::hover()
//     };

//     // 1. Affichage unique du contenu dans un cadre avec marges
//     let inner = egui::Frame::default()
//         .fill(egui::Color32::TRANSPARENT)
//         .inner_margin(egui::Margin::symmetric(8, 4))
//         .corner_radius(ui.visuals().widgets.inactive.corner_radius)
//         .show(ui, |ui| {
//             ui.set_min_width(0.0);
//             ui.horizontal(|ui| {
//                 ui.spacing_mut().item_spacing.x = 6.0;
//                 ui.vertical(|ui| {
//                     ui.add_space(icon_vert_offset);
//                     ui.label(icon);
//                 });
//                 ui.label(text);
//             });
//         });

//     // 2. Association de l'interaction sur la zone occupée
//     // let id = ui.make_persistent_id(id);
//     let widget_id = ui.scope_id().with(id as usize);
//     let mut response = ui.interact(inner.response.rect, widget_id, sense);

//     // Ajout du tooltip si fourni et que le bouton n'est pas désactivé
//     if let Some(tip) = tooltip {
//         if enabled {
//             // response.clone().on_hover_text(tip);
//             response = response.on_hover_text(tip);
//         }
//     }

//     let is_hovered = response.hovered() && enabled;
//     if is_hovered {
//         ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        
//         // 3. Dessin du fond et de la bordure au survol
//         let visuals = ui.visuals().widgets.hovered;

//         // Choix d'une couleur semi-transparente adaptée au mode (clair/sombre)
//         let semi_transparent_bg = if ui.visuals().dark_mode {
//             egui::Color32::from_black_alpha(80) // Noir transparent en mode sombre
//         } else {
//             egui::Color32::from_white_alpha(120) // Blanc transparent en mode clair
//         };

//         ui.painter().rect_filled(response.rect, visuals.corner_radius, semi_transparent_bg);
//         // ui.painter().rect_filled(response.rect, visuals.corner_radius, visuals.bg_fill);

//         ui.painter().rect_stroke(response.rect, visuals.corner_radius, visuals.bg_stroke, egui::StrokeKind::Inside);
        
//         inner.response.ctx.request_repaint();
//     }

//     response
// }

// pub fn icon_button(ui: &mut egui::Ui, id: ActionButtonId, icon: &str, icon_vert_offset :f32, text: &str, tooltip: Option<&str>, enabled: bool) -> egui::Response {
//     let sense = if enabled {
//         egui::Sense::click()
//     } else {
//         egui::Sense::hover()
//     };

//     let widget_id = ui.scope_id().with(id as usize);

//     // Utilisation de allocate_ui pour que le bouton ne prenne que la place strictement nécessaire
//     let inner_response = ui.allocate_ui(egui::vec2(0.0, 0.0), |ui| {
//         egui::Frame::default()
//             .fill(egui::Color32::TRANSPARENT)
//             .inner_margin(egui::Margin::symmetric(8, 4))
//             .corner_radius(ui.visuals().widgets.inactive.corner_radius)
//             .show(ui, |ui| {
//                 ui.horizontal(|ui| {
//                     ui.spacing_mut().item_spacing.x = 6.0;
//                     ui.vertical(|ui| {
//                         ui.add_space(icon_vert_offset);
//                         ui.label(icon);
//                     });
//                     ui.label(text);
//                 });
//             })
//             .response
//     });

//     let rect = inner_response.inner.rect;
//     let mut response = ui.interact(rect, widget_id, sense);

//     // Ajout du tooltip si fourni et que le bouton n'est pas désactivé
//     if let Some(tip) = tooltip {
//         if enabled {
//             response = response.on_hover_text(tip);
//         }
//     }

//     let is_hovered = response.hovered() && enabled;
//     if is_hovered {
//         ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        
//         let visuals = ui.visuals().widgets.hovered;

//         let semi_transparent_bg = if ui.visuals().dark_mode {
//             egui::Color32::from_black_alpha(80)
//         } else {
//             egui::Color32::from_white_alpha(120)
//         };

//         ui.painter().rect_filled(rect, visuals.corner_radius, semi_transparent_bg);
//         ui.painter().rect_stroke(rect, visuals.corner_radius, visuals.bg_stroke, egui::StrokeKind::Inside);
        
//         ui.ctx().request_repaint();
//     }

//     response
// }

// pub fn icon_button(ui: &mut egui::Ui, id: ActionButtonId, icon: &str, icon_vert_offset :f32, text: &str, tooltip: Option<&str>, enabled: bool) -> egui::Response {
//     let sense = if enabled {
//         egui::Sense::click()
//     } else {
//         egui::Sense::hover()
//     };

//     // 1. Affichage unique du contenu dans un cadre avec marges
//     let inner = egui::Frame::default()
//         .fill(egui::Color32::TRANSPARENT)
//         .inner_margin(egui::Margin::symmetric(8, 4))
//         .corner_radius(ui.visuals().widgets.inactive.corner_radius)
//         .show(ui, |ui| {
//             ui.set_min_width(0.0);
//             // On force explicitement un flux de gauche à droite pour contrer un éventuel parent right_to_left
//             ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
//                 ui.spacing_mut().item_spacing.x = 6.0;
//                 ui.vertical(|ui| {
//                     ui.add_space(icon_vert_offset);
//                     ui.label(icon);
//                 });
//                 ui.label(text);
//             });
//         });

//     // 2. Association de l'interaction sur la zone occupée
//     let widget_id = ui.scope_id().with(id as usize);
//     let mut response = ui.interact(inner.response.rect, widget_id, sense);

//     // Ajout du tooltip si fourni et que le bouton n'est pas désactivé
//     if let Some(tip) = tooltip {
//         if enabled {
//             response = response.on_hover_text(tip);
//         }
//     }

//     let is_hovered = response.hovered() && enabled;
//     if is_hovered {
//         ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        
//         // 3. Dessin du fond et de la bordure au survol
//         let visuals = ui.visuals().widgets.hovered;

//         let semi_transparent_bg = if ui.visuals().dark_mode {
//             egui::Color32::from_black_alpha(80)
//         } else {
//             egui::Color32::from_white_alpha(120)
//         };

//         ui.painter().rect_filled(response.rect, visuals.corner_radius, semi_transparent_bg);
//         ui.painter().rect_stroke(response.rect, visuals.corner_radius, visuals.bg_stroke, egui::StrokeKind::Inside);
        
//         inner.response.ctx.request_repaint();
//     }

//     response
// }

pub fn icon_button(ui: &mut egui::Ui, id: ActionButtonId, icon: &str, icon_vert_offset: f32, text: &str, tooltip: Option<&str>, enabled: bool) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };

    let widget_id = ui.scope_id().with(id as usize);

    let inner = egui::Frame::default()
        .fill(egui::Color32::TRANSPARENT)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.vertical(|ui| {
                    ui.add_space(icon_vert_offset);
                    ui.label(icon);
                });
                ui.label(text);
            });
        });

    let rect = inner.response.rect;
    let mut response = ui.interact(rect, widget_id, sense);

    if let Some(tip) = tooltip {
        if enabled {
            response = response.on_hover_text(tip);
        }
    }

    let is_hovered = response.hovered() && enabled;
    if is_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        
        let visuals = ui.visuals().widgets.hovered;
        let semi_transparent_bg = if ui.visuals().dark_mode {
            egui::Color32::from_black_alpha(80)
        } else {
            egui::Color32::from_white_alpha(120)
        };

        ui.painter().rect_filled(rect, visuals.corner_radius, semi_transparent_bg);
        ui.painter().rect_stroke(rect, visuals.corner_radius, visuals.bg_stroke, egui::StrokeKind::Inside);
        
        ui.ctx().request_repaint();
    }

    response
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StepState {
    Pending,
    InProgress,
    Completed,
    Error,
}

pub struct ProgressStep {
    pub label: String,
    pub state: StepState,
}

pub struct ProgressModal {
    pub title: String,
    pub steps: Vec<ProgressStep>,
}

impl ProgressModal {
    /// Crée une nouvelle modale avec une liste de libellés d'étapes
    pub fn new(title: impl Into<String>, step_labels: Vec<impl Into<String>>) -> Self {
        let steps = step_labels
            .into_iter()
            .map(|l| ProgressStep {
                label: l.into(),
                state: StepState::Pending,
            })
            .collect();

        Self {
            title: title.into(),
            steps,
        }
    }

    /// Met à jour l'état d'une étape spécifique par son index
    pub fn set_step_state(&mut self, index: usize, state: StepState) {
        if let Some(step) = self.steps.get_mut(index) {
            step.state = state;
        }
    }

    /// Affiche la fenêtre modale egui (renvoie false si l'utilisateur essaie de la fermer)
    pub fn show(&mut self, ui: &mut egui::Ui) {
        Window::new(&self.title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.set_min_width(320.0);
                ui.add_space(4.0);

                for step in &self.steps {
                    ui.horizontal(|ui| {
                        match step.state {
                            StepState::Pending => {
                                ui.label("🏁");
                            }
                            StepState::InProgress => {
                                ui.spinner();
                            }
                            StepState::Completed => {
                                ui.label("✅");
                            }
                            StepState::Error => {
                                ui.label("❌");
                            }
                        }
                        
                        // Optionnel : griser le texte si l'étape est en attente
                        if step.state == StepState::Pending {
                            ui.colored_label(ui.style().visuals.weak_text_color(), &step.label);
                        } else {
                            ui.label(&step.label);
                        }
                    });
                    ui.add_space(2.0);
                }
            });
    }
}