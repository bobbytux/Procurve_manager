use crate::connection::{Connection, ConnEvent};
use crate::widgets::StepState;
use std::sync::mpsc::Sender;
use std::collections::HashMap;
use std::io;
use std::time::Duration;

type ProgressMessage = (usize, StepState);

// Délai maximal d'attente du prompt après une commande
const CMD_TIMEOUT: Duration = Duration::from_secs(5);

pub struct SwitchInfos {
    pub configured_name: Option<String>,
    pub system_contact: Option<String>,
    pub system_location: Option<String>,
    pub time_zone: Option<String>,
    pub daylight_time_rule: Option<String>,
    pub software_revision: Option<String>,
    pub rom_version: Option<String>,
    pub base_mac: Option<String>,
    pub ip_address: Option<String>,
    pub serial_number: Option<String>,
    pub switch_time: Option<String>,
    pub ports: Vec<PortInfo>,
    pub vlans: Vec<VlanInfo>,
    pub trunks: Vec<TrunkInfo>,
    connection: Option<Connection>,
}

#[derive(Debug, Clone)]
pub struct PortInfo {
    pub port: u16,
    pub name: Option<String>, // TODO : implémenter 'show name' pour récupérer les éventuels noms donnés aux ports
    pub port_type: Option<String>,
    pub intrusion_alert: String,
    pub enabled: String,
    pub status: String,
    pub speed_mode: Option<String>,
    pub flow_ctrl: Option<String>,
    pub bcast_limit: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VlanInfo {
    pub id: String,
    pub name: String,
    pub ports: String,
    pub port_numbers: Vec<u16>,
}

#[derive(Debug, Clone)]
pub struct TrunkInfo {
    pub group: String,
    pub group_type: String,
    pub ports: String,
    // pub port_numbers: Vec<u16>,
    // pub status: String,
}

impl VlanInfo {
    pub fn is_deletable(&self) -> bool {
        self.id != "1"
            && !self.name.eq_ignore_ascii_case("DEFAULT_VLAN")
            && self.port_numbers.is_empty()
            && (self.ports.is_empty() || self.ports == "-")
    }
}

impl SwitchInfos {

    pub fn clone(&self) -> Self {
        Self {
            configured_name: self.configured_name.clone(),
            system_contact: self.system_contact.clone(),
            system_location: self.system_location.clone(),
            time_zone: self.time_zone.clone(),
            daylight_time_rule: self.daylight_time_rule.clone(),
            software_revision: self.software_revision.clone(),
            rom_version: self.rom_version.clone(),
            base_mac: self.base_mac.clone(),
            ip_address: self.ip_address.clone(),
            serial_number: self.serial_number.clone(),
            switch_time: self.switch_time.clone(),
            ports: self.ports.clone(),
            vlans: self.vlans.clone(),
            trunks: self.trunks.clone(),
            connection: None, // Le clone (displayed_switch) n'a pas de connexion
        }
    }

    pub fn new(connection: Connection) -> Self {
        Self {
            configured_name: None,
            system_contact: None,
            system_location: None,
            time_zone: None,
            daylight_time_rule: None,
            software_revision: None,
            rom_version: None,
            base_mac: None,
            ip_address: None,
            serial_number: None,
            switch_time: None,
            ports: Vec::new(),
            vlans: Vec::new(),
            trunks: Vec::new(),
            connection: Some(connection),
        }
    }

