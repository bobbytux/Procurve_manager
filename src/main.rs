#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
mod switch;
use switch::SwitchInfos;

mod switch_configs;
use switch_configs::SwitchConfig;

mod connection;
mod telnet_switch;
mod rs232_switch;
mod ssh_switch;

mod widgets;
use crate::widgets::{ProgressModal, StepState};

mod terminal;
use terminal::TerminalWidget;

use std::sync::{Arc, Mutex, mpsc::{channel, Receiver, Sender}};
// use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

mod i18n;
use i18n::{Translator, Lang};

const ALLOWED_SYMBOLS_FOR_VLAN_NAME: &str = "'(-_)=@]\\{}$*%!;:;.#<>";

#[derive(PartialEq)]
enum ConnectionState {
    Disconnected,
    RequestConnexion,
    Connecting,
    RequestSystemInfo,
    GrabbingSystemInfo,
    RequestIpAddress,
    GrabbingIpAddress,
    RequestPortsInfo,
    GrabbingPortsInfo,
    RequestVlans,
    GrabbingVlans,
    RequestTrunks,
    GrabbingTrunks,
    RequestSwitchTime,
    GrabbingSwitchTime,
    RequestAddVlan,
    GrabbingAddVlan,
    RequestRenameVlan,
    GrabbingRenameVlan,
    RequestDeleteVlan,
    GrabbingDeleteVlan,
    Connected,
    Terminal,
    Error(String),
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
pub enum ActionButtonId {
    RefreshPorts,
    RefreshVlans,
    AddVlan,
    DeleteVlan,
    Terminal
}

struct App {
    dark_mode: bool,
    connecting_to_a_switch: bool,
    config_modified: bool,
    saved_switches: Vec<SwitchConfig>,
    selected_switch: Option<SwitchConfig>,
    state: ConnectionState,
    // switch: Option<SwitchInfos>,
    displayed_switch: Option<SwitchInfos>,
    show_add_vlan_modal: bool,
    new_vlan_id: String,
    new_vlan_name: String,
    editing_vlan_id: Option<String>,
    editing_vlan_name: String,
    editing_vlan_target_id: Option<String>,
    editing_vlan_target_name: Option<String>,
    deleting_vlan_id: Option<String>,
    confirm_delete_vlan: Option<(String, String)>, // (id, name)
    tx: Sender<Result<SwitchInfos, String>>,
    rx: Receiver<Result<SwitchInfos, String>>,
    progress_modal: Option<ProgressModal>,
    progress_rx: Option<Receiver<(usize, StepState)>>,
    translator: Translator,
    terminal: TerminalWidget,
    terminal_initialised: bool,
    switch: Arc<Mutex<Option<SwitchInfos>>>,
}

impl Default for App {
    fn default() -> Self {
        let saved_switches = SwitchConfig::load_config();
        let (tx, rx) = channel();

        Self {
            dark_mode: true,
            connecting_to_a_switch: false,
            config_modified: false,
            saved_switches,
            selected_switch: None,
            state: ConnectionState::Disconnected,
            // switch: None,
            switch: Arc::new(Mutex::new(None)),
            displayed_switch: None,
            show_add_vlan_modal: false,
            new_vlan_id: "".to_string(),
            new_vlan_name: "".to_string(),
            editing_vlan_id: None,
            editing_vlan_name: "".to_string(),
            editing_vlan_target_id: None,
            editing_vlan_target_name: None,
            deleting_vlan_id: None,
            confirm_delete_vlan: None,
            tx,
            rx,
            progress_modal: None,
            progress_rx: None,
            translator: Translator::new(Lang::Fr),
            terminal: TerminalWidget::new(80, 24),
            terminal_initialised: false,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {

        if self.dark_mode {
            ui.ctx().set_visuals(egui::Visuals::dark());
        } else {
            ui.ctx().set_visuals(egui::Visuals::light());
        }

        manage_state(self, ui);

        if self.state != ConnectionState::Disconnected && self.state != ConnectionState::Connecting && !matches!(self.state, ConnectionState::Error(_)) {
            display_header(self, ui);
        }

        display_status_bar(self, ui);

        egui::CentralPanel::default().show(ui, |ui| {
            if self.state == ConnectionState::Disconnected || self.state == ConnectionState::Connecting || matches!(self.state, ConnectionState::Error(_)) {
                if self.dark_mode {
                    egmd_frame_fill(ui, egui::Color32::from_rgb(40, 40, 40));
                } else {
                    egmd_frame_fill(ui, egui::Color32::from_rgb(240, 240, 240));
                }
            } else if self.state == ConnectionState::Terminal {
                
                // if ! self.terminal_initialised {
                //     self.terminal_initialised = true;
                //     self.terminal.init(&self.switch);
                // } else {
                //     self.terminal.start_reader(&self.switch); // Réouverture : relance le thread en gardant l'historique
                // }
                if !self.terminal_initialised {
                    self.terminal_initialised = true;
                    self.terminal.init();
                }

                let total_width = ui.available_width();
                // let total_height = ui.available_height(); // Unused
                
                // Par exemple, on fixe une largeur cible pour le terminal (ou un ratio, ex: 850 pixels ou 80% de l'écran)
                let terminal_width = total_width.min(900.0);
                let horizontal_padding = (total_width - terminal_width).max(0.0) / 2.0;

                ui.horizontal(|ui| {
                    ui.add_space(horizontal_padding);
                    ui.vertical(|ui| {
                        ui.add_space(10.0);
                        
                        // // Barre d'outils du terminal avec titre et bouton de fermeture

                        ui.horizontal(|ui| {
                            ui.heading(format!("💻 {}", self.translator.t("terminal")));
    
                            ui.add_space(terminal_width - 400.0);

                            if widgets::icon_button(
                                ui, 
                                ActionButtonId::Terminal, 
                                "❌", 
                                2.0, 
                                self.translator.t(self.translator.t("close")), 
                                Some(self.translator.t("close_terminal")), 
                                true
                                ).clicked() {
                                    // self.terminal.stop();
                                    self.state = ConnectionState::Connected;
                                }
                        });
                        
                        ui.separator();
                        ui.add_space(5.0);
                        
                        // Affichage du widget terminal
                        self.terminal.show(&mut self.switch, self.dark_mode, ui);
                    });
                });
            } else {
                display_body(self, ui);
            }
        });

        // Affichage de la modale de progression si elle existe
        if let Some(modal) = &mut self.progress_modal {
            modal.show(ui);
        }

        if self.confirm_delete_vlan.is_some() {
            modale_delete_vlan(self, ui);
        }

    }
}

fn display_header(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::top("top_panel").show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            // Décalage du texte vers le bas pour l'aligner sur la ligne médiane du bouton
            ui.add_space(2.0); // Ajustement fin de la ligne de départ
            
            let heading_style = egui::RichText::new(format!("{} : ", app.translator.t("active_configuration")))
                .heading();
            ui.label(heading_style);

            let model_str = app.selected_switch
                .as_ref()
                .map(|s| s.name.clone())
                .unwrap_or_else(|| app.translator.t("unknown").to_string());
            
            let model_style = egui::RichText::new(model_str).heading();
            ui.label(model_style);

            ui.add_space(15.0);

            let are_buttons_enabled = app.state == ConnectionState::Connected || app.state == ConnectionState::Terminal;
            if widgets::icon_button(ui, ActionButtonId::Terminal, "💻", 4.0, app.translator.t("terminal"), Some(app.translator.t("terminal")), are_buttons_enabled).clicked() {
                app.state = ConnectionState::Terminal;
            }
        });

        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let name = app.displayed_switch.as_ref().and_then(|s| s.configured_name.as_deref()).unwrap_or("-");
            let serial = app.displayed_switch.as_ref().and_then(|s| s.serial_number.as_deref()).unwrap_or("-");
            let fw = app.displayed_switch.as_ref().and_then(|s| s.software_revision.as_deref()).unwrap_or("-");
            let rom = app.displayed_switch.as_ref().and_then(|s| s.rom_version.as_deref()).unwrap_or("-");
            let mac = app.displayed_switch.as_ref().and_then(|s| s.base_mac.as_deref()).unwrap_or("-");
            let ip = app.displayed_switch.as_ref().and_then(|s| s.ip_address.as_deref()).unwrap_or("-");

