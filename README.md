<p align="center">
  <img src="src-tauri/icons/icon.png" width="112" alt="Logo OrigamiShell">
</p>
<h1 align="center">OrigamiShell</h1>
<p align="center"><strong>Your infrastructure. Your freedom.</strong></p>
<p align="center">
  Le gestionnaire de connexions et le terminal moderne, libre et local-first<br>
  pour administrer vos serveurs Linux et Windows.
</p>
<p align="center">
  <a href="https://github.com/Maxime3d77/Origamishell/releases"><img alt="Versions" src="https://img.shields.io/github/v/release/Maxime3d77/Origamishell?include_prereleases&style=flat-square&label=release"></a>
  <a href="https://github.com/Maxime3d77/Origamishell/actions"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Maxime3d77/Origamishell/ci.yml?branch=main&style=flat-square&label=build"></a>
  <a href="LICENSE"><img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square"></a>
  <img alt="Linux / Windows" src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-5865f2?style=flat-square">
</p>
<p align="center">
  <a href="https://github.com/Maxime3d77/Origamishell/releases"><strong>Télécharger OrigamiShell</strong></a> ·
  <a href="#installation">Installation</a> ·
  <a href="#fonctionnalités">Fonctionnalités</a> ·
  <a href="#sécurité">Sécurité</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

---

OrigamiShell réunit vos connexions SSH, transferts SFTP, bureaux distants et outils d'administration dans une interface unique. Il s'adresse aux administrateurs système, équipes d'exploitation, DevOps et utilisateurs qui souhaitent garder la maîtrise de leur infrastructure et de leurs données.

**Libre, sans abonnement, sans compte obligatoire et sans télémétrie.** Vos connexions et votre coffre restent sur votre poste ; vous pouvez choisir votre propre Nextcloud pour partager vos données entre appareils.

> **Statut : alpha.** Les téléchargements sont des préversions x86_64. Utilisez des comptes et serveurs de recette. Les nouvelles fonctionnalités de la branche en cours peuvent ne pas être encore présentes dans la dernière release. Les installateurs Windows ne sont pas signés ; aucun audit de sécurité indépendant n'a été réalisé.

## Aperçu

![Explorateur SFTP à deux panneaux — environnement de démonstration](docs/images/sftp-preview.png)

## Fonctionnalités

| Espace de travail | Administration |
| --- | --- |
| Terminal SSH et local, onglets réorganisables | SFTP graphique à deux panneaux et console interactive |
| Écran partagé, duplication de connexion, tmux | Transferts récursifs avec progression et annulation |
| Dossiers, favoris, recherches, workspaces | Éditeur de configuration avec coloration syntaxique |
| Palette de commandes Ctrl+K, thèmes personnalisables | Snippets, commandes multiserveurs, supervision CPU/RAM/disque |
| RDP en fenêtre ou dans un onglet (selon plateforme) | Authentification par mot de passe, clé, agent ; MFA Windows native depuis 0.7.7 |
| Administration HTTPS en onglet (expérimental) ou fenêtre dédiée | Profils web, favoris, workspaces, navigateur système en secours |

### Nouveautés de la branche 0.8.0-alpha

- **Synchronisation Nextcloud bidirectionnelle à la demande :** connexions, workspaces, snippets, thèmes personnalisés et comptes du coffre. Phrase de synchronisation distincte, chiffrement avant envoi, contrôle des versions WebDAV par ETag, choix explicite en cas de conflit. Les autorisations Nextcloud et chemins propres à chaque appareil ne sont pas partagés.
- **Reprise SFTP :** sélectionnez les fichiers ou dossiers source et activez « Reprendre fichiers et dossiers partiels ». Envoi et téléchargement récursifs : inventaire et comparaison de tous les préfixes existants avant la première écriture de chaque élément sélectionné ; fichiers complets identiques conservés, partiels complétés sans troncature (contrôle SHA-256), absents créés exclusivement et relus. Un type incompatible, lien, préfixe divergent, fichier trop grand ou élément supplémentaire dans un dossier bloque sa reprise. Aucun élément supprimé ou écrasé. Les octets affichés incluent ceux déjà présents et vérifiés ; le dépôt natif depuis le bureau reste un transfert sans reprise. Ne modifiez pas les arborescences pendant le transfert : SFTP ne fournit pas de verrouillage transactionnel contre les modifications concurrentes.
- **VNC :** profils, connexion, onglet de contrôle, reconnexion et fermeture via TigerVNC en fenêtre séparée. VNC distant requiert un serveur TLS avec certificat ; VncAuth classique est limité aux adresses de bouclage (par exemple derrière un tunnel SSH). Saisie dans le viewer, pas d'injection du coffre ni de rendu VNC intégré à l'onglet.

