# Vérifications de l'alpha

## Recette 0.8.15-alpha — Coffre et authentification HTTPS

- Tests JS avec DOM synthétique : formulaire unique, remplissage à la demande et demande de soumission POST, refus de mauvaise origine/port/HTTP/frame, action externe/GET/cible ou bouton dérogatoire, champs cachés/ambigus/occupés/changement de mot de passe, AJAX et MFA sans soumission automatique. Tests Rust : profil enregistré et liaison compte/utilisateur/origine/chemin/empreinte, types de secrets, coffre verrouillé, JSON échappé.
- Recette native **à réaliser** Windows WebView2 et Linux WebKitGTK, en onglet et fenêtre séparée : compte associé à un serveur de recette, certificat approuvé ou exception SHA-256 confirmée. Ouvrir le profil sans auto, remplir depuis l’onglet, contrôler les champs et valider sur le site. Tester coffre verrouillé, annulation du déverrouillage, suppression ou changement du compte, changement d’adresse/port/chemin/empreinte dans le profil avant reconnexion.
- Activer l’automatisme et ouvrir avec coffre déverrouillé : une demande de soumission maximum par ouverture. Tester coffre verrouillé (aucune soumission), authentification échouée, rechargement, redirection et formulaire dynamique/OTP. Vérifier qu’aucune boucle de connexion ni tentative automatique supplémentaire n’est produite. Le résultat de l’authentification ne doit pas être annoncé comme réussi sur la seule soumission.
- Refuser un certificat puis tenter le remplissage ; aucun secret ne doit être transmis. Tester deux profils simultanés (comptes distincts), fermeture/reconnexion rapide, édition/synchronisation du profil pendant une session, accès aux commandes locales depuis la page distante, navigateur externe. Vérifier absence de secret dans les événements de la vue locale/configuration/logs et impossibilité de déclencher la commande depuis la page distante.
- Tester différentes générations iDRAC/iLO/IPMI, Proxmox et TrueNAS. L’adaptation aux formulaires spécifiques des firmwares et leur compatibilité ne sont pas garanties par les tests synthétiques. Le coffre verrouillé bloque les nouveaux remplissages sans effacer les identifiants déjà saisis dans la page.

## Recette 0.8.14-alpha — Exceptions TLS HTTPS

- Tests JS/Rust : valeur absente = mode strict, empreinte SHA-256 canonique, normalisation des formats saisis, rejet des valeurs invalides et des autres protocoles, confirmation si empreinte/origine changée, SHA-256 du DER, refus d’une autre empreinte ou origine lors d’une erreur TLS.
- Recette native **à réaliser** en fenêtre et onglet, sous Linux et Windows : ouvrir un site avec certificat valide et vérifier le comportement inchangé ; ouvrir un serveur de recette auto-signé sans exception (refus + empreinte dans l’onglet local) ; copier et comparer l’empreinte au certificat de laboratoire ; enregistrer l’empreinte confirmée, reconnecter et vérifier chargement des pages et des ressources.
- Modifier le certificat du serveur non reconnu, le port ou l’hôte ; vérifier le refus de l’empreinte différente, la confirmation lors du changement de profil et l’absence de contournement pour un autre certificat. Ouvrir en parallèle un profil strict vers le même hôte et vérifier qu’il reste bloqué. Effacer l’empreinte, reconnecter, fermer/réouvrir l’application ; vérifier que la confiance temporaire ne fuit pas entre vues, y compris vers la webview locale.
- Vérifier le refus des redirections hors origine, la non-transmission du coffre et l’absence d’exception dans le navigateur système ; aucun changement du magasin système. Vérifier la défaillance fermée si le contexte privé, les API natives ou le gestionnaire TLS sont indisponibles.
- Les caches natifs de dérogation ont une portée certificat + hôte dans une session, y compris potentiellement des sous-ressources sur un autre port du même hôte ; ils ne constituent pas une politique de filtrage réseau complète ni un épinglage des certificats PKI valides. Vérifier également l’absence de boucles de rechargement WebKitGTK et le nettoyage des dossiers temporaires Windows après fermeture.

## Recette 0.8.13-alpha — Mode HTTPS intégré expérimental

- Tests Rust/JS : anciens profils toujours en fenêtre séparée, opt-in HTTPS uniquement, limitation du rectangle natif à la taille du client, invalidation des rectangles masqués/vides/hors limites, coordonnées physiques en haute densité, visibilité en fonction des menus/dialogues/onglets.
- Recette native à réaliser sous Windows (échelles 100 % / 150 % / 200 %) et Linux (X11 et Wayland) : ouvrir deux profils HTTPS de test intégrés, changer d’onglet, redimensionner la fenêtre, la colonne et l’écran partagé, ouvrir un terminal, revenir à l’accueil, ouvrir menus/dialogues et déplacer les onglets ; aucune vue distante ne doit recouvrir les commandes locales. Vérifier le focus, la fermeture, les reconnexions rapides et la disparition des vues lors de la fermeture principale.
- Tester l’option en fenêtre séparée pour une seule tentative, la restauration au prochain reconnect et les anciens profils. Vérifier que la barre affiche l’origine configurée, et non le titre arbitraire d’une page distante.
- Tester dans une vue enfant et une fenêtre séparée les appels IPC non autorisés, les plugins fenêtre/dialogue/événements, redirections inter-origines, permissions, pop-ups, téléchargements, vérification native TLS. Les vues distantes ne doivent pas hériter des droits de la vue principale.
- Test de non-régression multiwebview : au démarrage puis avec un navigateur enfant actif, vérifier authentification SSH/MFA, remplacement d’empreinte, ouverture RDP/VNC, SCP, éditeur distant, sélecteurs de fichiers, synchronisation cloud une fois les sessions fermées et dépôts natifs dans le terminal, SFTP et SCP. Vérifier le redimensionnement de la vue principale et des fenêtres éditeur séparées.
- Le mode intégré utilise une fonctionnalité Tauri expérimentale : compilation CI et recette sur plusieurs matériels requises avant activation générale. Certificats auto-signés et connexion automatique restent hors périmètre.

