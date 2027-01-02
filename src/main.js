import {syncDestination,syncJob} from './cloud-sync-scheduler.js';
import {HOST_ICONS,hostIcon} from './host-icons.js';
import {openTerminal} from './terminal-open.js';
import {webProfileUrl,webProfileConnectable,webViewport,webPaneVisible,normalizeCertificateSha256,certificateExceptionNeedsConfirmation,validCertificateSha256,webLoginNeedsConfirmation} from './web-profile.js';
import {getVersion} from '@tauri-apps/api/app';
import {version as buildVersion} from '../package.json';
import {getCurrentWindow} from '@tauri-apps/api/window';
import {getCurrentWebview} from '@tauri-apps/api/webview';
import {open as pickFile} from '@tauri-apps/plugin-dialog';
import { invoke, Channel } from '@tauri-apps/api/core';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import '@xterm/xterm/css/xterm.css';
import './style.css';
import logo from './origami.png';
import { SmartColor,transportLost } from './smart-color.js';
import { mountRemoteTools } from './remote-ui.js';
import { parseOsc7,matchesOscHost,dropPosition,bashCwdHook } from './drop-path.js';
import { mountUpdates } from './updates-ui.js';
import { mountProductivity } from './productivity-ui.js';
import { mountTabMenu, duplicateSshHost } from './tab-menu.js';
import { mountVault } from './vault-ui.js';
import { THEMES, THEME_INFO, resolveTheme, sessionTheme, defaultConfig, defaultRdp, validateHost, groupedHosts, bytesFromBase64, registerCustomThemes, connectionTree, reorderIds } from './model.js';