Ces nouveautés doivent passer la recette CI et les essais sur des serveurs réels avant un usage professionnel.

### Nouveautés 0.8.2-alpha

- **Synchronisation Nextcloud planifiée** : 5, 15, 30 ou 60 minutes. Phrase stockée dans le coffre chiffré local, sans prolonger son délai de verrouillage. Le poste et le coffre doivent être ouverts. Comparaison et envoi en arrière-plan sans fermer les sessions ; réception différée jusqu’à la fermeture des sessions, transferts, dialogues et éditeurs. Conflits : pause et choix manuel, jamais d’écrasement automatique.
- **Glisser-déposer natif** : fichiers et dossiers depuis l'explorateur Windows/Linux vers le panneau distant SFTP ou le terminal SSH. Vérification du chemin et du droit d'écriture sur le canal authentifié avant le transfert, progression et annulation. Aucun écrasement ni suivi de liens symboliques.
- **VNC** : options par profil pour presse-papiers texte, lecture seule et plein écran, toujours via TigerVNC et sa validation du certificat. L'affichage dans un onglet et l'intégration complète du client Windows restent à réaliser.

### Nouveautés 0.8.3-alpha

- **VNC intégré dans un onglet** : rattachement au bureau TigerVNC sous Windows et Linux X11/XWayland, redimensionnement avec l’onglet, masquage lors des changements d’onglet et des dialogues. Les invites de certificat et d’authentification restent natives. Fenêtre séparée disponible en secours.
- **SCP historique indépendant de SFTP** : transfert de fichiers individuels dans les deux sens via un canal SSH exec sans PTY. Progression, annulation et refus d’écrasement. Le serveur requiert OpenSSH scp et un shell POSIX ; l’envoi utilise mktemp, stat et ln -T (GNU coreutils), avec publication atomique sans écrasement.

### Fonctionnalités actuelles de la branche 0.8.x

- SCP récursif bidirectionnel, explorateur à deux panneaux, file de transferts et glisser-déposer entre panneaux ; reprise SFTP explicite et vérifiée des fichiers et dossiers partiels (pas de reprise SCP).
- TigerVNC et OpenSSH privés inclus dans l'installateur Windows ; validation de présence, installation, mise à niveau, réparation et désinstallation en CI.
- RDP : récupération du focus clavier FreeRDP sous Linux X11/XWayland, affichage de la fenêtre native Windows et mode séparé de secours.
- 0.8.11-alpha : dépôt natif depuis l'explorateur vers la file SCP et isolation de la navigation et des sélections par connexion SSH. La recette graphique sur Linux et Windows reste nécessaire.

### Administration HTTPS (0.8.15-alpha)

Dans **Nouvelle connexion**, choisissez **HTTPS · Administration web**. Indiquez un nom, un DNS ou une adresse IP (sans schéma ni port), le port HTTPS (443 par défaut, par exemple 8006 pour Proxmox) et éventuellement un chemin absolu comme `/login` sans paramètres. Enregistrez puis connectez. Les profils se rangent dans les dossiers, favoris et workspaces comme les autres connexions.