## Recette 0.8.12-alpha — Administration HTTPS

- Tests JS et Rust : URL HTTPS, IPv4/IPv6, port personnalisé, chemin initial, rejet des valeurs ambiguës et des origines internes, refus des identifiants du coffre et du mode post-quantique obligatoire lors de la connexion. Les tests existants restent applicables aux profils SSH/RDP/VNC.
- Recette native **à réaliser** sous Linux et Windows avec deux serveurs HTTPS de test et certificats approuvés : ouvrir depuis la liste, la palette et un workspace ; vérifier changement de groupe, favoris, recherche, redémarrage, modification de profil puis reconnexion.
- Vérifier que les navigations principales de même origine (y compris les paramètres d’URL générés par le site) fonctionnent ; que les redirections vers un autre port/domaine, HTTP, schémas locaux, pop-ups, téléchargements et demandes de permissions sont refusés. Tester les certificats non approuvés, expirés et de nom incorrect ; aucune page non approuvée ne doit être acceptée automatiquement.
- Avec des données fictives, tenter d’appeler les commandes locales (configuration, coffre, terminal, fichiers, ouverture de fenêtre, événements) depuis la page distante : aucun accès ne doit être accordé. Vérifier les restrictions après une mise à jour Tauri, et que les fenêtres main/éditeur restent fonctionnelles.
- Fermer la fenêtre par le système, fermer/reconnecter l’onglet pendant une ouverture, ouvrir deux profils web en parallèle puis quitter l’application. Vérifier l’absence de fenêtre orpheline, de réutilisation des événements et de transmission d’identifiants. Contrôler le navigateur système uniquement après une action explicite et le refus du mode PQ obligatoire dans les deux modes.
- Tester la compatibilité des consoles HTML5 de différents matériels iDRAC/iLO/IPMI. Les consoles utilisant une redirection externe, des pop-ups ou téléchargements sont hors du périmètre de cette version.

## Recette 0.8.11-alpha
- SCP : ouvrir deux sessions SSH de recette, parcourir un dossier sur A, sélectionner un fichier, fermer le dialogue, ouvrir sur B ; provoquer un échec de navigation et vérifier qu'aucune sélection de A ne subsiste. Aucun ajout à la file depuis un panneau non confirmé.
- Retarder une réponse de listage ou changer rapidement de dossier : une réponse ancienne ne remplace jamais le dernier dossier demandé. Modifier le chemin sans cliquer sur Ouvrir : les sélections et actions de destination sont neutralisées.
- Ouvrir un dossier distant vide et y créer un dossier, y ajouter des fichiers ou dossiers sélectionnés localement.
- Depuis Explorer Windows et un gestionnaire Linux, déposer des fichiers/dossiers dans le panneau SCP distant : vérifier le chemin et la connexion dans la file, absence de transfert avant confirmation, refus des doublons en attente, vérification SHA-256 après exécution. Déposer pendant un listage, puis changer de dossier pendant la validation : aucun ajout obsolète.
- Interrompre la session SSH puis attendre sa reconnexion automatique : la file existante ne bascule pas sur la nouvelle connexion. Fermer puis rouvrir le dialogue. Tester l'annulation, la reprise manuelle des échecs et les transferts de dossiers vides, sans écrasement.
- Les tests JavaScript de `scp-workspace` couvrent isolation, invalidation, listage vide, chemins et construction de file ; ils ne remplacent pas cette recette desktop et réseau.

## Recette 0.8.10-alpha

- **Linux X11 ou XWayland.** Lancer une session lente avec FreeRDP et attendre que le bureau apparaisse. Dans un éditeur distant de test, saisir des lettres, des chiffres et des caractères accentués. Vérifier la saisie après un changement d’onglet et une réduction de la fenêtre. Tester « Reprendre le clavier RDP » sans reconnexion.
- **Destination des touches.** Ouvrir la recherche locale, un dialogue, un autre logiciel et un second onglet. Vérifier à chaque fois que le texte arrive uniquement dans la cible active. Tester deux bureaux côte à côte sans transfert de focus au simple survol.
- **Windows.** Ouvrir en onglet un profil qui fonctionne en fenêtre séparée. Vérifier les invites natives, l’apparition du bureau, la saisie et le redimensionnement. Déplacer la fenêtre entre deux écrans puis la réduire. Le bureau doit suivre la zone de l’onglet et rester masqué si l’onglet est inactif ou si un dialogue est ouvert.
- **Retour en fenêtre séparée.** En cas de refus du positionnement par Windows, contrôler que le même client reste ouvert, sans deuxième authentification automatique. Une nouvelle tentative avec saisie manuelle doit conserver le mode séparé. Rouvrir le profil et vérifier que son mode enregistré et ses paramètres de sécurité restent inchangés.

