//! Synthetic profile for the Windows installer lifecycle test, not a user migration tool.
use origamishell_core::{load_config, save_config, Config, Host, vault::{Secret, Vault}};
use std::{env, path::PathBuf};

const ID: &str = "installer-smoke";
// Public test values. Never use them for a real vault or an account.
const MASTER: &str = "CI-only-vault-passphrase";
const VALUE: &str = "CI-only-credential";

fn main() -> Result<(), String> {
    if env::var("GITHUB_ACTIONS").as_deref() != Ok("true")
        || env::var("RUNNER_OS").as_deref() != Ok("Windows")
        || env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted") {
        return Err("Reserved for disposable GitHub-hosted Windows runners".into());
    }
    let mode = env::args().nth(1).ok_or("seed or verify required")?;
    let dir = PathBuf::from(env::var_os("APPDATA").ok_or("APPDATA missing")?)
        .join("fr.origamishell.desktop");
    let config_file = dir.join("config.json");
    let vault_file = dir.join("vault.json");
    let mut vault = Vault::new(vault_file.clone());
    match mode.as_str() {
        "seed" => {
            if config_file.exists() || vault_file.exists() || dir.join("vault-keyring.enabled").exists() {
                return Err("Existing data; refusing to overwrite it".into());
            }
            let mut config = Config::default();
            config.font_size = 19;
            config.hosts.push(serde_json::from_value::<Host>(serde_json::json!({
                "id": ID, "name": "Installer CI fixture", "address": "example.invalid",
                "username": "ci", "port": 22, "credential_id": ID,
                "favorite": true, "quantum_policy": "prefer"
            })).map_err(|e| e.to_string())?);
            save_config(&config_file, &config)?;
            vault.create(MASTER.into())?;
            vault.put(Secret {
                id: ID.into(), label: "Installer CI fixture".into(), username: "ci".into(),
                kind: "password".into(), value: VALUE.into(), passphrase: String::new(),
            })?;
            vault.lock();
        }
        "verify" => {
            let config = load_config(&config_file)?;
            if config.font_size != 19 || config.hosts.len() != 1
                || config.hosts[0].id != ID || config.hosts[0].credential_id != ID
                || !config.hosts[0].favorite {
                return Err("Preferences or saved session changed".into());
            }
            vault.unlock(MASTER.into())?;
            if vault.reveal(ID)? != VALUE || vault.list()?.len() != 1 {
                return Err("Synthetic vault record changed".into());
            }
            vault.lock();
        }
        _ => return Err("seed or verify required".into()),
    }
    println!("Installer fixture: {mode} OK");
    Ok(())
}
