use crate::Result;
use serde::{Deserialize,Serialize};
use std::path::Path;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RdpOptions {
    pub domain: String,
    pub width: u16,
    pub height: u16,
    pub dynamic_resolution: bool,
    pub smart_sizing: bool,
    pub share_folder: String,
    pub share_drives: String,
    pub clipboard: bool,
    pub fullscreen: bool,
    pub multimon: bool,
    pub audio: bool,
    pub auto_reconnect: bool,
    pub certificate: String,
    pub security: String,
    pub resolution_mode: String,
    pub color_depth: u8,
    pub network: String,
    pub keyboard: String,
    pub monitors: String,
    pub microphone: bool,
    pub compression: bool,
    pub wallpaper: bool,
    pub admin_session: bool,
    pub notes: String,
    pub view_mode: String,
}
impl Default for RdpOptions {
    fn default() -> Self {
        Self { domain: String::new(), width: 1280, height: 800, dynamic_resolution: true, smart_sizing: false, share_folder: String::new(), share_drives: String::new(),
            clipboard: true, fullscreen: false, multimon: false, audio: false,
            auto_reconnect: true, certificate: "strict".into(), security: "nla".into(),
            resolution_mode: "custom".into(), color_depth: 0, network: "auto".into(),
            keyboard: "auto".into(), monitors: String::new(), microphone: false,
            compression: true, wallpaper: false, admin_session: false, notes: String::new(), view_mode: "separate".into() }
    }
}
impl RdpOptions {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.view_mode.as_str(),"separate"|"embedded") {return Err("Mode d’affichage RDP invalide".into());}
        if self.domain.len() > 255 || self.domain.chars().any(|c| c.is_control() || c.is_whitespace() || c == '/' || c == '\\') {
            return Err("Domaine RDP invalide".into());
        }
        if !(640..=8192).contains(&self.width) || !(480..=8192).contains(&self.height) {
            return Err("Résolution RDP invalide (640×480 à 8192×8192)".into());
        }
        if !matches!(self.certificate.as_str(), "strict" | "tofu" | "ignore") || !matches!(self.security.as_str(), "nla" | "tls" | "auto" | "rdp") {
            return Err("Politique de sécurité RDP invalide".into());
        }
        if !self.share_folder.is_empty() && (!Path::new(&self.share_folder).is_absolute() && !self.share_folder.starts_with('/') && !(self.share_folder.as_bytes().get(1)==Some(&b':') && matches!(self.share_folder.as_bytes().get(2),Some(b'/'|b'\\'))) && !self.share_folder.starts_with(r"\\") || self.share_folder.len() > 4096 || self.share_folder.chars().any(|c| c.is_control() || c == ',')) {
            return Err("Dossier RDP partagé invalide (chemin absolu, sans virgule)".into());
        }
        // Letters only: never allow wildcard, paths or additional .rdp properties.
        if !self.share_drives.is_empty() && (self.share_drives.len()>51 ||
            !self.share_drives.split(',').all(|v|v.len()==1 && v.as_bytes()[0].is_ascii_uppercase()) ||
            self.share_drives.split(',').collect::<std::collections::HashSet<_>>().len()!=self.share_drives.split(',').count()){
            return Err("Lecteurs RDP invalides (lettres uniques, exemple D,E)".into());
        }
        if !matches!(self.resolution_mode.as_str(), "custom" | "window" | "screen") ||
            !matches!(self.color_depth, 0 | 16 | 24 | 32) ||
            !matches!(self.network.as_str(), "auto" | "lan" | "wan" | "broadband" | "broadband-low" | "broadband-high" | "modem") ||
            !matches!(self.keyboard.as_str(), "auto" | "fr" | "us" | "gb" | "de" | "be" | "ch" | "es" | "it") ||
            self.notes.len() > 4096 {
            return Err("Options avancées RDP invalides".into());
        }
        if !self.monitors.is_empty() && (self.monitors.len() > 128 ||
            !self.monitors.split(',').all(|id| id.parse::<u8>().is_ok_and(|n| n <= 63))) {
            return Err("Liste de moniteurs invalide (exemple : 0,1)".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn windows_drive_selection_is_explicit() {
        let mut o=RdpOptions::default();
        assert!(o.share_drives.is_empty());
        for v in ["D,E","C",""] {o.share_drives=v.into();assert!(o.validate().is_ok());}
        for v in ["*","C:","D,D","d","D,","D\r\nredirectclipboard:i:1"] {o.share_drives=v.into();assert!(o.validate().is_err());}
        let old: RdpOptions=serde_json::from_str("{}").unwrap();
        assert!(old.share_drives.is_empty());
    }
}