- **Mise à jour.** Depuis la 0.8.9, vérifier la détection de la 0.8.10 sur Windows, DEB et AppImage. Après installation, rouvrir le coffre et vérifier les profils existants.

## Recette 0.8.9-alpha
- Sur Windows, enregistrer une nouvelle connexion SSH avec un compte du coffre et choisir « Enregistrer et connecter ». Vérifier l’empreinte sur un canal indépendant. Après acceptation, contrôler l’invite et une commande dès la première ouverture, puis reconnecter. Vérifier aussi le refus, une clé modifiée et l’authentification interactive.
- En RDP Windows intégré, vérifier successivement l’avertissement de l’éditeur, les invites de connexion, l’affichage du bureau, le changement d’onglet et le redimensionnement. Annuler avant l’apparition du bureau et vérifier le message de fermeture. Essayer ensuite « Essayer en fenêtre séparée » et contrôler que le profil conserve le mode intégré et ses réglages de sécurité.
- Sur Linux et Windows, modifier une connexion existante, choisir Windows Server 2025, enregistrer et rouvrir le profil. Tester Ctrl+K et Ctrl+U dans Nano sous tmux, puis Ctrl+K en dehors du terminal.
- Depuis la 0.8.8, vérifier la détection et l’installation de la mise à jour, puis la conservation des profils et du coffre.

Environnement de développement Debian, Rust stable 1.100.1, Node 24.

- Rust : validation des adresses SSH, configuration locale et permissions 0600, exécution réelle d'une commande via PTY, création / déverrouillage d'un coffre, chiffrement effectif, rejet d'un mauvais mot de passe et rejet du fichier chiffré altéré.
- JavaScript : validation des connexions, groupes et recherche, UTF-8/Base64 et thème par défaut.
- Build frontend Vite : réussi.
- Scripts shell : contrôle syntaxique Bash.
- Compilation desktop : non exécutée ici, dépendances de développement GTK/WebKit2GTK manquantes.
- SSH/SFTP distant : non validé de bout en bout ; les tests doivent être réalisés sur des machines de recette.
- Coffre-fort : pas d'audit cryptographique indépendant. Ne pas utiliser pour des identifiants de production avant recette.
- Test navigateur (aperçu) : accueil, ajout de connexion, changement de thème, ouverture d’onglet et dialogue de coffre-fort ; aucune erreur JavaScript.

## 0.3.0

