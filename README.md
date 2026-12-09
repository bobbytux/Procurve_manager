# ProCurve Manager

Application de bureau écrite en **Rust** permettant de gérer, configurer et administrer des commutateurs réseau **HP / Aruba ProCurve** via une interface graphique moderne, un terminal intégré et plusieurs protocoles de connexion.

---

## ✨ Fonctionnalités principales

* **Multi-protocoles de connexion** :
  * **SSH** (`ssh_switch.rs`) pour l'administration sécurisée à distance.
  * **Telnet** (`telnet_switch.rs`) pour la prise en charge des équipements hérités ou réseaux isolés.
  * **Liaison série RS-232** (`rs232_switch.rs`) pour l'accès console direct (USB-to-Serial / port COM).
* **Gestion centralisée des équipements** :
  * Chargement et sauvegarde des profils de commutateurs via fichier de configuration TOML (`config/switches.toml` et `switch_configs.rs`).
  * Abstraction unifiée du modèle de commutateur et de ses opérations (`switch.rs`).
* **Terminal intégré** :
  * Émulateur de terminal embarqué (`terminal.rs`) avec police monospace dédiée (`JetBrainsMono-Regular.ttf`) pour exécuter des commandes CLI ProCurve directement dans l'application.
* **Interface graphique réactive & composants dédiés** :
  * Widgets personnalisés (`widgets.rs`) adaptés à la visualisation des ports, VLANs et états des équipements.
* **Internationalisation (i18n)** :
  * Support multilingue intégré (`i18n.rs`).

---

## 🏗️ Architecture du projet

```text
Procurve_manager/
├── assets/
│   └── JetBrainsMono-Regular.ttf   # Police monospace pour le terminal intégré
├── config/
│   └── switches.toml               # Configuration des commutateurs (hôtes, ports, protocoles)
├── src/
│   ├── main.rs                     # Point d'entrée et boucle principale de l'interface graphique
│   ├── connection.rs               # Gestionnaire abstrait des sessions et états de connexion
│   ├── switch.rs                   # Modèle métier et commandes HP ProCurve
│   ├── switch_configs.rs           # Lecture / écriture et parsing de la configuration TOML
│   ├── ssh_switch.rs               # Implémentation du transport SSH
│   ├── telnet_switch.rs            # Implémentation du transport Telnet
│   ├── rs232_switch.rs             # Implémentation du transport Série (RS-232)
│   ├── terminal.rs                 # Logique et rendu du terminal intégré
│   ├── widgets.rs                  # Composants graphiques personnalisés
│   └── i18n.rs                     # Traductions et gestion des langues
├── Cargo.toml                      # Dépendances et métadonnées du projet Rust
└── README.md
```

---

## 🚀 Installation et compilation

### Prérequis

* **Rust** (édition 2021 ou supérieure) et **Cargo** installés via [rustup](https://rustup.rs/).
* *(Sous Linux)* Les bibliothèques système requises pour l'affichage graphique et l'accès aux ports série (ex. `libudev-dev`, `pkg-config`, `libssl-dev` selon les crates utilisées).

### Cloner et compiler

```bash
git clone https://github.com/bobbytux/Procurve_manager.git
cd Procurve_manager
cargo build --release
```

### Lancer l'application

```bash
cargo run --release
```

---

## ⚙️ Configuration

Les équipements sont définis dans le fichier `config/switches.toml`. Avant le premier lancement, adaptez ce fichier avec les paramètres de vos commutateurs (nom, adresse IP ou port série `/dev/ttyUSB0` / `COMx`, protocole `ssh` / `telnet` / `serial`, identifiants, etc.).

---

## 🛠️ Feuille de route / Améliorations prévues

* [ ] Sauvegarde et restauration automatique des configurations (`running-config` / `startup-config`).
* [ ] Gestion visuelle avancée des VLANs (tagged / untagged) par port.
* [ ] Chiffrement des identifiants stockés dans `switches.toml`.
* [ ] Export de rapports d'état et journaux de session.

---

## 📄 Licence

Ce projet est distribué sous licence open-source MIT.