            ui.label(format!("{} : {}", app.translator.t("switch_configured_name"), name));
            ui.separator();
            ui.label(format!("{} : {}", app.translator.t("serial_number"), serial));
            ui.separator();
            ui.label(format!("Firmware : {}", fw));
            ui.separator();
            ui.label(format!("ROM : {}", rom));
            ui.separator();
            ui.label(format!("{} : {}", app.translator.t("mac_address"), mac));
            ui.separator();
            ui.label(format!("IP : {}", ip));
        });
        ui.add_space(6.0);
    });
}

fn display_body(app: &mut App, ui: &mut egui::Ui) {
    let total_width = ui.available_width();
    let total_height = ui.available_height();

    let left_width = total_width * 0.65;
    let right_width = total_width * 0.33 - 10.0;
    let third_h = (total_height - 30.0) / 3.0;

    ui.horizontal(|ui| {
        // --- Colonne de Gauche : Gestion des Ports ---
        ui.vertical(|ui| {
            ui.set_width(left_width);
            ui.set_height(total_height);

            ui.horizontal(|ui| {
                ui.heading(app.translator.t("ports_management"));
                           
                let are_buttons_enabled = app.state == ConnectionState::Connected;

                if widgets::icon_button(ui,
                    ActionButtonId::RefreshPorts,
                    "💫", 4.0,
                    app.translator.t("refresh"),
                    Some(app.translator.t("update_ports_list")),
                    are_buttons_enabled).clicked() {
                        app.state = ConnectionState::RequestPortsInfo;
                    }
            });

            ui.add_space(10.0);

            let ports_ref = app.displayed_switch.as_ref().map(|s| &s.ports);

            if ports_ref.map_or(true, |p| p.is_empty()) {
                ui.label(app.translator.t("no_ports_detected_or_not_connected"));
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(total_height - 50.0)
                    .id_salt("ports_scroll_area")
                    .show(ui, |ui| {
                        egui::Grid::new("ports_grid")
                            .striped(true)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Port").strong());
                                ui.label(egui::RichText::new("Type").strong());
                                ui.label(egui::RichText::new("Alert").strong());
                                ui.label(egui::RichText::new("Enabled").strong());
                                ui.label(egui::RichText::new("Status").strong());
                                ui.label(egui::RichText::new("Mode").strong());
                                ui.label(egui::RichText::new("Flow Ctrl").strong());
                                ui.label(egui::RichText::new("Bcast Limit").strong());
                                ui.end_row();

                                if let Some(ports) = ports_ref {
                                    for p in ports {
                                        ui.label(p.port.to_string());
                                        ui.label(p.port_type.as_deref().unwrap_or("-"));
                                        ui.label(&p.intrusion_alert);
                                        ui.label(&p.enabled);

                                        if p.status.to_lowercase() == "up" {
                                            ui.label(
                                                egui::RichText::new(&p.status)
                                                    .color(egui::Color32::GREEN),
                                            );
                                        } else {
                                            ui.label(
                                                egui::RichText::new(&p.status)
                                                    .color(egui::Color32::DARK_RED),
                                            );
                                        }

                                        ui.label(p.speed_mode.as_deref().unwrap_or("-"));
                                        ui.label(p.flow_ctrl.as_deref().unwrap_or("-"));
                                        ui.label(p.bcast_limit.as_deref().unwrap_or("-"));
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            }
        });

        ui.add_space(10.0);

        // --- Colonne de Droite (3 sous-panels) ---
        ui.vertical(|ui| {
            ui.set_width(right_width);
            ui.set_height(total_height);

            // 1. VLANs
            let mut vlan_pannel_color = egui::Color32::from_rgb(225, 245, 225);
            if app.dark_mode {
                vlan_pannel_color = egui::Color32::from_rgb(25, 45, 25);
            }

            egui::Frame::default()
                .fill(vlan_pannel_color)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width(right_width);
                    ui.set_height(third_h);

                    ui.horizontal(|ui| {
                        ui.heading(app.translator.t("vlans"));

                        let are_buttons_enabled = app.state == ConnectionState::Connected;

                        if widgets::icon_button(ui, ActionButtonId::RefreshVlans, "💫", 4.0, app.translator.t("refresh"), Some(app.translator.t("update_vlans_list")), are_buttons_enabled).clicked() {
                            app.state = ConnectionState::RequestVlans;
                        }

                        if widgets::icon_button(ui, ActionButtonId::AddVlan, "➕", 4.0, app.translator.t("add"), Some(app.translator.t("add_a_vlan")), are_buttons_enabled).clicked() {
                            app.show_add_vlan_modal = !app.show_add_vlan_modal;
                        }
                    });

                    ui.add_space(5.0);

                    let vlans_ref = app.displayed_switch.as_ref().map(|s| &s.vlans);

                    let editing_id = app.editing_vlan_id.clone();
                    let new_name_to_save: Option<(String, String)> = None; // (v.id, nouveau_nom)
                    let mut stop_editing = false;
                    let mut start_editing: Option<(String, String)> = None; // (v.id, v.name)

                    if let Some(vlans) = vlans_ref {
                        if vlans.is_empty() {
                            ui.label("-");
                        } else {
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .max_height(third_h - 40.0)
                                .id_salt("vlans_scroll_area")
                                .show(ui, |ui| {
                                    egui::Grid::new("vlans_grid")
                                        .striped(true)
                                        .spacing([15.0, 8.0])
                                        .show(ui, |ui| {
                                            ui.label(egui::RichText::new("ID").strong());
                                            ui.label(egui::RichText::new("Nom").strong());
                                            ui.label(egui::RichText::new("Ports").strong());
                                            ui.label("");
                                            ui.end_row();

                                            for v in vlans {
                                                ui.label(&v.id);

                                                let is_editing = editing_id.as_deref() == Some(&v.id);
                                                if is_editing {
                                                    let response = ui.text_edit_singleline(&mut app.editing_vlan_name);
                                                    response.request_focus();

                                                    if response.changed() {
                                                        
                                                        app.editing_vlan_name = app.editing_vlan_name
                                                        .chars()
                                                        .take(12)
                                                        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' || ALLOWED_SYMBOLS_FOR_VLAN_NAME.contains(c) { c } else { '_' })
                                                        .collect();
                                                    }

                                                    else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                        app.editing_vlan_target_id = Some(v.id.clone());
                                                        app.editing_vlan_target_name = Some(app.editing_vlan_name.clone());
                                                        app.state = ConnectionState::RequestRenameVlan;
                                                        stop_editing = true;


                                                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                                        stop_editing = true;
                                                    }
                                                } else {
                                                    let name_label = ui.label(&v.name);
                                                    if name_label.hovered() {
                                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if name_label.clicked() {
                                                        start_editing = Some((v.id.clone(), v.name.clone()));
                                                    }
                                                }

                                                ui.label(&v.ports);

                                                let can_delete = app.state == ConnectionState::Connected
                                                    && v.id != "1"
                                                    && !v.name.eq_ignore_ascii_case("DEFAULT_VLAN")
                                                    && v.port_numbers.is_empty()
                                                    && (v.ports.is_empty() || v.ports == "-");

                                                // if can_delete {
                                                //     let btn = egui::Button::new(
                                                //         egui::RichText::new("❌")
                                                //         .color(egui::Color32::from_rgb(220, 53, 69))
                                                //         .strong(),
                                                //     )
                                                //     .frame(false);

                                                //     let resp = ui
                                                //         .add(btn)
                                                //         .on_hover_text(app.translator.t("delete"));

                                                //     if resp.clicked() {
                                                //         app.confirm_delete_vlan = Some((v.id.clone(), v.name.clone()));
                                                //     }
                                                // } else {
                                                //         ui.label("");
                                                // }

                                                if can_delete {
                                                    let clicked = ui
                                                        .push_id(&v.id, |ui| {
                                                            widgets::icon_button(
                                                                ui,
                                                            ActionButtonId::DeleteVlan,
                                                            "  ❌",
                                                4.0,
                                                            "",
                                                        Some(app.translator.t("delete")),
                                                        true,
                                                            )
                                                            .clicked()
                                                        })
                                                    .inner;

                                                if clicked {
                                                    app.confirm_delete_vlan = Some((v.id.clone(), v.name.clone()));
                                                    }
                                                } else {
                                                    ui.label("");
                                                }

                                                ui.end_row();
                                                }
                                        });
                                });
                        }
                    }

                    // Applique le changement de nom
                    if let Some((id, new_name)) = new_name_to_save {
                        if let Some(sw) = &mut app.displayed_switch {
                            if let Some(vlan_mut) = sw.vlans.iter_mut().find(|item| item.id == id) {
                                vlan_mut.name = new_name;
                            }
                        }
                        app.editing_vlan_id = None;
                    }

                if stop_editing {
                    app.editing_vlan_id = None;
                }

                if let Some((id, name)) = start_editing {
                    app.editing_vlan_id = Some(id);
                    app.editing_vlan_name = name;
                }
            });

            ui.add_space(4.0);

            if app.show_add_vlan_modal {
                modale_add_vlan(app, ui);
            }

            // 2. Trunks
            let mut trunk_pannel_color = egui::Color32::from_rgb(255, 255, 220);
            if app.dark_mode {
                trunk_pannel_color = egui::Color32::from_rgb(55, 55, 20);
            }

            egui::Frame::default()
                .fill(trunk_pannel_color)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width(right_width);
                    ui.set_height(third_h);

                    ui.heading(app.translator.t("trunks"));
                    ui.add_space(5.0);

                    let trunks_ref = app.displayed_switch.as_ref().map(|s| &s.trunks);

                    if trunks_ref.map_or(true, |t| t.is_empty()) {
                        ui.label("Aucun trunk n'est défini");
                    } else {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height(third_h - 40.0)
                            .id_salt("trunks_scroll_area")
                            .show(ui, |ui| {
                                egui::Grid::new("trunks_grid")
                                    .striped(true)
                                    .spacing([15.0, 8.0])
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new("Groupe").strong());
                                        ui.label(egui::RichText::new("Type").strong());
                                        ui.label(egui::RichText::new("Ports").strong());
                                        ui.end_row();

                                        if let Some(trunks) = trunks_ref {
                                            for t in trunks {
                                                ui.label(&t.group);
                                                ui.label(&t.group_type);
                                                ui.label(&t.ports);

                                                // TODO : récupérer le status si LACP

                                                // if t.status.to_lowercase() == "up" {
                                                //     ui.label(
                                                //         egui::RichText::new(&t.status)
                                                //             .color(egui::Color32::GREEN),
                                                //     );
                                                // } else {
                                                //     ui.label(
                                                //         egui::RichText::new(&t.status)
                                                //             .color(egui::Color32::RED),
                                                //     );
                                                // }
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });
                    }
                });

                ui.add_space(4.0);

            // 3. Informations système
            let mut infos_pannel_color = egui::Color32::from_rgb(255, 235, 225);
            if app.dark_mode {
                infos_pannel_color = egui::Color32::from_rgb(55, 35, 25);
            }

            egui::Frame::default()
                .fill(infos_pannel_color)
                .inner_margin(8.0)
                .show(ui, |ui| {

                ui.set_width(right_width);
                ui.set_height(third_h - 30.0);

                ui.heading(app.translator.t("system_informations"));
                ui.add_space(5.0);

                let contact = app.displayed_switch.as_ref().and_then(|s| s.system_contact.as_deref()).unwrap_or("-");
                let location = app.displayed_switch.as_ref().and_then(|s| s.system_location.as_deref()).unwrap_or("-");
                let tz = app.displayed_switch.as_ref().and_then(|s| s.time_zone.as_deref()).unwrap_or("-");
                let dl_time = app.displayed_switch.as_ref().and_then(|s| s.daylight_time_rule.as_deref()).unwrap_or("-");
                let time = app.displayed_switch.as_ref().and_then(|s| s.switch_time.as_deref()).unwrap_or("-");

                ui.label(format!("{} : {}", app.translator.t("contact"),contact));
                ui.label(format!("{} : {}", app.translator.t("location"), location));
                ui.add_space(5.0);
                ui.label(format!("🕒 {} : {}", app.translator.t("time"), time));
                ui.label(format!("{} : {}", app.translator.t("time_zone"), tz));
                ui.label(format!("{} : {}", app.translator.t("daylight_time_rule"), dl_time));
            });
        });
    });
}

fn display_status_bar(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::bottom("bottom_panel").show(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            match &app.state {
                ConnectionState::Disconnected => {
                    app.connecting_to_a_switch = false;
                    ui.label(format!("✖ {}",app.translator.t("disconnected")));
                }
                ConnectionState::RequestConnexion => {
                    ui.label(app.translator.t("establishing_connexion"));
                }
                ConnectionState::Connecting => {
                    ui.spinner();
                    ui.label(app.translator.t("Connecting"));
                }
                ConnectionState::RequestSystemInfo => {
                    ui.label(app.translator.t("resquest_system_infos"));
                }
                ConnectionState::GrabbingSystemInfo => {
                    ui.spinner();
                    ui.label(app.translator.t("reading_system_infos"));
                }
                ConnectionState::RequestIpAddress => {
                    ui.label(app.translator.t("request_ip_address"));
                }
                ConnectionState::GrabbingIpAddress => {
                    ui.spinner();
                    ui.label(app.translator.t("reading_ip_address"));
                }
                ConnectionState::RequestPortsInfo => {
                    ui.label(app.translator.t("request_ports_infos"));
                }
                ConnectionState::GrabbingPortsInfo => {
                    ui.spinner();
                    ui.label(app.translator.t("reading_ports_infos"));
                }
                ConnectionState::RequestVlans => {
                    ui.label(app.translator.t("request_vlans_list"));
                }
                ConnectionState::GrabbingVlans => {
                    ui.spinner();
                    ui.label(app.translator.t("reading_vlans_list"));
                }
                ConnectionState::RequestTrunks => {
                    ui.label(app.translator.t("request_trunks_list"));
                }
                ConnectionState::GrabbingTrunks => {
                    ui.spinner();
                    ui.label(app.translator.t("reading_trunks_list"));
                }
                ConnectionState::RequestSwitchTime => {
                    ui.label(app.translator.t("request_switch_time"));
                }
                ConnectionState::GrabbingSwitchTime => {
                    ui.spinner();
                    ui.label(app.translator.t("reading_switch_time"));
                }
                ConnectionState::Connected => {
                    app.connecting_to_a_switch = false;
                    if ui.button(format!("❌ {}", app.translator.t("disconnect"))).clicked() {
                        app.selected_switch = None;
                        *app.switch.lock().unwrap() = None;
                        app.displayed_switch = None;
                        app.show_add_vlan_modal = false;
                        app.state = ConnectionState::Disconnected;
                        app.terminal_initialised = false;
                    }
                }
                ConnectionState::RequestAddVlan => {
                    ui.label(app.translator.t("vlan_add_request"));
                }
                ConnectionState::GrabbingAddVlan => {
                    ui.spinner();
                    ui.label(app.translator.t("adding_vlan"));
                }
                ConnectionState::RequestRenameVlan => {
                    ui.label(app.translator.t("vlan_rename_request"));
                }
                ConnectionState::GrabbingRenameVlan => {
                    ui.spinner();
                    ui.label(app.translator.t("renaming_vlan"));
                }
                ConnectionState::RequestDeleteVlan => {
                    ui.label(app.translator.t("delete_vlan_request"));
                }
                ConnectionState::GrabbingDeleteVlan => {
                    ui.spinner();
                    ui.label(app.translator.t("deleting_vlan"));
                }

                ConnectionState::Terminal => {
                    ui.label(format!("💻 {}", app.translator.t("terminal")));
                }
                ConnectionState::Error(err) => { // TODO : gérer les cas où la String est trop longue (limiter la taille dans la status bar et ajouter un tooltip à déclencher au survol de l'erreur)
                    ui.label(egui::RichText::new(format!("⚠ {} : {}", app.translator.t("error"), err))
                        .color(egui::Color32::RED),
                    );

                    let btn = egui::Button::new(
                        egui::RichText::new("✔ OK").color(egui::Color32::DARK_GREEN)
                    );
            
                    if ui.add(btn).clicked() {
                        app.selected_switch = None;
                        // app.switch = None;
                        *app.switch.lock().unwrap() = None;
                        app.displayed_switch = None;
                        app.state = ConnectionState::Disconnected;
                    }
                }
            }

            ui.separator();

            if ui.button(if app.dark_mode { format!("☀ {}", app.translator.t("light_mode")) } else { format!("🌙 {}", app.translator.t( "dark_mode")) }).clicked() {
                app.dark_mode = !app.dark_mode;
            }
                
            if let Some(conf) = &app.selected_switch && conf.access_mode.is_some() {
                ui.separator();
                ui.label(format!("Mode de connexion : {}", conf.access_mode.as_ref().unwrap()));

                let target = if conf.access_mode.as_ref().unwrap().eq_ignore_ascii_case("RS232") {
                    let port = conf.port_name.as_deref().unwrap_or("COM1").to_string();
                    let baud = conf.baud_rate.unwrap_or(9600);
                    let nb_bits = conf.nb_bits.unwrap_or(8);
                    let parity = conf.parity.as_deref().unwrap_or("N");
                    let nb_stops = conf.nb_stopbits.unwrap_or(1);
                    format!("{} {}:{}{}{}", port, baud, nb_bits, parity, nb_stops)
                } else {
                    let host = conf.ip.as_deref().unwrap_or("-");
                    let port;
                    if conf.access_mode.as_ref().unwrap().eq_ignore_ascii_case("TELNET") {
                        port = conf.tcp_port.map(|p| p.to_string()).unwrap_or_else(|| "23".to_string()); // 23 by default for telnet
                    } else {
                        port = conf.tcp_port.map(|p| p.to_string()).unwrap_or_else(|| "22".to_string()); // 22 by default for ssh
                    }
                    format!("{}:{}", host, port)
                };

                ui.separator();
                ui.label(format!("Cible : {}", target));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let current_label = match app.translator.lang {
                    Lang::Fr => "🇫🇷 Français",
                    Lang::En => "🇬🇧 English",
                };

                egui::ComboBox::from_id_salt("lang_selector")
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut app.translator.lang, Lang::Fr, "🇫🇷 Français");
                        ui.selectable_value(&mut app.translator.lang, Lang::En, "🇬🇧 English");
                    });             
            });         
        });
        ui.add_space(4.0);
    });
}