Par défaut l’onglet ouvre une fenêtre native dédiée (WebView2 sous Windows, WebKitGTK sous Linux). Activez **Afficher dans l’onglet (expérimental)** dans le profil pour ouvrir une vue native enfant directement dans OrigamiShell. Elle suit la taille du panneau et se masque lors des changements d’onglet, menus et dialogues. L’origine configurée et les commandes restent dans la barre locale. Le bouton **Fenêtre séparée** relance en mode dédié pour cette tentative uniquement, sans changer le profil. Le mode privé est demandé dans les deux cas. Les anciennes configurations conservent le mode séparé. Le bouton **Navigateur système** est une alternative explicite ; OrigamiShell ne contrôle pas cette fenêtre externe. Les identifiants sont saisis directement dans la page par défaut ; un compte de type mot de passe du coffre peut être associé au profil (voir ci-dessous). La navigation principale reste dans la même origine HTTPS ; les redirections vers un autre hôte, les fenêtres pop-up, téléchargements et demandes de permissions sont refusés par les gestionnaires natifs. Les capacités sont attribuées aux labels des webviews locales (pas au label de la fenêtre parente), et les commandes personnalisées filtrent la webview appelante, même dans une fenêtre partagée. Les dépôts de fichiers gérés par OrigamiShell restent réservés à la vue locale. Ce n’est pas un navigateur complet ni une isolation de processus garantie.

La vérification TLS native reste le défaut recommandé. Installez de préférence votre autorité de confiance. Pour un équipement auto-signé ou autrement non reconnu :

1. Ouvrez le profil en HTTPS ; en cas de refus, revenez à son onglet OrigamiShell et utilisez **Copier SHA-256** pour relever l’empreinte du certificat présenté.
2. Comparez cette empreinte à celle obtenue par une source indépendante de confiance (console locale de l’équipement, certificat exporté depuis une session déjà authentifiée, inventaire de certificats). La première connexion non reconnue ne prouve pas l’identité de l’équipement.
3. Dans **Modifier le profil**, renseignez **Exception de certificat (SHA-256, facultatif)**, confirmez et reconnectez. Les formats hexadécimal et séparé par deux-points sont acceptés. Videz le champ et reconnectez pour revenir au mode strict. Lors d’un renouvellement d’un certificat non reconnu, vérifiez et enregistrez la nouvelle empreinte.

La dérogation ne s’applique qu’aux erreurs TLS natives dont l’URI appartient à l’origine configurée et dont le certificat feuille (DER) correspond exactement à l’empreinte sauvegardée. Une empreinte différente est bloquée si la validation native échoue. Il ne s’agit pas d’un épinglage universel : un certificat approuvé par le moteur reste accepté selon les règles PKI normales. Les moteurs mémorisent la dérogation pour ce certificat et cet **hôte** dans la session privée (pas une restriction réseau par port pour toutes les sous-ressources) ; chaque navigation principale reste limitée à l’origine HTTPS, port compris. Linux utilise un contexte WebKitGTK éphémère ; Windows un répertoire WebView2 temporaire unique et un profil InPrivate. La suppression de fichiers temporaires Windows est au mieux lors de la libération du moteur. Si le gestionnaire natif ne peut pas être installé avant la connexion, la vue ne s’ouvre pas. Aucun magasin de confiance global n’est modifié. Une dérogation ne s’applique pas au navigateur système.

Les anciens équipements, SSO inter-origines et consoles nécessitant des fenêtres supplémentaires peuvent requérir le navigateur système. L’exigence post-quantique stricte bloque l’ouverture (y compris le repli), car l’échange TLS du navigateur n’est pas vérifiable par OrigamiShell. Le mode intégré utilise l’API multiwebview expérimentale et, comme la dérogation TLS, nécessite une recette graphique Windows/Linux. Mettez tous les clients à jour avant la synchronisation Nextcloud des profils comportant cette option.