    pub fn initialize(&mut self) -> Result<(), Box<dyn std::error::Error>> {

        self.run_soft("\x03", 300); // CTRL+C au cas où une commande aurait été entrée et non validée
        self.run_soft("\r\n", 300); // Deux CRLF au cas où la vitesse n'aurait pas été détectée (RS232)
        self.run_soft("\r\n", 300);

        let resp_nopage = self.run_soft("no page\r\n", 500); // Suppression de la pagination automatique
        if resp_nopage.contains("Press any key") {
            self.run_soft("\r\n", 300);
        }

        let response = self.run("show system-information")?;

        if response.trim().is_empty() {
            return Err("Le switch n'a pas répondu à la demande d'informations système".into());
        }

        for line in response.lines() {
            if line.contains("System Name") {
                if let Some(part) = line.split(':').nth(1) {
                    let cleaned = part.trim();
                    if !cleaned.is_empty() {
                        self.configured_name = Some(cleaned.to_string());
                    }
                }
            }

            if line.contains("System Contact") {
                if let Some(part) = line.split(':').nth(1) {
                    let cleaned = part.trim();
                    if !cleaned.is_empty() {
                        self.system_contact = Some(cleaned.to_string());
                    }
                }
            }

            if line.contains("System Location") {
                if let Some(part) = line.split(':').nth(1) {
                    let cleaned = part.trim();
                    if !cleaned.is_empty() {
                        self.system_location = Some(cleaned.to_string());
                    }
                }
            }

            if line.contains("Time Zone") {
                if let Some(part) = line.split("Time Zone").nth(1) {
                    let sub_part = part.split("Daylight").next().unwrap_or(part);
                    let cleaned = sub_part.trim_start_matches(|c| c == ':' || c == ' ').trim();
                    if !cleaned.is_empty() {
                        let formatted_tz = if let Ok(tz_minutes) = cleaned.parse::<i32>() {
                            let sign = if tz_minutes >= 0 { "+" } else { "-" };
                            let abs_minutes = tz_minutes.abs();
                            let hours = abs_minutes / 60;
                            let mins = abs_minutes % 60;
                            format!("{} (UTC{}{:02}:{:02})", cleaned, sign, hours, mins)
                        } else {
                            cleaned.to_string()
                        };

                        self.time_zone = Some(formatted_tz);
                    }
                }
            }

            if line.contains("Daylight Time Rule") {
                if let Some(part) = line.split("Daylight Time Rule").nth(1) {
                    let cleaned = part.trim_start_matches(|c| c == ':' || c == ' ').trim();
                    if !cleaned.is_empty() {
                        self.daylight_time_rule = Some(cleaned.to_string());
                    }
                }
            }

            if line.contains("Software revision") {
                if let Some(sw_part) = line.split("Software revision").nth(1) {
                    if let Some(val) = sw_part.split("Base MAC Addr").next() {
                        let cleaned = val.trim_start_matches(|c| c == ':' || c == ' ').trim();
                        if !cleaned.is_empty() {
                            self.software_revision = Some(cleaned.to_string());
                        }
                    }
                }
            }

            if line.contains("Firmware revision") {
                // println!("****** Firmware revision trouvé : [{}]", line);
                if let Some(sw_part) = line.split("Firmware revision").nth(1) {
                    if let Some(val) = sw_part.split("Base MAC Addr").next() {
                        let cleaned = val.trim_start_matches(|c| c == ':' || c == ' ').trim();
                        if !cleaned.is_empty() {
                            self.software_revision = Some(cleaned.to_string());
                        }
                    }
                }
            }

            if line.contains("Base MAC Addr") {
                if let Some(part) = line.split("Base MAC Addr").nth(1) {
                    let cleaned = part.trim_start_matches(|c| c == ':' || c == ' ').trim();
                    if let Some(mac) = cleaned.split_whitespace().next() {
                        self.base_mac = Some(mac.to_string());
                    }
                }
            }

            if line.contains("ROM Version") {
                if let Some(rom_part) = line.split("ROM Version").nth(1) {
                    if let Some(val) = rom_part.split("Serial Number").next() {
                        let cleaned = val.trim_start_matches(|c| c == ':' || c == ' ').trim();
                        if !cleaned.is_empty() {
                            self.rom_version = Some(cleaned.to_string());
                        }
                    }
                }
            }

            if line.contains("Serial Number") {
                if let Some(part) = line.split("Serial Number").nth(1) {
                    let cleaned = part.trim_start_matches(|c| c == ':' || c == ' ').trim();
                    if let Some(sn) = cleaned.split_whitespace().next() {
                        self.serial_number = Some(sn.to_string());
                    }
                }
            }
        }

        self.configured_name = Some(self.configured_name.clone().unwrap_or_else(|| "?".to_string()));
        self.system_contact = Some(self.system_contact.clone().unwrap_or_else(|| "".to_string()));
        self.system_location = Some(self.system_location.clone().unwrap_or_else(|| "".to_string()));
        self.time_zone = Some(self.time_zone.clone().unwrap_or_else(|| "".to_string()));
        self.daylight_time_rule = Some(self.daylight_time_rule.clone().unwrap_or_else(|| "".to_string()));
        self.software_revision = Some(self.software_revision.clone().unwrap_or_else(|| "".to_string()));
        self.rom_version = Some(self.rom_version.clone().unwrap_or_else(|| "".to_string()));
        self.base_mac = Some(self.base_mac.clone().unwrap_or_else(|| "".to_string()));
        self.serial_number = Some(self.serial_number.clone().unwrap_or_else(|| "".to_string()));

        Ok(())
    }