if(window.__TAURI_INTERNALS__ && getCurrentWindow().label.startsWith("editor-")) {
  import("./code-editor.js").then(m=>m.mountEditor()).catch(e=>{document.querySelector("#app").textContent=String(e);});
} else {
const $ = (s,p=document) => p.querySelector(s);
const el = (tag, cls, txt) => {const e=document.createElement(tag); if(cls)e.className=cls;if(txt!==undefined)e.textContent=txt;return e;};
const paths = {
  keyboard:'<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M5 9h1m2 0h1m2 0h1m2 0h1m2 0h1M5 12h1m2 0h1m2 0h1m2 0h1m2 0h1M8 15h8"/>',
  transfer:'<path d="M3 8h17m-4-4 4 4-4 4M21 16H4m4-4-4 4 4 4"/>',
  monitor:'<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8m-4-4v4"/>',
  terminal:'<rect x="3" y="5" width="18" height="14" rx="3"/><path d="m7 9 3 3-3 3m6 0h4"/>',
  server:'<rect x="3" y="3" width="18" height="8" rx="2"/><rect x="3" y="13" width="18" height="8" rx="2"/><path d="M7 7h.01M7 17h.01M11 7h6m-6 10h6"/>',
  folder:'<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v10H3z"/>',
  search:'<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/>',
  plus:'<path d="M12 5v14M5 12h14"/>',
  star:'<path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9z"/>',
  settings:'<circle cx="12" cy="12" r="3"/><path d="m12 2 2 3 4-1 2 3-1 4 3 2-2 3-4 1-2 3-4-1-3 1-2-3-3-2 1-4-1-3 3-2 4 1z"/>',
  grid:'<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
  x:'<path d="m6 6 12 12M18 6 6 18"/>',
  more:'<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
  edit:'<path d="m4 16 12-12 4 4L8 20H4zM14 6l4 4"/>',
  split:'<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/>',
  refresh:'<path d="M20 6v5h-5M4 18v-5h5"/><path d="M5 10a7 7 0 0 1 12-4l3 5M19 14a7 7 0 0 1-12 4l-3-5"/>',
  download:'<path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>',
  shield:'<path d="M12 3 3 7v5c0 5 9 9 9 9s9-4 9-9V7z"/><path d="m9 12 2 2 4-5"/>',
  arrow:'<path d="M5 12h14m-5-5 5 5-5 5"/>',
  trash:'<path d="M4 7h16M9 7V4h6v3m3 0-1 14H7L6 7m4 4v6m4-6v6"/>',
  activity:'<path d="M3 12h4l3-7 4 14 3-7h4"/>',
  layers:'<path d="m3 8 9-5 9 5-9 5zM3 12l9 5 9-5M3 16l9 5 9-5"/>',
  lock:'<rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3m-4 4v3"/>',
  book:'<path d="M3 4h7c2 0 2 2 2 2s0-2 2-2h7v15h-7c-2 0-2 2-2 2s0-2-2-2H3z"/>',
};
const icon = name => '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'+paths[name]+'</svg>';
function button(name,label,action,cls='icon-btn'){const b=el('button',cls);b.type='button';b.innerHTML=icon(name);b.title=label;b.setAttribute('aria-label',label);if(cls.includes('with-text'))b.append(el('span','',label));b.addEventListener('click',action);return b;}
const isDesktop = !!window.__TAURI_INTERNALS__;
const isWindows = isDesktop && /Windows/i.test(navigator.userAgent);
let config=defaultConfig(), configReady=false, configSaving=Promise.resolve(), active=null, secondary=null, selectedView='all', query='', collapsed=new Set();
const tabs=new Map();
let draggedTab=null;
const app=$('#app');
app.innerHTML=`
<header class="topbar"><div class="brand"><img alt="" src="${logo}"><div><strong>Origami<span>Shell</span></strong><small>SSH · SFTP · RDP · TERMINAL</small></div></div><div class="top-separator"></div><div id="top-actions" class="top-actions"></div><div class="top-right"><span id="save-state" class="save-state">Initialisation…</span><button id="update-indicator" class="update-indicator" hidden></button><span class="version" id="app-version">v${buildVersion} alpha</span><div id="settings-button"></div></div></header>
<div class="layout"><aside class="rail" id="rail"></aside><aside class="sidebar"><div class="sidebar-heading"><h2 id="sidebar-title">Connexions</h2><div id="new-side"></div></div><div class="searchbox">${icon('search')}<input id="host-search" placeholder="Rechercher un serveur…" autocomplete="off"></div><div id="server-list" class="server-list"></div><div class="sidebar-footer"><div class="privacy">${icon('shield')}<div><strong>Mode local</strong><small>Aucune télémétrie</small></div></div></div></aside>
<main class="main"><div class="tabsbar"><div id="tabs" class="tabs"></div><div id="tab-actions" class="tab-actions"></div></div><div id="content" class="content"><section id="welcome" class="welcome"><div class="welcome-inner"><div class="kicker"><span class="statusdot"></span> ESPACE DE TRAVAIL</div><h1>Votre infrastructure,<br><em>à portée de terminal.</em></h1><p>Connectez vos serveurs, organisez vos sessions et retrouvez vos outils dans un seul espace.</p><div id="welcome-actions" class="cards"></div><div class="welcome-tip">${icon('shield')} OpenSSH natif · Empreintes SSH · Coffre-fort local</div></div></section><div id="panels" class="panels" hidden></div></div><footer class="statusbar"><div><span class="statusdot" id="status-dot"></span><span id="status-text">Prêt</span></div><div><span id="cloud-sync-indicator" hidden></span><span id="session-count">0 session</span><span>UTF-8</span><span>${isWindows?"Windows":"Linux"}</span></div></footer></main></div>
<dialog id="ssh-auth-dialog"><form id="ssh-auth-form"><div class="dialog-head"><div><h2>Authentification SSH</h2><p id="ssh-auth-host"></p></div></div><div class="fields"><label>Authentification<select id="ssh-auth-kind"><option value="password">Mot de passe</option><option value="key">Clé privée locale</option><option value="agent">Agent OpenSSH (si actif)</option><option value="interactive">Interactif / MFA (natif)</option><option value="openssh">OpenSSH avancé (certificats, configuration SSH)</option></select></label><label id="ssh-auth-key-label" hidden>Clé locale<div class="cloud-path"><input id="ssh-auth-key" placeholder="C:\\Users\\…\\.ssh\\id_ed25519"><button type="button" class="secondary-btn" id="ssh-auth-key-pick">Parcourir…</button></div></label><label id="ssh-auth-secret-label"><span id="ssh-auth-secret-title">Mot de passe</span><input id="ssh-auth-secret" type="password" maxlength="4096" autocomplete="off"></label><small id="ssh-auth-help">Le secret n’est pas enregistré. Les outils SFTP, l’éditeur et la supervision partagent la connexion.</small></div><div class="dialog-actions"><button type="button" id="ssh-auth-cancel" class="secondary-btn">Annuler</button><button type="submit" class="primary-btn">Connecter</button></div></form></dialog><dialog id="ssh-challenge-dialog"><form id="ssh-challenge-form"><div class="dialog-head"><div><h2>Vérification SSH / MFA</h2><p id="ssh-challenge-host"></p></div></div><div class="fields"><strong id="ssh-challenge-name"></strong><p id="ssh-challenge-instructions"></p><small>Ces demandes viennent du serveur SSH dont vous avez vérifié l’empreinte. Ne saisissez que les réponses attendues pour ce serveur.</small><div class="fields" id="ssh-challenge-prompts"></div></div><div class="dialog-actions"><button type="button" class="secondary-btn" id="ssh-challenge-cancel">Annuler</button><button type="submit" class="primary-btn">Continuer</button></div></form></dialog>
<dialog id="rdp-password-dialog"><form id="rdp-password-form"><div class="dialog-head"><div><h2>Authentification RDP</h2><p id="rdp-password-host"></p></div></div><div class="fields"><label>Mot de passe<input id="rdp-password" type="password" autocomplete="off" required maxlength="500"></label><small>Le mot de passe n’est pas enregistré dans le profil.</small></div><div class="dialog-actions"><button type="button" class="secondary-btn" id="rdp-password-cancel">Annuler</button><button type="submit" class="primary-btn">Connecter</button></div></form></dialog>
<dialog id="host-dialog"><form id="host-form"><div class="dialog-head"><div><h2 id="form-title">Nouvelle connexion</h2><p>Choisissez le protocole et le mode d’authentification.</p></div><button type="button" class="icon-btn dialog-close" aria-label="Fermer">${icon('x')}</button></div><input id="host-id" type="hidden"><div class="fields"><label>Protocole<select id="protocol"><option value="ssh">SSH · Terminal / SFTP</option><option value="rdp">RDP · Bureau à distance</option><option value="vnc">VNC · Bureau à distance (TigerVNC)</option><option value="web">HTTPS · Administration web</option></select></label><label>Échange de clés<select id="quantum-policy"><option value="prefer">Préférer le post-quantique (compatible)</option><option value="require">Post-quantique obligatoire (sans repli)</option></select><small id="quantum-hint"></small></label><label>Nom<input id="name" required maxlength="200" placeholder="Serveur de production"></label><label>Adresse / DNS<input id="address" required maxlength="253" placeholder="serveur.example.org"></label><label>Authentification<select id="vault-account"><option value="">Manuelle / clé locale</option></select><small id="vault-account-hint">Sélectionnez un compte enregistré dans votre coffre-fort.</small></label><button type="button" class="secondary-btn" id="host-unlock-vault" hidden>Déverrouiller le coffre-fort</button><div class="form-grid"><label>Utilisateur<input id="username" required value="root"></label><label>Port<input id="port" type="number" min="1" max="65535" required value="22"></label></div><div class="form-grid"><label>Dossier / Sous-dossier<input id="group" maxlength="200" placeholder="Production/Linux"><small>Ex. Production/Linux/Mail</small></label><label>Environnement<select id="environment"><option value="">Aucun</option><option value="production">Production</option><option value="staging">Préproduction</option><option value="development">Développement</option></select></label></div><label>Rechercher une icône<input id="host-icon-search" placeholder="Debian, VMware, réseau…" autocomplete="off"></label><label>Icône du serveur<select id="host-icon"><option value="">Automatique</option><option value="debian">Debian</option><option value="ubuntu">Ubuntu</option><option value="linux">Linux</option><option value="windows">Windows</option><option value="proxmox">Proxmox</option><option value="truenas">TrueNAS</option><option value="docker">Docker</option><option value="server">Serveur</option><option value="database">Base de données</option><option value="switch">Switch</option><option value="router">Routeur</option><option value="firewall">Pare-feu</option><option value="access-point">Point d’accès Wi-Fi</option><option value="storage">Baie de stockage</option><option value="ups">Onduleur</option><option value="hypervisor">Hyperviseur</option></select></label><div id="host-icon-gallery" class="host-icon-gallery" aria-label="Bibliothèque de logos"></div><label class="setting-check" id="tmux-label"><input id="host-tmux" type="checkbox"> Session persistante tmux<small>Retrouve le même shell après reconnexion (tmux doit être installé sur le serveur).</small></label><label id="terminal-theme-label">Thème du terminal<select id="terminal-theme"></select><small>Ce choix ne modifie que le terminal de cette connexion.</small></label><label id="local-identity-label">Chemin de clé SSH (optionnel)<input id="identity" placeholder="/home/user/.ssh/id_ed25519"><small>Le fichier reste sur votre machine. Laissez vide pour utiliser OpenSSH et ssh-agent.</small></label><section id="web-options" class="rdp-options" hidden><label class="setting-check"><input id="web-embedded" type="checkbox"> Afficher dans l’onglet (expérimental)</label><label>Chemin initial (facultatif)<input id="web-path" maxlength="2048" placeholder="/"><small>Ex. /login. Adresse et port HTTPS définis ci-dessus.</small></label><small>Activez le mode intégré pour afficher la page directement dans un onglet (expérimental). Sinon, une fenêtre dédiée s’ouvre. </small><label class="setting-check"><input id="web-auto-login" type="checkbox"> Connexion automatique à l’ouverture (expérimental)<small>Avec un compte du coffre et un formulaire compatible : une seule tentative, sans retry. Sinon utilisez « Remplir depuis le coffre » dans l’onglet. Le coffre doit déjà être déverrouillé pour le mode automatique.</small></label><label>Exception de certificat (SHA-256, facultatif)<input id="web-certificate-sha256" class="certificate-fingerprint" maxlength="95" placeholder="Vérification stricte si vide" spellcheck="false" autocomplete="off"><small>Pour un certificat non reconnu, saisissez son empreinte SHA-256 vérifiée indépendamment (iDRAC, iLO, IPMI…). Ne validez jamais une empreinte sur la seule foi de la connexion refusée. Les certificats reconnus restent vérifiés normalement. Reconnectez-vous après modification.</small></label></section><section id="vnc-options" class="rdp-options" hidden><details class="rdp-section" open><summary>Options du bureau VNC</summary><div class="rdp-checks"><label><input id="vnc-embedded" type="checkbox" checked> Intégrer le bureau dans un onglet</label><label><input id="vnc-clipboard" type="checkbox"> Autoriser le presse-papiers texte bidirectionnel</label><label><input id="vnc-view-only" type="checkbox"> Lecture seule (sans clavier ni souris)</label><label><input id="vnc-fullscreen" type="checkbox"> Ouvrir en plein écran</label></div><small>Le bureau est intégré à OrigamiShell après authentification. Les invites TigerVNC restent natives. Linux : X11/XWayland uniquement ; décochez pour utiliser une fenêtre séparée. Le presse-papiers VNC ne transfère pas les fichiers.</small></details></section><section id="rdp-options" class="rdp-options" hidden><label>Domaine Windows / Active Directory (facultatif)<input id="rdp-domain" maxlength="255" placeholder="ENTREPRISE"></label><details class="rdp-section" open><summary>Affichage et clavier</summary><label>Mode d’affichage<select id="rdp-view_mode"><option value="separate">Fenêtre séparée</option><option value="embedded">Intégré à l’onglet</option></select><small>Mode intégré : pas de plein écran multi-écrans. Linux : X11/XWayland requis. Windows : client Bureau à distance natif.</small></label><label>Résolution initiale<select id="rdp-resolution_mode"><option value="window">Taille de la fenêtre OrigamiShell</option><option value="screen">Taille de l’écran du poste</option><option value="custom">Personnalisée</option></select></label><div class="form-grid" id="rdp-custom-size"><label>Largeur initiale<input id="rdp-width" type="number" min="640" max="8192"></label><label>Hauteur initiale<input id="rdp-height" type="number" min="480" max="8192"></label></div><div class="form-grid"><label>Profondeur de couleur<select id="rdp-color_depth"><option value="0">Automatique</option><option value="32">32 bits</option><option value="24">24 bits</option><option value="16">16 bits</option></select></label><label>Disposition du clavier<select id="rdp-keyboard"><option value="auto">Automatique</option><option value="fr">Français AZERTY</option><option value="be">Belge</option><option value="ch">Suisse francophone</option><option value="us">Anglais US QWERTY</option><option value="gb">Anglais UK</option><option value="de">Allemand</option><option value="es">Espagnol</option><option value="it">Italien</option></select></label></div><div class="rdp-checks"><label><input id="rdp-dynamic_resolution" type="checkbox"> Redimensionnement dynamique</label><label><input id="rdp-smart_sizing" type="checkbox"> Adapter l’image (si résolution dynamique désactivée)</label><label><input id="rdp-fullscreen" type="checkbox"> Plein écran</label><label><input id="rdp-multimon" type="checkbox"> Multi-écrans (plein écran)</label></div><label>Identifiants des écrans (facultatif)<input id="rdp-monitors" maxlength="128" placeholder="0,1"><small>Utilisé en plein écran ou multi-écrans ; vide = tous les écrans en multi-écrans.</small></label></details><details class="rdp-section" id="rdp-clipboard-section" open><summary>Presse-papiers, fichiers et périphériques</summary><div class="rdp-checks"><label><input id="rdp-clipboard" type="checkbox"> Copier-coller de texte et de fichiers</label><label><input id="rdp-audio" type="checkbox"> Audio distant vers ce poste</label><label><input id="rdp-microphone" type="checkbox"> Microphone (du poste vers le serveur)</label></div><small>Ctrl+C / Ctrl+V entre le poste et le bureau distant, dans les deux sens. Les fichiers nécessitent un moteur et un serveur compatibles. Reconnectez la session après modification. Aucun lecteur n’est partagé automatiquement.</small><label id="rdp-folder-label">Dossier local partagé (facultatif)<input id="rdp-share_folder" placeholder="/home/user/Partage-RDP" maxlength="4096"><small>Le serveur distant pourra lire et modifier ce dossier. Ne partagez pas votre dossier personnel complet.</small></label><button type="button" class="secondary-btn" id="rdp-pick-folder">Choisir un dossier…</button><label id="rdp-drives-label" hidden>Lecteurs Windows à partager (facultatif)<input id="rdp-share_drives" maxlength="51" placeholder="D,E"><small>Partage intégral des lecteurs sélectionnés, en lecture et écriture. Laissez vide pour ne rien partager. Confirmation à chaque connexion.</small></label></details><details class="rdp-section" open><summary>Connexion et sécurité</summary><label>Type de réseau<select id="rdp-network"><option value="auto">Automatique</option><option value="lan">LAN / réseau local</option><option value="wan">WAN</option><option value="broadband">Haut débit</option><option value="broadband-low">Débit limité</option><option value="broadband-high">Très haut débit</option><option value="modem">Faible débit</option></select></label><div class="rdp-checks"><label><input id="rdp-compression" type="checkbox"> Compression</label><label><input id="rdp-wallpaper" type="checkbox"> Afficher le fond d’écran distant</label><label><input id="rdp-auto_reconnect" type="checkbox"> Reconnexion automatique (3 tentatives)</label><label><input id="rdp-admin_session" type="checkbox"> Session console administrateur</label></div><label>Sécurité<select id="rdp-security"><option value="auto">Automatique (négociation FreeRDP)</option><option value="nla">NLA (recommandé)</option><option value="tls">TLS</option><option value="rdp">RDP classique (Windows 2008 ancien, sans TLS/NLA)</option></select></label><label>Certificat du serveur<select id="rdp-certificate"><option value="strict">Vérification stricte (recommandé)</option><option value="tofu">Faire confiance au premier contact (TOFU)</option><option value="ignore">Ignorer le certificat (non recommandé)</option></select><small id="rdp-cert-help">TOFU mémorise le certificat du premier contact. Le mode Ignorer désactive la vérification d’identité du serveur et expose à une interception ; utilisez-le uniquement en connaissance de cause.</small><small id="rdp-cert-warning" class="rdp-cert-warning" hidden>⚠ Le certificat ne sera pas vérifié pour ce profil.</small></label></details><details class="rdp-section"><summary>Notes</summary><label>Informations sur la connexion<textarea id="rdp-notes" maxlength="4096" rows="4" placeholder="Notes locales, sans mot de passe"></textarea></label></details><small id="rdp-engine-help">Le redimensionnement dépend du serveur, et plusieurs écrans utilisent un bureau plein écran.</small></section><p class="form-error" id="form-error" role="alert"></p></div><div class="dialog-actions"><button type="button" id="delete-host" class="danger-btn">Supprimer</button><button type="button" class="secondary-btn dialog-close">Annuler</button><button type="submit" class="secondary-btn">Enregistrer</button><button type="submit" class="primary-btn" id="save-connect-host">Enregistrer et connecter</button></div></form></dialog>
<dialog id="settings-dialog"><div class="dialog-head"><div><h2>Préférences</h2><p>Personnalisez votre environnement.</p></div><button class="icon-btn dialog-close" aria-label="Fermer">${icon('x')}</button></div><nav id="settings-nav" class="settings-nav" aria-label="Catégories des paramètres"><button type="button" data-settings="general">Général</button><button type="button" data-settings="appearance">Apparence</button><button type="button" data-settings="cloud">Sauvegarde cloud</button><button type="button" data-settings="updates">Mises à jour</button><button type="button" data-settings="dependencies">Dépendances</button></nav>
<section data-settings-panel="general" class="fields"><label class="setting-check"><input id="autostart" type="checkbox" disabled> Ouvrir OrigamiShell à l’ouverture de session</label><p class="form-error" id="autostart-status"></p><label class="setting-check"><input id="auto-reconnect" type="checkbox"> Reconnexion automatique après rupture (3 tentatives maximum)</label><label class="setting-check"><input id="copy-selection" type="checkbox"> Copier automatiquement la sélection du terminal</label><label>Verrouillage automatique du coffre<select id="vault-idle"><option value="5">Après 5 minutes</option><option value="15">Après 15 minutes</option><option value="30">Après 30 minutes</option><option value="60">Après 1 heure</option><option value="0">Uniquement à la fermeture</option></select><small>Le délai repart à chaque utilisation du coffre. Vous pouvez toujours le verrouiller manuellement.</small></label><label class="setting-check"><input id="vault-remember-system" type="checkbox" disabled> Déverrouiller automatiquement le coffre au démarrage</label><small id="vault-remember-status">Utilise le trousseau sécurisé de votre session Linux.</small><div class="info-panel">Les secrets peuvent être conservés dans le coffre-fort local. Aucun service cloud n'est requis.</div></section>
<section data-settings-panel="appearance" class="fields" hidden><section class="theme-settings"><h3>Apparence</h3><div id="theme-gallery" class="theme-gallery" role="group" aria-label="Thème de couleur"></div><div class="theme-custom-actions"><button type="button" class="secondary-btn" id="theme-create">+ Créer un thème</button><button type="button" class="secondary-btn" id="theme-edit" hidden>Modifier le thème</button></div></section><label class="setting-check"><input id="compact-mode" type="checkbox"> Mode compact des connexions</label><label>Taille de police <span id="font-value"></span><input id="font" type="range" min="10" max="24" step="1"></label><label class="setting-check"><input id="crt-effects" type="checkbox"> Texture CRT subtile (thèmes sombres)</label><label class="setting-check"><input id="smart-colors" type="checkbox"> Coloration intelligente du terminal</label></section>
<section data-settings-panel="cloud" class="fields" hidden>
  <div class="info-panel">Sauvegardes versionnées chiffrées : connexions, workspaces, préférences et coffre. Aucune donnée en clair dans le cloud.</div>
  <label>Destination<select id="cloud-mode"><option value="folder">Dossier local ou synchronisé par un client cloud</option><option value="nextcloud">Nextcloud (WebDAV / SSO)</option></select></label>
  <section id="cloud-folder-fields" class="cloud-fields" hidden>
    <label>Dossier de sauvegarde<div class="cloud-path"><input id="cloud-folder" placeholder="/home/utilisateur/Nextcloud/OrigamiShell"><button id="cloud-folder-pick" class="secondary-btn" type="button">Parcourir…</button></div><small>Choisissez un dossier existant : Nextcloud Desktop, Syncthing ou autre client. Le client cloud assure la synchronisation.</small></label>
  </section>
  <section id="cloud-nextcloud-fields" class="cloud-fields">
    <label class="setting-check"><input id="cloud-quantum-required" type="checkbox"> TLS post-quantique obligatoire (ML-KEM)</label><small>Moteur TLS natif Rustls : requiert un serveur TLS 1.3 compatible X25519MLKEM768. Le SSO navigateur ne peut pas être vérifié : autorisez d’abord Nextcloud, puis activez ce mode. Aucun repli.</small>
    <label>Adresse Nextcloud ou lien du dossier<input id="cloud-server" type="url" maxlength="4096" placeholder="https://cloud.example.org/apps/files/personal/12345"><small>Collez le lien du dossier depuis votre navigateur. Avec la seule adresse du serveur, un dossier OrigamiShell sera créé.</small></label>
    <div class="cloud-actions"><button type="button" class="primary-btn" id="cloud-sso">Autoriser dans le navigateur (SSO / MFA)</button><button type="button" class="secondary-btn" id="cloud-sso-cancel" hidden>Annuler</button></div>
    <small>Après autorisation, OrigamiShell récupère automatiquement l'adresse WebDAV du dossier. Aucun identifiant ni mot de passe à saisir ici.</small>
    <p id="cloud-connected" class="remote-message" hidden></p>
    <details class="cloud-manual"><summary>Configuration WebDAV manuelle (avancée)</summary>
      <label>URL HTTPS WebDAV du dossier<input id="cloud-url" type="url" maxlength="2048" placeholder="https://cloud.example.org/remote.php/dav/files/utilisateur/OrigamiShell"><small>Ce champ attend une URL WebDAV, pas un lien du navigateur. Pour un lien Fichiers, utilisez le champ SSO ci-dessus.</small></label>
      <label>Utilisateur Nextcloud<input id="cloud-user" maxlength="200" autocomplete="off"></label>
      <label>Mot de passe d’application<input type="password" id="cloud-password" maxlength="1024" autocomplete="off" placeholder="Laissez vide après autorisation"></label>
      <label class="setting-check"><input id="cloud-remember" type="checkbox" checked> Mémoriser le mot de passe d’application dans le coffre chiffré</label>
    </details>
    <button type="button" class="secondary-btn" id="cloud-forget">Oublier l’autorisation locale</button>
  </section>
  <section class="info-panel cloud-automation"><strong>Sauvegarde automatique et historique</strong>
    <label class="setting-check"><input id="cloud-auto" type="checkbox"> Sauvegarder automatiquement après modification</label>
    <small>Connexions, workspaces, préférences et coffre. Les modifications rapprochées sont regroupées ; le coffre doit être déverrouillé. En cas d'échec, la sauvegarde est retentée.</small>
    <label>Nombre maximum de versions à conserver<input id="cloud-keep" type="number" min="0" max="500" step="1" value="0"><small>0 = illimité. Les plus anciennes archives OrigamiShell de ce dossier sont supprimées uniquement après une nouvelle sauvegarde réussie et vérifiée.</small></label>
    <div id="cloud-auto-status" class="remote-message" role="status"></div><small id="cloud-last-backup"></small>
  </section>
  <div class="cloud-actions"><button type="button" class="primary-btn" id="cloud-backup">Créer une sauvegarde chiffrée</button></div>
  <section class="info-panel" id="cloud-sync-panel">
    <strong>Synchronisation entre postes · alpha</strong>
    <p>Connexions, workspaces, snippets, thèmes personnalisés et comptes du coffre. Vos autorisations Nextcloud et chemins locaux restent propres à chaque appareil. Les modifications concurrentes demandent votre choix.</p>
    <label>Phrase de synchronisation<input id="cloud-sync-phrase" type="password" autocomplete="off" minlength="12" maxlength="1024" placeholder="Même phrase sur chaque poste"></label>
    <small>Distincte du mot de passe du coffre. Conservez-la en lieu sûr. Le coffre doit être déverrouillé. Les envois automatiques peuvent se faire pendant les sessions. La réception attend la fermeture des sessions et dialogues pour ne pas modifier le coffre en cours d’utilisation.</small>
    <label>Intervalle automatique<select id="cloud-sync-interval"><option value="0">Désactivé</option><option value="5">Toutes les 5 minutes</option><option value="15">Toutes les 15 minutes</option><option value="30">Toutes les 30 minutes</option><option value="60">Toutes les heures</option></select></label>
    <div class="cloud-actions"><button type="button" class="primary-btn" id="cloud-sync">Synchroniser maintenant</button><button type="button" class="secondary-btn" id="cloud-sync-schedule">Appliquer l’intervalle</button></div>
    <small>Pour activer l’automatisation, saisissez la phrase ci-dessus. Elle reste chiffrée dans le coffre de ce poste ; utilisez un mot de passe d’application Nextcloud enregistré. Un conflit suspend l’automatisation sans écrasement.</small>
    <p id="cloud-sync-status" role="status"></p>
  </section>
  <section class="info-panel"><strong>Récupérer une sauvegarde</strong>
    <div class="cloud-actions"><button id="cloud-list-versions" class="secondary-btn" type="button">Lister les sauvegardes</button></div><label id="cloud-versions-label" hidden>Versions disponibles<select id="cloud-versions"></select></label>
    <label>Fichier .osb<div class="cloud-path"><input id="cloud-restore-name" placeholder="origamishell-… .osb"><button id="cloud-restore-pick" class="secondary-btn" type="button" hidden>Parcourir…</button></div></label>
    <label>Mot de passe maître de la sauvegarde<input id="cloud-restore-master" type="password" autocomplete="off" maxlength="1024"></label><div class="cloud-actions"><button class="secondary-btn" type="button" id="cloud-restore">Vérifier la sauvegarde</button><button class="danger-btn" type="button" id="cloud-apply-restore" hidden>Restaurer maintenant</button></div><small>La restauration nécessite la fermeture des sessions et des éditeurs. Une copie des données actuelles est conservée.</small></section>
  <p id="cloud-result" class="remote-message cloud-result" role="status"></p>
</section>
<section data-settings-panel="dependencies" class="fields" hidden><div class="update-heading"><h3>Composants système</h3><button type="button" class="secondary-btn" id="dependency-refresh">Actualiser</button></div><p class="remote-message" id="dependency-message" role="status"></p><div id="dependency-list" class="dependency-list"></div><small>La présence d’un composant ne garantit pas que son service est actif ou que le serveur distant autorise la fonctionnalité.</small></section>
<section data-settings-panel="updates" class="fields" hidden><section id="update-panel" class="update-panel"><div class="update-heading"><h3>Mises à jour</h3><button type="button" class="secondary-btn update-check">Vérifier</button></div><p class="update-status" role="status">En attente de vérification…</p><p class="update-details"></p><progress max="100" hidden></progress><div class="update-actions"></div></section><div class="info-panel">Vérification automatique au démarrage et toutes les six heures. Aucune session n'est interrompue automatiquement. Les paquets sont contrôlés par SHA-256, non signés indépendamment.</div></section>
<div class="dialog-actions"><button class="primary-btn dialog-close">Terminé</button></div></dialog>
<dialog id="workspace-dialog"><form id="workspace-form"><div class="dialog-head"><div><h2>Nouveau workspace</h2><p>Enregistrez les connexions SSH ouvertes.</p></div><button type="button" class="icon-btn dialog-close" aria-label="Fermer">${icon('x')}</button></div><div class="fields"><label>Nom<input id="workspace-name" required maxlength="200" placeholder="Maintenance"></label><p id="workspace-detail"></p></div><div class="dialog-actions"><button type="button" class="secondary-btn dialog-close">Annuler</button><button type="submit" class="primary-btn">Sauvegarder</button></div></form></dialog>
<div id="toast" class="toast" role="status" hidden></div>`;
const top=$('#top-actions'), rail=$('#rail'), side=$('#server-list'), panelContainer=$('#panels');
if(isDesktop)getVersion().then(v=>{$('#app-version').textContent='v'+v+' alpha';}).catch(()=>{});
let toastTimer;
function notify(message,error=false){const t=$('#toast');t.hidden=false;t.textContent=message;t.classList.toggle('error',error);clearTimeout(toastTimer);toastTimer=setTimeout(()=>{t.hidden=true;},4500);}
const updateUI=mountUpdates({isDesktop,notify,openSettings,hasSessions:()=>tabs.size>0});
const vaultUI=mountVault({isDesktop,notify,activeTab});
const remoteUI=mountRemoteTools({isDesktop,notify,activeTab,allTabs:()=>[...tabs.values()]});
const cwdHelp=el('dialog','remote-dialog cwd-help');
const cwdTitle=el('h2','','Suivi du dossier courant SSH');
const cwdText=el('p','','Si votre shell n’envoie pas déjà le chemin courant (OSC 7), exécutez ce bloc dans Bash, à l’invite de commandes. Il ajoute un hook à la session actuelle sans modifier vos fichiers de configuration. Le chemin proposé reste confirmé avant chaque envoi.');
const cwdCode=el('textarea','cwd-hook');cwdCode.readOnly=true;cwdCode.value=bashCwdHook;
cwdHelp.append(cwdTitle,cwdText,cwdCode,button('x','Fermer',()=>cwdHelp.close(),'secondary-btn with-text'));document.body.append(cwdHelp);
function openCwdHelp(){cwdHelp.showModal();cwdCode.select();}
let nativeDropHighlight=null,nativeDropBusy=false;
function clearDropHighlight(){nativeDropHighlight?.classList.remove('native-drop-target');nativeDropHighlight=null;}
async function handleTerminalDrop(tab,paths){
  const run=tab.runId;if(!run||tab.state!=='running'||nativeDropBusy)return;
  nativeDropBusy=true;
  try{
    const report=tab.remoteCwd;
    let destination=null;
    if(report){
      let matches=matchesOscHost(report,[tab.host.address]);
      if(!matches)try{const result=await invoke('remote_exec',{sessionId:run,command:'hostname'});matches=result.code===0&&matchesOscHost(report,[result.stdout.trim()]);}catch{}
      if(matches&&tab.remoteCwd===report)destination=report.path;
    }
    if(!tabs.has(tab.id)||tab.runId!==run||tab.state!=='running'||document.querySelector('dialog[open]'))throw Error('La session ou la fenêtre a changé pendant le dépôt.');
    if(!destination){
      destination=prompt('Le chemin courant du shell n’a pas pu être vérifié. Sur '+tab.host.address+', utilisez pwd, puis indiquez le dossier distant absolu. Le transfert utilise le compte SSH de la connexion (pas sudo ou une session imbriquée).','');
      if(destination===null)return;
    }
    if(!destination.startsWith('/')||destination.length>8192||/[\x00-\x1f\x7f]/.test(destination))throw Error('Le chemin distant absolu est requis.');
    if(!tabs.has(tab.id)||tab.runId!==run||tab.state!=='running')throw Error('Session fermée.');
    active=tab.id;showPanels();await remoteUI.dropDesktopFiles(paths,tab,destination);
  }catch(e){notify(String(e),true);}finally{nativeDropBusy=false;}
}
if(isDesktop)getCurrentWebview().onDragDropEvent(event=>{
  const payload=event.payload;clearDropHighlight();
  if(payload.type==='leave')return;
  const pos=dropPosition(payload.position,window.devicePixelRatio||1);if(!pos)return;
  const element=document.elementFromPoint(pos.x,pos.y);
  const remoteTarget=remoteUI.desktopDropTarget(element);
  const tab=!document.querySelector('dialog[open]')&&[...tabs.values()].find(t=>t.mode==='ssh'&&t.state==='running'&&!t.panel.hidden&&t.terminalBody?.contains(element));
  const target=remoteTarget||tab?.terminalBody;if(!target)return;
  if(payload.type==='enter'||payload.type==='over'){nativeDropHighlight=target;target.classList.add('native-drop-target');return;}
  if(payload.type==='drop'&&Array.isArray(payload.paths)&&payload.paths.length){
    if(remoteTarget)remoteUI.dropDesktopFiles(payload.paths);else if(tab)handleTerminalDrop(tab,payload.paths);
  }
}).catch(e=>console.warn('Glisser-déposer natif indisponible',e));

const productivity=mountProductivity({getConfig:()=>config,save,notify,activeTab,connect:h=>openSession(h.protocol||'ssh',h),isDesktop,onThemeChanged:()=>{applyTheme();renderThemeGallery();},actions:()=>[
  {label:'Nouvelle connexion',detail:'SSH / RDP',run:()=>openHost()},
  {label:'Terminal local',detail:'Ouvrir une session',run:()=>openSession('local')},
  {label:'Explorateur SFTP',detail:'Fichiers distants',run:openSftp},
  {label:'Snippets SSH',detail:'Bibliothèque de commandes',run:()=>productivity.openSnippets()},
  {label:'Coffre-fort',detail:'Comptes et clés SSH',run:()=>vaultUI.open()},
  {label:'Workspaces',detail:'Ensembles de connexions',run:()=>chooseView('workspaces')},
  {label:'Préférences',detail:'Apparence, cloud et mises à jour',run:()=>openSettings()},
  {label:'Créer un thème personnalisé',detail:'Couleurs du terminal',run:()=>productivity.openTheme()},
  {label:'Mode compact',detail:'Liste des serveurs',run:()=>{config.compact_mode=!config.compact_mode;applyLayout();save();}},
  {label:'Supervision',detail:'CPU, RAM, disque',run:()=>remoteUI.openMonitor()},
]});
function chooseView(view){selectedView=view;query='';$('#host-search').value='';renderSidebar();renderRail();}
function renderRail(){rail.replaceChildren();for(const [v,i,l] of [['all','server','Connexions'],['favorites','star','Favoris'],['workspaces','grid','Workspaces']]){const b=button(i,l,()=>chooseView(v),'rail-btn');b.classList.toggle('selected',selectedView===v);rail.append(b);}rail.append(button('lock','Coffre-fort',()=>vaultUI.open(),'rail-btn'),button('folder','Explorateur SFTP',()=>remoteUI.openFiles(),'rail-btn'),button('layers','Exécution multiserveur',()=>remoteUI.openMulti(),'rail-btn'),button('book','Snippets SSH',()=>productivity.openSnippets(),'rail-btn'),button('activity','Supervision',()=>remoteUI.openMonitor(),'rail-btn'),el('div','rail-spacer'),button('settings','Préférences',openSettings,'rail-btn'));}
function save(){if(syncBusy){notify('Synchronisation en cours : attendez la fin avant de modifier les préférences.',true);return Promise.resolve(false);}if(!configReady){notify('Configuration non chargée : écriture refusée.',true);return Promise.resolve(false);}const snapshot=structuredClone(config);$('#save-state').textContent='Enregistrement…';configSaving=configSaving.catch(()=>{}).then(async()=>{if(isDesktop)await invoke('save_config',{config:snapshot});$('#save-state').textContent=isDesktop?'Enregistré localement':'Aperçu (non enregistré)';return true;}).catch(e=>{notify('Enregistrement impossible : '+e,true);$('#save-state').textContent='Erreur de sauvegarde';return false;});return configSaving;}
let hostAccounts=[],hostAccountsReady=false,hostAccountGeneration=0;
function applyHostAccount(fill=false){
  const selected=$('#vault-account').value,entry=hostAccounts.find(x=>x.id===selected);
  if(fill&&entry?.username)$('#username').value=entry.username;
  $('#username').readOnly=!!entry?.username;
  const web=isWebProfile(),vnc=isVncProfile();
  if(web){
    $('#username').closest('label').hidden=!selected;
    $('#username').required=!!selected;
    $('#web-auto-login').disabled=!selected;
    if(fill&&!selected){$('#username').value='';$('#web-auto-login').checked=false;}
  }
  const rdp=isRdpProfile(),manual=vnc||web;$('#local-identity-label').hidden=rdp||manual||!!selected;$('#identity').disabled=rdp||manual||!!selected;
}
async function loadHostAccounts(selected=''){
  const generation=++hostAccountGeneration,select=$('#vault-account'),hint=$('#vault-account-hint'),unlock=$('#host-unlock-vault');
  hostAccounts=[];hostAccountsReady=false;select.replaceChildren(new Option(isWebProfile()?'Saisie dans le navigateur':isRdpProfile()?'Mot de passe manuel':'Manuelle / clé locale',''));
  if(selected)select.add(new Option('Compte associé (coffre verrouillé ou indisponible)',selected));
  select.value=selected;unlock.hidden=true;applyHostAccount();
  if(isVncProfile()){select.value='';hint.textContent='Saisie dans TigerVNC.';return;}
  if(!isDesktop){hint.textContent='Le coffre est disponible dans l’application desktop.';return;}
  try{
    const status=await invoke('vault_status');
    if(generation!==hostAccountGeneration||!$('#host-dialog').open)return;
    if(!status.unlocked){
      hint.textContent='Déverrouillez le coffre pour choisir un compte enregistré.';
      unlock.hidden=false;unlock.textContent=status.exists?'Déverrouiller le coffre-fort':'Créer le coffre-fort';return;
    }
    const entries=await invoke('vault_list');
    if(generation!==hostAccountGeneration||!$('#host-dialog').open)return;
    hostAccountsReady=true;hostAccounts=entries.filter(x=>(isRdpProfile()||isWebProfile())?x.kind==='password':['password','ssh-key'].includes(x.kind));
    const current=select.value;
    select.replaceChildren(new Option(isWebProfile()?'Saisie dans le navigateur':isRdpProfile()?'Mot de passe manuel':'Manuelle / clé locale',''));
    for(const entry of hostAccounts)select.add(new Option(entry.label+(entry.username?' · '+entry.username:'')+' ('+(entry.kind==='password'?'Mot de passe':'Clé SSH')+')',entry.id));
    if(current&&!hostAccounts.some(x=>x.id===current))select.add(new Option('Compte introuvable — choisissez un autre compte',current));
    select.value=current;applyHostAccount(true);
    hint.textContent=hostAccounts.length?(isWebProfile()?'Le compte sera proposé uniquement sur cette origine HTTPS.':'Le compte sera utilisé à la connexion. Vérifiez toujours l’identité du serveur.'):'Ajoutez un compte dans le coffre-fort pour le sélectionner ici.';
  }catch(e){if(generation===hostAccountGeneration){hint.textContent='Coffre indisponible : '+e;unlock.hidden=false;}}
}
$('#vault-account').onchange=()=>applyHostAccount(true);
$('#host-unlock-vault').onclick=async()=>{try{if(await vaultUI.ensureUnlocked()&&$('#host-dialog').open)await loadHostAccounts($('#vault-account').value);}catch(e){$('#form-error').textContent=String(e);}};
$('#host-dialog').addEventListener('close',()=>{hostAccountGeneration++;hostAccounts=[];$('#vault-account').replaceChildren();});
const rdpFields=['domain','width','height','dynamic_resolution','smart_sizing','share_folder','share_drives','clipboard','fullscreen','multimon','audio','auto_reconnect','certificate','security','resolution_mode','color_depth','network','keyboard','monitors','microphone','compression','wallpaper','admin_session','notes','view_mode'];
function isRdpProfile(){return $('#protocol').value==='rdp';}
function isVncProfile(){return $('#protocol').value==='vnc';}
function isWebProfile(){return $('#protocol').value==='web';}
function updateVncDisplay(){const embedded=$('#vnc-embedded').checked;$('#vnc-fullscreen').disabled=embedded;if(embedded)$('#vnc-fullscreen').checked=false;}
$('#vnc-embedded').onchange=updateVncDisplay;

function fillRdp(options){const r={...defaultRdp(),...options};for(const k of rdpFields){const input=$('#rdp-'+k);if(input.type==='checkbox')input.checked=r[k];else input.value=r[k];}updateRdpOptions();}
function readRdp(){const r={};for(const k of rdpFields){const input=$('#rdp-'+k);r[k]=input.type==='checkbox'?input.checked:input.type==='number'||k==='color_depth'?Number(input.value):input.value.trim();if(k==='share_drives')r[k]=r[k].toUpperCase().replace(/ +/g,'');}return r;}
function updateRdpOptions(){
 $('#rdp-cert-warning').hidden=$('#rdp-certificate').value!=='ignore';
 const custom=$('#rdp-resolution_mode').value==='custom';
 $('#rdp-custom-size').hidden=!custom;
 for(const id of ['rdp-width','rdp-height'])$('#'+id).disabled=!custom;
 $('#rdp-drives-label').hidden=!isWindows;
 $('#rdp-folder-label').hidden=isWindows&&!$('#rdp-share_folder').value;
 $('#rdp-pick-folder').hidden=isWindows;
 if(isWindows){$('#rdp-cert-help').textContent='Première confiance : confirmation du certificat par Windows, pas d’épinglage garanti. Ignorer désactive la vérification d’identité. Utilisez uniquement sur un serveur de confiance.';$('#rdp-engine-help').textContent='Le client Bureau à distance Windows ouvre une fenêtre native. Les redirections dépendent des politiques du poste et du serveur.';$('#rdp-view_mode').disabled=false;$('#rdp-pick-folder').disabled=true;$('#rdp-security').querySelector('option[value=tls]').disabled=true;$('#rdp-security').querySelector('option[value=rdp]').disabled=false;for(const k of ['keyboard']){$('#rdp-'+k).disabled=true;}$('#rdp-view_mode').title='Windows : bureau natif intégré ou fenêtre séparée';$('#rdp-monitors').disabled=!$('#rdp-multimon').checked||$('#rdp-view_mode').value==='embedded';$('#rdp-share_folder').title='Non pris en charge sous Windows : laissez vide.';}
 const embedded=$('#rdp-view_mode').value==='embedded';$('#rdp-multimon').disabled=embedded;$('#rdp-fullscreen').disabled=embedded;
 const multimon=!embedded&&$('#rdp-multimon').checked;
 $('#rdp-dynamic_resolution').disabled=multimon;
 $('#rdp-smart_sizing').disabled=multimon||$('#rdp-dynamic_resolution').checked;
}
for(const field of ['resolution_mode','multimon','dynamic_resolution','certificate','view_mode'])$('#rdp-'+field).onchange=updateRdpOptions;
function updateProtocol(){
  const r=isRdpProfile(),v=isVncProfile(),w=isWebProfile(),manual=v||w;
  const legacy=$('#rdp-security').value==='rdp';
  $('#rdp-security').title=legacy?'Mode ancien non chiffré : à utiliser uniquement sur un réseau isolé ou via VPN.':'Choisissez la sécurité négociée avec le serveur.';
  $('#quantum-hint').textContent=w?'HTTPS : échange post-quantique non vérifiable par OrigamiShell. Le mode obligatoire bloque la connexion.':v?'VNC : TLS avec certificat pour les connexions distantes. VncAuth uniquement via une adresse de bouclage (ex. tunnel SSH). Post-quantique obligatoire non pris en charge.':r?'RDP : échange hybride non vérifiable avec le moteur actuel. Le mode obligatoire bloque la connexion.':'SSH/SFTP : ML-KEM ou SNTRUP hybride. Le mode obligatoire refuse les serveurs et clients incompatibles.';
  $('#rdp-options').hidden=!r;$('#vnc-options').hidden=!v;$('#web-options').hidden=!w;
  $('#terminal-theme-label').hidden=r||manual;$('#tmux-label').hidden=r||manual;
  $('#vault-account').closest('label').hidden=v;$('#username').closest('label').hidden=manual;$('#username').required=!manual;
  if(v){$('#username').value='';$('#vault-account').value='';$('#identity').value='';$('#host-unlock-vault').hidden=true;}
  if(w)$('#identity').value='';
  $('#host-dialog').classList.toggle('rdp-profile',r);applyHostAccount();
}
$('#rdp-pick-folder').onclick=async()=>{if(!isDesktop)return;try{const path=await pickFile({directory:true,multiple:false});if(typeof path==='string')$('#rdp-share_folder').value=path;}catch(e){notify(String(e),true);}};
$('#protocol').onchange=()=>{$('#web-auto-login').checked=false;const r=isRdpProfile(),v=isVncProfile(),w=isWebProfile();$('#port').value=w?'443':v?'5900':r?'3389':'22';if(['root','Administrator',''].includes($('#username').value))$('#username').value=v||w?'':r?'Administrator':'root';updateProtocol();loadHostAccounts('');};
function filterHostIcons(query,selected=$('#host-icon').value){const select=$('#host-icon');const base=[['','Automatique',''],['windows','Windows','Systèmes'],['server','Serveur','Matériel'],['database','Base de données','Stockage'],['switch','Switch','Réseau'],['router','Routeur','Réseau'],['firewall','Pare-feu','Réseau'],['access-point','Point d’accès Wi-Fi','Réseau'],['storage','Baie de stockage','Stockage'],['ups','Onduleur','Matériel'],['hypervisor','Hyperviseur','Virtualisation'],...HOST_ICONS.map(x=>[x.id,x.label,x.category])];const norm=x=>x.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();select.replaceChildren();for(const [id,label,category] of new Map(base.map(item=>[item[0],item])).values()){if(id!==selected&&!norm(id+' '+label+' '+category).includes(norm(query)))continue;const option=el('option','',category?label+' · '+category:label);option.value=id;select.append(option);}select.value=selected;const gallery=$('#host-icon-gallery');gallery.replaceChildren();for(const option of select.options){const b=el('button','host-icon-tile');b.type='button';b.setAttribute('aria-pressed',String(option.value===selected));const brand=hostIcon(option.value);if(brand){const img=el('img');img.alt='';img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(brand.svg.replace('<svg ','<svg fill="'+brand.color+'" '));b.append(img);}else{const symbol=el('span');symbol.innerHTML=icon('server');b.append(symbol);}b.append(el('span','',option.textContent.split(' · ')[0]));b.onclick=()=>{select.value=option.value;filterHostIcons($('#host-icon-search').value,option.value);};gallery.append(b);}}
function openHost(host){$('#host-icon-search').oninput=e=>filterHostIcons(e.target.value);$('#host-icon').onchange=e=>filterHostIcons($('#host-icon-search').value,e.target.value);const h=host||{id:'',name:'',address:'',username:'root',port:22,group:'',identity:'',environment:''};for(const key of ['name','address','username','port','group','identity','environment'])$('#'+key).value=h[key]??'';const themeSelect=$('#terminal-theme');themeSelect.replaceChildren(el('option','','Thème global (par défaut)'));themeSelect.firstChild.value='';for(const [key,t] of Object.entries(THEMES)){const option=el('option','',t.label);option.value=key;themeSelect.append(option);}themeSelect.value=Object.hasOwn(THEMES,h.terminal_theme)?h.terminal_theme:'';$('#host-icon-search').value='';filterHostIcons('',h.icon||'');$('#host-tmux').checked=!!h.tmux;$('#host-id').value=h.id;$('#form-title').textContent=host?'Modifier la connexion':'Nouvelle connexion';$('#delete-host').hidden=!host;$('#form-error').textContent='';$('#protocol').value=h.protocol||'ssh';$('#web-path').value=h.web_path||'';$('#web-embedded').checked=h.web_embedded===true;$('#web-certificate-sha256').value=h.web_certificate_sha256||'';$('#web-auto-login').checked=h.web_auto_login===true;$('#quantum-policy').value=h.quantum_policy||'prefer';fillRdp(host?h.rdp:(isWindows?{view_mode:"embedded"}:undefined));$('#vnc-embedded').checked=h.vnc?.embedded!==false;$('#vnc-clipboard').checked=!!h.vnc?.clipboard;$('#vnc-view-only').checked=!!h.vnc?.view_only;$('#vnc-fullscreen').checked=!!h.vnc?.fullscreen;updateVncDisplay();updateProtocol();$('#host-dialog').showModal();loadHostAccounts(h.credential_id||'');}
function renderSidebar(){side.replaceChildren();$('#sidebar-title').textContent=({all:'Connexions',favorites:'Favoris',workspaces:'Workspaces'})[selectedView];$('#host-search').placeholder=selectedView==='workspaces'?'Rechercher un workspace…':'Rechercher un serveur…';if(selectedView==='workspaces'){const list=config.workspaces.filter(w=>w.name.toLowerCase().includes(query.toLowerCase()));for(const w of list){const r=el('div','host-row');const launch=button('grid',w.name,()=>{for(const id of w.hosts){const h=config.hosts.find(h=>h.id===id);if(h)openSession('ssh',h);}},'host-main with-text');r.append(launch,button('trash','Supprimer',()=>{if(confirm('Supprimer ce workspace ?')){config.workspaces=config.workspaces.filter(x=>x.id!==w.id);save();renderSidebar();}}));side.append(r);}if(!list.length)side.append(el('p','empty-list','Aucun workspace. Enregistrez les sessions ouvertes.'));return;}
const tree=connectionTree(groupedHosts(config.hosts,query,selectedView==='favorites'));
const counts=node=>node.hosts.length+[...node.children.values()].reduce((sum,c)=>sum+counts(c),0);
function addHost(h,depth){const row=el('div','host-row');row.style.paddingLeft=(3+depth*12)+'px';const main=el('button','host-main');main.type='button';
  const marks={debian:['DEB','#d85c91'],ubuntu:['UBU','#ed895b'],linux:['LNX','#f3c76a'],proxmox:['PVE','#f0a264'],truenas:['NAS','#66d8e6'],docker:['DKR','#78a9f3'],database:['DB','#b998ee'],switch:['⇄','#67d4df'],router:['↔','#81b6ff'],firewall:['▦','#f28b82'],'access-point':['◉','#79d6ac'],storage:['▤','#b998ee'],ups:['ϟ','#f3c76a'],hypervisor:['▣','#f0a264']};
  const brand=hostIcon(h.icon);if(brand){const img=el('img');img.alt=brand.label;img.title=brand.label;img.style.cssText='width:22px;height:22px;object-fit:contain';img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(brand.svg.replace('<svg ','<svg fill="'+brand.color+'" '));main.append(img);}else if(marks[h.icon]){const mark=el('span','os-mark',marks[h.icon][0]);mark.style.color=marks[h.icon][1];mark.title=h.icon;main.append(mark);}else main.innerHTML=icon(['rdp','vnc','web'].includes(h.protocol)?'monitor':'server');
  const info=el('span','host-info');info.append(el('strong','',h.name),el('small','',(h.protocol==='web'?'HTTPS · '+h.address+':'+h.port:h.protocol==='vnc'?'VNC · '+h.address:(h.protocol==='rdp'?'RDP · ':'')+h.username+'@'+h.address)));main.append(info);main.title=h.name+' · '+h.address;main.addEventListener('click',()=>openSession('ssh',h));
  if(h.environment){const dot=el('span','env-dot '+h.environment);dot.title=h.environment;main.append(dot);}
  const fav=button('star',h.favorite?'Retirer des favoris':'Ajouter aux favoris',()=>{h.favorite=!h.favorite;save();renderSidebar();});fav.classList.toggle('fav',h.favorite);row.append(main,fav,button('edit','Modifier',()=>openHost(h)));side.append(row);
}
function addNode(node,depth){
  const header=el('button','group-header');header.type='button';header.style.paddingLeft=(8+depth*12)+'px';header.innerHTML=icon('folder');
  header.append(el('span','',node.name),el('span','group-count',String(counts(node))),el('span','chevron',collapsed.has(node.path)&&!query?'›':'⌄'));
  header.setAttribute('aria-expanded',String(!collapsed.has(node.path)||!!query));header.onclick=()=>{collapsed.has(node.path)?collapsed.delete(node.path):collapsed.add(node.path);renderSidebar();};side.append(header);
  if(collapsed.has(node.path)&&!query)return;
  for(const child of [...node.children.values()].sort((a,b)=>a.name.localeCompare(b.name,'fr')))addNode(child,depth+1);
  for(const h of node.hosts)addHost(h,depth);
}
for(const node of tree.children.values())addNode(node,0);for(const h of tree.hosts)addHost(h,0);
if(!side.childElementCount)side.append(el('p','empty-list',query?'Aucun résultat.':selectedView==='favorites'?'Aucun favori.':'Ajoutez votre première connexion SSH, RDP, VNC ou HTTPS.'));}
function renderThemeGallery(){
  const gallery=$('#theme-gallery');gallery.replaceChildren();
  for(const [key,t] of Object.entries(THEMES)){
    const info=THEME_INFO[key],card=el('button','theme-card');card.type='button';
    card.dataset.themeKey=key;card.setAttribute('aria-pressed',String(config.theme===key));
    const preview=el('div','theme-preview');preview.style.backgroundColor=t.background;preview.style.color=t.foreground;
    const prompt=el('div','theme-preview-line','user@host:~ $');prompt.style.color=t.cyan;
    const line=el('div','theme-preview-line');const ok=el('span','','● active');ok.style.color=t.green;const error=el('span','','failed');error.style.color=t.red;line.append(ok,error);
    const colors=el('div','theme-swatches');for(const color of [t.red,t.yellow,t.green,t.cyan,t.blue,t.magenta]){const dot=el('i');dot.style.backgroundColor=color;colors.append(dot)}
    preview.append(prompt,line,colors);
    const name=el('div','theme-card-name');name.append(el('strong','',t.label),el('span','theme-check','✓'));
    card.append(preview,name,el('small','',info.description));
    card.onclick=()=>{config.theme=key;applyTheme();save();};gallery.append(card);
  }
  updateSelectedTheme();
}
function updateSelectedTheme(){
  for(const card of document.querySelectorAll('.theme-card')){const active=card.dataset.themeKey===config.theme;card.classList.toggle('selected',active);card.setAttribute('aria-pressed',String(active));}
  $('#theme-edit').hidden=!config.theme.startsWith('custom-');$('#crt-effects').disabled=false;$('#crt-effects').checked=!!config.crt_effects;
}
function setSettingsSection(section){
  if(!['general','appearance','cloud','updates','dependencies'].includes(section))section='general';
  for(const panel of document.querySelectorAll('[data-settings-panel]'))panel.hidden=panel.dataset.settingsPanel!==section;
  for(const button of document.querySelectorAll('#settings-nav button'))button.setAttribute('aria-pressed',String(button.dataset.settings===section));
  if(section==='dependencies')refreshDependencies();
}
for(const button of document.querySelectorAll('#settings-nav button'))button.onclick=()=>setSettingsSection(button.dataset.settings);
async function refreshDependencies(){
 const list=$('#dependency-list'), message=$('#dependency-message');
 list.replaceChildren();message.textContent='Vérification…';
 if(!isDesktop){message.textContent='Disponible dans l’application installée.';return;}
 try{
  const statuses=await invoke('dependency_status');
  message.textContent=statuses.every(d=>d.available)?'Tous les composants détectés.':'Certains composants sont manquants.';
  for(const d of statuses){
   const item=el('div','dependency-row'), description=el('div','dependency-name');
   description.append(el('strong','',d.name),el('small','',d.feature));
   if(d.version)description.append(el('small','',d.version));
   if(d.path){const location=el('small','',d.path);location.title=d.path;location.style.overflowWrap='anywhere';description.append(location);}
   const tag=el('span',d.available?'dependency-ok':'dependency-missing',d.available?'Disponible':'Manquant');
   item.append(description,tag);
   list.append(item);
  }
  if(statuses.some(d=>!d.available&&d.action==='linux'))list.append(el('small','','Sur Linux : relancez l’installateur Linux de la release (ou sudo apt install ./OrigamiShell…deb sur Debian/Ubuntu/Mint).'));
  if(statuses.some(d=>!d.available&&d.action==='vnc_windows'))list.append(el('small','','VNC : installez TigerVNC depuis tigervnc.org (client uniquement).'));
  if(statuses.some(d=>!d.available&&d.action==='windows_install'))list.append(el('small','','Composant Windows intégré absent : réinstallez le setup complet depuis les Releases GitHub.'));
  if(statuses.some(d=>!d.available&&d.action==='windows'))list.append(el('small','','Vérifiez les fonctionnalités Windows et les mises à jour du système. Ces composants font partie de Windows.'));
 }catch(e){message.textContent=String(e);}
}
$('#dependency-refresh').onclick=refreshDependencies;
function openSettings(section='general'){renderThemeGallery();$('#compact-mode').checked=!!config.compact_mode;$('#font').value=config.font_size;$('#font-value').textContent=config.font_size+' px';$('#smart-colors').checked=config.smart_colors;$('#auto-reconnect').checked=config.auto_reconnect;$('#copy-selection').checked=config.copy_selection!==false;$('#vault-idle').value=String(config.vault_idle_minutes??30);loadCloudSettings();loadRemember();setSettingsSection(section);$('#settings-dialog').showModal();refreshBackupStatus();updateUI.loadAutostart();}
$('#settings-dialog').addEventListener('cancel',e=>{if(syncBusy)e.preventDefault();});
$('#settings-dialog').addEventListener('close',()=>{$('#cloud-sync-phrase').value='';$('#cloud-password').value='';$('#cloud-restore-master').value='';if(cloudLoginRunning)cancelCloudLogin();});
function applyLayout(){const layout=$('.layout');layout.style.setProperty('--sidebar-width',Math.min(config.sidebar_width,Math.max(180,window.innerWidth-400))+'px');document.documentElement.dataset.compact=String(!!config.compact_mode);panelContainer.style.setProperty('--split-ratio',config.split_ratio+'%');for(const t of tabs.values())if(secondary&&active)t.panel.style.flex=t.id===active?config.split_ratio+' 1 0':(100-config.split_ratio)+' 1 0';else t.panel.style.flex='1';}
function applyTheme(){
  applyLayout();config.theme=resolveTheme(config.theme);const t=THEMES[config.theme],info=THEME_INFO[config.theme],root=document.documentElement;
  root.dataset.theme=config.theme;root.dataset.crt=String(!!config.crt_effects&&!info.light);root.style.colorScheme=info.light?'light':'dark';
  const keys=['bg','surface','surface2','surface3','border','text','muted','accent','accent-deep','accent-ink'];
  keys.forEach((key,i)=>root.style.setProperty('--'+key,info.ui[i]));
  root.style.setProperty('--terminal-bg',t.background);
  root.style.setProperty('--error-color',t.red);root.style.setProperty('--warning-color',t.yellow);
  root.style.setProperty('--glow',t.cursor+'30');root.style.setProperty('--ambient',t.cursor+'0c');
  updateSelectedTheme();
  for(const tab of tabs.values())applySessionTheme(tab);
}
function themeForSession(tab){return sessionTheme(config.theme,tab.host?.terminal_theme);}
function applySessionTheme(tab){
  if(['rdp','vnc','web'].includes(tab.mode))return;
  const key=themeForSession(tab),t=THEMES[key],info=THEME_INFO[key],custom=!!tab.host?.terminal_theme&&Object.hasOwn(THEMES,tab.host.terminal_theme);
  tab.panel.style.setProperty('--terminal-bg',t.background);
  tab.panel.style.setProperty('--session-accent',info.ui[7]);
  tab.panel.dataset.sessionTheme=key;tab.panel.dataset.customTheme=String(custom);
  tab.panel.dataset.crt=String(!!config.crt_effects&&!info.light);
  tab.themeLabel.hidden=!custom;tab.themeLabel.textContent=t.label;
  tab.term.options.theme=t;tab.term.options.fontSize=config.font_size;
  fit(tab);tab.color?.schedule();
}
function fit(tab){if(tab.fit&&!tab.panel.hidden){try{tab.fit.fit();tab.color?.schedule();}catch{}}}
function activeTab(){return tabs.get(active);}
const tabMenu=mountTabMenu({duplicate:duplicateSsh,reconnect:tab=>restart(tab,!!tab.manualAuth),closeTab});
function renderTabs(){tabMenu.close();const root=$('#tabs');root.replaceChildren();const home=button('grid','Accueil',()=>{active=null;secondary=null;showPanels();},'home-tab');home.classList.toggle('active',!active);root.append(home);for(const tab of tabs.values()){const item=el('div','tab');item.classList.toggle('active',tab.id===active);const btn=el('button','tab-select');btn.type='button';const dot=el('span','statusdot '+(tab.state==='running'?'':['connecting','reconnecting'].includes(tab.state)?'pending':'offline'));btn.append(dot,el('span','tab-label',tab.label));btn.title=tab.label;btn.setAttribute('aria-haspopup','menu');btn.setAttribute('aria-expanded','false');item.oncontextmenu=e=>{e.preventDefault();tabMenu.show(tab,e.clientX,e.clientY,btn);};btn.onclick=()=>{active=tab.id;if(secondary===active)secondary=null;showPanels();};item.append(btn,button('x','Fermer',()=>closeTab(tab.id),'tab-close'));item.draggable=true;item.ondragstart=e=>{tabMenu.close();draggedTab=tab.id;syncWebViewports();e.dataTransfer.setData('text/plain',tab.id);e.dataTransfer.effectAllowed='move';};item.ondragend=()=>{draggedTab=null;syncWebViewports();item.classList.remove('drag-over');};item.ondragover=e=>{if(draggedTab&&draggedTab!==tab.id){e.preventDefault();e.dataTransfer.dropEffect='move';item.classList.add('drag-over');}};item.ondragleave=()=>item.classList.remove('drag-over');item.ondrop=e=>{e.preventDefault();if(!draggedTab)return;const ordered=reorderIds([...tabs.keys()],draggedTab,tab.id).map(id=>[id,tabs.get(id)]);tabs.clear();for(const [id,t] of ordered)tabs.set(id,t);draggedTab=null;syncWebViewports();renderTabs();};btn.onkeydown=e=>{if(e.key==='ContextMenu'||(e.shiftKey&&e.key==='F10')){e.preventDefault();const r=btn.getBoundingClientRect();tabMenu.show(tab,r.left,r.bottom,btn);return;}if(e.altKey&&['ArrowLeft','ArrowRight'].includes(e.key)){const ids=[...tabs.keys()],i=ids.indexOf(tab.id),j=i+(e.key==='ArrowLeft'?-1:1);if(ids[j]){e.preventDefault();const ordered=reorderIds(ids,tab.id,ids[j]).map(id=>[id,tabs.get(id)]);tabs.clear();for(const [id,t] of ordered)tabs.set(id,t);renderTabs();$('#tabs .tab.active .tab-select')?.focus();}}};root.append(item);}}
function showPanels(){if(active&&!tabs.has(active))active=null;if(secondary&&(!tabs.has(secondary)||secondary===active))secondary=null;$('#welcome').hidden=!!active;panelContainer.hidden=!active;panelContainer.classList.toggle('split',!!secondary&&!!active);for(const tab of tabs.values()){tab.panel.hidden=!(active===tab.id||secondary===tab.id);tab.panel.style.order=tab.id===active?'0':'1';}applyLayout();splitGrip.hidden=!secondary||!active;syncRdpViewports();syncWebViewports();renderTabs();renderStatus();requestAnimationFrame(()=>{for(const t of tabs.values())fit(t);activeTab()?.term?.focus();});}
function renderStatus(){const t=activeTab();$('#status-text').textContent=!t?'Prêt':t.label+' · '+({running:'Processus actif',connecting:'Démarrage…',reconnecting:'Reconnexion planifiée',closed:'Session terminée',error:'Erreur'})[t.state];$('#status-dot').className='statusdot '+(t&&t.state!=='running'?'offline':'');$('#session-count').textContent=tabs.size+' session'+(tabs.size!==1?'s':'');}
let sshAuthQueue=Promise.resolve();
function manualSshCredential(host){
 const dialog=$('#ssh-auth-dialog'),kind=$('#ssh-auth-kind'),secret=$('#ssh-auth-secret'),key=$('#ssh-auth-key');
 kind.value=host.identity?'key':'password';key.value=host.identity||'';secret.value='';
 $('#ssh-auth-host').textContent=host.username+' @ '+host.address+':'+host.port;
 function refresh(){
  const local=kind.value==='key',password=kind.value==='password';
  $('#ssh-auth-key-label').hidden=!local;key.required=local;
  $('#ssh-auth-secret-label').hidden=!local&&!password;secret.required=password;
  $('#ssh-auth-secret-title').textContent=local?'Phrase secrète (facultative)':'Mot de passe';
  $('#ssh-auth-help').textContent=kind.value==='openssh'?'Le terminal utilise OpenSSH. Les outils SFTP peuvent nécessiter une clé ou un agent.':kind.value==='interactive'?'Les demandes du serveur (mot de passe, code MFA, etc.) seront affichées après vérification de son empreinte. Les outils SFTP et l’éditeur partageront la connexion.':'Le secret n’est pas enregistré. Si le serveur exige une vérification supplémentaire, elle sera demandée dans OrigamiShell.';
 }
 kind.onchange=()=>{secret.value='';refresh();};refresh();
 $('#ssh-auth-key-pick').onclick=async()=>{try{const path=await pickFile({multiple:false,directory:false,title:'Choisir la clé privée SSH'});if(typeof path==='string')key.value=path;}catch(e){notify(String(e),true);}};
 return new Promise(resolve=>{
  let choice=null;
  $('#ssh-auth-form').onsubmit=e=>{e.preventDefault();choice={kind:kind.value,value:['password','key'].includes(kind.value)?secret.value:'',key_path:kind.value==='key'?key.value.trim():''};dialog.close();};
  $('#ssh-auth-cancel').onclick=()=>dialog.close();
  dialog.onclose=()=>{secret.value='';key.value='';dialog.onclose=null;resolve(choice);};
  dialog.showModal();
 });
}
let sshChallengeRun=null;
function dismissSshChallenge(run){
 const dialog=$('#ssh-challenge-dialog');
 if(sshChallengeRun===run&&dialog.open)dialog.close();
}
function manualSshChallenge(host,run,event){
 const dialog=$('#ssh-challenge-dialog'),fields=$('#ssh-challenge-prompts');
 const inputs=[];
 $('#ssh-challenge-host').textContent=host.username+' @ '+host.address+':'+host.port;
 $('#ssh-challenge-name').textContent=event.name||'Demande du serveur';
 $('#ssh-challenge-instructions').textContent=event.instructions||'';
 fields.replaceChildren();
 for(const p of event.prompts){
   const label=el('label','',p.prompt||'Réponse vide');
   const field=document.createElement('input');
   field.type=p.echo?'text':'password';
   field.maxLength=4096;field.autocomplete='off';field.spellcheck=false;
   field.disabled=!p.prompt;label.append(field);
   if(p.echo&&p.prompt)label.append(el('small','','Cette réponse est visible pendant la saisie.'));
   fields.append(label);inputs.push(field);
 }
 return new Promise((resolve,reject)=>{
   let answers=null;
   sshChallengeRun=run;
   $('#ssh-challenge-form').onsubmit=e=>{e.preventDefault();answers=inputs.map(field=>field.disabled?'':field.value);dialog.close();};
   $('#ssh-challenge-cancel').onclick=()=>dialog.close();
   const clear=()=>{for(const field of inputs)field.value='';fields.replaceChildren();$('#ssh-challenge-name').textContent='';$('#ssh-challenge-instructions').textContent='';sshChallengeRun=null;dialog.onclose=null;};
   dialog.onclose=()=>{clear();resolve(answers);};
   try{dialog.showModal();inputs.find(field=>!field.disabled)?.focus();}catch(e){clear();reject(e);}
 });
}
function queueSshChallenge(tab,run,event,automatic){
 const current=()=>tabs.has(tab.id)&&tab.runId===run&&!tab.closing&&tab.state==='connecting';
 if(!current()){invoke('session_close',{id:run}).catch(()=>{});return;}
 tab.usedInteractive=true;
 const job=sshAuthQueue.catch(()=>{}).then(async()=>{
   if(!current()){await invoke('session_close',{id:run}).catch(()=>{});return;}
   let answers=null;
   try{
     if(automatic){
       tab.term.writeln('\r\n[OrigamiShell] Une vérification MFA exige une reconnexion manuelle.');
     }else{
       // Treat all server-supplied strings as plain text and reject unexpected payloads.
       if(!Number.isInteger(event.round)||event.round<1||event.round>8||typeof event.challenge_id!=='string'||!/^[a-f0-9]{32}$/.test(event.challenge_id)||!Array.isArray(event.prompts)||event.prompts.length>16||
          typeof event.name!=='string'||typeof event.instructions!=='string'||
          event.prompts.some(p=>!p||typeof p.prompt!=='string'||typeof p.echo!=='boolean'))throw Error('Demande SSH interactive invalide.');
       answers=await manualSshChallenge(tab.host,run,event);
     }
     if(!current()){await invoke('session_close',{id:run}).catch(()=>{});return;}
     await invoke('session_auth_reply',{id:run,reply:{round:event.round,challenge_id:event.challenge_id,answers}});
   }catch(e){
     if(current()){notify(String(e),true);await invoke('session_close',{id:run}).catch(()=>{});}
   }finally{if(answers)answers.fill('');}
 });
 sshAuthQueue=job.then(()=>{},()=>{});
}
let rdpAuthQueue=Promise.resolve();
function manualRdpPassword(host){
  const dialog=$('#rdp-password-dialog'),field=$('#rdp-password');
  return new Promise(resolve=>{
    let result=null;field.value='';$('#rdp-password-host').textContent=(host.rdp?.domain?host.rdp.domain+' / ':'')+host.username+' @ '+host.address+':'+host.port;
    $('#rdp-password-form').onsubmit=e=>{e.preventDefault();result=field.value;dialog.close();};
    $('#rdp-password-cancel').onclick=()=>dialog.close();
    dialog.onclose=()=>{field.value='';dialog.onclose=null;resolve(result);};
    dialog.showModal();field.focus();
  });
}
function refreshRdpFeatures(chips,options){
  const opts={...defaultRdp(),...options};chips.replaceChildren();
  for(const label of [opts.multimon?'Multi-écrans':opts.dynamic_resolution?'Résolution dynamique':opts.smart_sizing?'Image adaptative':opts.resolution_mode==='screen'?'Taille écran':opts.resolution_mode==='window'?'Taille fenêtre':opts.width+' × '+opts.height,opts.clipboard?'Copier-coller autorisé dans le profil':'Copier-coller désactivé',opts.security==='auto'?'NLA / TLS':opts.security.toUpperCase(),opts.auto_reconnect?'Reconnexion automatique':'Reconnexion manuelle'])chips.append(el('span','',label));
  if(opts.certificate==='ignore')chips.append(el('span','rdp-cert-warning','⚠ Certificat ignoré'));
}
function rdpViewport(tab,visible){
  const r=tab.rdpBody.getBoundingClientRect(),scale=window.devicePixelRatio||1;
  if(r.width>=10&&r.height>=10)tab.lastRect={x:Math.max(0,Math.round((r.left+4)*scale)),y:Math.max(0,Math.round((r.top+4)*scale)),width:Math.max(1,Math.min(8192,Math.round((r.width-8)*scale))),height:Math.max(1,Math.min(8192,Math.round((r.height-8)*scale)))};
  const rect={...(tab.lastRect||{x:0,y:0,width:640,height:480}),visible:!!visible&&r.width>=10&&r.height>=10};
  if(!isWindows&&tab.mode==='rdp'){
    const editing=document.activeElement?.closest?.('input,textarea,select,[contenteditable="true"],.xterm');
    rect.active=rect.visible&&tab.id===active&&!editing;
    rect.keyboard=rect.active&&!!tab.requestKeyboard;
  }
  return rect;
}
function paneVisible(tab){
  return !tab.panel.hidden&&!document.querySelector('dialog[open],.tab-context-menu:not([hidden])')&&!document.hidden;
}
async function syncRdpViewports(onlyTab=null){
  if(!isDesktop)return;
  for(const tab of tabs.values()){
    if(onlyTab&&onlyTab!==tab)continue;
    if(!['rdp','vnc'].includes(tab.mode)||!tab.embeddedRunning||!tab.runId||tab.viewportBusy)continue;
    const active=()=>tab.state==='running'||(tab.mode==='rdp'&&tab.state==='connecting'&&tab.embeddedRunning);
    const run=tab.runId,rect=rdpViewport(tab,active()&&paneVisible(tab));
    if(rect.keyboard)tab.requestKeyboard=false;
    tab.viewportBusy=true;try{await invoke(tab.mode==='vnc'?'vnc_viewport':'rdp_viewport',{id:run,rect});}catch(e){if(tab.runId===run&&active()){tab.embeddedRunning=false;tab.state='error';tab.status.textContent='Affichage '+tab.mode.toUpperCase()+' intégré indisponible : '+e+' · Réessayez en fenêtre séparée.';try{await invoke(tab.mode==='vnc'?'vnc_close':'rdp_close',{id:run});}catch{}renderTabs();renderStatus();}}finally{tab.viewportBusy=false;}
  }
}
setInterval(syncRdpViewports,250);
// Sample clicks only in the active FreeRDP pane. The backend checks the
// X11 window, foreground application and PID before giving it the keyboard.
if(isDesktop&&!isWindows)setInterval(()=>{
  const tab=activeTab();
  if(tab?.mode==='rdp'&&tab.embeddedRunning&&paneVisible(tab))syncRdpViewports(tab);
},50);
const modalWatch=new MutationObserver(()=>syncRdpViewports());modalWatch.observe(document.body,{subtree:true,attributes:true,attributeFilter:['open','hidden']});
async function switchRdpView(tab){
  const mode=tab.host.rdp?.view_mode==='embedded'?'separate':'embedded';
  if((tab.state==='running'||tab.embeddedRunning)&&!confirm('Changer le mode d’affichage va reconnecter la session RDP. Continuer ?'))return;
  tab.host.rdp={...defaultRdp(),...tab.host.rdp,view_mode:mode};const h=config.hosts.find(x=>x.id===tab.host.id);
  if(h){h.rdp={...h.rdp,view_mode:mode};save();}
  await restart(tab);
}
async function sendRdpShortcut(tab,shortcut){if(tab.state!=='running'||!tab.runId){notify('Connectez-vous au bureau distant avant d’utiliser ce raccourci.',true);return;}try{await invoke('rdp_send_shortcut',{id:tab.runId,shortcut});}catch(e){notify('Raccourci RDP : '+String(e),true);}}
function createRdpTab(host){
  const id=crypto.randomUUID(),label=host.name+' · RDP',panel=el('section','terminal-panel rdp-panel');
  const head=el('div','terminal-heading'),left=el('div','terminal-label'),actions=el('div','terminal-actions');
  left.append(el('span','protocol','RDP'),el('strong','',host.name),el('small','',host.username+'@'+host.address+':'+host.port));
  head.append(left,actions);
  const body=el('div','rdp-body'),card=el('div','rdp-card'),visual=el('div','rdp-monitor');visual.innerHTML=icon('monitor');
  const title=el('h2','','Bureau à distance'),status=el('p','rdp-status','Préparation…'),detail=el('p','rdp-info','Le bureau s’ouvre dans une fenêtre FreeRDP indépendante. Redimensionnez cette fenêtre pour adapter la session.');
  const chips=el('div','rdp-features');
  refreshRdpFeatures(chips,host.rdp);

  const engineLabel=el('small','rdp-engine-info','');
  const controls=el('div','rdp-controls');
  const tab={id,mode:'rdp',host:structuredClone(host),label,panel,state:'connecting',runId:null,status,term:null,chips,rdpHeading:left,engineLabel,rdpBody:body,detail,embeddedRunning:false,viewportBusy:false};
  controls.append(button('refresh','Reconnecter',()=>restart(tab),'primary-btn with-text'),button('lock','Mot de passe manuel',()=>restart(tab,true,isWindows&&tab.host.rdp?.view_mode==='separate'),'secondary-btn with-text'),button('edit','Modifier le profil',()=>openHost(config.hosts.find(h=>h.id===tab.host.id)||tab.host),'secondary-btn with-text'),button('x','Fermer',()=>closeTab(id),'secondary-btn with-text'));
  if(isWindows){
    tab.trySeparate=button('split','Essayer en fenêtre séparée',()=>{
      if(tab.embeddedRunning&&!confirm('Fermer la tentative en cours et relancer Windows en fenêtre séparée pour cette fois ? Le profil restera inchangé.'))return;
      restart(tab,tab.manualAuth,true);
    },'secondary-btn with-text');
    controls.prepend(tab.trySeparate);
  }else if(isDesktop){
    tab.keyboardButton=button('keyboard','Reprendre le clavier RDP',()=>{
      if(!tab.embeddedRunning||!paneVisible(tab))return;
      tab.keyboardButton.focus();
      tab.requestKeyboard=true;
      if(tab.id===secondary){secondary=active;active=tab.id;showPanels();}
      else syncRdpViewports(tab);
    });
    actions.append(tab.keyboardButton);
  }
  const viewButton=button('split','Basculer fenêtre / onglet',()=>switchRdpView(tab));tab.viewButton=viewButton;actions.append(button('shield','Ctrl + Alt + Suppr (distant)',()=>sendRdpShortcut(tab,'ctrl-alt-end')),button('activity','Gestionnaire des tâches',()=>sendRdpShortcut(tab,'ctrl-shift-esc')),button('layers','Fenêtre distante suivante',()=>sendRdpShortcut(tab,'ctrl-alt-tab')),button('monitor','Basculer plein écran',()=>sendRdpShortcut(tab,'ctrl-alt-break')),viewButton,button('edit','Configurer le copier-coller',()=>{openHost(config.hosts.find(h=>h.id===tab.host.id)||tab.host);$('#rdp-clipboard-section').open=true;$('#rdp-clipboard').focus();$('#rdp-clipboard-section').scrollIntoView({block:'center'});}),button('refresh','Reconnecter',()=>restart(tab)),button('x','Fermer la session',()=>closeTab(id)));
  card.append(visual,title,status,chips,detail,engineLabel,controls);body.append(card);panel.append(head,body);panelContainer.append(panel);tabs.set(id,tab);return tab;
}
async function startRdp(tab,manual=false){
  const run=crypto.randomUUID();tab.runId=run;tab.embeddedRunning=false;tab.state='connecting';tab.status.textContent='Préparation de la connexion…';renderTabs();renderStatus();
  const valid=()=>tabs.has(tab.id)&&tab.runId===run&&!tab.closing;
  let password='';
  const host=structuredClone(tab.host);if(manual)host.credential_id='';
  const opts={...defaultRdp(),...host.rdp};
  if(opts.resolution_mode!=='custom'){const screenMode=opts.resolution_mode==='screen';const scale=window.devicePixelRatio||1;opts.width=Math.max(640,Math.min(8192,Math.round((screenMode?screen.availWidth:window.innerWidth)*scale)));opts.height=Math.max(480,Math.min(8192,Math.round((screenMode?screen.availHeight:window.innerHeight)*scale)));}
  const embedded=opts.view_mode==='embedded';
  tab.requestKeyboard=false;
  if(tab.keyboardButton)tab.keyboardButton.hidden=!embedded;
  if(tab.trySeparate){
    tab.trySeparate.hidden=!embedded;
    tab.trySeparate.disabled=true;
  }
  if(embedded){opts.fullscreen=false;opts.multimon=false;tab.detail.textContent='Bureau intégré à l’onglet. Le bouton en haut permet de revenir à une fenêtre séparée.';}else{tab.detail.textContent='Le bureau s’ouvre dans une fenêtre FreeRDP indépendante. Redimensionnez cette fenêtre pour adapter la session.';}
  tab.viewButton.hidden=false;
  if(isWindows)tab.detail.textContent=(embedded?'Bureau Windows intégré à l’onglet : les invites de sécurité ou de connexion peuvent rester dans une fenêtre native. ':'Bureau à distance Windows en fenêtre séparée. ')+(host.credential_id?'Compte du coffre transmis via le chiffrement Windows.':'Saisissez les identifiants dans la fenêtre native.')+' Résolution dynamique selon le serveur.';
  tab.viewButton.title=embedded?'Ouvrir en fenêtre séparée':'Intégrer à l’onglet';
  host.rdp=opts;refreshRdpFeatures(tab.chips,opts);tab.chips.append(el('span','rdp-chip','PQ non vérifiable'));tab.label=host.name+' · RDP';tab.rdpHeading.replaceChildren(el('span','protocol','RDP'),el('strong','',host.name),el('small','',(opts.domain?opts.domain+' / ':'')+host.username+'@'+host.address+':'+host.port));renderTabs();renderStatus();
  try{
    if(!isDesktop)throw Error('Le RDP nécessite l’application desktop OrigamiShell.');
    if(host.quantum_policy==='require')throw Error('RDP bloqué : échange post-quantique non vérifiable. Modifiez la politique du profil pour autoriser le mode conventionnel.');
    if(isWindows&&opts.share_drives&&!confirm('Partager les lecteurs '+opts.share_drives+' avec '+host.address+' ? Le serveur pourra lire ET modifier leurs fichiers. Continuez uniquement si vous faites confiance à ce serveur.')){throw Error('Connexion annulée : partage des lecteurs non autorisé.');}
    const engine=await invoke('rdp_engine');if(!engine&&isWindows)throw Error('Client Bureau à distance Windows introuvable.');if(!engine)throw Error('FreeRDP absent : installez freerdp3-x11 (ou freerdp2-x11) sur Debian/Ubuntu/Mint, ou freerdp sur Arch.');
    tab.engineLabel.textContent=engine;
    const auth=rdpAuthQueue.catch(()=>{}).then(async()=>{
      if(!valid())return false;
      if(host.credential_id){
        const status=await invoke('vault_status');
        return status.unlocked||await vaultUI.ensureUnlocked();
      }
      if(isWindows)return true; // Manual credentials are entered in mstsc itself.
      password=await manualRdpPassword(host);return password!==null;
    });
    rdpAuthQueue=auth.then(()=>{},()=>{});
    if(!await auth)throw Error('Authentification annulée.');
    if(!valid())return;
    const output=new Channel();
    let displayed=false,separateFallback=false;
    output.onmessage=event=>{
      if(!valid()||tab.restarting||tab.state==='error'||tab.state==='closed')return;
      if(event.type==='embedded'){
        displayed=true;tab.embeddedRunning=true;tab.state='running';
        tab.status.textContent='Bureau Windows intégré.';
        syncRdpViewports();
      }else if(event.type==='waiting'){
        tab.state='connecting';tab.status.textContent=event.message;
      }else if(event.type==='separate'){
        separateFallback=true;
        tab.embeddedRunning=false;tab.state='running';
        tab.host.rdp={...opts,view_mode:'separate'};
        tab.status.textContent=event.message;
        tab.detail.textContent='Fenêtre Windows séparée pour cette session. Le mode enregistré reste inchangé.';
        tab.viewButton.title='Intégrer à l’onglet';
        if(tab.trySeparate)tab.trySeparate.hidden=true;
      }else if(event.type==='exit'){
        tab.embeddedRunning=false;
        tab.state=event.code===0?'closed':'error';
        if(event.code===0){
          tab.status.textContent=isWindows&&embedded&&!displayed&&!separateFallback
            ?'Windows a fermé le client avant l’affichage du bureau. Essayez en fenêtre séparée pour voir les invites de connexion.'
            :'Session terminée.';
        }else{
          tab.status.textContent=(isWindows?'Le client RDP':'FreeRDP')+' s’est arrêté (code '+(event.code??'?')+'). '+(event.diagnostic||'Vérifiez la connexion, le certificat et les identifiants.');
        }
      }else return;
      renderTabs();renderStatus();
    };
    await invoke('rdp_open',{id:run,host,password,viewport:embedded?rdpViewport(tab,isWindows&&paneVisible(tab)):null,output});
    if(!valid()){await invoke('rdp_close',{id:run});return;}
    if(tab.state==='connecting'){
      tab.embeddedRunning=embedded;
      if(!isWindows||!embedded)tab.state='running';
      tab.status.textContent=embedded?(isWindows?'En attente du bureau intégré. Vérifiez les invites Windows avec Alt+Tab.':'Bureau intégré lancé · authentification en cours.'):'Fenêtre RDP lancée · authentification ou session en cours. Utilisez Alt+Tab pour la retrouver.';
      syncRdpViewports();
    }
  }catch(e){if(valid()){tab.state='error';tab.status.textContent=String(e);}}
  finally{password='';if(valid()){if(tab.trySeparate)tab.trySeparate.disabled=false;renderTabs();renderStatus();}}
}
async function switchVncView(tab){
  const embedded=tab.host.vnc?.embedded===false;
  if(tab.state==='running'&&!confirm('Changer le mode d’affichage va reconnecter la session VNC. Continuer ?'))return;
  tab.host.vnc={...tab.host.vnc,embedded,fullscreen:false};
  const h=config.hosts.find(x=>x.id===tab.host.id);
  if(h){h.vnc={...h.vnc,embedded,fullscreen:false};save();}
  await restart(tab);
}
function createVncTab(host){
  const id=crypto.randomUUID(),panel=el('section','terminal-panel rdp-panel'),head=el('div','terminal-heading'),left=el('div','terminal-label'),actions=el('div','terminal-actions');
  left.append(el('span','protocol','VNC'),el('strong','',host.name),el('small','',host.address+':'+host.port));head.append(left,actions);
  const body=el('div','rdp-body'),card=el('div','rdp-card'),visual=el('div','rdp-monitor');visual.innerHTML=icon('monitor');
  const status=el('p','rdp-status','Préparation…'),detail=el('p','rdp-info','Saisissez les identifiants dans TigerVNC et vérifiez le certificat du serveur. Le bureau s’intègre ensuite à l’onglet si ce mode est choisi. '+(host.vnc?.clipboard?'Presse-papiers texte autorisé.':'Presse-papiers désactivé.')+(host.vnc?.view_only?' Lecture seule.':''));
  const tab={id,mode:'vnc',host:structuredClone(host),label:host.name+' · VNC',panel,state:'connecting',runId:null,status,term:null,rdpBody:body,embeddedRunning:false,viewportBusy:false};
  const controls=el('div','rdp-controls');controls.append(button('refresh','Reconnecter',()=>restart(tab),'primary-btn with-text'),button('split','Fenêtre / onglet',()=>switchVncView(tab),'secondary-btn with-text'),button('edit','Modifier le profil',()=>openHost(config.hosts.find(h=>h.id===tab.host.id)||tab.host),'secondary-btn with-text'),button('x','Fermer',()=>closeTab(id),'secondary-btn with-text'));
  actions.append(button('split','Basculer fenêtre / onglet',()=>switchVncView(tab)),button('refresh','Reconnecter',()=>restart(tab)),button('x','Fermer',()=>closeTab(id)));
  card.append(visual,el('h2','','Bureau VNC'),status,detail,controls);body.append(card);panel.append(head,body);panelContainer.append(panel);tabs.set(id,tab);return tab;
}
async function startVnc(tab){
  tab.embeddedRunning=false;
  if(!isDesktop){tab.state='error';tab.status.textContent='VNC nécessite l’application desktop.';renderTabs();renderStatus();return;}
  const run=crypto.randomUUID();tab.runId=run;tab.state='connecting';tab.status.textContent='Recherche du client TigerVNC…';
  const embedded=tab.host.vnc?.embedded!==false;
  const valid=()=>tab.runId===run&&!tab.closing&&tabs.has(tab.id);
  try{
    const engine=await invoke('vnc_engine');if(!engine)throw Error('TigerVNC absent. Sous Linux installez tigervnc-viewer ; sous Windows installez TigerVNC depuis tigervnc.org.');
    if(!valid())return;
    if(tab.host.quantum_policy==='require')throw Error('VNC ne prend pas en charge le mode post-quantique obligatoire.');
    const output=new Channel();output.onmessage=event=>{
      if(!valid())return;
      if(event.type==='embedded'){tab.state='running';tab.embeddedRunning=true;tab.status.textContent='Bureau VNC intégré.';syncRdpViewports();return;}
      if(event.type==='waiting'){tab.status.textContent=event.message;return;}
      if(event.type==='exit'){tab.embeddedRunning=false;tab.state=event.code===0&&!event.diagnostic?'closed':'error';tab.status.textContent=event.diagnostic||('Le viewer VNC est fermé'+(event.code==null?'': ' (code '+event.code+')')+'.');renderTabs();renderStatus();}
    };
    await invoke('vnc_open',{id:run,host:tab.host,viewport:embedded?rdpViewport(tab,false):null,output});
    if(!valid()){await invoke('vnc_close',{id:run});return;}
    if(tab.state==='connecting'){tab.state='running';tab.embeddedRunning=embedded;tab.status.textContent=embedded?'En attente du bureau intégré. Utilisez Alt+Tab pour les invites TigerVNC.':'TigerVNC lancé · authentification et connexion dans la fenêtre du viewer.';syncRdpViewports();}
  }catch(e){if(tab.runId===run){tab.embeddedRunning=false;tab.state='error';tab.status.textContent=String(e);}}
  renderTabs();renderStatus();
}
function currentWebRect(tab){
  const visible=webPaneVisible({panelHidden:tab.panel.hidden,documentHidden:document.hidden,
    dialogOpen:!!document.querySelector('dialog[open]'),menuOpen:!!document.querySelector('.tab-context-menu:not([hidden])'),
    dragging:!!draggedTab,closing:tab.closing,restarting:tab.restarting,running:tab.state==='running'});
  return webViewport(tab.webBody.getBoundingClientRect(),window.devicePixelRatio||1,{width:window.innerWidth,height:window.innerHeight},visible);
}
async function syncWebViewport(tab){
  if(!isDesktop||!tab.embeddedRunning||!tab.runId||tab.viewportBusy||tab.closing||tab.restarting)return;
  const run=tab.runId,rect=currentWebRect(tab),key=JSON.stringify(rect);
  if(tab.lastWebRect===key)return;
  tab.viewportBusy=true;
  try{
    await invoke('web_viewport',{id:run,rect});
    if(tab.runId===run)tab.lastWebRect=key;
  }catch(e){
    if(tab.runId===run&&!tab.closing&&!tab.restarting&&tab.embeddedRunning){
      tab.embeddedRunning=false;tab.state='error';tab.status.textContent='Affichage intégré indisponible : '+e+' · Réessayez en fenêtre séparée.';
      try{await invoke('web_close',{id:run});}catch{}
      renderTabs();renderStatus();
    }
  }finally{
    tab.viewportBusy=false;
    // A dialog, split or tab change may have happened during the IPC call.
    if(tabs.has(tab.id)&&tab.embeddedRunning&&tab.runId===run&&!tab.closing&&!tab.restarting&&tab.lastWebRect!==JSON.stringify(currentWebRect(tab)))queueMicrotask(()=>syncWebViewport(tab));
  }
}
function syncWebViewports(){for(const tab of tabs.values())if(tab.mode==='web')void syncWebViewport(tab);}
setInterval(syncWebViewports,150);
new MutationObserver(syncWebViewports).observe(document.body,{subtree:true,attributes:true,attributeFilter:['open','hidden']});
document.addEventListener('visibilitychange',syncWebViewports);
window.addEventListener('resize',syncWebViewports);
function createWebTab(host){
  const id=crypto.randomUUID(),panel=el('section','terminal-panel rdp-panel web-panel');
  const head=el('div','terminal-heading'),left=el('div','terminal-label'),actions=el('div','terminal-actions');
  left.append(el('span','protocol','HTTPS'),el('strong','',host.name),el('small','',host.address+':'+host.port));
  head.append(left,actions);
  const strip=el('div','web-status-strip');
  const status=el('span','web-status','Préparation du navigateur…'),address=el('span','web-address','');
  status.setAttribute('role','status');
  const certificateCopy=el('button','secondary-btn certificate-copy','Copier SHA-256');certificateCopy.type='button';certificateCopy.hidden=true;
  const authButton=button('lock','Remplir depuis le coffre',()=>webLogin(tab,false),'secondary-btn with-text certificate-copy');
  authButton.hidden=!host.credential_id;authButton.disabled=true;
  strip.append(address,status,certificateCopy,authButton);
  const body=el('div','rdp-body web-body'),card=el('div','rdp-card'),visual=el('span','rdp-monitor');
  visual.innerHTML=icon('monitor');
  const detail=el('p','rdp-info','Saisissez vos identifiants directement sur le site ou utilisez le compte du coffre associé au profil. Redirections hors origine, téléchargements et pop-ups bloqués. En cas de difficulté, utilisez une fenêtre séparée ou le navigateur système.');
  const tab={id,mode:'web',host:structuredClone(host),label:host.name+' · HTTPS',panel,state:'connecting',runId:null,status,address,heading:left,term:null,webBody:body,certificateCopy,authButton,webPageReady:false,webTlsRejected:false,webAutoAttempted:false,webLoginBusy:false,certificateNotice:false,observedCertificate:'',embeddedRunning:false,viewportBusy:false,lastWebRect:null};
  certificateCopy.onclick=async()=>{if(!tab.observedCertificate)return;try{await navigator.clipboard.writeText(tab.observedCertificate);notify('Empreinte copiée. Vérifiez-la auprès d’une source de confiance.');}catch(e){notify('Copie impossible : '+e,true);}};
  const focus=()=>focusWeb(tab),external=()=>openWebExternal(tab),reconnect=()=>restart(tab),separate=()=>restart(tab,false,true);
  const controls=el('div','rdp-controls');
  controls.append(button('monitor','Afficher le navigateur',focus,'primary-btn with-text'),button('refresh','Reconnecter',reconnect,'secondary-btn with-text'),button('monitor','Fenêtre séparée',separate,'secondary-btn with-text'),button('arrow','Navigateur système',external,'secondary-btn with-text'),button('edit','Modifier le profil',()=>openHost(config.hosts.find(h=>h.id===tab.host.id)||tab.host),'secondary-btn with-text'));
  actions.append(button('monitor','Donner le focus au navigateur',focus),button('refresh','Reconnecter',reconnect),button('arrow','Fenêtre séparée',separate),button('edit','Modifier le profil',()=>openHost(config.hosts.find(h=>h.id===tab.host.id)||tab.host)),button('x','Fermer',()=>closeTab(id)));
  card.append(visual,el('h2','','Administration HTTPS'),detail,controls);body.append(card);panel.append(head,strip,body);panelContainer.append(panel);tabs.set(id,tab);
  tab.observer=new ResizeObserver(()=>syncWebViewport(tab));tab.observer.observe(body);return tab;
}
async function focusWeb(tab){
  if(tab.state!=='running'||!tab.runId){if(!tab.restarting&&!tab.closing&&tab.state!=='connecting')await restart(tab);return;}
  if(tab.embeddedRunning){
    if(!currentWebRect(tab).visible)return;
    await syncWebViewport(tab);
    if(!tab.embeddedRunning||!currentWebRect(tab).visible)return;
  }
  try{await invoke('web_focus',{id:tab.runId});}catch(e){notify(String(e),true);}
}
async function openWebExternal(tab){
  try{webProfileConnectable(tab.host);if((tab.host.web_certificate_sha256||tab.host.credential_id)&&!confirm('Le navigateur système utilise sa propre confiance TLS et ne reçoit ni l’exception de certificat ni le compte du coffre OrigamiShell. Continuer ?'))return;if(!isDesktop)throw Error('Disponible dans OrigamiShell desktop.');await invoke('web_external',{host:tab.host});}catch(e){notify(String(e),true);}
}
function updateWebAuthButton(tab){
  tab.authButton.hidden=!tab.host.credential_id;
  tab.authButton.disabled=tab.state!=='running'||!tab.webPageReady||tab.webTlsRejected||tab.webLoginBusy;
}
function maybeAutoWebLogin(tab){
  if(tab.host.web_auto_login&&tab.host.credential_id&&tab.state==='running'&&tab.webPageReady&&!tab.webTlsRejected&&!tab.webAutoAttempted){
    tab.webAutoAttempted=true;void webLogin(tab,true);
  }
}
async function webLogin(tab,automatic=false){
  if(tab.state!=='running'||!tab.runId||!tab.webPageReady||tab.webTlsRejected||tab.webLoginBusy||!tab.host.credential_id)return;
  const run=tab.runId,current=()=>tabs.has(tab.id)&&tab.runId===run&&!tab.closing&&!tab.restarting;
  tab.webLoginBusy=true;updateWebAuthButton(tab);
  try{
    if(automatic){
      if(!(await invoke('vault_status')).unlocked){
        if(current())notify(tab.host.name+' : coffre verrouillé. Utilisez « Remplir depuis le coffre ».');
        return;
      }
    }else if(!await vaultUI.ensureUnlocked())return;
    if(!current())return;
    const result=await invoke('web_login',{id:run,automatic});
    if(!current())return;
    const messages={filled:'Identifiants remplis. Validez dans le navigateur.',submitted:'Soumission demandée. Vérifiez le résultat dans le navigateur.',no_form:'Formulaire de connexion non reconnu. Utilisez la saisie manuelle.',unsafe_form:'Formulaire non compatible : destination, méthode ou cible non sûre.',occupied:'Champs déjà renseignés ou non compatibles. Aucun écrasement automatique.',unavailable:'Remplissage indisponible sur cette page.'};
    notify(tab.host.name+' : '+(messages[result]||messages.unavailable),!['filled','submitted'].includes(result));
    if(['filled','submitted'].includes(result)&&!automatic)await focusWeb(tab);
  }catch(e){if(current())notify('Coffre HTTPS : '+String(e),true);}
  finally{if(current()){tab.webLoginBusy=false;updateWebAuthButton(tab);}}
}
async function startWeb(tab){
  tab.embeddedRunning=false;tab.lastWebRect=null;tab.certificateNotice=false;tab.observedCertificate='';tab.certificateCopy.hidden=true;tab.status.title='';tab.webPageReady=false;tab.webTlsRejected=false;tab.webAutoAttempted=false;tab.webLoginBusy=false;tab.authButton.hidden=!tab.host.credential_id;tab.authButton.disabled=true;
  if(!isDesktop){tab.state='error';tab.status.textContent='Le navigateur intégré nécessite OrigamiShell desktop.';renderTabs();renderStatus();return;}
  const run=crypto.randomUUID(),embedded=tab.host.web_embedded===true;tab.runId=run;tab.state='connecting';tab.navigationBlocked=false;tab.status.textContent=embedded?'Ouverture du navigateur dans l’onglet…':'Ouverture de la fenêtre native…';
  tab.label=tab.host.name+' · HTTPS';tab.heading.replaceChildren(el('span','protocol','HTTPS'),el('strong','',tab.host.name),el('small','',tab.host.address+':'+tab.host.port));
  renderTabs();renderStatus();
  const valid=()=>tabs.has(tab.id)&&tab.runId===run&&!tab.closing&&!tab.restarting;
  try{
    tab.address.textContent=webProfileUrl(tab.host);tab.address.title=tab.address.textContent;webProfileConnectable(tab.host);
    const output=new Channel();
    output.onmessage=event=>{
      if(!valid())return;
      if(event.type==='closed'){tab.embeddedRunning=false;tab.state='closed';updateWebAuthButton(tab);tab.status.textContent='Fenêtre fermée. Reconnectez-vous pour la rouvrir.';renderTabs();renderStatus();}
      else if(event.type==='navigation_blocked'){tab.navigationBlocked=true;if(!tab.certificateNotice)tab.status.textContent='Navigation hors origine bloquée. Navigateur système disponible.';}
      else if(event.type==='page_loading'){tab.webPageReady=false;updateWebAuthButton(tab);}
      else if(event.type==='page_ready'){tab.webPageReady=true;updateWebAuthButton(tab);maybeAutoWebLogin(tab);}
      else if(event.type==='certificate'){
        tab.certificateNotice=true;
        const hash=validCertificateSha256(event.sha256)?event.sha256:'';
        tab.observedCertificate=hash;tab.certificateCopy.hidden=!hash;tab.certificateCopy.title=hash||'Copier SHA-256';
        tab.status.title=hash?'Empreinte du certificat présenté : '+hash:'Empreinte indisponible';
        tab.status.textContent=event.accepted?'Exception TLS appliquée · certificat correspondant.':tab.host.web_certificate_sha256?'Certificat refusé · empreinte différente ou erreur TLS persistante.':'Certificat non reconnu · connexion refusée. Vérifiez son empreinte.';
        if(!event.accepted){tab.webTlsRejected=true;updateWebAuthButton(tab);notify(tab.host.name+' : certificat HTTPS refusé. Consultez la barre de l’onglet.',true);}
      }
    };
    await invoke('web_open',{id:run,host:tab.host,output});
    if(!valid()){await invoke('web_close',{id:run});return;}
    if(tab.state==='connecting'){
      tab.state='running';tab.embeddedRunning=embedded;
      if(!tab.navigationBlocked&&!tab.certificateNotice)tab.status.textContent=(embedded?'Navigateur en onglet':'Fenêtre dédiée')+(tab.host.web_certificate_sha256?' · exception SHA-256 configurée.':' · validation TLS native.');
      if(embedded)await syncWebViewport(tab);
      updateWebAuthButton(tab);maybeAutoWebLogin(tab);
    }
  }catch(e){if(valid()){tab.embeddedRunning=false;tab.state='error';tab.status.textContent=String(e)+(embedded?' · Essayez en fenêtre séparée.':'');}}
  if(valid()){renderTabs();renderStatus();}
}
function createTab(mode,host){if(mode==='web')return createWebTab(host);if(mode==='vnc')return createVncTab(host);if(mode==='rdp')return createRdpTab(host);const id=crypto.randomUUID();const label=mode==='local'?'Terminal local':host.name+(mode==='sftp'?' · SFTP':'');const panel=el('section','terminal-panel');const heading=el('div','terminal-heading');const left=el('div','terminal-label');left.append(el('span','protocol',mode.toUpperCase()),el('strong','',label),el('small','',host?host.username+'@'+host.address+':'+host.port:'Shell utilisateur'));const themeLabel=el('span','session-theme-label');themeLabel.hidden=true;left.append(themeLabel);const pqLabel=el('span','pq-label');pqLabel.hidden=mode==='local';left.append(pqLabel);const actions=el('div','terminal-actions');const terminal=el('div','terminal-body');panel.append(heading,terminal);heading.append(left,actions);panelContainer.append(panel);const term=new Terminal({cursorBlink:true,allowProposedApi:true,fontFamily:'"JetBrains Mono","Cascadia Code","DejaVu Sans Mono",monospace',fontSize:config.font_size,theme:THEMES[sessionTheme(config.theme,host?.terminal_theme)],scrollback:10000,convertEol:false});const fa=new FitAddon(), search=new SearchAddon();term.loadAddon(fa);term.loadAddon(search);const mount=el('div','terminal-mount');terminal.append(mount);term.open(mount);const tab={id,mode,host:host?structuredClone(host):null,label,panel,term,fit:fa,search,state:'connecting',runId:null,queue:Promise.resolve(),labelEl:left,themeLabel,pqLabel,observer:null,retries:0,reconnectTimer:null,tail:'',decoder:new TextDecoder()};tab.color=new SmartColor(term,()=>({...config,theme:themeForSession(tab)}));tab.remoteCwd=null;tab.terminalBody=terminal;if(mode==='ssh')term.parser.registerOscHandler(7,data=>{tab.remoteCwd=parseOsc7(data);terminal.title=tab.remoteCwd?'Dossier annoncé par le terminal : '+tab.remoteCwd.path:'Déposez des fichiers pour les envoyer via SFTP';return true;});tabs.set(id,tab);applySessionTheme(tab);
if(mode==='ssh'){actions.append(button('book','Snippets SSH',()=>{active=id;showPanels();productivity.openSnippets();}),button('folder','Explorateur SFTP',()=>{active=id;showPanels();remoteUI.openFiles()}),button('transfer','Transfert SCP',()=>{active=id;showPanels();remoteUI.openScp()}),button('terminal','Activer le suivi du dossier courant (Bash)',()=>openCwdHelp()),button('terminal','SFTP en console',()=>openSession('sftp',tab.host)),button('activity','Supervision',()=>{active=id;showPanels();remoteUI.openMonitor()}));}
if(host?.credential_id)actions.append(button('lock','Connexion manuelle / vérifier l’empreinte',()=>{if(confirm('Ouvrir cette session sans utiliser le coffre ? Vérifiez l’empreinte SSH auprès de votre administrateur avant de l’accepter.'))restart(tab,true);},'icon-btn'));
actions.append(button('search','Rechercher dans le terminal',()=>{const q=prompt('Rechercher dans le terminal');if(q&&!search.findNext(q))notify('Aucun résultat.');}),button('refresh','Reconnecter',()=>restart(tab)),button('x','Fermer la session',()=>closeTab(id)));
terminal.addEventListener('mouseup',()=>{if(config.copy_selection!==false&&tab.mode==='ssh'&&term.hasSelection()){navigator.clipboard.writeText(term.getSelection()).catch(()=>notify('Copie automatique indisponible',true));}});
// Route clipboard text through xterm explicitly so multiline pastes stay one bracketed-paste operation.
terminal.addEventListener('paste',event=>{const text=event.clipboardData?.getData('text/plain');if(typeof text==='string'&&text.length){event.preventDefault();term.paste(text);}});
term.onData(data=>{if(tab.state!=='running'||!tab.runId)return;tab.remoteCwd=null;terminal.title='Déposez des fichiers pour les envoyer via SFTP';const run=tab.runId;tab.queue=tab.queue.catch(()=>{}).then(()=>invoke('session_write',{id:run,data})).catch(e=>{if(tab.runId===run&&tab.state==='running')notify('Envoi impossible : '+e,true);});});
term.onResize(({rows,cols})=>{if(tab.runId&&tab.state==='running')invoke('session_resize',{id:tab.runId,rows,cols}).catch(()=>{});});
term.attachCustomKeyEventHandler(event=>{if(event.type==='keydown'&&event.ctrlKey&&event.shiftKey&&event.key.toLowerCase()==='f'){const q=prompt('Rechercher dans le terminal');if(q)search.findNext(q);return false;}return true;});
tab.observer=new ResizeObserver(()=>fit(tab));tab.observer.observe(mount);return tab;}
async function start(tab,manual=false,automatic=false){tab.manualAuth=manual;if(tab.mode==='web')return startWeb(tab);if(tab.mode==='vnc')return startVnc(tab);if(tab.mode==='rdp')return startRdp(tab,manual);if(!isDesktop){tab.state='error';tab.term.writeln('\x1b[33mMode aperçu : lancez OrigamiShell via Tauri pour ouvrir un vrai terminal.\x1b[0m');renderTabs();renderStatus();return;}const run=crypto.randomUUID();tab.runId=run;tab.remoteCwd=null;if(tab.pqLabel){tab.pqLabel.className='pq-label';tab.pqLabel.textContent=tab.host?.quantum_policy==='require'?'PQ exigé':'PQ préféré';tab.pqLabel.title='Politique configurée ; échange non confirmé';}tab.tail='';tab.decoder=new TextDecoder();tab.state='connecting';renderTabs();renderStatus();fit(tab);const onOutput=event=>{if(event.type==='auth_challenge'){queueSshChallenge(tab,run,event,automatic);return;}if(tab.runId!==run||!tabs.has(tab.id))return;if(event.type==='auth_notice'){tab.usedInteractive=true;tab.term.writeln('\r\n[OrigamiShell · serveur SSH] '+[event.name,event.instructions].filter(Boolean).join(' — ').replace(/[\x00-\x1f\x7f]/g,' '));return;}if(event.type==='security'){tab.pqLabel.textContent=event.hybrid?'PQ hybride · initial':'Échange classique';tab.pqLabel.className='pq-label '+(event.hybrid?'pq-ok':'pq-warn');tab.pqLabel.title=event.algorithm+' (échange initial, authentification serveur distincte)';tab.term.writeln('\r\n[OrigamiShell] Échange initial : '+event.algorithm);return;}if(event.type==='data'){const bytes=bytesFromBase64(event.base64);tab.tail=(tab.tail+tab.decoder.decode(bytes,{stream:true})).slice(-8192);tab.term.write(bytes,()=>tab.color.schedule());}else if(event.type==='error'){tab.tail=(tab.tail+String(event.message)).slice(-8192);tab.term.writeln('\r\n[OrigamiShell] '+String(event.message).replace(/[\x00-\x1f\x7f]/g,''));}else if(event.type==='exit'){tab.state='closed';tab.term.writeln('\r\n\x1b[90m[Session terminée · code '+(event.code??'?')+']\x1b[0m');renderTabs();renderStatus();if(!automatic&&!tab.closing&&tab.mode==='ssh'&&event.code===255&&tab.tail.includes('REMOTE HOST IDENTIFICATION HAS CHANGED')){
const fp=tab.tail.match(/fingerprint for the [^\r\n]+[\r\n]+\s*(SHA256:[A-Za-z0-9+/]{43})/i)?.[1];
if(fp){setTimeout(async()=>{if(!tabs.has(tab.id)||tab.runId!==run||tab.closing)return;
if(!confirm('ATTENTION : la clé SSH de '+tab.host.address+' a changé.\n\nNouvelle empreinte : '+fp+'\n\nVérifiez cette empreinte depuis la console du serveur ou auprès de votre administrateur. Confirmez uniquement si elle correspond. Remplacer la clé enregistrée et reconnecter ?'))return;
try{await invoke('ssh_replace_host_key',{host:tab.host,fingerprint:fp});if(tabs.has(tab.id)&&tab.runId===run)await restart(tab,manual);}catch(e){notify('Remplacement SSH : '+String(e),true);}},0);}
return;
}if(!tab.closing&&!tab.restarting&&config.auto_reconnect&&tab.mode==='ssh'&&transportLost(event.code,tab.tail)&&tab.retries<3){const delay=2000*2**tab.retries++;tab.state='reconnecting';tab.term.writeln('\r\n[OrigamiShell] Reconnexion dans '+delay/1000+' s (tentative '+tab.retries+'/3). Aucune commande ne sera rejouée.');renderTabs();renderStatus();tab.reconnectTimer=setTimeout(()=>{tab.reconnectTimer=null;if(tabs.has(tab.id)&&config.auto_reconnect&&tab.runId===run){tab.queue=Promise.resolve();start(tab,manual,true);}else if(tabs.has(tab.id)){tab.state='closed';renderTabs();renderStatus();}},delay);}}};let manualCredential=null;try{
if(automatic&&tab.usedInteractive)throw Error('Cette session exige une vérification interactive. Cliquez sur Reconnecter.');
if(!automatic)tab.usedInteractive=false;
if(tab.host?.credential_id&&!manual){
  const status=await invoke('vault_status');
  if(!status.unlocked&&(automatic||!await vaultUI.ensureUnlocked()))throw new Error('Coffre verrouillé. Cliquez sur Reconnecter pour le déverrouiller.');
  if(!tabs.has(tab.id)||tab.runId!==run||tab.closing)return;
  tab.term.writeln('[OrigamiShell] Authentification via le coffre. Vérifiez l’empreinte du serveur lors de la première connexion.');
}
if(tab.mode==='ssh'&&tab.host?.tmux)tab.term.writeln('[OrigamiShell] Session tmux persistante · Ctrl+B puis D pour détacher.');
let manualMode=manual;
if(isWindows&&tab.mode!=='local'&&(manual||!tab.host?.credential_id)){
  const current=()=>tabs.has(tab.id)&&tab.runId===run&&!tab.closing;
  let choice;
  if(automatic){
    if(!['agent','openssh'].includes(tab.manualMethod))throw Error('Reconnexion manuelle requise pour un secret non enregistré. Utilisez le coffre pour une reconnexion automatique.');
    choice={kind:tab.manualMethod,value:'',key_path:''};
  }else{
    const pending=sshAuthQueue.catch(()=>{}).then(()=>current()?manualSshCredential(tab.host):null);
    sshAuthQueue=pending.then(()=>{},()=>{});choice=await pending;
  }
  if(!current())return;
  if(!choice)throw Error('Authentification annulée.');
  tab.manualMethod=choice.kind;manualMode=true;
  if(choice.kind!=='openssh')manualCredential=choice;
}
const request={id:run,mode:tab.mode,host:tab.host,rows:tab.term.rows,cols:tab.term.cols,manual_auth:manualMode,allow_interactive:!automatic};
const opened=await openTerminal(request,{
  invoke,Channel,manualCredential,onOutput,confirm:message=>window.confirm(message),
  isCurrent:()=>tabs.has(tab.id)&&tab.runId===run&&!tab.closing
});
if(!opened)return;
if(!tabs.has(tab.id)||tab.runId!==run){await invoke('session_close',{id:run});return;}if(tab.state==='connecting')tab.state='running';}catch(e){if(tab.runId===run){tab.state='error';tab.term.writeln('\r\n[OrigamiShell] '+String(e).replace(/[\x00-\x1f\x7f]/g,''));}}finally{dismissSshChallenge(run);if(manualCredential)manualCredential.value='';manualCredential=null;}renderTabs();renderStatus();fit(tab);}
function openSession(mode,host=null,{manual=false,after=null,duplicate=false}={}){if(mode==='ssh'&&['rdp','vnc','web'].includes(host?.protocol))mode=host.protocol;const tab=createTab(mode,host);if(duplicate){
  const labels=new Set([...tabs.values()].filter(t=>t.id!==tab.id).map(t=>t.label));let n=2;while(labels.has(host.name+' · '+n))n++;tab.label=host.name+' · '+n;
}
if(after&&tabs.has(after)){tabs.delete(tab.id);const ordered=[];for(const entry of tabs){ordered.push(entry);if(entry[0]===after)ordered.push([tab.id,tab]);}tabs.clear();for(const [id,t] of ordered)tabs.set(id,t);}
active=tab.id;showPanels();start(tab,manual);return tab;}
function duplicateSsh(tab,shareTmux=false){
  if(!tabs.has(tab.id)||tab.closing)return;
  const host=duplicateSshHost(tab,shareTmux);if(!host)return;
  openSession('ssh',host,{manual:!!tab.manualAuth,after:tab.id,duplicate:true});
}
async function restart(tab,manual=false,separateOnce=false){if(tab.restarting||tab.closing)return;tab.restarting=true;const id=tab.runId;if(id&&isDesktop)try{await invoke(tab.mode==='web'?'web_close':tab.mode==='vnc'?'vnc_close':tab.mode==='rdp'?'rdp_close':'session_close',{id});}catch(e){tab.restarting=false;notify('Fermeture impossible : '+e,true);return;}tab.restarting=false;clearTimeout(tab.reconnectTimer);tab.reconnectTimer=null;tab.retries=0;tab.color?.clear();tab.runId=null;tab.state='connecting';if(!tabs.has(tab.id))return;if(tab.host){const saved=config.hosts.find(h=>h.id===tab.host.id);if(saved&&(saved.protocol||'ssh')===(['rdp','vnc','web'].includes(tab.mode)?tab.mode:'ssh'))tab.host=structuredClone(saved);}
  // Only override the tab's own snapshot. Never persist a diagnostic retry.
  if(tab.mode==='rdp'&&separateOnce)tab.host.rdp={...tab.host.rdp,view_mode:'separate'};
  if(tab.mode==='web'&&separateOnce)tab.host.web_embedded=false;
  tab.term?.reset();tab.queue=Promise.resolve();start(tab,manual);}
async function closeTab(id){const tab=tabs.get(id);if(!tab||tab.closing)return;tab.closing=true;const run=tab.runId;if(run&&isDesktop)try{await invoke(tab.mode==='web'?'web_close':tab.mode==='vnc'?'vnc_close':tab.mode==='rdp'?'rdp_close':'session_close',{id:run});}catch(e){tab.closing=false;notify('Fermeture impossible : '+e,true);return;}tab.runId=null;clearTimeout(tab.reconnectTimer);tab.color?.dispose();tabs.delete(id);tab.observer?.disconnect();tab.term?.dispose();tab.panel.remove();if(active===id)active=[...tabs.keys()].at(-1)||null;if(secondary===id)secondary=null;showPanels();}
function toggleSplit(){if(secondary){secondary=null;showPanels();return;}if(!active){notify('Ouvrez deux sessions pour les afficher côte à côte.');return;}const other=[...tabs.keys()].reverse().find(id=>active!==id);if(other){secondary=other;showPanels();}else{notify('Ouvrez une seconde session.');}}
function openSftp(){remoteUI.openFiles();}
function saveWorkspace(){const ids=[...new Set([...tabs.values()].filter(t=>['ssh','rdp','vnc','web'].includes(t.mode)&&t.host&&config.hosts.some(h=>h.id===t.host.id)).map(t=>t.host.id))];if(!ids.length){notify('Ouvrez au moins une connexion enregistrée.');return;}$('#workspace-name').value='';$('#workspace-detail').textContent=ids.length+' connexion(s) à restaurer.';$('#workspace-dialog').showModal();}
for(const b of document.querySelectorAll('.dialog-close'))b.onclick=()=>{const dialog=b.closest('dialog');if(dialog.id==='settings-dialog'&&syncBusy){notify('Synchronisation en cours. Attendez la fin de l’opération.');return;}dialog.close();};
$('#new-side').append(button('plus','Nouvelle connexion',()=>openHost()));
$('#settings-button').append(button('settings','Préférences',openSettings));
top.append(button('search','Ctrl+K',()=>productivity.openPalette(),'secondary-btn with-text'),button('plus','Connexion',()=>openHost(),'primary-btn with-text'),button('terminal','Terminal local',()=>openSession('local'),'secondary-btn with-text'),button('folder','SFTP',openSftp,'secondary-btn with-text'));
$('#tab-actions').append(button('grid','Enregistrer le workspace',saveWorkspace),button('split','Écran partagé',toggleSplit),button('plus','Nouvelle session locale',()=>openSession('local')));
for(const [i,title,detail,action] of [['server','Nouvelle connexion','Ajoutez une connexion SSH, RDP, VNC ou HTTPS.',()=>openHost()],['terminal','Terminal local','Ouvrez le shell de votre machine.',()=>openSession('local')],['grid','Workspaces','Restaurez vos ensembles de connexions.',()=>chooseView('workspaces')]]){const b=el('button','action-card');b.innerHTML='<span class="card-icon">'+icon(i)+'</span>';b.append(el('strong','',title),el('p','',detail));const arrow=el('span','action-arrow');arrow.innerHTML=icon('arrow');b.append(arrow);b.onclick=action;$('#welcome-actions').append(b);}

$('#host-search').oninput=e=>{query=e.target.value;renderSidebar();};
$('#host-form').onsubmit=async e=>{e.preventDefault();if(!configReady){$('#form-error').textContent='Configuration non disponible.';return;}const id=$('#host-id').value||crypto.randomUUID(),old=config.hosts.find(h=>h.id===id);let certificateSha='';try{if(isWebProfile())certificateSha=normalizeCertificateSha256($('#web-certificate-sha256').value);}catch(err){$('#form-error').textContent=String(err.message||err);return;}const h={id,name:$('#name').value.trim(),address:$('#address').value.trim(),username:isVncProfile()||(isWebProfile()&&!$('#vault-account').value)?'':$('#username').value.trim(),port:Number($('#port').value),group:$('#group').value.trim(),protocol:$('#protocol').value,web_path:isWebProfile()?$('#web-path').value.trim():'',web_embedded:isWebProfile()&&$('#web-embedded').checked,web_certificate_sha256:certificateSha,web_auto_login:isWebProfile()&&!!$('#vault-account').value&&$('#web-auto-login').checked,quantum_policy:$('#quantum-policy').value,rdp:readRdp(),vnc:{embedded:!isVncProfile()||$('#vnc-embedded').checked,clipboard:isVncProfile()&&$('#vnc-clipboard').checked,view_only:isVncProfile()&&$('#vnc-view-only').checked,fullscreen:isVncProfile()&&!$('#vnc-embedded').checked&&$('#vnc-fullscreen').checked},identity:isVncProfile()||isRdpProfile()||isWebProfile()||$('#vault-account').value?'':$('#identity').value.trim(),credential_id:isVncProfile()?'':$('#vault-account').value,icon:$('#host-icon').value,tmux:!isRdpProfile()&&!isVncProfile()&&!isWebProfile()&&$('#host-tmux').checked,environment:$('#environment').value,terminal_theme:$('#terminal-theme').value,favorite:old?.favorite||false};const account=hostAccounts.find(x=>x.id===h.credential_id);if(h.credential_id&&hostAccountsReady&&!account){$('#form-error').textContent='Le compte associé est introuvable.';return;}if(account?.username&&account.username!==h.username){$('#form-error').textContent='L’utilisateur ne correspond pas au compte du coffre.';return;}const error=validateHost(h)||(isWindows&&h.protocol==='rdp'&&h.rdp.share_folder?'Sous Windows, videz le dossier Linux partagé. Utilisez les lettres de lecteurs si nécessaire.':'');if(!error&&h.protocol==='web'&&certificateExceptionNeedsConfirmation(old,h)&&!confirm('Autoriser uniquement ce certificat non reconnu pour '+h.address+':'+h.port+' ? Vérifiez son empreinte SHA-256 auprès de l’équipement ou d’une source de confiance. Il ne s’agit pas d’une validation PKI stricte. Continuer ?'))return;if(!error&&h.protocol==='web'&&webLoginNeedsConfirmation(old,h)&&!confirm('Associer le compte '+h.username+' à '+new URL(webProfileUrl(h)).origin+' ? Cette interface recevra le mot de passe du coffre lors du remplissage'+(h.web_auto_login?' et une tentative automatique sera effectuée à l’ouverture si le coffre est déverrouillé.':'.')+' Vérifiez l’identité de l’équipement. Continuer ?'))return;if(!error&&h.protocol==='rdp'&&h.port===22&&!confirm('Le port 22 est normalement réservé à SSH. Confirmer ce port RDP personnalisé ?'))return;if(!error&&h.protocol==='rdp'&&h.rdp.share_folder&&old?.rdp?.share_folder!==h.rdp.share_folder&&!confirm('Le serveur distant pourra lire et modifier le dossier '+h.rdp.share_folder+'. Autoriser ce partage ?'))return;if(!error&&h.protocol==='rdp'&&h.rdp.certificate==='tofu'&&old?.rdp?.certificate!=='tofu'&&!confirm('TOFU accepte le premier certificat sans autorité de confiance. Vérifiez l’identité de ce serveur avant de continuer. Activer TOFU ?'))return;if(!error&&h.protocol==='rdp'&&h.rdp.certificate==='ignore'&&(old?.protocol!=='rdp'||old?.rdp?.certificate!=='ignore'||old?.address!==h.address||old?.port!==h.port)&&!confirm('Ignorer le certificat pour '+h.address+':'+h.port+' ? L’identité du serveur ne sera PAS vérifiée. Un tiers pourrait intercepter la connexion et les identifiants. Ce choix s’applique uniquement à ce profil. Continuer ?'))return;if(error){$('#form-error').textContent=error;return;}config.hosts=old?config.hosts.map(x=>x.id===id?h:x):[...config.hosts,h];for(const tab of tabs.values()){if(tab.host?.id===id){tab.host.terminal_theme=h.terminal_theme;applySessionTheme(tab);}}const connect=e.submitter?.id==='save-connect-host';const buttons=[...$('#host-form').querySelectorAll('button[type=submit]')];for(const b of buttons)b.disabled=true;try{if(!await save()){$('#form-error').textContent='Enregistrement impossible. Réessayez avant de vous connecter.';return;}renderSidebar();$('#host-dialog').close();if(connect){await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));openSession(h.protocol,h);}}finally{for(const b of buttons)b.disabled=false;}};
$('#delete-host').onclick=()=>{const id=$('#host-id').value;if(!confirm('Supprimer cette connexion enregistrée ? Les sessions ouvertes resteront actives.'))return;config.hosts=config.hosts.filter(h=>h.id!==id);for(const w of config.workspaces)w.hosts=w.hosts.filter(x=>x!==id);save();renderSidebar();$('#host-dialog').close();};
$('#crt-effects').onchange=e=>{config.crt_effects=e.target.checked;applyTheme();save();};$('#font').oninput=e=>{config.font_size=Number(e.target.value);$('#font-value').textContent=config.font_size+' px';applyTheme();};$('#font').onchange=save;$('#smart-colors').onchange=e=>{config.smart_colors=e.target.checked;for(const t of tabs.values())t.color?.schedule();save();};$('#copy-selection').onchange=e=>{config.copy_selection=e.target.checked;save();};$('#auto-reconnect').onchange=e=>{config.auto_reconnect=e.target.checked;save();};
$('#workspace-form').onsubmit=e=>{e.preventDefault();const name=$('#workspace-name').value.trim();const ids=[...new Set([...tabs.values()].filter(t=>['ssh','rdp','vnc','web'].includes(t.mode)&&t.host&&config.hosts.some(h=>h.id===t.host.id)).map(t=>t.host.id))];if(!name||!ids.length)return;config.workspaces.push({id:crypto.randomUUID(),name,hosts:ids});save();chooseView('workspaces');$('#workspace-dialog').close();};
window.addEventListener('keydown',e=>{if(e.ctrlKey&&e.key.toLowerCase()==='k'&&!e.target?.closest?.('.xterm')&&!document.activeElement?.closest?.('.xterm')&&!document.querySelector('dialog[open]')){e.preventDefault();productivity.openPalette();}},true);
$('#theme-create').onclick=()=>productivity.openTheme();
$('#theme-edit').onclick=()=>productivity.openTheme(config.theme);
$('#compact-mode').onchange=e=>{config.compact_mode=e.target.checked;applyLayout();save();};
const splitGrip=el('div','resize-grip split-grip');splitGrip.hidden=true;panelContainer.append(splitGrip);
const sidebarGrip=el('div','resize-grip sidebar-grip');$('.sidebar').append(sidebarGrip);
function grip(node,kind){node.tabIndex=0;node.setAttribute('role','separator');node.setAttribute('aria-orientation','vertical');node.setAttribute('aria-label',kind==='sidebar'?'Redimensionner la liste des connexions':'Redimensionner les terminaux');
  const change=e=>{if(kind==='sidebar'){const rect=$('.sidebar').getBoundingClientRect();config.sidebar_width=Math.max(180,Math.min(520,Math.round(e.clientX-rect.left)));}else{const rect=panelContainer.getBoundingClientRect();config.split_ratio=Math.max(20,Math.min(80,Math.round((e.clientX-rect.left)/rect.width*100)));}applyLayout();};
  node.onpointerdown=e=>{if(e.button!==0)return;e.preventDefault();node.setPointerCapture(e.pointerId);document.body.classList.add('resizing');};
  node.onpointermove=e=>{if(node.hasPointerCapture(e.pointerId))change(e);};
  node.onlostpointercapture=()=>{document.body.classList.remove('resizing');save();};
  node.onkeydown=e=>{if(!['ArrowLeft','ArrowRight'].includes(e.key))return;e.preventDefault();const step=e.key==='ArrowRight'?1:-1;if(kind==='sidebar')config.sidebar_width=Math.max(180,Math.min(520,config.sidebar_width+step*12));else config.split_ratio=Math.max(20,Math.min(80,config.split_ratio+step*2));applyLayout();save();};
}
grip(sidebarGrip,'sidebar');grip(splitGrip,'split');window.addEventListener('resize',applyLayout);
$('#vault-idle').onchange=e=>{config.vault_idle_minutes=Number(e.target.value);save();};
async function loadRemember(){
  const checkbox=$('#vault-remember-system'),hint=$('#vault-remember-status');
  checkbox.disabled=true;if(!isDesktop)return;
  try{const r=await invoke('vault_status');checkbox.checked=!!r.remembered;checkbox.disabled=!r.keyring_available&&!r.remembered;
    hint.textContent=r.keyring_available?'Le trousseau système doit être déverrouillé. Le mot de passe maître reste nécessaire si le trousseau est indisponible.':'Trousseau indisponible : vérifiez le gestionnaire d’identifiants du système.';
  }catch(e){hint.textContent=String(e);}
}
$('#vault-remember-system').onchange=async e=>{
  const checkbox=e.target,enabled=checkbox.checked;checkbox.disabled=true;
  try{if(enabled&&!await vaultUI.ensureUnlocked())throw Error('Déverrouillage annulé.');await invoke('vault_remember',{enabled});notify(enabled?'Déverrouillage au démarrage activé.':'Déverrouillage automatique désactivé.');}
  catch(e){notify(String(e),true);}finally{await loadRemember();}
};
let cloudBusy=false,syncBusy=false,cloudLoginRunning=false,cloudLoginGeneration=0;
let autoSyncNext=0,autoSyncConflict=false,autoSyncChecking=false,autoSyncDeferred=false,autoSyncScope='',autoSyncMessage='',autoSyncLabel='En attente';
function cloudInput(){
  const url=$('#cloud-url').value.trim().replace(/\/+$/,'');
  const username=$('#cloud-user').value.trim();
  if(!url.startsWith('https://')||!url.includes('/remote.php/dav/files/')||!username)throw Error('Autorisez d’abord Nextcloud avec le bouton SSO, ou configurez une véritable URL WebDAV dans les options avancées.');
  return {url,username};
}
function cloudStatus(text,error=false){const e=$('#cloud-result');e.textContent=text;e.classList.toggle('form-error',error);}
function loadCloudSettings(){
  $('#cloud-mode').value=config.cloud_mode||'nextcloud';$('#cloud-folder').value=config.cloud_folder||'';$('#cloud-url').value=config.cloud_url||'';$('#cloud-user').value=config.cloud_username||'';
  $('#cloud-sync-interval').value=String(config.cloud_sync_minutes||0);renderAutoSyncStatus();
  $('#cloud-quantum-required').checked=!!config.cloud_quantum_required;$('#cloud-auto').checked=!!config.cloud_auto_backup;$('#cloud-keep').value=String(config.cloud_keep_versions??0);
  $('#cloud-server').value=config.cloud_login_url||(config.cloud_url||'').split('/remote.php/dav/')[0];
  const connected=$('#cloud-connected');connected.hidden=!(config.cloud_url||'').includes('/remote.php/dav/files/');connected.textContent=connected.hidden?'':'Destination configurée : '+config.cloud_url+' · '+config.cloud_username;renderCloudMode();
}
function renderCloudMode(){
  const folder=$('#cloud-mode').value==='folder';$('#cloud-folder-fields').hidden=!folder;$('#cloud-nextcloud-fields').hidden=folder;$('#cloud-sync-panel').hidden=folder;$('#cloud-restore-pick').hidden=!folder;
  $('#cloud-versions-label').hidden=true;$('#cloud-versions').replaceChildren();
  $('#cloud-restore-name').placeholder=folder?'/chemin/sauvegarde.osb':'origamishell-… .osb';
}
$('#cloud-quantum-required').onchange=()=>{config.cloud_quantum_required=$('#cloud-quantum-required').checked;save();};
$('#cloud-mode').onchange=()=>{config.cloud_mode=$('#cloud-mode').value;$('#cloud-restore-name').value='';$('#cloud-apply-restore').hidden=true;renderCloudMode();renderAutoSyncStatus();save();};
$('#cloud-folder').onchange=()=>{config.cloud_folder=$('#cloud-folder').value.trim();save();};
$('#cloud-folder-pick').onclick=async()=>{try{const path=await pickFile({directory:true,multiple:false,title:'Dossier de sauvegarde'});if(path){$('#cloud-folder').value=path;config.cloud_folder=path;save();}}catch(e){cloudStatus(String(e),true);}};
$('#cloud-restore-pick').onclick=async()=>{try{const path=await pickFile({directory:false,multiple:false,filters:[{name:'Sauvegarde OrigamiShell',extensions:['osb']}]});if(path)$('#cloud-restore-name').value=path;}catch(e){cloudStatus(String(e),true);}};
async function persistCloud(){save();await configSaving;if($('#save-state').textContent==='Erreur de sauvegarde')throw Error('Impossible d’enregistrer les préférences cloud.');}
async function cloudOperation(fn){
  if(cloudBusy)return;if(autoSyncChecking){cloudStatus('Synchronisation automatique en cours. Réessayez après sa fin.');return;}if(!isDesktop){cloudStatus('La sauvegarde nécessite OrigamiShell desktop.',true);return;}
  cloudBusy=true;const ids=['cloud-sync','cloud-sync-schedule','cloud-sync-interval','cloud-backup','cloud-restore','cloud-forget','cloud-apply-restore','cloud-sso','cloud-mode','cloud-folder-pick','cloud-restore-pick','cloud-list-versions','cloud-auto','cloud-keep','cloud-quantum-required'];for(const id of ids)$('#'+id).disabled=true;
  try{await fn();}catch(e){cloudStatus(String(e),true);notify(String(e),true);}
  finally{cloudBusy=false;for(const id of ids)$('#'+id).disabled=false;$('#cloud-password').value='';$('#cloud-restore-master').value='';$('#cloud-sync-phrase').value='';refreshBackupStatus();}
}
$('#cloud-auto').onchange=()=>{
  config.cloud_auto_backup=$('#cloud-auto').checked;save();
  if(config.cloud_auto_backup)cloudStatus('Sauvegarde automatique activée. Configurez la destination et déverrouillez le coffre.');
  refreshBackupStatus();
};
$('#cloud-keep').onchange=()=>{
  const number=Number($('#cloud-keep').value),old=config.cloud_keep_versions??0;
  if(!Number.isInteger(number)||number<0||number>500){$('#cloud-keep').value=String(old);cloudStatus('Indiquez un nombre entier de 0 à 500.',true);return;}
  if(number>0&&number!==old&&!confirm('Conserver au maximum '+number+' version(s) dans le dossier sélectionné ? Les anciennes archives OrigamiShell seront supprimées après une prochaine sauvegarde réussie.')){$('#cloud-keep').value=String(old);return;}
  config.cloud_keep_versions=number;save();cloudStatus(number===0?'Conservation illimitée.':'Conservation des '+number+' versions les plus récentes activée.');
};
async function refreshBackupStatus(){
  if(!isDesktop||!$('#settings-dialog').open)return;
  try{
    const status=await invoke('cloud_backup_status');
    $('#cloud-auto-status').textContent=status.message||'';
    $('#cloud-auto-status').classList.toggle('form-error',status.state==='error');
    $('#cloud-last-backup').textContent=status.last_time?'Dernière sauvegarde : '+new Date(status.last_time*1000).toLocaleString('fr-FR')+' · '+status.last_filename+(status.warning?' · Attention : '+status.warning:status.removed?' · '+status.removed+' ancienne(s) version(s) supprimée(s)':''):'Aucune sauvegarde enregistrée sur ce poste.';
  }catch(e){$('#cloud-auto-status').textContent=String(e);}
}
setInterval(refreshBackupStatus,3000);
function rotationMessage(r){
  return r.retention_warning?'\nSauvegarde créée, rotation à vérifier : '+r.retention_warning:r.removed?'\n'+r.removed+' ancienne(s) version(s) supprimée(s).':'';
}
function selectCloudVersion(){
  const name=$('#cloud-versions').value;if(!name)return;
  $('#cloud-restore-name').value=$('#cloud-mode').value==='folder'?$('#cloud-folder').value.trim().replace(/\/+$/,'')+'/'+name:name;
  $('#cloud-apply-restore').hidden=true;
}
$('#cloud-versions').onchange=selectCloudVersion;
$('#cloud-list-versions').onclick=()=>cloudOperation(async()=>{
  let password=$('#cloud-password').value;$('#cloud-password').value='';
  if($('#cloud-mode').value==='folder'){
    config.cloud_folder=$('#cloud-folder').value.trim();config.cloud_mode='folder';await persistCloud();
  }else{
    const target=cloudInput();
    if(config.cloud_url!==target.url||config.cloud_username!==target.username)config.cloud_login_url="";
    config.cloud_url=target.url;config.cloud_username=target.username;config.cloud_mode='nextcloud';await persistCloud();
    if(!password&&!await vaultUI.ensureUnlocked())throw Error('Déverrouillage annulé.');
  }
  try{
    const versions=await invoke('cloud_list_versions',{password});
    const select=$('#cloud-versions');select.replaceChildren(new Option('Choisissez une version…',''));
    for(const version of versions)select.add(new Option(new Date(version.timestamp*1000).toLocaleString('fr-FR')+' — '+version.filename,version.filename));
    $('#cloud-versions-label').hidden=false;
    cloudStatus(versions.length?versions.length+' sauvegarde(s) trouvée(s).':'Aucune sauvegarde trouvée dans la destination.');
    if(versions.length){select.value=versions[0].filename;selectCloudVersion();}
  }finally{password='';}
});
async function cancelCloudLogin(){
  cloudLoginGeneration++;cloudLoginRunning=false;$('#cloud-sso-cancel').hidden=true;cloudStatus('Autorisation annulée.');
  try{await invoke('cloud_login_cancel');}catch(e){cloudStatus(String(e),true);}
}
$('#cloud-sso-cancel').onclick=cancelCloudLogin;
$('#cloud-sso').onclick=()=>cloudOperation(async()=>{
  if(config.cloud_quantum_required)throw Error('SSO navigateur non vérifiable en mode obligatoire. Autorisez Nextcloud d’abord, puis activez ce mode.');
  const base=$('#cloud-server').value.trim();if(!base.startsWith('https://'))throw Error('Indiquez une adresse HTTPS Nextcloud.');
  if(!await vaultUI.ensureUnlocked())throw Error('Déverrouillage annulé.');
  const generation=++cloudLoginGeneration;cloudLoginRunning=true;$('#cloud-sso-cancel').hidden=false;
  try{
    await invoke('cloud_login_start',{base});cloudStatus('Autorisez OrigamiShell dans votre navigateur. En attente de votre accord…');
    while(generation===cloudLoginGeneration){
      await new Promise(resolve=>setTimeout(resolve,3000));if(generation!==cloudLoginGeneration)return;
      const r=await invoke('cloud_login_poll');if(generation!==cloudLoginGeneration)return;
      if(r.pending)continue;
      const loginUrl=new URL(base);loginUrl.search='';loginUrl.hash='';
      config.cloud_mode='nextcloud';config.cloud_url=r.url;config.cloud_username=r.username;config.cloud_login_url=loginUrl.href.replace(/\/$/,'');loadCloudSettings();await persistCloud();
      cloudStatus('OrigamiShell autorisé. Le dossier sélectionné est prêt à recevoir les sauvegardes.');notify('Connexion Nextcloud autorisée.');return;
    }
  }finally{cloudLoginRunning=false;$('#cloud-sso-cancel').hidden=true;}
});
$('#cloud-backup').onclick=()=>cloudOperation(async()=>{
  if(!await vaultUI.ensureUnlocked())throw Error('Déverrouillage du coffre annulé.');
  config.cloud_mode=$('#cloud-mode').value;
  if(config.cloud_mode==='folder'){
    const folder=$('#cloud-folder').value.trim();if(!folder.startsWith('/'))throw Error('Choisissez un dossier absolu existant.');
    config.cloud_folder=folder;await persistCloud();cloudStatus('Écriture de la sauvegarde chiffrée…');
    const r=await invoke('cloud_backup_folder',{folder});$('#cloud-restore-name').value=folder.replace(/\/+$/,'')+'/'+r.filename;
    cloudStatus('Sauvegarde chiffrée enregistrée :\n'+r.filename+'\nVotre client cloud la synchronisera.'+rotationMessage(r));notify('Sauvegarde terminée.');return;
  }
  const target=cloudInput(),remember=$('#cloud-remember').checked;
  if(config.cloud_url!==target.url||config.cloud_username!==target.username)config.cloud_login_url="";
  config.cloud_url=target.url;config.cloud_username=target.username;await persistCloud();
  cloudStatus('Chiffrement et envoi en cours…');
  let password=$('#cloud-password').value;$('#cloud-password').value='';
  try{const r=await invoke('cloud_backup',{...target,password,remember});$('#cloud-restore-name').value=r.filename;cloudStatus('Sauvegarde chiffrée enregistrée sur Nextcloud :\n'+r.filename+rotationMessage(r));notify('Sauvegarde Nextcloud terminée.');}finally{password='';}
});
function renderAutoSyncStatus(message=autoSyncMessage,label=autoSyncLabel){
  autoSyncMessage=message;autoSyncLabel=label;
  const enabled=!!config.cloud_sync_minutes&&config.cloud_mode==='nextcloud';
  const detail=enabled?(message||'Automatisation activée · attente du coffre déverrouillé.'):'Synchronisation automatique désactivée.';
  $('#cloud-sync-status').textContent=detail;
  const indicator=$('#cloud-sync-indicator');indicator.hidden=!enabled;indicator.textContent='Cloud : '+label;indicator.title=detail;
}
async function reloadSyncedConfig(){
  // If the committed remote state cannot be reloaded, never allow the old
  // frontend config to be saved over it. Restart is needed in that case.
  configReady=false;
  try{config={...defaultConfig(),...await invoke('load_config')};}
  catch(e){$('#save-state').textContent='Configuration indisponible';notify('Données reçues, mais rechargement impossible : redémarrez OrigamiShell avant toute modification.',true);throw e;}
  registerCustomThemes(config.custom_themes);configReady=true;applyTheme();renderSidebar();renderRail();showPanels();loadCloudSettings();loadRemember();
}
$('#cloud-sync-schedule').onclick=()=>cloudOperation(async()=>{
  const minutes=Number($('#cloud-sync-interval').value);
  if(![0,5,15,30,60].includes(minutes))throw Error('Intervalle invalide.');
  if(minutes!==0){
    const target=cloudInput();let phrase=$('#cloud-sync-phrase').value;$('#cloud-sync-phrase').value='';
    if(phrase.length<12)throw Error('Saisissez la même phrase de synchronisation (12 caractères minimum).');
    if(!await vaultUI.ensureUnlocked())throw Error('Déverrouillage annulé.');
    config.cloud_mode='nextcloud';config.cloud_url=target.url;config.cloud_username=target.username;await persistCloud();
    try{await invoke('cloud_sync_remember',{phrase});}finally{phrase='';}
  }
  config.cloud_sync_minutes=minutes;await persistCloud();
  autoSyncConflict=false;autoSyncDeferred=false;autoSyncScope=syncDestination(config);autoSyncNext=Date.now();renderAutoSyncStatus(minutes?'Automatisation activée. Premier passage lorsque le coffre est disponible.':'Synchronisation automatique désactivée. La phrase reste chiffrée dans le coffre local.','En attente');
});
const autoSyncDialog=el('dialog','remote-dialog auto-sync-dialog');
autoSyncDialog.append(el('h2','','Synchronisation Nextcloud'),el('p','','Comparaison chiffrée des données · aucune modification concurrente autorisée. Merci de patienter.'));
autoSyncDialog.addEventListener('cancel',e=>e.preventDefault());document.body.append(autoSyncDialog);
function currentSyncJob(){
  return syncJob({enabled:!!config.cloud_sync_minutes&&config.cloud_mode==='nextcloud',conflict:autoSyncConflict,busy:cloudBusy||syncBusy,dialog:!!document.querySelector('dialog[open]'),tabs:tabs.size,deferred:autoSyncDeferred,next:autoSyncNext,now:Date.now()});
}
async function autoSyncTick(){
  if(!isDesktop||!configReady||autoSyncChecking)return;
  const scope=syncDestination(config);
  if(autoSyncScope!==scope){
    autoSyncScope=scope;autoSyncConflict=false;autoSyncDeferred=false;autoSyncNext=0;
    renderAutoSyncStatus('','En attente');
  }
  if(!currentSyncJob())return;
  autoSyncChecking=true;let ownsSync=false;
  try{
    const status=await invoke('vault_status');
    if(scope!==syncDestination(config))return;
    if(!status.unlocked){renderAutoSyncStatus('Synchronisation en pause : coffre verrouillé.','Coffre verrouillé');return;}
    // The second check is essential: a tab/dialog may have opened during
    // vault_status. Only the reserved foreground apply may replace local data.
    const job=currentSyncJob();if(!job)return;
    const allowPull=job==='apply';
    if(allowPull){syncBusy=true;ownsSync=true;autoSyncDialog.showModal();}
    renderAutoSyncStatus(allowPull?'Réception des données après une nouvelle comparaison…':'Comparaison Nextcloud en arrière-plan…','En cours');
    await configSaving;
    if(scope!==syncDestination(config)||!config.cloud_sync_minutes)return;
    if($('#save-state').textContent==='Erreur de sauvegarde')throw Error('Configuration locale non enregistrée.');
    const result=await invoke('cloud_sync_auto',{allowPull});
    if(scope!==syncDestination(config)||!config.cloud_sync_minutes)return;
    autoSyncNext=Date.now()+config.cloud_sync_minutes*60_000;
    if(result.state==='conflict'){
      autoSyncConflict=true;autoSyncDeferred=false;
      renderAutoSyncStatus('Conflit : synchronisation automatique suspendue. Ouvrez Préférences → Sauvegarde cloud pour comparer manuellement.','Conflit');
      notify('Nextcloud : conflit à résoudre manuellement.',true);return;
    }
    autoSyncDeferred=result.state==='deferred';
    if(autoSyncDeferred){
      renderAutoSyncStatus(result.message,'Réception en attente');return;
    }
    if(result.state==='pulled'){
      await reloadSyncedConfig();notify('Nextcloud : données reçues. Le coffre a été verrouillé par sécurité.');
    }
    renderAutoSyncStatus(new Date().toLocaleString('fr-FR')+' · '+result.message,result.state==='pulled'?'Reçu':result.state==='pushed'?'Envoyé':'À jour');
  }catch(e){
    // Back off after an error even if a pull was deferred. The next comparison
    // will rediscover it without trying a failing apply every fifteen seconds.
    autoSyncDeferred=false;
    autoSyncNext=Date.now()+Math.max(1,config.cloud_sync_minutes)*60_000;
    if(scope===syncDestination(config))renderAutoSyncStatus('Synchronisation reportée : '+String(e),'Reporté');
  }
  finally{if(ownsSync){if(autoSyncDialog.open)autoSyncDialog.close();syncBusy=false;}autoSyncChecking=false;}
}
setInterval(autoSyncTick,15000);
$('#cloud-sync').onclick=()=>cloudOperation(async()=>{
  if(tabs.size)throw Error('Fermez tous les onglets avant de synchroniser.');
  const target=cloudInput();let phrase=$('#cloud-sync-phrase').value,password=$('#cloud-password').value;
  $('#cloud-sync-phrase').value='';$('#cloud-password').value='';
  if(phrase.length<12)throw Error('Saisissez la même phrase de synchronisation, au moins 12 caractères.');
  if(!await vaultUI.ensureUnlocked())throw Error('Déverrouillage annulé.');
  config.cloud_mode='nextcloud';config.cloud_url=target.url;config.cloud_username=target.username;await persistCloud();
  $('#cloud-apply-restore').hidden=true;
  cloudStatus('Comparaison chiffrée des données locales et Nextcloud…');syncBusy=true;
  const controls=[...$('#settings-dialog').querySelectorAll('button,input,select,textarea')].map(e=>[e,e.disabled]);
  for(const [e] of controls)e.disabled=true;
  try{
    let result=await invoke('cloud_sync',{password,phrase,resolution:null});
    if(result.state==='conflict'){
      cloudStatus(result.message,true);
      let side=null;
      if(result.remoteEtag&&confirm(result.message+'\n\nConserver la version distante ? Une copie privée de ce poste sera créée.'))side='remote';
      else if(confirm('Conserver la version de ce poste et la publier sur Nextcloud ? La version distante actuelle sera archivée séparément si elle existe.'))side='local';
      if(!side){cloudStatus('Conflit non résolu : aucune donnée remplacée.');return;}
      result=await invoke('cloud_sync',{password,phrase,resolution:{side,localStamp:result.localStamp,remoteEtag:result.remoteEtag}});
    }
    if(result.state==='pulled'){
      await reloadSyncedConfig();
    }
    if(result.state!=='conflict'){autoSyncConflict=false;autoSyncDeferred=false;autoSyncScope=syncDestination(config);autoSyncNext=Date.now()+(config.cloud_sync_minutes||5)*60_000;renderAutoSyncStatus(result.message,result.state==='pulled'?'Reçu':result.state==='pushed'?'Envoyé':'À jour');}
    cloudStatus(result.message+(result.recovery?'\nCopie de récupération : '+result.recovery:''));notify('Synchronisation Nextcloud terminée.');
  }finally{for(const [e,disabled] of controls)e.disabled=disabled;phrase='';password='';syncBusy=false;}
});
$('#cloud-forget').onclick=()=>cloudOperation(async()=>{
  if(!await vaultUI.ensureUnlocked())throw Error('Déverrouillage annulé.');
  await invoke('cloud_forget');cloudStatus('Autorisation locale oubliée. Révoquez aussi l’appareil dans les paramètres de sécurité Nextcloud si nécessaire.');
});
$('#cloud-restore').onclick=()=>cloudOperation(async()=>{
  const filename=$('#cloud-restore-name').value.trim();
  if(!filename||!$('#cloud-restore-master').value)throw Error('Indiquez le fichier .osb et son mot de passe maître.');
  let password=$('#cloud-password').value,master=$('#cloud-restore-master').value;$('#cloud-password').value='';$('#cloud-restore-master').value='';
  try{
    $('#cloud-apply-restore').hidden=true;cloudStatus('Vérification de la sauvegarde…');
    let r;
    if($('#cloud-mode').value==='folder')r=await invoke('cloud_prepare_restore_file',{path:filename,master});
    else{const target=cloudInput();if(!password&&!await vaultUI.ensureUnlocked())throw Error('Saisissez le mot de passe d’application Nextcloud.');await persistCloud();r=await invoke('cloud_prepare_restore',{...target,password,filename,master});}
    cloudStatus('Sauvegarde vérifiée. Fichiers préparés dans :\n'+r.folder+'\nFermez les sessions et éditeurs puis cliquez sur Restaurer maintenant.');$('#cloud-apply-restore').hidden=false;
  }finally{password='';master='';}
});
$('#cloud-apply-restore').onclick=()=>cloudOperation(async()=>{
  if(tabs.size)throw Error('Fermez tous les onglets avant de restaurer.');
  if(!confirm('Remplacer les connexions, préférences et le coffre actuels par la sauvegarde vérifiée ? Une copie privée de l’état précédent sera conservée.'))return;
  await configSaving;
  const previous=await invoke('cloud_apply_restore');
  config={...defaultConfig(),...await invoke('load_config')};registerCustomThemes(config.custom_themes);configReady=true;applyTheme();renderSidebar();renderRail();showPanels();
  $('#vault-idle').value=String(config.vault_idle_minutes??30);loadCloudSettings();loadRemember();
  $('#cloud-apply-restore').hidden=true;cloudStatus('Restauration terminée. Le coffre est verrouillé. Copie précédente :\n'+previous);notify('Configuration restaurée.');
});
async function init(){try{if(isDesktop){config={...defaultConfig(),...await invoke('load_config')};registerCustomThemes(config.custom_themes);$('#save-state').textContent='Enregistré localement';}else{$('#save-state').textContent='Aperçu web';}configReady=true;applyTheme();renderSidebar();}catch(e){$('#save-state').textContent='Configuration indisponible';notify('Chargement impossible : '+e,true);}renderRail();showPanels();}
init();

}