fn modale_select_switch(app: &mut App, ui: &mut egui::Ui) {
    egui::Window::new(app.translator.t("select_switch"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);

            if app.saved_switches.is_empty() {
                ui.label("Aucune configuration trouvée dans switches.toml."); // TODO : remplacer par une fenêtre pour la création d'une nouvelle configuration.
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([true, false])
                    .max_height(400.0)
                    .id_salt("switches_scroll_area")
                    .show(ui, |ui| {
                        egui::Grid::new("switches_config_grid")
                            .striped(true)
                            .spacing([15.0, 8.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(app.translator.t("name")).strong());
                                ui.label(egui::RichText::new(app.translator.t("protocol")).strong());
                                ui.label(egui::RichText::new(app.translator.t("parameters")).strong());
                                ui.label(egui::RichText::new(app.translator.t("action")).strong());
                                ui.end_row();

                                for conf in &app.saved_switches {
                                    ui.label(&conf.name);
                                    ui.label(conf.access_mode.as_deref().unwrap_or("?"));

                                    let mode = conf.access_mode.as_deref().unwrap_or("?");
                                    let params_display = match mode {
                                        m if m.eq_ignore_ascii_case("RS232") => {
                                            let port = conf.port_name.as_deref().unwrap_or("?");
                                            let baud = conf.baud_rate.unwrap_or(9600);
                                            let databits = conf.nb_bits.unwrap_or(8);
                                            let parity_letter = match conf.parity.as_deref().unwrap_or("none").chars().next().unwrap_or('N') {
                                                'E' | 'e' => 'E',
                                                'O' | 'o' => 'O',
                                                _ => 'N',
                                            };
                                            let stopbits = conf.nb_stopbits.unwrap_or(1);
                                            format!("{} {}:{}{}{}", port, baud, databits, parity_letter, stopbits)
                                        }
                                        m if m.eq_ignore_ascii_case("Ssh") => {
                                            let host = conf.ip.as_deref().unwrap_or("-");
                                            let port = conf.tcp_port.unwrap_or(22);
                                            format!("{}:{}", host, port)
                                        }
                                        _ => {
                                            let host = conf.ip.as_deref().unwrap_or("-");
                                            let port = conf.tcp_port.unwrap_or(23);
                                            format!("{}:{}", host, port)
                                        }
                                    };

                                    ui.label(params_display);

                                    if ui.button(app.translator.t("connect")).clicked() {
                                        app.selected_switch = Some(conf.clone());
                                        app.state = ConnectionState::RequestConnexion;
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            }
        });
}

fn modale_add_vlan(app: &mut App, ui: &mut egui::Ui) {
    egui::Window::new(app.translator.t("new_vlan"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
 
            egui::Grid::new("vlan_modal_grid")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label("ID :");
                    });
                    ui.text_edit_singleline(&mut app.new_vlan_id);
                    app.new_vlan_id.retain(|c| c.is_ascii_digit());
                    ui.end_row();

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!("{} :",app.translator.t("name")));
                    });
                    let text_edit = ui.text_edit_singleline(&mut app.new_vlan_name);

                    if text_edit.changed() {
                        app.new_vlan_name = app.new_vlan_name
                            .chars()
                            .take(12)
                            .map(|c| if c.is_ascii_alphanumeric() || c == ' ' || ALLOWED_SYMBOLS_FOR_VLAN_NAME.contains(c) { c } else { '_' })
                            .collect();
                    }
                    ui.end_row();
                });

            ui.add_space(8.0);

            let vlan_id_val = app.new_vlan_id.parse::<u32>().unwrap_or(0);
            let id_already_exists = app.displayed_switch.as_ref().map_or(false, |s| s.vlans.iter().any(|v| v.id == app.new_vlan_id));
            let can_create = vlan_id_val > 0 && !app.new_vlan_name.is_empty() && !id_already_exists;

            ui.horizontal(|ui| {
                if ui.add_enabled(can_create, egui::Button::new(app.translator.t("create"))).clicked() {
                    app.state = ConnectionState::RequestAddVlan;
                    app.show_add_vlan_modal = false;
                }

                if ui.button(app.translator.t("cancel")).clicked() {
                    app.show_add_vlan_modal = false;
                }
            });
        });
}

