use eframe::egui::{self, Color32, Key, Painter, Response, Sense, Vec2};
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex};
use vt100::Parser;

use crate::connection::ConnEvent;

// Le remplacement de ESC E (NEL) est fait en amont, dans le thread de lecture de Connection.
// Ce callback ne sert plus qu'à tracer les séquences non gérées en mode debug.
struct TerminalCallbacks;

impl vt100::Callbacks for TerminalCallbacks {
    fn unhandled_escape(
        &mut self,
        _screen: &mut vt100::Screen,
        _i1: Option<u8>,
        _i2: Option<u8>,
        b: u8,
    ) {
        #[cfg(debug_assertions)]
        eprintln!("Séquence d'échappement non gérée : i1={:?}, i2={:?}, b={}", _i1, _i2, b);
        #[cfg(not(debug_assertions))]
        let _ = b;
    }
}

pub struct TerminalWidget {
    parser: Parser<TerminalCallbacks>,
    cols: u16,
    rows: u16,
}

impl TerminalWidget {
    pub fn new(cols: u16, rows: u16) -> Self {
        let parser = Parser::new_with_callbacks(
            NonZeroU16::new(rows).unwrap(),
            NonZeroU16::new(cols).unwrap(),
            0,
            TerminalCallbacks,
        );

        Self { parser, cols, rows }
    }

    /// Réinitialisation via séquence ANSI standard (reset complet, effacement, curseur en haut à gauche)
    pub fn init(&mut self) {
        self.parser.process(b"\x1bc\x1b[2J\x1b[H\x1b[?25h\x1b[2 q");
    }

    pub fn show(
        &mut self,
        switch_arc: &Arc<Mutex<Option<crate::switch::SwitchInfos>>>,
        dark_mode: bool,
        ui: &mut egui::Ui,
    ) -> Response {

        // --- Récupération non bloquante de ce que le switch a envoyé depuis la dernière frame ---
        let mut accumulated_data = Vec::new();

        if let Some(sw) = switch_arc.lock().unwrap().as_ref() {
            while let Some(ev) = sw.try_recv() {
                match ev {
                    ConnEvent::Data(d) => accumulated_data.extend_from_slice(&d),
                    ConnEvent::Closed => {
                        accumulated_data.extend_from_slice(b"\r\n[connexion fermee]\r\n")
                    }
                    ConnEvent::Error(e) => accumulated_data
                        .extend_from_slice(format!("\r\n[erreur : {e}]\r\n").as_bytes()),
                }
            }
        }

        if !accumulated_data.is_empty() {
            self.parser.process(&accumulated_data);
            ui.ctx().request_repaint();
        }

        let char_width = 8.5;
        let row_height = 18.0;

        let desired_size = Vec2::new(
            self.cols as f32 * char_width + 12.0,
            self.rows as f32 * row_height + 12.0,
        );

        // Utilisation de Sense::click() pour que le widget soit pleinement interactif et garde ses flèches
        let (rect, response) = ui.allocate_exact_size(
            desired_size,
            Sense::click(),
        );

        if response.clicked() {
            response.request_focus();
        }

        // Verrouillage permanent du focus sur le terminal tant qu'il est affiché
        if !response.has_focus() {
            response.request_focus();
        }

        let has_focus = response.has_focus();

        if has_focus {
            ui.ctx().input_mut(|i| {
                i.events.retain(|event| {
                    match event {
                        egui::Event::Text(text) => {
                            if !text.is_empty() {
                                if let Some(sw) = switch_arc.lock().unwrap().as_mut() {
                                    let _ = sw.send_command(text);
                                }
                            }
                            true
                        }
                        egui::Event::Key { key, pressed: true, .. } => {
                            let cmd_str = match key {
                                Key::Tab => Some("\t".to_string()),
                                Key::Enter => Some("\r".to_string()),
                                Key::Backspace => Some("\x08".to_string()),
                                Key::ArrowUp => Some("\x1b[A".to_string()),
                                Key::ArrowDown => Some("\x1b[B".to_string()),
                                Key::ArrowRight => Some("\x1b[C".to_string()),
                                Key::ArrowLeft => Some("\x1b[D".to_string()),
                                _ => None,
                            };

                            if let Some(s) = cmd_str {
                                if let Some(sw) = switch_arc.lock().unwrap().as_mut() {
                                    let _ = sw.send_command(&s);
                                }
                            }

                            match key {
                                Key::Tab | Key::ArrowUp | Key::ArrowDown | Key::ArrowRight | Key::ArrowLeft | Key::Enter | Key::Backspace => false,
                                _ => true,
                            }
                        }
                        _ => true,
                    }
                });
            });
        }

        // Rendu graphique de la grille VT100
        if ui.is_rect_visible(rect) {
            let painter: Painter = ui.painter_at(rect);

            let bg_color = if dark_mode {
                Color32::from_rgb(15, 15, 15)
            } else {
                Color32::from_rgb(25, 25, 25)
            };
            painter.rect_filled(rect, 4.0, bg_color);

            if has_focus {
                painter.rect_stroke(
                    rect,
                    4.0,
                    (1.0, Color32::from_rgb(100, 150, 250)),
                    egui::StrokeKind::Inside,
                );
            }

            let screen = self.parser.screen();
            let contents = screen.contents();
            let (cursor_row, cursor_col) = screen.cursor_position();

            let font_id = egui::TextStyle::Monospace.resolve(ui.style());

            // Découpage propre des lignes du buffer
            let all_lines: Vec<&str> = contents.lines().collect();

            // On cherche la dernière ligne non vide pour adapter dynamiquement la hauteur affichée
            let mut last_non_empty = 0;
            for (idx, line) in all_lines.iter().enumerate() {
                if !line.trim().is_empty() {
                    last_non_empty = idx;
                }
            }

            // On s'assure d'afficher au moins jusqu'au curseur ou jusqu'au dernier contenu
            let render_rows_count = std::cmp::max(cursor_row as usize + 1, last_non_empty + 1);

            let mut y_offset = 6.0;
            for (row_idx, &row_text) in all_lines.iter().enumerate().take(render_rows_count) {
                let display_text = row_text.to_string();

                // 1. Affichage du texte normal
                painter.text(
                    rect.min + egui::vec2(6.0, y_offset),
                    egui::Align2::LEFT_TOP,
                    &display_text,
                    font_id.clone(),
                    Color32::from_rgb(200, 200, 200),
                );

                // 2. Positionnement précis du curseur par-dessus
                if row_idx as u16 == cursor_row {
                    // On extrait le texte situé avant la colonne du curseur
                    let prefix: String = display_text.chars().take(cursor_col as usize).collect();

                    // On mesure la largeur exacte de ce préfixe et d'un caractère avec le layout egui
                    let prefix_galley = painter.layout_no_wrap(prefix, font_id.clone(), Color32::TRANSPARENT);
                    let char_galley = painter.layout_no_wrap("M".to_string(), font_id.clone(), Color32::TRANSPARENT);

                    let cursor_x = 6.0 + prefix_galley.size().x;
                    let cursor_width = char_galley.size().x;

                    let cursor_rect = egui::Rect::from_min_size(
                        rect.min + egui::vec2(cursor_x, y_offset + row_height - 3.0),
                        egui::vec2(cursor_width, 2.0),
                    );
                    painter.rect_filled(cursor_rect, 0.0, Color32::from_rgb(100, 150, 250));
                }

                y_offset += row_height;
            }
        }

        response
    }
}