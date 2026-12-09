use std::collections::HashMap;
use std::fs;
use std::path::Path;
use serde::{Deserialize, Serialize};

// Structure représentant un switch avec tous ses champs à plat
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchConfig {
    pub name: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_mode: Option<String>, // ex: "Telnet", "RS232", "Ssh"
    
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,

    // Champs spécifiques aux modes Telnet et SSH
    
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tcp_port: Option<u16>,
    
    // Champs spécifiques au mode RS232

    #[serde(skip_serializing_if = "Option::is_none")]
    pub port_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baud_rate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nb_bits: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nb_stopbits: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parity: Option<String>,
    
    // Authentification
    // TODO : Gérer authentication & demande de password

    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
}

// Structure globale pour le fichier TOML basée sur une HashMap (clé = nom du switch)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub switches: HashMap<String, SwitchConfig>,
}

const CONFIG_DIR: &str = "config";
const CONFIG_FILE: &str = "config/switches.toml";

impl SwitchConfig {
    /// Crée une configuration par défaut
    pub fn new_default(name: &str) -> Self {
        Self {
            name: name.to_string(),
            access_mode: None,  // Telnet ou RS232
            model: None,        // inutilisé pour le moment
            ip: None,           // Aucune ip par défaut
            tcp_port: None,     // 23 par défaut pour Telnet, 22 par défaut por ssh si non spécifié
            port_name: None,    // COM1 par défaut si non spécifié
            baud_rate: None,    // 9600 par défaut si non spécifié
            nb_bits: None,      // 8 par défaut si non spécifié
            nb_stopbits: None,  // 1 par défaut si non spécifié
            parity: None,       // none par défaut si non spécifié
            username: None,     // Inutilisé pour le moment
        }
    }

    /// Charge la liste des switches depuis le fichier config/switches.toml sous forme de vecteur
    /// TODO : vérifier la configuration et proposer de la mettre à jour si incomplète ou incohérente

    pub fn load_config() -> Vec<SwitchConfig> {
        if !Path::new(CONFIG_DIR).exists() {
            let _ = fs::create_dir_all(CONFIG_DIR);
        }

        if Path::new(CONFIG_FILE).exists() {
            if let Ok(contents) = fs::read_to_string(CONFIG_FILE) {
                if let Ok(app_config) = toml::from_str::<AppConfig>(&contents) {
                    if !app_config.switches.is_empty() {
                        return app_config.switches.into_values().collect();
                    }
                }
            }
        }

        // Si le fichier n'existe pas ou est vide, on initialise avec un switch par défaut
        let default_switch = SwitchConfig::new_default("switch 1");
        let switches = vec![default_switch];
        SwitchConfig::save_config(&switches);

        switches
    }

    /// Sauvegarde la collection des switches dans config/config.toml
    pub fn save_config(switches: &[SwitchConfig]) {
        if !Path::new(CONFIG_DIR).exists() {
            let _ = fs::create_dir_all(CONFIG_DIR);
        }

        let mut switches_map = HashMap::new();
        for s in switches {
            switches_map.insert(s.name.clone(), s.clone());
        }
        
        let app_config = AppConfig { switches: switches_map };
        if let Ok(encoded) = toml::to_string(&app_config) {
            let _ = fs::write(CONFIG_FILE, encoded);
        }
    }
}