fn modale_delete_vlan(app: &mut App, ui: &mut egui::Ui) {
    let Some((vlan_id, vlan_name)) = app.confirm_delete_vlan.clone() else {
        return;
    };

    let mut close = false;

    egui::Window::new(app.translator.t("delete"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            ui.label(format!(
                "{} {} ({}) ?",
                app.translator.t("delete_vlan_confirm"),
                vlan_id,
                vlan_name
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(app.translator.t("delete")).clicked() {
                    app.deleting_vlan_id = Some(vlan_id);
                    app.state = ConnectionState::RequestDeleteVlan;
                    close = true;
                }
                if ui.button(app.translator.t("cancel")).clicked() {
                    close = true;
                }
            });
        });

    if close {
        app.confirm_delete_vlan = None;
    }
}

fn manage_state(app: &mut App, ui: &mut egui::Ui) {
        // Machine d'état de connexion en arrière-plan
        match app.state {
            ConnectionState::RequestConnexion => {
                let conf = app.selected_switch.clone();
                let tx = app.tx.clone();

                // Réveille l'interface à chaque donnée reçue du switch
                let ctx = ui.ctx().clone();
                let on_data = move || ctx.request_repaint();

                app.connecting_to_a_switch = true;

                thread::spawn(move || {
                    let result = (|| {
                        let conf = conf.as_ref().ok_or("Aucune configuration sélectionnée")?;
                        let mode = conf.access_mode.as_ref().ok_or("Mode non configuré")?;

                        if mode.eq_ignore_ascii_case("RS232") {
                            let interface = conf.port_name.as_deref().unwrap_or("COM1");
                            let baud = conf.baud_rate.unwrap_or(9600);
                            let databits = conf.nb_bits.unwrap_or(8);
                            let stopbits = conf.nb_stopbits.unwrap_or(1);
                            let parity = conf.parity.as_deref().unwrap_or("none");
                            let conn = rs232_switch::connect(interface, baud, databits, stopbits, parity, on_data)
                                .map_err(|e| e.to_string())?;
                            Ok(SwitchInfos::new(conn))
                        } else if mode.eq_ignore_ascii_case("Ssh") {
                            let host = conf.ip.as_deref().ok_or("IP manquante")?;
                            let port_num = conf.tcp_port.unwrap_or(22);
                            let username = conf.username.as_deref().unwrap_or("admin");
                            let conn = ssh_switch::connect(host, port_num, username, None, on_data)
                                .map_err(|e| e.to_string())?;
                            Ok(SwitchInfos::new(conn))
                        } else {
                            let host = conf.ip.as_deref().ok_or("IP manquante")?;
                            let port_num = conf.tcp_port.unwrap_or(23);
                            let conn = telnet_switch::connect(host, port_num, on_data)
                                .map_err(|e| e.to_string())?;
                            Ok(SwitchInfos::new(conn))
                        }
                    })().map_err(|e: String| e);

                let _ = tx.send(result);
                });

                app.state = ConnectionState::Connecting;
            }

            ConnectionState::Connecting => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            app.state = ConnectionState::RequestSystemInfo;
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Connexion échouée : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestSystemInfo => {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            sw.initialize()?;
                            Ok(sw)
                        })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                        let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingSystemInfo;
            }

            ConnectionState::GrabbingSystemInfo => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            app.state = ConnectionState::RequestIpAddress;
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Info système : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestIpAddress => {
                // if let Some(mut sw) = app.switch.take() {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            let _ = sw.get_ip_address();
                            Ok(sw)
                        })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                        let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingIpAddress;
            }

            ConnectionState::GrabbingIpAddress => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            
                            app.state = ConnectionState::RequestPortsInfo;
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("IP : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestPortsInfo => {
                // if let Some(mut sw) = app.switch.take() {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            sw.get_interfaces_brief()?;
                            Ok(sw)
                        })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                        let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingPortsInfo;
            }

            ConnectionState::GrabbingPortsInfo => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);

                            if app.connecting_to_a_switch {
                                app.state = ConnectionState::RequestVlans;
                            } else {
                                app.state = ConnectionState::Connected;
                            }
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Ports : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestVlans => {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            sw.get_vlans()?;
                            Ok(sw)
                        })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                        let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingVlans;
            }

            ConnectionState::GrabbingVlans => {
                // println!("State : ConnectionState::GrabbingVlans");
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                             *app.switch.lock().unwrap() = Some(sw);
                            if app.connecting_to_a_switch {
                                app.state = ConnectionState::RequestTrunks;
                            } else {
                                app.state = ConnectionState::Connected;
                            }
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("VLANs : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestTrunks => {
                // if let Some(mut sw) = app.switch.take() {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            sw.get_trunks()?;
                            Ok(sw)
                        })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                        let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingTrunks;
            }

            ConnectionState::GrabbingTrunks => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            app.state = ConnectionState::RequestSwitchTime;
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Trunks : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestSwitchTime => {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            let time = sw.fetch_switch_time()?;
                            sw.switch_time = Some(time);
                            Ok(sw)
                    })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                    let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingSwitchTime;
            }

            ConnectionState::GrabbingSwitchTime => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            app.state = ConnectionState::Connected;
                        }
                        Err(_) => {
                            // En cas d'erreur de lecture d'heure, on connecte quand même
                            app.state = ConnectionState::Connected;
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestAddVlan => {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();
                    let vlan_id = app.new_vlan_id.clone();
                    // let vlan_name = self.new_vlan_name.trim().replace(' ', "_");
                    let mut vlan_name = app.new_vlan_name.clone();

                    thread::spawn(move || {
                        let result = (|| {
                            vlan_name = vlan_name.trim().to_string();
                            sw.add_vlan(&vlan_id, &vlan_name)?;
                            sw.get_vlans()?;
                            Ok(sw)
                        })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                        let _ = tx.send(result);
                    });
                }
                app.state = ConnectionState::GrabbingAddVlan;
            }

            ConnectionState::GrabbingAddVlan => {
                if let Ok(msg) = app.rx.try_recv() {
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            app.config_modified = true;
                            app.state = ConnectionState::Connected;
                            app.new_vlan_id.clear();
                            app.new_vlan_name.clear();
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Création VLAN : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::RequestRenameVlan => {
   
                // 1. Création du canal de progression (Sender / Receiver)
                let (progress_tx, progress_rx) = channel();
                app.progress_rx = Some(progress_rx);

                // 2. Initialisation de la modale avec les 5 étapes
                let labels = vec![
                    "Entrée en mode configuration".to_string(),
                    "Sélection du VLAN".to_string(),
                    "Application du nouveau nom".to_string(),
                    "Enregistrement et sortie".to_string(),
                    "Actualisation de la table".to_string(),
                ];
                app.progress_modal = Some(ProgressModal::new("Mise à jour du switch", labels));

                // if let Some(mut sw) = app.switch.take() {
                if let Some(mut sw) = app.switch.lock().unwrap().take() {
                    let tx = app.tx.clone();
                    if let (Some(vlan_id), Some(vlan_name)) = (app.editing_vlan_target_id.take(), app.editing_vlan_target_name.take()) {
                        thread::spawn(move || {
                            let result = (|| {
                                // On passe progress_tx à la fonction du switch
                                sw.rename_vlan(&vlan_id, &vlan_name, progress_tx)?;
                                Ok(sw)
                            })().map_err(|e: Box<dyn std::error::Error>| e.to_string());

                            let _ = tx.send(result);
                        });
                    }
                }
                app.state = ConnectionState::GrabbingRenameVlan;
            }

            ConnectionState::GrabbingRenameVlan => {
                // 1. Dépouillement en temps réel des messages de progression du thread
                if let Some(rx) = &app.progress_rx {
                    while let Ok((index, state)) = rx.try_recv() {
                        if let Some(modal) = &mut app.progress_modal {
                            modal.set_step_state(index, state);
                        }
                    }
                }

                if let Ok(msg) = app.rx.try_recv() {
                    
                    // Fermeture et nettoyage de la modale de progression
                    app.progress_modal = None;
                    app.progress_rx = None;

                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            // app.switch = Some(sw);
                            *app.switch.lock().unwrap() = Some(sw);
                            app.config_modified = true;
                            app.state = ConnectionState::Connected;
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Renommage VLAN : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }
            
            ConnectionState::RequestDeleteVlan => {
                if let Some(vlan_id) = app.deleting_vlan_id.clone() {
                    if let Some(mut sw) = app.switch.lock().unwrap().take() {
                        let tx = app.tx.clone();
                        thread::spawn(move || {
                            let result = (|| {
                                sw.delete_vlan(&vlan_id)?;
                                Ok(sw)
                            })()
                            .map_err(|e: Box<dyn std::error::Error>| e.to_string());

                            let _ = tx.send(result);
                        });
                    }
                }
                app.state = ConnectionState::GrabbingDeleteVlan;
            }

            ConnectionState::GrabbingDeleteVlan => {
                if let Ok(msg) = app.rx.try_recv() {
                    app.deleting_vlan_id = None;
                    match msg {
                        Ok(sw) => {
                            app.displayed_switch = Some(sw.clone());
                            *app.switch.lock().unwrap() = Some(sw);
                            app.config_modified = true;
                            app.state = ConnectionState::Connected;
                        }
                        Err(e) => {
                            app.state = ConnectionState::Error(format!("Suppression VLAN : {}", e));
                        }
                    }
                }
                ui.ctx().request_repaint();
            }

            ConnectionState::Disconnected => {
                modale_select_switch(app, ui);
            }
            _ => {}
        }
    }

fn egmd_frame_fill(ui: &mut egui::Ui, color: egui::Color32) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, color);
}

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([900.0, 640.0])
            .with_title("ProCurve Manager"),
        ..Default::default()
    };

    eframe::run_native(
        "Gestionnaire ProCurve",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}