    // Contruit une hasmap à partir des entêtes des tables retournées par le switch
    // lignes de la table -> pour chaque colonne de la table [nom_de_la_colonne => (index_de_début, index_fin)]

    fn parse_table_headers(lines: &[&str], separator_idx: usize) -> HashMap<String, (usize, usize)> {
        let mut col_map = HashMap::new();
    
        if separator_idx == 0 || separator_idx >= lines.len() {
            return col_map;
        }

        let separator_line = lines[separator_idx];

        // 1. Découpage des plages (start, end) basé sur les tirets de la ligne "---"
        let mut col_ranges = Vec::new();
        let bytes = separator_line.as_bytes();
        let mut i = 0;

        while i < bytes.len() {
            if bytes[i] == b'-' {
                let start = i;
                while i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                let end = i;
                col_ranges.push((start, end));
            } else {
                i += 1;
            }
        }

        // 2. Remontée dynamique pour collecter toutes les lignes d'en-tête situées au-dessus
        let mut header_lines = Vec::new();
        let mut current_idx = separator_idx as isize - 1;

        while current_idx >= 0 {
            let line = lines[current_idx as usize];
            // Si la ligne est vide ou ne contient que des espaces/pipes de séparation de tableau, on s'arrête
            if line.trim().is_empty() || line.chars().all(|c| c == '|' || c.is_whitespace()) {
                break;
            }
            header_lines.push(line);
            current_idx -= 1;
        }

        // Les lignes ont été récupérées de bas en haut, on les remet dans l'ordre chronologique (de haut en bas)
        header_lines.reverse();

        // 3. Pour chaque plage de colonnes, concaténer les morceaux de texte verticaux
        for range in col_ranges {
            let mut full_name_parts = Vec::new();

            for h_line in &header_lines {
                let part = if h_line.len() >= range.1 {
                    h_line[range.0..range.1].trim()
                } else if h_line.len() > range.0 {
                    h_line[range.0..].trim()
                } else {
                    ""
                };

                if !part.is_empty() {
                    full_name_parts.push(part);
                }
            }

            // Concaténation avec un espace si l'en-tête est sur plusieurs lignes (ex: "Flow" + "Ctrl" -> "flow ctrl")
            let col_name = full_name_parts.join(" ");

            if !col_name.is_empty() {
                col_map.insert(col_name.to_lowercase(), range);
            }
        }

        col_map
    }