- Tests Rust : 5 tests réussis, dont protocole SFTP sur serveur local (navigation, édition avec sauvegarde, refus de conflits, transferts, refus d'écrasement).
- Tests JavaScript : 7 réussis, dont classification sémantique, stratégie de reconnexion et parseur de supervision Linux.
- Build frontend Vite : réussi.
- Le serveur SFTP local ne constitue pas un test de bout en bout du multiplexage OpenSSH. Ce dernier nécessite une machine de recette avec SSH fonctionnel.
- Test navigateur avec API Tauri simulée : terminal, navigation SFTP, édition/sauvegarde, supervision et exécution multiserveur réussis. Les dialogues natifs et les transferts via SSH restent à valider sur une machine réelle.
- La compilation desktop v0.3.0 sera vérifiée par GitHub Actions ; les paquets v0.2.0 ont réussi leur compilation.

## 0.4.0

- Rust : 6 tests réussis, dont un transfert récursif réel via le protocole SFTP (dossiers imbriqués et vides, fichiers binaires et vides, refus de réécriture, de liens symboliques et test de l'annulation avant création).
- JavaScript : 7 tests réussis, build Vite réussi.
- Test navigateur avec API Tauri simulée : deux panneaux, sélection multiple, transferts d'envoi et de téléchargement, glisser-déposer interne, édition distante et supervision.
- La chaîne de compilation desktop et publication GitHub Releases sera vérifiée par GitHub Actions. Pas encore de test SSH distant sur un système graphique réel. Les données de la capture d'écran sont simulées.

## 0.4.1

- Rust : 6 tests réussis, compatibilité de la configuration existante conservée (option CRT désactivée par défaut).
- JavaScript : 8 tests réussis, dont contrôle des 16 couleurs ANSI, contraste d'au moins 4,5:1 des couleurs sémantiques sur le fond terminal et repli pour thème inconnu. Build Vite réussi.
- Test navigateur avec API Tauri simulée : galerie de huit thèmes, commutation à chaud, sauvegarde des paramètres, effet CRT sur thème sombre et désactivation automatique sur fond clair.
- Le rendu natif WebKitGTK et les paquets v0.4.1 restent à valider via GitHub Actions et sur les distributions cibles.

## 0.4.2

- Rust : 6 tests réussis, dont sauvegarde/relecture du thème du profil. Option facultative pour les anciennes configurations.
- JavaScript : 9 tests réussis, dont neuf palettes, contraste et choix du thème par connexion. Build Vite réussi.
- Test navigateur API Tauri simulée : Graphite Melon, deux palettes sur deux terminaux côte à côte, modification d'un profil sans reconnexion, mémorisation et CRT adapté à chacun.
- Compilation native v0.4.2 et recette Linux graphique encore à valider.

## 0.4.3

- Rust : 10 tests réussis, dont gestion de l'entrée XDG utilisateur, analyse des releases (version numérique, rejet des brouillons, provenance, SHA-256 requis), refus de fichier altéré, remplacement atomique de l'AppImage et conservation de l'ancienne version.
- JavaScript : 9 tests réussis, build Vite réussi.
- Test navigateur API Tauri simulée : recherche d'un serveur par IP, indicateur de mise à jour, accès direct à l'onglet, démarrage automatique, confirmation, progression et annonce du redémarrage différé.
- Les captures et la release 0.4.4 affichée dans le test sont simulées ; le téléchargement et l'installation complets entre deux versions réelles, le gestionnaire de paquets natif et la recette sur Linux restent à valider.


## 0.4.4

- JavaScript : 9 tests réussis, build Vite réussi.
- Test navigateur avec API Tauri simulée : coffre verrouillé, déverrouillage depuis la fiche, filtrage des comptes, remplissage automatique de l'utilisateur, persistance de la référence seule, modification de la fiche verrouillée et lancement SSH après déverrouillage.
- Rust : compilation du cœur réussie, 10 tests exécutés avec succès, dont validation de l'association et refus d'un utilisateur différent, d'une référence manquante ou d'un coffre verrouillé.
- Deux nouveaux tests (courtier askpass à usage unique et chargement/nettoyage de l'agent SSH isolé) sont exécutés par CI. L'environnement local interdit le bind sur les sockets Unix ; ces deux tests ont été explicitement désactivés lors du passage local via ORIGAMISHELL_SKIP_SOCKET_TESTS.
- Authentification contre un serveur SSH distant, package desktop final et audit de sécurité : à valider. Testez d'abord avec des comptes de recette.


## 0.4.5

- Tests Rust ciblés : sélection d'une release compatible, propriété exacte du paquet DEB, construction de la commande d'installation sans shell, contrôle SHA-256, statut configuré du paquet, métadonnées d’un vrai paquet de test et remplacement atomique AppImage (7 réussis).
- Vérification du paquet v0.4.4 publié : SHA-256 GitHub conforme, métadonnées `Package: origami-shell`, `Version: 0.4.4`, `Architecture: amd64`, exécutable `/usr/bin/origamishell`.
- Tests JavaScript (9 réussis), build Vite et navigateur avec API Tauri simulée (DEB, AppImage, autorisation refusée, action de redémarrage) réussis. Une installation APT avec élévation de privilèges et un redémarrage réel de l'application doivent être validés sur un poste Linux de recette muni d'un agent Polkit. Les contrôles locaux ne modifient pas les paquets du système.


## 0.4.6

- Test réel sur le serveur SFTP OpenSSH local : création sans écrasement, déplacement SFTP v3, refus d'une destination existante, suppression de fichier/dossier vide et refus de suppression d'un dossier non vide.
- Tests Rust : validation du délai de verrouillage, sauvegarde chiffrée, rejet du mauvais mot de passe et de l'archive altérée, récupération avec copie de l'état précédent, association du compte Nextcloud à son adresse exacte et validation des paramètres WebDAV.
- Tests JavaScript et build Vite réussis ; navigateur avec commandes Tauri simulées : clic droit, edit/save, renommage, déplacement, suppression, création de fichier, préférence du coffre, sauvegarde et restauration Nextcloud.
- Le serveur Nextcloud réel, les autorisations de fichiers sur un serveur distant et la compilation desktop finale restent à valider. L'environnement local bloque le bind de sockets Unix ; les deux tests d'authentification correspondants sont explicitement désactivés localement, mais exécutés dans GitHub Actions.

## 0.4.7

- 11 tests JavaScript réussis : détection du langage par extension ou shebang, commentaire et décommentaire de sélections multilignes Bash, Perl, Python, JS, Rust et SQL, tests précédents. Build Vite réussi.
- 22 tests Rust signalés réussis, dont ouverture avec clé dérivée correcte/refus de la mauvaise clé, validation des origines Login Flow v2 et écriture/lecture de plusieurs snapshots dans un dossier. Les deux tests de sockets Unix sont bypassés localement via `ORIGAMISHELL_SKIP_SOCKET_TESTS=1` et restent activés en CI.
- À valider sur un poste Linux graphique : nouvelle fenêtre native, fermeture avec modifications, service Secret Service sur plusieurs bureaux et récupération après redémarrage, autorisation Nextcloud avec SSO/MFA réel. La construction des binaires natifs est effectuée en CI (GTK/WebKitGTK indisponibles localement).


## 0.4.8

- Tests ciblés Rust : liens de dossiers Nextcloud par ID, correspondance d'un dossier WebDAV et rejet d'un fichier, identifiant incorrect, résultat hors espace personnel ou chemin dangereux. Tests précédents de sauvegarde et origine Login Flow conservés.
- Tests JavaScript et Vite réussis. L'autorisation SSO et la résolution du dossier sur un vrai serveur Nextcloud restent à valider.


## 0.4.9

- Tests ciblés Rust : regroupement automatique, coffre verrouillé, détection des modifications du coffre et de la configuration, état de sauvegarde persistant, limite de versions, exclusion des fichiers non conformes, répertoires et liens symboliques, lecture sûre des listes WebDAV.
- Test de non-prolongation du délai d'inactivité par une sauvegarde automatique. Tests JavaScript et build Vite.
- À valider en recette : autorisation SSO réelle, liste et rotation conditionnelle WebDAV sur un dossier de test Nextcloud, synchronisation par un client cloud tiers et paquet graphique final.


## 0.5.0 — recette RDP
1. Créer un profil RDP, vérifier port 3389, options et compte du coffre de type mot de passe. Réouvrir le profil.
2. Connecter un Windows ou xrdp de recette, vérifier NLA ou TLS, certificat vérifié ; tester un certificat non approuvé (refus strict) puis TOFU sur un hôte identifié.
3. Redimensionner la fenêtre FreeRDP : vérifier le changement effectif de la résolution côté distant. Désactiver la résolution dynamique et activer la mise à l'échelle pour tester le mode alternatif.
4. Copier du texte dans les deux sens, puis désactiver le presse-papiers et vérifier qu'il ne traverse plus. Tester clavier AZERTY, audio, plein écran et multi-écrans.
5. Avec un répertoire temporaire non sensible, vérifier le dossier redirigé et sa disparition lorsque l'option est désactivée.
6. Simuler une coupure réseau, vérifier la reconnexion et la limite de tentatives. Fermer la fenêtre, vérifier l'état de l'onglet ; fermer l'onglet et vérifier l'arrêt du processus.
7. Un workspace mixte SSH/RDP doit restaurer les deux types. Vérifier également l'absence de mot de passe dans la ligne de commande du processus.
8. Tester le DEB sur Debian/Ubuntu et l'AppImage avec FreeRDP installé sur un poste X11 puis Wayland/XWayland.
Les tests unitaires couvrent la migration des profils, la validation et la génération des options ; ils ne testent pas une session distante réelle.


## 0.5.1 — recette RDP avancée
- Vérifier le numéro de version en haut de l’interface et le protocole RDP dans la barre latérale.
- Vérifier les profils existants, les réglages avancés, la saisie manuelle sans coffre et le rechargement du profil à la reconnexion.
- Tester NLA, TLS, négociation automatique (sans protocole historique), puis les diagnostics de certificat, identifiants, DNS et réseau.
- Valider les options clavier avec FreeRDP 2 et 3, profondeur de couleur, réseau, microphone et choix des écrans sur un poste de test.
- Vérifier qu’aucun mot de passe n’apparaît dans les arguments du processus ni les diagnostics affichés. Les tests unitaires ne remplacent pas la recette graphique RDP.


## 0.5.2 — politique de certificat RDP
- Le profil neuf et les profils migrés restent en mode strict.
- Le passage à Ignorer, ou un changement d’adresse/port avec ce mode, demande une confirmation ; annuler ne doit pas sauvegarder les modifications.
- Le mode Ignorer est visible dans l’onglet RDP. Les tests de génération d’arguments couvrent FreeRDP 2 et 3 ; la recette sur serveur réel reste à effectuer.

## 0.5.3 — identité visuelle RDP
- Ouvrir une session RDP sous KDE ou GNOME X11, puis Wayland/XWayland. Vérifier le logo dans la barre de titre, le sélecteur de fenêtres et la barre des tâches ; le regroupement dépend du gestionnaire de fenêtres.
- Ouvrir deux sessions RDP simultanées depuis OrigamiShell et une instance FreeRDP indépendante. Seules les fenêtres lancées par OrigamiShell doivent recevoir son logo. Fermer puis reconnecter une session.
- Tests unitaires : format EWMH ARGB des logos intégrés et filtrage de classe FreeRDP.

## 0.6.0 — recette productivité
- Créer un snippet sans secret, l’exécuter sur un SSH authentifié, vérifier résultat/code et annulation de confirmation.
- Créer un profil avec tmux ; détacher Ctrl+B puis D, reconnecter et retrouver le shell. Tester également sur un serveur sans tmux.
- Créer une clé OpenSSH de recette protégée, associer la phrase secrète ; tester la bonne et une mauvaise phrase, vérifier que ni clé claire ni phrase ne sont écrites sur disque.
- Tester Ctrl+K, dossiers Production/Linux/Mail, mode compact, changement d’icône, glisser-déposer, Alt+flèches, déplacement des séparateurs, thème personnalisé et persistance après redémarrage.
- RDP intégré expérimental : tester X11/XWayland, taille et clavier, redimensionnement, changement d’onglet, dialogues modaux, deux sessions, bascule par reconnexion et fenêtre séparée. Sous Wayland natif, vérifier le message de repli.

## 0.6.1 — menu contextuel des onglets
- Clic droit sur un onglet SSH, y compris inactif : dupliquer ; vérifier l’ouverture d’un nouveau terminal à côté de l’original, des identifiants de session distincts et la conservation de la connexion d’origine.
- Profil tmux : duplication standard indépendante ; « Ouvrir la même session tmux » conserve le profil tmux.
- Maj+F10, flèches, Échap, clic extérieur ; vérifier aussi les actions reconnecter/fermer et les menus en écran partagé.

## 0.7.0-alpha / Windows
- Cible x86_64-pc-windows-msvc : vérifier le cœur Rust et les tests par cargo check --tests ; GitHub Actions exécute les tests Windows et génère le NSIS.
- Recette sur Windows 10/11 x64 : installation actuelle utilisateur, démarrage puis mise à jour EXE, connexion SSH interactive, hôte connu puis SFTP avec clé/agent, clavier / copier-coller / duplication, coffre et restauration Nextcloud, RDP mstsc par NLA. Tester refus de certificat, fermeture/reconnexion et redirection du presse-papiers.
- L’installateur est non signé. Pas encore de validation d’une session réelle sur Windows dans cet environnement Linux.

## 0.7.2-alpha / coffre sous Windows
- Le transport natif est compilé et testé sur Linux et Windows par les tests Rust. Le serveur SSH de recette vérifie refus de clé hôte inconnue/modifiée, mot de passe, clé claire et clé protégée, PTY, exécution de commande et ouverture d’un canal SFTP sans réauthentification.
- Recette Windows : associer un compte du coffre à un profil SSH, vérifier l’empreinte initiale, ouvrir deux onglets puis transférer un fichier dans le gestionnaire SFTP et éditer un fichier de recette. Tester aussi mot de passe incorrect, passphrase, fermeture et reconnexion.


## 0.7.3-alpha / coffre RDP et console SFTP
- Test Windows : chiffrer un mot de passe Unicode par DPAPI et vérifier son déchiffrement sur le même compte ; le profil RDP doit contenir seulement le blob chiffré et respecter le choix manuel/automatique et la politique de certificat.
- Sur Windows 10/11, associer un compte de type mot de passe, connecter à un serveur de recette, vérifier domaine, certificat et politique de saisie ; essayer le bouton Mot de passe manuel. Vérifier la suppression du fichier temporaire à la fermeture normale. Un arrêt brutal peut laisser un profil chiffré lié au compte Windows.
- Tester la console SFTP avec un compte du coffre et un serveur SSH de recette : pwd, ls, cd, lpwd, lcd, put/get vers des destinations inexistantes, mkdir, rm, rename et exit, fermeture pendant le transfert (vérifier les fichiers partiels). Pas d’écrasement. Le test Rust du serveur SSH embarqué vérifie aussi la console pwd/help/exit et le parser de chemins Windows.


## 0.7.4-alpha
- Serveur SSH de recette hybride : tester le mode obligatoire, l’empreinte, mot de passe/clé et SFTP. Serveur classique : obligatoire doit échouer sans authentification ; préféré doit négocier le classique.
- OpenSSH : vérifier que le mode obligatoire n’accepte que les échanges hybrides ; ancien client sans algorithme compatible refusé. Badge de politique distinct du résultat natif.
- Nextcloud : vérifier refus curl Schannel/OpenSSL antérieur à 3.5, puis WebDAV réel sur serveur TLS 1.3 X25519MLKEM768. Tester sauvegarde, liste, restauration et rotation. SSO non contrôlable refusé en mode obligatoire.
- RDP : profil obligatoire refusé ; Windows mstsc conventionnel, tester résolution dynamique, paramètres réseau et multi-écrans sur une machine réelle.

## 0.7.5-alpha — recette
- [ ] Installation DEB via apt sur Debian/Ubuntu/Mint : dépendances résolues, lancement sans compiler.
- [ ] AppImage + script autonome + SHA256SUMS : vérifier l’installation utilisateur sur Debian/Mint/Arch/Fedora, refuser une somme erronée, vérifier raccourci et logo.
- [ ] Windows vierge : WebView2, proposer OpenSSH si absent, accepter/refuser l’UAC, vérifier que les sessions coffre fonctionnent sans OpenSSH. Actualiser le diagnostic après installation.
- [ ] RDP Windows : pas de redirection par défaut ; tester un lecteur dédié D, confirmation à chaque connexion ; vérifier partage selon politique du serveur, refuser wildcard/lettres dupliquées.
- [ ] SFTP : Parcourir vers un autre lecteur et transférer dans les deux sens.
- Tests automatiques : validation des lettres de lecteur côté Rust/JS, profil .rdp Windows, absence de partage par défaut. Les tests de recette système restent à réaliser.

## 0.7.6-alpha — validation
- TLS : serveur local Rustls avec CA de test, vérification de X25519MLKEM768 réellement négocié, refus du serveur X25519 classique en mode strict, repli en mode compatible, refus du certificat non approuvé. Pas de curl.
- RDP Windows : test Win32 réel, contrôle de propriété PID, rattachement d’une fenêtre de processus fixture, masquage/réaffichage et redimensionnement. La fixture n’est pas un serveur RDP.
- CI Windows : vérifier installation silencieuse du NSIS, ssh.exe/sftp.exe/ssh-keygen.exe privés, absence de sshd.exe, ML-KEM disponible. Installer WebView2 hors ligne si absent.
- [ ] Recette sur Windows 10 et 11 : RDP intégré vers Windows Server/xrdp, NLA, certificat, taille à 100/150 % DPI, clavier/souris, presse-papiers, plusieurs onglets, masquage d’une modale, bascule séparée, audio et redirections.
- [ ] SSH manuel password/clé protégée/agent sur Windows : terminal, SFTP graphique, édition, supervision, commandes multiserveurs, première empreinte refusée ou validée, changement d’empreinte bloqué, secret non sauvegardé.
- [ ] Nextcloud véritable avec et sans mode TLS obligatoire, rotation, SSO avant activation stricte, restauration, proxy d’entreprise et racine d’entreprise.


## Recette automatique du cycle de vie Windows (installateur NSIS)
Le script `scripts/test-windows-installer.ps1` est réservé aux runners Windows GitHub hébergés et jetables. Il bloque si des données OrigamiShell existent déjà. Il ne demande aucun accès à une machine ni à un compte de production.

La CI Windows vérifie, avant publication :
1. Installation silencieuse dans un chemin contenant des espaces, enregistrement par utilisateur, raccourcis Bureau et menu Démarrer, client OpenSSH privé avec ML-KEM et aucun serveur SSH embarqué.
2. Démarrage de l'exécutable installé : fenêtre principale visible, processus WebView2 et fermeture normale.
3. Désinstallation : binaires, raccourcis et inscription de désinstallation supprimés.
4. Passage de la version 0.7.6-alpha (installateur publié dont le SHA-256 est épinglé) au nouveau setup ; la recette historique de 0.7.6 conserve la base 0.7.5, puis réinstallation. Vérification octet pour octet de la configuration et d'un coffre chiffré synthétique, et réouverture du coffre via le cœur Rust.
5. Désinstallation silencieuse sans suppression de données : session, préférences et coffre préservés, entrée d'ouverture automatique supprimée, PATH utilisateur et présence du service sshd inchangés.

Le workflow **Validate published Windows installer** exécute aussi ces contrôles sur le fichier 0.7.6-alpha publié (SHA-256 épinglé), sous Windows Server 2022 hébergé. Les résultats se consultent dans GitHub Actions ; les contrôles ne sont pas une preuve de compatibilité sur un PC Windows 10/11 vierge, de l'installation WebView2 en son absence ni de connexion RDP réelle. Ces scénarios restent à réaliser sur un poste de recette.

## 0.7.7-alpha — SSH interactif Windows
- Le serveur Rust de recette exerce keyboard-interactive (plusieurs prompts, masquage, notification sans prompt, seconde demande), mot de passe partiellement accepté suivi d’un second facteur, refus de réponse erronée, annulation, empreinte inconnue sans secret et absence de relance MFA automatique. Un canal SFTP et une commande sont ouverts après authentification sans nouvelle saisie.
- Vérifier les réponses obsolètes, le nombre de réponses, la fermeture durant l’authentification, la non-réutilisation d’une ancienne demande et la fermeture globale.
- Recette manuelle : utiliser un serveur SSH de test PAM/OTP, cliquer sur Interactif / MFA (natif), vérifier l’empreinte, valider les challenges, puis ouvrir l’explorateur SFTP, éditer un fichier et ouvrir la supervision. Répéter avec mot de passe ou clé du coffre suivi du challenge. Annuler, fermer l’onglet, tester une empreinte modifiée et la reconnexion après coupure. Aucune réponse MFA ne doit apparaître dans le terminal, les journaux ou la configuration.


## Recette 0.8.0-alpha

- Nextcloud : deux postes de test, deux coffres locaux distincts, même dossier WebDAV et même phrase de synchronisation. Premier envoi A, réception B, changement B, réception A ; comparer profils, snippets et secrets. Vérifier qu'un mot de passe d'application propre à B reste utilisable après réception. Tester phrase incorrecte, verrouillage du coffre, modifications sur A et B avant l'échange, annulation du conflit et résolution explicite de chaque côté ; contrôler les fichiers de récupération. Tester suppression du fichier actif, HTTP 412, ETag absent et perte réseau. Confirmer que la rétention des sauvegardes n'efface pas le fichier actif .bin. Ne jamais utiliser un coffre de production.
- SFTP : envoi et téléchargement interrompus, reprise avec préfixe valide de longueur non multiple de 32 Kio, destination complète, source tronquée, préfixe incorrect, lien symbolique et annulation pendant la vérification. Vérifier SHA-256 de la destination ; aucune écriture sur préfixe divergent. Reprise récursive : mélanger fichiers complets, partiels, manquants et dossiers vides, en envoi et téléchargement. Vérifier qu’aucune écriture n’est effectuée si un préfixe divergent apparaît plus loin, si un fichier est trop grand, si un type diffère, si un lien ou un élément supplémentaire existe. Annuler puis reprendre ; vérifier tous les contenus, ainsi que l’absence de modifications des fichiers complets. Sous Windows, tester aussi les noms de casse ambiguë et les points de réanalyse. Le dépôt natif depuis le bureau reste sans reprise.
- VNC : TigerVNC installé, profil VNC port 5900 et port personnalisé, test X509Vnc/X509Plain sur un serveur de recette, vérifier le certificat et confirmer que VncAuth distant est refusé. Tester VncAuth via tunnel en loopback, fermeture du viewer, reconnexion, fermeture de l'application et refus du mode PQ obligatoire. Test Windows et Linux à réaliser avec un vrai serveur ; l'état « viewer lancé » ne prouve pas une connexion réussie.
- Installer : simuler une réponse GitHub contenant une alpha et un brouillon ; vérifier la sélection et la somme ; tester DEB/AppImage sur Linux x86_64 et exécuter le cycle Windows NSIS. Les tests de CI ne remplacent pas cette recette réseau.


## Recette 0.8.1-alpha — presse-papiers RDP

- Sur le client Windows natif et Linux FreeRDP 2/3 (modes onglet et fenêtre), tester Ctrl+C/Ctrl+V d'un texte Unicode dans les deux sens.
- Depuis chaque explorateur, copier successivement un petit fichier, deux fichiers sélectionnés et un fichier volumineux ; vérifier les tailles et SHA-256 à destination dans les deux sens. Aucun lecteur/dossier partagé ne doit être nécessaire quand le canal de fichiers est disponible.
- Enregistrer la case désactivée, reconnecter et vérifier que le presse-papiers est bloqué dans les deux sens ; réactiver et reconnecter.
- Tester FreeRDP ancien sans les options directionnelles, FreeRDP récent et environnement sans FUSE ; contrôler que la connexion continue et documenter les limites observées.
- Sur un serveur de recette avec les politiques de redirection bloquées, vérifier que les restrictions sont respectées. Vérifier séparément le dossier/lecteur partagé explicitement et l'absence de partage implicite.
- Tests automatisés : options du moteur moderne/ancien et désactivation, absence de lecteur partagé automatique, paramètres mstsc et DPAPI. Ils ne constituent pas une recette de transfert réelle.


## Recette 0.8.2-alpha
- Nextcloud : effectuer une première sync manuelle sur deux postes avec mot de passe d'application enregistré. Activer 5 min, fermer sessions/dialogues, vérifier un envoi puis une réception et le verrouillage du coffre. Redémarrer, déverrouiller, vérifier la phrase mémorisée. Désactiver et attendre un intervalle. Vérifier la pause sur coffre verrouillé, restauration préparée, changement de destination, HTTP 412 et conflit. Avec une session SSH/RDP/VNC ouverte, modifier un profil et vérifier l’envoi en arrière-plan (aucun dialogue modal ni interruption). Modifier un profil local pendant un PUT : le changement doit être publié lors du passage suivant ou signalé en conflit si le distant a changé. Depuis le deuxième poste, publier une mise à jour et vérifier que le premier annonce « Réception en attente » sans remplacer ses données ni verrouiller son coffre. Fermer les onglets et dialogues : une nouvelle comparaison doit précéder la réception ; vérifier qu’un conflit intervenu entre-temps bloque celle-ci. Tester aussi les erreurs réseau et la reprise après l’intervalle, le changement de cible pendant un passage et l’indicateur de statut. Le délai de verrouillage ne doit pas être prolongé par un passage automatique.
- Glisser-déposer depuis Explorer (Windows) et un gestionnaire de fichiers Linux, à 100 % et 150 % de mise à l'échelle : fichier, dossier récursif, noms Unicode, plusieurs éléments, lien symbolique et destination existante. Dans le terminal, activer le hook Bash (ou OSC 7 natif), changer de dossier, déposer, vérifier la destination, tester SSH imbriqué et sudo. Sans OSC 7, une saisie explicite est requise. Tester refus d'écriture, ACL et système de fichiers en lecture seule, annulation et absence de sonde de droit résiduelle après succès. Tester les deux panneaux SFTP internes ainsi que le dépôt natif.
- VNC : profil existant sans options, presse-papiers texte activé/désactivé, lecture seule, plein écran, politique de certificat et refus du mode post-quantique obligatoire. Tester Linux et Windows sur serveur TLS.
- Tests locaux : parseur OSC 7, coordonnées de dépôt, validation des entrées locales et isolement de la phrase de synchronisation ; recette réelle multiplateforme à compléter.


## Recette 0.8.3-alpha
- VNC : lancer sur Windows et X11/XWayland, répondre à l'authentification et au certificat dans le viewer. Vérifier que seul le bureau TigerVNC du processus lancé est intégré, passage entre onglets, division d'écran, redimensionnement, dialogue et minimisation, fermeture, reconnexion et mode séparé. Verifier que le mode Wayland natif indique le repli, ainsi que l'absence de plein écran en mode intégré. Tester plusieurs sessions VNC simultanées et un serveur TLS.
- SCP : sur serveur de recette avec sous-système SFTP désactivé mais exec SCP autorisé, envoyer/télécharger fichiers vides, binaires, noms Unicode, espaces et guillemets. Comparer SHA-256. Tester destination existante, filesystem sans lien physique, droits d’écriture refusés, source lien symbolique, nom distant inattendu, en-tête malformé/taille excessive, annulation avant publication ou pendant la copie, fermeture de session et coupure réseau. Tester les modes natifs Windows et ControlMaster Linux.
- Test Rust: exécuter le véritable scp -t/-f sous Linux sans SFTP, vérifier la publication et un EOF avant en-tête ; tests Win32 de sélection de classe/titre et garde PID ; tests des options VNC. Ces tests ne remplacent pas la recette graphique et réseau.