**Authentification depuis le coffre (expérimental).** Dans le profil HTTPS, choisissez un compte de type **Mot de passe**, vérifiez son utilisateur et confirmez son association à l'adresse HTTPS du serveur. Sans compte, la saisie manuelle reste le défaut. Une fois la page chargée, **Remplir depuis le coffre** déverrouille le coffre si nécessaire, renseigne le formulaire compatible, puis laisse l'utilisateur valider. L'option **Connexion automatique à l’ouverture** effectue au plus une tentative par ouverture, si le coffre est déjà déverrouillé ; une soumission automatique est demandée uniquement pour un formulaire POST de même origine sans cible ou bouton de soumission dérogatoire, ni champ OTP détecté. La demande de soumission ne constitue pas une confirmation de connexion réussie. Les champs non standard, pages AJAX ou MFA peuvent nécessiter une action manuelle ; les formulaires GET, destinations externes, champs ambigus, de changement de mot de passe ou déjà renseignés sont refusés. Aucun retry automatique. Pour un équipement non reconnu, vérifiez d'abord le certificat et son empreinte.

La commande native prend uniquement l'identifiant de la vue et le mode de remplissage : elle retrouve le profil enregistré, son compte et le contexte TLS côté Rust. Changer la destination, le compte, l'utilisateur, l'empreinte, le chemin initial ou le mode automatique demande une nouvelle confirmation et une reconnexion. La page distante ne peut pas appeler la commande ; aucune valeur du coffre n'est renvoyée à la vue locale ni au navigateur système. L'évaluation ne s'effectue que dans le document principal de l'origine HTTPS attendue après chargement, et après vérification native de la confiance TLS ; après erreur TLS refusée, le remplissage est interdit pour cette ouverture. Le mot de passe est naturellement accessible au site authentifié et à son moteur de rendu au moment du remplissage : ne l'activez que pour des équipements de confiance. La mémoire interne du navigateur n'est pas contrôlable par le coffre. Verrouiller le coffre empêche les nouveaux remplissages, mais ne termine pas une session web déjà authentifiée.

Le mécanisme de formulaire est générique, pas un adaptateur testé pour chaque firmware iDRAC/iLO/IPMI/Proxmox/TrueNAS. La compatibilité des consoles, des formulaires constructeur et la recette graphique restent à vérifier sur matériel réel.

## Installation

Aucun compilateur requis pour utiliser les paquets de release. Vérifiez la provenance et les sommes SHA-256 avant lancement.

| Plateforme | Format | Prérequis |
| --- | --- | --- |
| Debian, Ubuntu, Mint x86_64 | **DEB** | APT résout les dépendances |
| Linux x86_64 (Debian, Ubuntu, Mint, Arch, Fedora) | **AppImage** | Installateur utilisateur et dépendances système |
| Windows 10 / 11 x64 | **Setup EXE** | WebView2 et OpenSSH inclus ; RDP via Windows |
| macOS / ARM64 | — | Non distribués actuellement |

### Linux — installer automatiquement la dernière version

L'outil sélectionne la release publiée la plus récente compatible, **y compris les alphas**, puis vérifie les sommes des fichiers téléchargés. Le raccourci de menu et les dépendances sont gérés par le paquet ou l'installateur.

Debian / Ubuntu / Mint :

```bash
wget https://raw.githubusercontent.com/Maxime3d77/Origamishell/main/scripts/install-latest.sh
bash install-latest.sh --deb
```

Autres distributions Linux :

```bash
wget https://raw.githubusercontent.com/Maxime3d77/Origamishell/main/scripts/install-latest.sh
bash install-latest.sh --appimage
```