    pub fn get_interfaces_brief(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.run_soft("no page\r\n", 500);

        let response = self.run("show interfaces brief")?;

        let mut ports = Vec::new();
        let lines: Vec<&str> = response.lines().collect();
        let mut separator_idx = None;

        // Recherche de l'index de la ligne de tirets "---"
        for (idx, line) in lines.iter().enumerate() {
            if line.trim().starts_with("---") {
                separator_idx = Some(idx);
                break;
            }
        }

        let Some(sep_idx) = separator_idx else {
            return Err("Impossible de trouver le tableau des interfaces dans la réponse du switch".into());
        };

        // Récupération immédiate et fiable de la map des colonnes via la ligne juste au-dessus
        let col_map = Self::parse_table_headers(&lines, sep_idx);

        // Analyse des lignes de données situées après la ligne de tirets
        for line in lines.iter().skip(sep_idx + 1) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed.ends_with('#') || (trimmed.contains("switch") && trimmed.contains('#')) {
                break;
            }

            // Fonction helper pour extraire une valeur par le nom de sa colonne
            let extract = |name: &str| -> String {
                if let Some(&(start, end)) = col_map.get(&name.to_lowercase()) {
                    if line.len() >= end {
                        return line[start..end].trim().to_string();
                    } else if line.len() > start {
                        return line[start..].trim().to_string();
                    }
                }
                "".to_string()
            };

            let port_str = extract("port");
            let port_digits: String = port_str.chars().take_while(|c| c.is_ascii_digit()).collect();
            if port_digits.is_empty() {
                continue;
            }
            let port: u16 = port_digits.parse().unwrap_or(0);

            let name_str = extract("name");
            let name = if name_str.is_empty() { None } else { Some(name_str) };

            let type_str = extract("type");
            let port_type = if type_str.is_empty() { None } else { Some(type_str) };

            let intrusion_alert = extract("intrusion alert");
            let enabled = extract("enabled");
            let status = extract("status");
        
            let speed_mode = {
                let s = extract("mode");
                if s.is_empty() { None } else { Some(s) }
            };
            let flow_ctrl = {
                let s = extract("flow ctrl");
                if s.is_empty() { None } else { Some(s) }
            };
            let bcast_limit = {
                let s = extract("bcast limit");
                if s.is_empty() { None } else { Some(s) }
            };

            ports.push(PortInfo {
                port,
                name,
                port_type,
                intrusion_alert,
                enabled,
                status,
                speed_mode,
                flow_ctrl: Some(flow_ctrl.unwrap_or_else(|| "?".to_string())),
                bcast_limit: Some(bcast_limit.unwrap_or_else(|| "?".to_string())),
            });
        }

        self.ports = ports;
        Ok(())
    }


    pub fn get_ip_address(&mut self) -> Result<Option<String>, Box<dyn std::error::Error>> {
        let response = self.run("show ip")?;

        if response.trim().is_empty() {
            return Ok(None);
        }

        for line in response.lines() {
            let trimmed = line.trim();
            if trimmed.contains("DEFAULT_VLAN") || trimmed.contains("DHCP/Bootp") || trimmed.contains("Manual") || trimmed.contains("Static") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                
                for part in parts {
                    let clean_part = part.trim_matches(|c| c == '|' || c == ' ');
                    if clean_part.chars().filter(|&c| c == '.').count() == 3 
                        && clean_part.chars().all(|c| c.is_ascii_digit() || c == '.') 
                        && clean_part != "255.255.255.0" 
                    {
                        self.ip_address = Some(clean_part.to_string());
                        return Ok(Some(clean_part.to_string()));
                    }
                }
            }
        }
        Ok(None)
    }

    pub fn get_vlans(&mut self) -> Result<(), Box<dyn std::error::Error>> {

        // LECTURE DE LA LISTE DES VLANS

        let response = self.run("show vlans")?;

        let mut vlan_list = Vec::new();
        let mut parsing = false;
        let mut cols_sizes: Vec<usize> = Vec::new();

        for line in response.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("---") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                for part in parts {
                    cols_sizes.push(part.len());
                }
                parsing = true;
                continue;
            }
            if parsing {

                // Ligne vide ou retour au prompt ?
                if trimmed.is_empty() || trimmed.ends_with('#') {
                    break;
                }

                let id = trimmed[0..cols_sizes[0]].trim();
                let name = trimmed[(cols_sizes[0]+1)..(cols_sizes[0]+cols_sizes[1]+1)].trim();

                vlan_list.push((id, name));
            }
        }


        // POUR CHAQUE VLAN, LECTURE DE LA LISTE DES PORTS QUI Y SONT RATTACHES

        let mut vlans = Vec::new();

        for (vlan_id, vlan_name) in vlan_list {
            let cmd = format!("show vlans {}", vlan_id);
            let vlan_resp = self.run(&cmd)?;

            let mut numeric_ports = Vec::new();
            let mut other_items = Vec::new(); // Il peut aussi y avoir un nom de trunk
            let mut port_parsing = false;

            for line in vlan_resp.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("---") {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    for part in parts {
                        cols_sizes.push(part.len());
                    }
                    port_parsing = true;
                    continue;
                }
                if port_parsing {
                    if trimmed.is_empty() || trimmed.ends_with('#') {
                        break;
                    }
                    let port_name = trimmed[0..cols_sizes[0]].trim();
                    if let Ok(num) = port_name.parse::<u32>() {
                        numeric_ports.push(num);
                    } else {
                        other_items.push(port_name.to_string());
                    }
                }
            }

            // MISE EN FORME / REGROUPEMENT DES PORTS PAR PLAGES

            numeric_ports.sort();

            let mut ranges = Vec::new();
            if !numeric_ports.is_empty() {
                let mut start = numeric_ports[0];
                let mut end = numeric_ports[0];

                for &p in numeric_ports.iter().skip(1) {
                    if p == end + 1 {
                        end = p;
                    } else {
                        if start == end {
                            ranges.push(format!("{}", start));
                        } else if start + 1 == end {
                            ranges.push(format!("{}", start));
                            ranges.push(format!("{}", end));
                        } else {
                            ranges.push(format!("{}-{}", start, end));
                        }
                        start = p;
                        end = p;
                    }
                }
                if start == end {
                    ranges.push(format!("{}", start));
                } else if start + 1 == end {
                    ranges.push(format!("{}", start));
                    ranges.push(format!("{}", end));
                } else {
                    ranges.push(format!("{}-{}", start, end));
                }
            }

            for item in other_items {
                ranges.push(item);
            }

            let ports_str = if ranges.is_empty() {
                "-".to_string()
            } else {
                ranges.join(",")
            };

            let port_numbers: Vec<u16> = numeric_ports.iter().map(|&p| p as u16).collect();

            vlans.push(VlanInfo {
                id: vlan_id.to_string(),
                name: vlan_name.to_string(),
                ports: ports_str,
                port_numbers,
            });
        }

        self.vlans = vlans;

        Ok(())
    }

    // 
    
    pub fn get_trunks(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let response = self.run("show trunk")?;

        let lines: Vec<&str> = response.lines().collect();
        let mut separator_idx = None;

        for (idx, line) in lines.iter().enumerate() {
            if line.trim().starts_with("---") {
                separator_idx = Some(idx);
                break;
            }
        }

        let Some(sep_idx) = separator_idx else {
            return Err("Impossible de trouver le tableau des trunks dans la réponse du switch".into());
        };

        // Utilisation de notre fonction générique d'en-tête
        let col_map = Self::parse_table_headers(&lines, sep_idx);

        // Structures temporaires pour regrouper les ports par groupe de trunk
        // et mémoriser leur type respectif
        let mut trunk_ports_map: std::collections::HashMap<String, Vec<u16>> = std::collections::HashMap::new();
        let mut trunk_types_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();

        for line in lines.iter().skip(sep_idx + 1) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed.ends_with('#') || (trimmed.contains("switch") && trimmed.contains('#')) {
                break;
            }

            let extract = |name: &str| -> String {
                if let Some(&(start, end)) = col_map.get(&name.to_lowercase()) {
                    if line.len() >= end {
                        return line[start..end].trim().to_string();
                    } else if line.len() > start {
                        return line[start..].trim().to_string();
                    }
                }
                "".to_string()
            };

            // Extraction des colonnes clés
            let port_str = extract("port");
            let group_str = extract("trunk"); // ou "group" selon le firmware du switch
            let type_str = extract("type");

            // Si le champ trunk/group est vide ou ne commence pas par Trk, on ignore la ligne
            let group = if group_str.is_empty() {
                extract("group")
            } else {
                group_str
            };

            if !group.starts_with("Trk") && !group.starts_with("TRK") {
                continue;
            }

            // Extraction du numéro de port numérique (ex: "A1" -> 1 ou port direct)
            let port_digits: String = port_str.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(port_num) = port_digits.parse::<u16>() {
                trunk_ports_map.entry(group.clone()).or_default().push(port_num);
                if !type_str.is_empty() {
                    trunk_types_map.insert(group, type_str);
                }
            }
        }

        let mut trunks = Vec::new();
        for (group, mut ports_vec) in trunk_ports_map {
            ports_vec.sort();
            
            // Gestion de la mise en forme des plages de ports (ex: 1-4, 24)
            let mut ranges = Vec::new();
            if !ports_vec.is_empty() {
                let mut start = ports_vec[0];
                let mut end = ports_vec[0];

                for &p in ports_vec.iter().skip(1) {
                    if p == end + 1 {
                        end = p;
                    } else {
                        if start == end {
                            ranges.push(format!("{}", start));
                        } else if start + 1 == end {
                            ranges.push(format!("{}", start));
                            ranges.push(format!("{}", end));
                        } else {
                            ranges.push(format!("{}-{}", start, end));
                        }
                        start = p;
                        end = p;
                    }
                }
                if start == end {
                    ranges.push(format!("{}", start));
                } else if start + 1 == end {
                    ranges.push(format!("{}", start));
                    ranges.push(format!("{}", end));
                } else {
                    ranges.push(format!("{}-{}", start, end));
                }
            }

            let ports_str = ranges.join(",");
            let group_type = trunk_types_map.get(&group).cloned().unwrap_or_else(|| "LACP".to_string());

            trunks.push(TrunkInfo {
                group,
                group_type,
                ports: ports_str,
                // port_numbers: ports_vec,
            });
        }

        // Tri optionnel par nom de groupe pour un affichage propre dans l'UI
        trunks.sort_by(|a, b| a.group.cmp(&b.group));

        self.trunks = trunks;
        Ok(())
    }

    pub fn fetch_switch_time(&mut self) -> Result<String, Box<dyn std::error::Error>> {
        let response = self.run("show time")?; 
        let mut switch_time = String::new();

        for line in response.lines() {
            let trimmed = line.trim();
            if (trimmed.contains("Sun") || trimmed.contains("Mon") || trimmed.contains("Tue") || 
                trimmed.contains("Wed") || trimmed.contains("Thu") || trimmed.contains("Fri") || 
                trimmed.contains("Sat")) && trimmed.contains(':') 
            {
                let clean_line = if let Some(idx) = trimmed.find("show time") {
                    &trimmed[idx + 9..]
                } else {
                    trimmed
                };

                switch_time = clean_line.trim().to_string();
                break;
            }
        }

        if switch_time.is_empty() {
            return Err("Impossible de trouver l'heure dans la réponse du switch".into());
        }

        Ok(switch_time)
    }

    pub fn add_vlan(&mut self, id: &str, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.run_all(&[
            "configure terminal",
            &format!("vlan {}", id),
            &format!("name \"{}\"", name),
            "exit",
            "exit",
        ])?;
        Ok(())
    }

    pub fn rename_vlan(&mut self, id: &str, name: &str, tx: Sender<ProgressMessage>) -> Result<(), Box<dyn std::error::Error>> {

        let _ = tx.send((0, StepState::InProgress));
        self.run_all(&["enable", "configure terminal"])?;
        let _ = tx.send((0, StepState::Completed));

        let _ = tx.send((1, StepState::InProgress));
        self.run(&format!("vlan {}", id))?;
        let _ = tx.send((1, StepState::Completed));

        let _ = tx.send((2, StepState::InProgress));
        self.run(&format!("name \"{}\"", name))?;
        let _ = tx.send((2, StepState::Completed));

        let _ = tx.send((3, StepState::InProgress));
        self.run_all(&["exit", "exit"])?;
        let _ = tx.send((3, StepState::Completed));

        let _ = tx.send((4, StepState::InProgress));
        // Récupération de la table globale actualisée
        let response = self.run("show vlans")?;
        let _ = tx.send((4, StepState::Completed));

        // println!("Liste reçue");

        let mut parsing = false;
        let mut cols_sizes: Vec<usize> = Vec::new();

        for line in response.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("---") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    for part in parts {
                        cols_sizes.push(part.len());
                    }
                parsing = true;
                continue;
            }
            if parsing {
                if trimmed.is_empty() || trimmed.ends_with('#') {
                    break;
                }
                let v_id_str = trimmed[0..cols_sizes[0]].trim();

                let v_name = trimmed[cols_sizes[0]..(cols_sizes[0]+cols_sizes[1]+1)].trim();
                        
                // Mise à jour du nom dans self.vlans en conservant les ports existants
                if let Some(vlan_info) = self.vlans.iter_mut().find(|v| v.id == v_id_str) {
                    vlan_info.name = v_name.to_string();
                }
            }
        }

        // println!("Nom mis à jour dans la liste");

        Ok(())
    }

    pub fn delete_vlan(&mut self, id: &str) -> Result<(), Box<dyn std::error::Error>> {
        if id == "1" {
            return Err("Impossible de supprimer le VLAN par défaut (1)".into());
        }

        if let Some(vlan) = self.vlans.iter().find(|v| v.id == id) {
            if !vlan.is_deletable() {
                return Err(format!("Le VLAN {} a encore des ports affectés", id).into());
            }
        }

        self.run_all(&[
            "configure terminal",
            &format!("no vlan {}", id),
            "exit",
        ])?;

        self.get_vlans()?;
        Ok(())
    }

    fn conn(&mut self) -> io::Result<&mut Connection> {
        self.connection
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "Pas de connexion active"))
    }

    /// Envoie `cmd` + CRLF et attend le prompt. Erreur si le switch ne répond pas.
    fn run(&mut self, cmd: &str) -> io::Result<String> {
        let (text, prompt) = self.conn()?.request(&format!("{}\r\n", cmd), CMD_TIMEOUT)?;
        if prompt {
            Ok(text)
        } else {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("pas de prompt après « {} »", cmd),
            ))
        }
    }

    /// Enchaîne plusieurs commandes, renvoie la réponse de la dernière.
    fn run_all(&mut self, cmds: &[&str]) -> io::Result<String> {
        let mut last = String::new();
        for c in cmds {
            last = self.run(c)?;
        }
        Ok(last)
    }

    /// Envoi « au cas où » : texte brut (rien n'est ajouté), timeout court, jamais d'erreur.
    fn run_soft(&mut self, raw: &str, ms: u64) -> String {
        match self.conn().and_then(|c| c.request(raw, Duration::from_millis(ms))) {
            Ok((text, _)) => text,
            Err(_) => String::new(),
        }
    }

    // Utilisés par le terminal

    pub fn send_command(&mut self, cmd: &str) -> io::Result<()> {
        self.conn()?.send(cmd.as_bytes())
    }

    pub fn try_recv(&self) -> Option<ConnEvent> {
        self.connection.as_ref()?.try_recv()
    }
}