Lisez le [script d'installation](scripts/install-latest.sh) avant l'exécution. Il requiert `wget`, `python3` et les utilitaires usuels. Ne lancez pas l'installateur AppImage avec sudo ; il demandera une élévation uniquement pour les dépendances. Les alphas ne sont pas renvoyées par l'URL GitHub `releases/latest/download` ; le script interroge donc l'API Releases.

<details>
<summary>Installation manuelle depuis une release</summary>

Téléchargez le fichier DEB ou AppImage, `SHA256SUMS.txt` et, pour l'AppImage, `install-origamishell-linux.sh` et `origamishell.png` dans un même dossier depuis [Releases](https://github.com/Maxime3d77/Origamishell/releases). Vérifiez chaque fichier téléchargé dans le manifeste :

```bash
sha256sum --check --ignore-missing SHA256SUMS.txt
```

Puis installez en adaptant le nom exact du fichier à la version choisie :

```bash
sudo apt install ./OrigamiShell_0.7.7_amd64.deb
# OU
bash install-origamishell-linux.sh ./OrigamiShell_0.7.7_amd64.AppImage SHA256SUMS.txt
```

</details>

### Windows — installation en deux clics

1. Ouvrez [la page des releases](https://github.com/Maxime3d77/Origamishell/releases) et téléchargez `OrigamiShell_<version>_x64-setup.exe` ainsi que `SHA256SUMS.txt`.
2. Comparez le SHA-256 puis ouvrez le setup. L'installation standard est réalisée dans votre compte, sans Cygwin, sans ajout au PATH ou installation d'un serveur SSH.

<details>
<summary>PowerShell : télécharger et vérifier automatiquement la dernière release</summary>

```powershell
$repo = 'Maxime3d77/Origamishell'
$r = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=30" |
  Where-Object { -not $_.draft -and $_.published_at -and $_.tag_name -match '^v\d+\.\d+\.\d+(-alpha)?$' -and @($_.assets | Where-Object { $_.name -like '*_x64-setup.exe' }).Count -eq 1 -and @($_.assets | Where-Object { $_.name -eq 'SHA256SUMS.txt' }).Count -eq 1 } |
  Sort-Object { [version]($_.tag_name -replace '^v','' -replace '-alpha$','') } -Descending |
  Select-Object -First 1
if (-not $r) { throw 'Aucune release compatible' }
$version = $r.tag_name -replace '^v','' -replace '-alpha$',''
$name = "OrigamiShell_${version}_x64-setup.exe"
$asset = @($r.assets | Where-Object { $_.name -eq $name })
if ($asset.Count -ne 1) { throw 'Installateur introuvable' }
$base = "https://github.com/$repo/releases/download/$($r.tag_name)"
Invoke-WebRequest "$base/$name" -OutFile $name
Invoke-WebRequest "$base/SHA256SUMS.txt" -OutFile SHA256SUMS.txt
$line = @(Get-Content SHA256SUMS.txt | Where-Object { $_ -match ('^[a-fA-F0-9]{64}  '+[regex]::Escape($name)+'$') })
if ($line.Count -ne 1 -or (Get-FileHash $name -Algorithm SHA256).Hash -ne $line[0].Split(' ')[0]) {
  throw 'SHA-256 incorrect ou absent : ne lancez pas le fichier'
}
Start-Process -FilePath (Resolve-Path $name).Path
```

</details>

Le setup Windows inclut WebView2 hors ligne, le client OpenSSH privé et le viewer TigerVNC privé (sans serveur VNC). Aucun installateur TigerVNC séparé n'est requis pour les paquets actuels. Linux installe TigerVNC avec les dépendances. Les composants et leurs chemins sont détectés dans les Préférences.

### Mettre à jour

Dans l'application : **Préférences → Mises à jour**. La nouvelle version est téléchargée et sa somme contrôlée avant installation. Fermez les sessions ouvertes. Consultez [Releases](https://github.com/Maxime3d77/Origamishell/releases) pour les nouveautés et les paquets signés lorsqu'ils seront disponibles.

## Premiers pas

1. Créez une connexion : nom, adresse, port et protocole (SSH, RDP ou VNC).
2. Créez un coffre local avec un mot de passe maître fort. Associez les comptes SSH ou RDP compatibles à vos profils ; comparez toujours les empreintes des serveurs.
3. Organisez votre infrastructure en dossiers et workspaces. Utilisez Ctrl+K pour retrouver rapidement serveurs et outils.
4. Dans **Préférences → Sauvegarde cloud**, autorisez votre Nextcloud via le navigateur (SSO / MFA) ou configurez WebDAV. Les sauvegardes chiffrées sont versionnées et peuvent être automatiques.
5. Pour synchroniser deux postes (0.8.0), choisissez le **même dossier Nextcloud**, déverrouillez le coffre local de chaque appareil, fermez les sessions et indiquez la même phrase de synchronisation forte. Cliquez sur **Synchroniser maintenant** sur le premier puis le second poste. En cas de conflit, l'application ne choisit pas seule : sélectionnez la version à retenir ou annulez. Un poste qui reçoit une version conserve une copie privée préalable ; une version distante écartée est archivée sous un nom distinct. Le fichier actif de synchronisation est distinct des archives de sauvegarde. N'utilisez pas plusieurs instances simultanées sur le même poste.

## Synchronisation Nextcloud automatique

1. Autorisez Nextcloud via SSO ou enregistrez le mot de passe d'application sur chaque poste (case de mémorisation).
2. Effectuez une première synchronisation manuelle avec la même phrase de synchronisation forte sur chaque poste ; vérifiez ou résolvez tout conflit.
3. Dans **Préférences → Sauvegarde cloud**, saisissez de nouveau la phrase, sélectionnez un intervalle (5/15/30/60 minutes) puis cliquez sur **Appliquer l'intervalle**.
4. Le statut dans la barre inférieure et les préférences indique le dernier passage, l’attente du coffre, une réception différée ou un conflit. Après réception d'un état distant, le coffre est verrouillé et une copie de récupération est conservée. Déverrouillez-le pour reprendre.
5. Pour arrêter, choisissez **Désactivé** et appliquez. La phrase reste chiffrée dans le coffre du poste. Elle n'est ni transmise en clair ni incluse dans l'état portable synchronisé.

La planification fonctionne tant que l’application est ouverte et le coffre déverrouillé : les comparaisons et envois n’interrompent pas les sessions en cours. Les dialogues ouverts retardent le départ d’un passage ; si une version distante doit être reçue, elle est différée puis recomparée dès que les sessions, dialogues, transferts et éditeurs sont fermés. Une modification locale survenue pendant un envoi est conservée pour le passage suivant : c’est la révision effectivement envoyée qui est mémorisée. Les opérations cloud manuelles attendent la fin d’un passage en cours. Elle ne remplace pas les sauvegardes versionnées. Mettez tous les postes à jour avant d'utiliser les nouvelles options VNC synchronisées.

## Déposer des fichiers directement dans SSH/SFTP

- Ouvrez une session SSH et glissez un fichier ou un dossier depuis votre explorateur vers le panneau distant SFTP, ou directement sur le terminal.
- Le terminal utilise le répertoire absolu annoncé par OSC 7 par un shell compatible. Dans Bash, le bouton **Activer le suivi du dossier courant (Bash)** fournit un hook à exécuter volontairement à l'invite ; il ne modifie aucun fichier d'initialisation. Si aucun chemin fiable n'est annoncé, indiquez celui obtenu avec `pwd`.
- Vérifiez l'hôte et le répertoire de destination dans la confirmation. Le compte du canal de transfert est celui de la connexion SSH d'origine, pas celui d'un `sudo`, `su` ou SSH imbriqué.
- OrigamiShell teste la création/suppression d'un fichier vide temporaire `.origamishell-write-test-…` avant un nouveau transfert. En cas d'échec (permissions, quota, lecture seule ou coupure), consultez le message. Une coupure peut laisser cette sonde vide ; vérifiez son emplacement avant suppression. Aucun fichier existant n'est écrasé.

Le dépôt direct dans le terminal continue à utiliser SFTP pour les fichiers et dossiers. Le transfert SCP de fichiers et dossiers est accessible séparément dans la barre de la session SSH.

## Bureau VNC en onglet

1. Créez ou modifiez le profil VNC. **Intégrer le bureau dans un onglet** est activé par défaut ; vous pouvez choisir la fenêtre séparée.
2. Connectez-vous et répondez aux demandes de TigerVNC (Alt+Tab si elles sont masquées). Vérifiez toujours le certificat TLS. Le bureau authentifié est rattaché à l’onglet ; les fenêtres de dialogue ne sont pas rattachées.
3. Utilisez **Basculer fenêtre / onglet** pour changer de mode (reconnexion nécessaire). Le plein écran s’applique uniquement à la fenêtre séparée.

Sous Linux, l’intégration exige X11/XWayland et la prise en charge du gestionnaire de fenêtres ; sous Wayland natif, utilisez la fenêtre séparée. Sous Windows, le viewer TigerVNC privé est fourni par l'installateur OrigamiShell ; la recette sur un serveur VNC réel reste à effectuer. L’intégration n’affaiblit pas l’authentification ni la vérification des certificats.

## Transfert SCP sans SFTP

Ouvrez une session SSH et cliquez sur **Transfert SCP** dans sa barre d’outils. Parcourez les deux panneaux, sélectionnez des fichiers ou dossiers puis ajoutez-les à la file à l’aide des flèches ou du glisser-déposer. Vous pouvez aussi déposer des éléments de l’explorateur de votre poste dans le panneau distant. Vérifiez la file, puis cliquez sur **Exécuter la file** et confirmez. Pour un transfert direct, renseignez les chemins absolus complets et utilisez **Transférer**. C’est le protocole SCP historique (`scp -t` / `scp -f` côté serveur), pas le mode SCP moderne utilisant SFTP. Il est donc utilisable même si le sous-système SFTP est désactivé, lorsque l'exécution distante est autorisée.

- Le canal natif SSH ou le socket ControlMaster est réutilisé ; le mode OpenSSH Windows avancé applique les mêmes restrictions d’authentification et de vérification d’hôte.
- Fichiers réguliers et répertoires récursifs, maximum 1 Tio par transfert, 10 000 éléments et profondeur 64 pour un dossier, délai maximal d’une heure. Les liens symboliques et fichiers spéciaux sont exclus. Pas de reprise SCP ; la reprise SFTP des fichiers et dossiers est disponible.
- La navigation est liée à une connexion SSH authentifiée. Si la connexion change, fermez puis rouvrez le dialogue. Une destination doit être confirmée par une navigation réussie avant un ajout depuis les panneaux ou un dépôt natif.
- La copie de dossiers crée progressivement les dossiers et publie les fichiers un à un : un échec peut laisser des éléments déjà transférés. Vérifiez-les avant une nouvelle tentative ; aucun écrasement automatique.
- Envoi : dossier de staging privé et publication sans écrasement par lien physique atomique (OpenSSH scp, shell POSIX et GNU coreutils `mktemp`, `stat`, `ln -T`, système de fichiers compatible). Téléchargement : validation de l’en-tête et du nom attendu, fichier temporaire local puis publication sans écrasement.
- Si une annulation ou une coupure intervient près de la publication, contrôlez la destination ; un dossier temporaire `.origamishell-scp.*` peut subsister côté distant. Ne supprimez que les fichiers temporaires liés à votre transfert.

## Copier-coller dans une session RDP

Le profil RDP autorise le presse-papiers bidirectionnel par défaut. Depuis la 0.8.1, OrigamiShell demande explicitement les deux directions (texte et fichiers) lorsque le moteur FreeRDP les expose, et conserve la redirection native pour les versions antérieures et le client Windows (mstsc).

1. Dans le profil RDP, ouvrez **Presse-papiers, fichiers et périphériques** et cochez **Copier-coller de texte et de fichiers**. Le bouton **Configurer le copier-coller** est également accessible dans la barre de l'onglet RDP.
2. Enregistrez puis reconnectez la session.
3. Texte : sélectionnez votre texte, faites Ctrl+C, cliquez dans le champ de destination de l'autre bureau et faites Ctrl+V. Le fonctionnement est identique dans l'autre sens.
4. Fichiers : sélectionnez les fichiers dans l'explorateur local ou distant, faites Ctrl+C, ouvrez le dossier cible dans l'autre explorateur et faites Ctrl+V. Utilisez des fichiers de test avant de transférer des données sensibles.

**Si les fichiers ne passent pas :** le serveur peut interdire la redirection du presse-papiers ou des lecteurs (ces dernières restrictions peuvent aussi bloquer la copie de fichiers). Demandez à l'administrateur de vérifier la politique RDS ; OrigamiShell ne la modifie pas. Sous Linux, la copie de fichiers dépend aussi de FreeRDP, de la prise en charge FUSE et du gestionnaire de fichiers. Vérifiez la compilation du moteur avec `xfreerdp3 /buildconfig` (ou `xfreerdp /buildconfig`) et la présence de `/dev/fuse`.

Le partage de dossier/lecteur reste indépendant et facultatif : sous Linux, choisissez un dossier dédié, accessible sur un serveur Windows via `\\tsclient\OrigamiShell` ; sous Windows, choisissez explicitement les lecteurs (par exemple `\\tsclient\D`). Aucun lecteur complet n'est partagé automatiquement. Désactivez la redirection du presse-papiers sur les connexions sensibles.

## Sécurité

OrigamiShell privilégie une architecture locale et un chiffrement explicite :

- Coffre local : Argon2id, XChaCha20-Poly1305, vérification d'intégrité et verrouillage automatique configurable.
- HTTPS natif Rustls/AWS-LC ; politique TLS hybride stricte facultative avec X25519 + ML-KEM-768 pour Nextcloud, si le serveur le permet.
- SSH/SFTP : échange hybride ML-KEM ou SNTRUP préféré, mode obligatoire sans repli. La négociation initiale du moteur Windows natif est affichée ; OpenSSH indique la politique demandée, pas nécessairement l'algorithme réellement négocié.
- Vérification des hôtes SSH ; RDP avec NLA/TLS et validation du certificat par défaut. Sous Windows, mode TOFU et intégration des fenêtres soumis aux limites du client système.
- Les certificats et clés d'authentification classiques ne deviennent pas post-quantiques par ces échanges. RDP, VNC et le navigateur SSO ne garantissent pas la politique hybride obligatoire.
- Les sommes SHA-256 contrôlent l'intégrité par rapport au manifeste GitHub, mais ne remplacent pas une signature de code. Un audit indépendant, des signatures et des tests réels restent nécessaires avant production.

Signalez les problèmes de sécurité sans publier de secrets réels dans les tickets. Voir [l'historique technique](docs/legacy-readme-v0.7.7.md) pour les détails spécifiques aux versions antérieures.

## Contribuer

OrigamiShell est construit avec **Rust**, **Tauri**, **xterm.js** et **CodeMirror**. Le cœur réseau et le coffre sont séparés de l'interface.

```bash
git clone https://github.com/Maxime3d77/Origamishell.git
cd Origamishell
npm ci
npm test
cargo test --locked --manifest-path core/Cargo.toml
npm run tauri build -- --bundles deb
```

Installez au préalable Node.js et Rust stables ainsi que les dépendances de compilation Tauri de votre plateforme. Sous Windows, préparez les clients privés avec `scripts/prepare-openssh-windows.ps1` et `scripts/prepare-tigervnc-windows.ps1`. Les [workflows CI](.github/workflows/ci.yml) sont la référence pour les environnements de compilation et les [tests](TESTS.md) décrivent les recettes.

### Feuille de route

- Stabiliser la synchronisation Nextcloud automatique, le glisser-déposer natif et la fusion granulaire.
- Stabiliser le VNC intégré et qualifier les transferts SCP récursifs sur des serveurs réels.
- Ajouter tunnels SSH graphiques, bastions, intégrations FIDO2 et import de profils.
- Valider les connexions réelles sur Linux/Windows, signer les distributions et faire auditer le coffre.
- Améliorer la collaboration, étudier macOS et les intégrations d'infrastructure.

## Licence

[GPL-3.0-or-later](LICENSE). Contributions, rapports de bugs et retours d'expérience bienvenus sur [GitHub Issues](https://github.com/Maxime3d77/Origamishell/issues).

<p align="center"><strong>OrigamiShell — Your infrastructure. Your freedom.</strong></p>
