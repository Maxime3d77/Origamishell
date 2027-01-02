# Changelog

## 0.8.17-alpha
- Synchronisation Nextcloud planifiée : comparaison et envoi en arrière-plan pendant les sessions, sans bloquer les modifications locales pendant les requêtes réseau.
- Réception différée : nouvelle comparaison dès que le poste est libre, contrôle de révision et application protégée ; copie de récupération et verrouillage du coffre conservés. Indicateur de statut dans la barre inférieure.
- Vérification de l’autorisation avant publication, état de référence associé à la révision effectivement envoyée ; conflits et modifications concurrentes signalés, jamais écrasés automatiquement. Tests de planification et de décision ; recette sur deux postes avec Nextcloud réel requise.

## 0.8.16-alpha
- Reprise SFTP récursive explicite en envoi et téléchargement : comparaison des préfixes avant la première écriture, fichiers complets conservés, partiels complétés, absents créés exclusivement, vérification finale.
- Refus des conflits de contenu, types incompatibles, liens et éléments supplémentaires. Tests avec serveur OpenSSH SFTP et compilations Windows, DEB et AppImage réussis.

## 0.8.15-alpha
- Profils HTTPS : compte de type mot de passe du coffre associé à une origine et à un utilisateur, confirmation explicite, remplissage à la demande dans le navigateur natif.
- Option expérimentale de connexion automatique après chargement (une seule tentative si le coffre est déverrouillé). Soumission uniquement pour un formulaire POST de même origine et sans cible/attribut de soumission dérogatoire ni OTP détecté ; saisie/validation manuelle pour les formulaires incompatibles.
- Liaison de la session native au profil enregistré, refus si le profil ou la confiance TLS a changé, aucun secret renvoyé au frontend ni accès aux commandes locales depuis la page distante. Aucun mot de passe transmis au navigateur externe.
- Tests JS de formulaires synthétiques, tests Rust de liaison/configuration/coffre. Compilation et recette des firmwares réels Windows/Linux à valider.

## 0.8.14-alpha
- Administration HTTPS : exception de certificat non reconnu par empreinte SHA-256 de la feuille, enregistrée par profil après confirmation explicite ; vide = vérification native stricte. Affichage du refus dans la barre locale et copie de l’empreinte présentée. Une empreinte nouvelle ou un changement d’origine exige une nouvelle confirmation.
- Traitement de l’erreur TLS dans WebKitGTK et WebView2 avant la première navigation, comparaison de l’origine et du certificat exacts. Contextes privés isolés (WebKitGTK éphémère, répertoire temporaire propre à chaque session Windows). Aucun changement du magasin système ni désactivation globale de TLS.
- Les exceptions natives sont limitées au certificat et à l’hôte dans la session ; la navigation principale reste limitée à l’origine. Les certificats approuvés par le moteur restent traités normalement (pas d’épinglage universel). Pas d’exception transmise au navigateur externe ou d’identifiants du coffre. Compilation CI et recette sur les deux plateformes requises.

## 0.8.13-alpha
- Profil HTTPS : option expérimentale « Afficher dans l’onglet » (WebView native enfant), avec redimensionnement, écran partagé et masquage lors des menus/dialogues/changements d’onglet. Les profils existants conservent leur fenêtre dédiée par défaut.
- Barre locale d’origine HTTPS et état, focus, reconnexion, mode séparé de secours pour une seule tentative sans modifier le profil.
- Permissions locales attribuées aux labels de webviews et non aux fenêtres parentes ; commandes sensibles identifiées par la webview appelante. Les vues distantes conservent le refus de navigations inter-origines, pop-ups, téléchargements et permissions. Pas de transmission du coffre ni de dérogation TLS.
- Réception des dépôts natifs SSH/SFTP/SCP par la webview locale en mode multiwebview. Recette native Windows/Linux (y compris les interactions RDP/VNC et l’éditeur) à réaliser.

## 0.8.12-alpha
- Nouveau profil HTTPS pour les interfaces d’administration (iDRAC, iLO, IPMI, Proxmox, TrueNAS…). Adresse, port et chemin initial enregistrables ; favoris, recherche et workspaces.
- Navigateur natif en fenêtre dédiée, contrôlé depuis un onglet : ouverture, focus, reconnexion, fermeture et repli explicite vers le navigateur système.
- Navigation principale limitée à l’origine HTTPS configurée, refus des pop-ups, téléchargements et demandes de permissions ; commandes et capacités OrigamiShell non accessibles au navigateur distant.
- Vérification TLS native conservée, aucun accès au coffre ni injection des identifiants. Le mode post-quantique obligatoire est refusé pour ce protocole. Affichage dans l’onglet, exceptions de certificat et connexion automatique restent à réaliser.

## 0.8.11-alpha
- SCP : glisser-déposer natif depuis l’explorateur Linux/Windows vers la file du panneau distant, sans lancer un transfert avant confirmation.
- Navigation SCP isolée par session SSH authentifiée : les anciennes sélections, réponses tardives et destinations non confirmées sont refusées. Une reconnexion exige la réouverture du dialogue.
- Les dossiers distants vides sont utilisables ; progression des dossiers et fichiers vides corrigée, sens des transferts et connexion affichés dans la file/confirmation.
- Documentation actualisée pour le SCP récursif et les clients Windows embarqués.

## 0.8.10-alpha
- Sous Linux X11 et XWayland, OrigamiShell attend que FreeRDP affiche le bureau avant de lui donner le clavier. Le bouton « Reprendre le clavier RDP » permet de récupérer la saisie dans l’onglet actif sans se reconnecter.
- Sous Windows, le client RDP conserve sa fenêtre native et suit la position de l’onglet. Si Windows refuse le positionnement, OrigamiShell conserve la session en fenêtre séparée.
- Après un essai en fenêtre séparée sous Windows, le bouton « Mot de passe manuel » conserve ce mode pour la nouvelle tentative. Le profil enregistré reste inchangé.

## 0.8.9-alpha
- SSH ouvre un nouveau canal de sortie après approbation de la première empreinte. Les demandes d’authentification et l’invite peuvent ainsi apparaître dès la première connexion.
- Sous Windows, OrigamiShell attend que la fenêtre RDP soit disponible et la réaffiche si le client la masque pendant la connexion. Le bouton « Essayer en fenêtre séparée » permet de relancer une fois la connexion sans modifier le mode enregistré.
- Les profils disposent de neuf icônes Windows Server de 2003 à 2025, y compris les versions 2008 R2 et 2012 R2.
- Ctrl+K est transmis au terminal qui a le focus. Hors du terminal, il ouvre la palette de commandes.

## 0.8.3-alpha
- VNC : intégration native du bureau authentifié TigerVNC en onglet Windows/X11, après identification de la fenêtre du processus lancé ; mode séparé, masquage et dimensionnement. Invites d’authentification et certificats natives. Wayland natif non intégré, viewer Windows toujours à installer.
- SCP historique : transfert unitaire bidirectionnel sur SSH exec sans SFTP, progression et annulation. Validation des en-têtes et noms, staging privé, publication atomique sans écrasement. Serveur POSIX avec OpenSSH scp et GNU coreutils pour l’envoi ; aucune copie récursive ni reprise SCP pour l’instant.

## 0.8.2-alpha
- Nextcloud : synchronisation bidirectionnelle planifiée, phrase locale chiffrée, report pendant les sessions/dialogues/éditeurs, respect du délai de verrouillage et pause en cas de conflit.
- Glisser-déposer natif (explorateur vers SFTP/terminal SSH), fichiers et dossiers, contrôle d’hôte/répertoire OSC 7, confirmation de chemin si absent, vérification préalable du droit d’écriture et file SFTP sans écrasement.
- VNC : presse-papiers texte optionnel, lecture seule et plein écran par profil sans relâcher TLS. Intégration de la fenêtre et SCP à venir.

## 0.8.1-alpha
- RDP : presse-papiers texte/fichiers bidirectionnel demandé explicitement sur les moteurs FreeRDP compatibles ; repli sur la redirection native pour les anciens moteurs, conservation de mstsc sous Windows. Réglage visible, accès dans la barre de l’onglet et guide de dépannage. Aucun lecteur partagé par défaut. La recette de transfert sur un serveur réel reste à effectuer.

## 0.8.0-alpha
- Nextcloud : synchronisation bidirectionnelle à la demande des connexions, workspaces, snippets, thèmes et secrets du coffre. Phrase de synchronisation distincte, enveloppe chiffrée, contrôle ETag et choix en cas de conflit. Les paramètres locaux, chemins et autorisations Nextcloud restent propres au poste. Pas de fusion granulaire ou synchronisation automatique à ce stade.
- SFTP : reprise explicite de fichiers individuels, vérification du préfixe et contrôle SHA-256 final, dans les deux sens.
- VNC : profils, lancement/fermeture de TigerVNC et onglet de contrôle, avec authentification dans le viewer. TLS X509 distant, VncAuth uniquement sur loopback ; pas de rendu intégré. Le paquet Linux installe la dépendance ; Windows nécessite TigerVNC séparément.
- Nouveau README et installateur Linux de dernière release publiée (y compris les préversions), contrôles SHA-256.

## 0.7.7-alpha
- Windows : mode SSH keyboard-interactive/MFA natif ; dialogues successifs, prompts masqués selon le serveur, notifications sans réponse, continuation après un premier facteur accepté partiellement.
- Les canaux SFTP et commandes partagent la connexion authentifiée. Pas de stockage des réponses MFA, pas de relance MFA automatique ; empreinte contrôlée avant tout secret et fermeture/annulation des connexions en cours.
- Gestion séparée des sessions en attente d’authentification ; réponses invalides, périmées, annulation et réutilisation d’identifiant testées.
- Tests avec un serveur SSH de recette local pour confirmer le dialogue multi-étapes, l’accès SFTP/exec et le refus d'une authentification non autorisée. Les spécificités PAM/serveur réels restent à valider.

## 0.7.6-alpha
- Transport HTTPS natif Rustls/AWS-LC pour sauvegardes WebDAV, Login Flow Nextcloud et GitHub Releases. Préférence hybride, mode strict TLS 1.3 X25519MLKEM768 sans repli, certificats système, tests de négociation réelle.
- Windows : client OpenSSH Microsoft 10.4.0.0p1-Preview épinglé, SHA-256 vérifié, binaires clients/notice inclus dans NSIS. WebView2 hors ligne, aucune installation séparée du client OpenSSH, aucun serveur.
- Windows : RDP en onglet par rattachement Win32 de la fenêtre mstsc du processus lancé ; taille, visibilité, changement d’onglet, mode séparé. Tests de fenêtre inter-processus Windows et validation de propriété des HWND.
- Windows : saisie native des mots de passe et clés locales avec phrase secrète, agent OpenSSH si actif, mêmes canaux SFTP/éditeur/supervision. OpenSSH avancé reste possible.
- Le mode strict ne certifie pas le RDP, la session SSO du navigateur ni l’authentification asymétrique classique. RDP Windows : partage de lecteurs, pas de dossier ciblé ; recette sur serveurs réels nécessaire.

## 0.7.5-alpha
- Linux : installateur autonome de release pour DEB et AppImage, installation des dépendances via APT, Pacman ou DNF, raccourci utilisateur et contrôle SHA-256 facultatif. Dépendances RPM complétées.
- Windows : WebView2 installé via le bootstrapper ; proposition OpenSSH Client (optionnelle, UAC), réinstallation depuis Préférences → Dépendances. Diagnostic des composants pour les deux systèmes.
- Windows RDP : redirection explicite des lecteurs choisis, sans wildcard ni partage par défaut, confirmation à chaque session. SFTP : sélecteur de dossier local du système.
- RDP intégré Windows et TLS post-quantique natif Windows restent à réaliser. Aucun assouplissement de la politique PQ obligatoire.

## 0.7.4-alpha
- SSH/SFTP : échange hybride ML-KEM / SNTRUP préféré par défaut, politique obligatoire par profil sans repli. Moteur Windows natif : indication de l’algorithme d’échange initial réellement négocié ; OpenSSH : indication de la politique, pas une preuve de négociation. Les clés d’authentification classiques ne deviennent pas post-quantiques.
- Nextcloud WebDAV : option TLS 1.3 hybride obligatoire (curl + OpenSSL 3.5+ et serveur compatibles), aucun repli ; le SSO navigateur reste non vérifiable et est refusé pour une nouvelle autorisation dans ce mode. Les dossiers synchronisés continuent d’utiliser les archives symétriques chiffrées.
- RDP : la politique obligatoire bloque explicitement les connexions dont l’échange ne peut pas être vérifié. Windows : résolution dynamique, couleur, réseau, compression, fond d’écran et moniteurs sélectionnés transmis au client mstsc. RDP intégré Windows toujours à réaliser.

## 0.7.3-alpha
- Windows : comptes de mot de passe du coffre utilisables en RDP natif (mstsc). Mot de passe protégé par DPAPI utilisateur dans un profil temporaire, sans argument secret ni modification du Gestionnaire d’identifiants. Le prompt manuel reste disponible ; une politique Windows peut l’imposer.
- Windows : console SFTP intégrée pour les comptes du coffre, y compris les clés protégées. Navigation locale/distante, transferts, création de dossiers, suppression et renommage sans shell ni écrasement.
- Fermeture explicite des consoles et détection de perte de connexion SFTP au repos. Fenêtre RDP séparée sous Windows ; pas d’intégration de bureau à l’onglet à ce stade.

## 0.7.2-alpha
- Windows : sélection et authentification des comptes SSH du coffre (mot de passe, clé privée et passphrase) via un transport Rust intégré.
- SFTP graphique, éditeur et supervision réutilisent la même connexion SSH authentifiée, sans redemander les secrets.
- Première connexion : confirmation de l’empreinte SHA-256 ; une empreinte modifiée est bloquée.
- Le mode manuel OpenSSH reste possible ; SFTP console et RDP natif restent interactifs sous Windows.

## 0.7.1-alpha
- Windows : exécutable graphique natif sans console CMD associée (fermer une console ne ferme plus le processus de l’application).
- Windows : SSH non interactif (SFTP et supervision) lancé sans fenêtre de console supplémentaire.
- CI : vérification du sous-système graphique PE avant publication du paquet Windows.

## 0.7.0-alpha
- Première cible Windows x64, installateur NSIS utilisateur et icône ICO.
- Terminal PowerShell/ConPTY, OpenSSH interactif, SFTP par clé locale/agent, RDP natif externe.
- Trousseau Windows, sauvegardes portables, démarrage automatique utilisateur, choix de mise à jour EXE avec vérification SHA-256.
- Limites Windows explicites : authentification coffre non automatique, RDP intégré indisponible, validation réelle à effectuer sur Windows.
- Les paquets Linux DEB et AppImage restent disponibles.

## 0.6.1-alpha
- Menu contextuel des onglets : duplication d’une connexion SSH dans un nouveau terminal, rattachement explicite au même tmux, reconnexion et fermeture. Accessible au clavier.

## 0.6.0-alpha
- SSH : snippets, sessions persistantes tmux et passphrase facultative des clés OpenSSH dans le coffre.
- Interface : Ctrl+K, onglets réorganisables, panneaux redimensionnables, dossiers imbriqués, mode compact, icônes de profil et thèmes personnalisés.
- RDP : intégration native expérimentale X11/XWayland et fenêtre séparée, bascule par reconnexion. Wayland natif conserve le mode séparé.

## 0.5.3-alpha
- RDP : logo OrigamiShell dans la fenêtre native FreeRDP (X11/XWayland), classe de fenêtre cohérente pour faciliter le regroupement dans le dock.
- Identification du processus de chaque session avant application du logo ; aucun changement des réglages de connexion, du coffre ou des certificats.

## 0.5.2-alpha
- RDP : mode Ignorer le certificat configurable par profil, avec confirmation explicite et indicateur d’avertissement. La vérification stricte reste la valeur par défaut ; aucune désactivation automatique.
- Ne modifie pas le mode NLA/TLS. Une erreur d’identifiants reste possible indépendamment du certificat.

## 0.5.1-alpha
- Correctif : badge de version dynamique, identification du protocole et bouton enregistrer/connecter.
- RDP : diagnostic d’erreurs FreeRDP sans journaliser les identifiants ou d’autres données brutes ; bouton de connexion manuelle et modification du profil depuis l’onglet.
- Réglages d’affichage, clavier, moniteurs, couleur, réseau, microphone, compression, fond d’écran, session console, notes.
- Négociation automatique sécurisée NLA/TLS optionnelle (pas de sécurité RDP historique). Syntaxe clavier adaptée à FreeRDP 2/3.
- Les connexions RDP réelles restent à valider avec FreeRDP et les serveurs cibles.

## 0.5.0-alpha
- Connexions RDP avec FreeRDP 2/3 : profils, comptes du coffre, domaine, NLA/TLS, certificat strict ou TOFU explicite.
- Résolution dynamique et mode de mise à l'échelle, presse-papiers bidirectionnel, plein écran, multi-écrans, audio, dossier partagé optionnel, reconnexion automatique.
- Onglet de contrôle, fenêtres RDP indépendantes, favoris, recherche et workspaces. Compatibilité des profils SSH existants.
- Dépendance FreeRDP pour le DEB ; moteur système pour AppImage. Intégration du rendu directement dans les onglets et tests RDP sur un serveur réel à venir.

## 0.4.9-alpha

- Sauvegarde automatique après modification, délai de regroupement, réessais et état local persistant.
- Rétention configurable après une sauvegarde réussie et liste des versions pour restauration, pour les dossiers locaux/synchronisés et Nextcloud.
- Le verrouillage et le délai d'inactivité du coffre restent prioritaires.

## 0.4.8-alpha

- Acceptation des liens Fichiers Nextcloud par ID de dossier dans le parcours SSO.
- Recherche WebDAV authentifiée du dossier, vérification du type et du périmètre.
- Configuration WebDAV manuelle séparée et destination résolue affichée.

## 0.4.7-alpha

- Déverrouillage au démarrage facultatif via le trousseau Linux Secret Service.
- Éditeur de code CodeMirror en fenêtre indépendante, coloration multilangage, commentaires multiligne, recherche et raccourcis.
- Sauvegarde chiffrée dans un dossier synchronisé par un client cloud, restauration locale.
- Autorisation Nextcloud via Login Flow v2 et navigateur système (SSO/MFA) ; WebDAV manuel conservé.

## 0.4.6-alpha

- SFTP distant : clic droit et barre d'outils, nouveau fichier, édition, renommage, déplacement et suppression confirmée des fichiers et dossiers vides.
- Déplacement SFTP v3 sans remplacement demandé ; refus des destinations existantes.
- Délai de verrouillage du coffre configurable, 30 minutes par défaut ou jusqu'à fermeture.
- Sauvegardes Nextcloud WebDAV versionnées et chiffrées, mot de passe d'application mémorisable dans le coffre.
- Restauration vérifiée avec confirmation et conservation des données locales précédentes.

## 0.4.5-alpha

- Détection du format installé (DEB propriétaire de l’exécutable ou AppImage).
- Un bouton installe directement le paquet compatible depuis GitHub, avec autorisation système pour le DEB.
- Affichage de la progression, confirmation de la version effectivement installée et relance du nouvel exécutable après confirmation.
- Conservation du paquet vérifié en cas d’annulation ou de refus d’autorisation, sans changement de format automatique.

## 0.4.4-alpha

- Sélection du compte du coffre dans les fiches de connexion SSH/SFTP et remplissage de l'utilisateur.
- Association persistante sans secret, déverrouillage à la demande et authentification native par mot de passe ou clé privée sans phrase secrète.
- Connexion manuelle ponctuelle pour vérifier une empreinte inconnue ou utiliser une autre méthode SSH.
- Le coffre ne fournit aucun mot de passe à une invite arbitraire du terminal.

## 0.4.3-alpha

- Démarrage automatique XDG facultatif, depuis les préférences.
- Vérification automatique et manuelle des nouvelles releases GitHub.
- Téléchargement direct avec contrôle SHA-256 et progression.
- Remplacement de l'AppImage personnelle après confirmation, conservation de l'ancienne version, sans redémarrage forcé.
- Téléchargement DEB et ouverture via le gestionnaire de paquets du système.

## 0.4.2-alpha

- Nouveau thème Graphite Melon (anthracite et jaune melon).
- Palette spécifique à une connexion : persistance, changement à chaud et écran partagé multithème.
- Effet CRT et coloration sémantique adaptés à la palette de chaque terminal.

## 0.4.1-alpha

- Cinq nouveaux thèmes originaux : Night Circuit, Phosphor 77, Amber Relay, Deep Ocean et Sakura Dusk.
- Galerie de huit thèmes avec aperçu, changement immédiat et mémorisation.
- Seize couleurs ANSI par thème et palette sémantique adaptée.
- Texture CRT facultative et statique, sans scintillement.
- Exemples visuels dans le README.

## 0.4.0-alpha

- Logo GitHub dans le README.
- Deux panneaux SFTP, sélection multiple et glisser-déposer interne.
- Transferts récursifs, file d'attente, progression et annulation.
- Protection contre l'écrasement et refus des liens symboliques.
- Publication automatisée des préversions GitHub (DEB, AppImage et SHA-256).

## 0.3.0-alpha

- Identité applicative et icônes Linux renouvelées.
- Explorateur et transferts SFTP graphiques ; éditeur distant avec sauvegarde et contrôle de conflits.
- Réutilisation des sessions OpenSSH authentifiées via ControlMaster.
- Coloration sémantique du terminal en préservant les couleurs ANSI, reconnexion automatique optionnelle.
- Exécution multiserveur et supervision rapide.
- Tests du protocole SFTP avec un véritable serveur SFTP local.

## 0.2.0-alpha

- Coffre-fort local chiffré et verrouillage automatique.
- Entrées mot de passe, clé SSH (stockage), note ; révélation volontaire et insertion explicite du mot de passe.
- Détection des modifications du coffre et tests de chiffrement, mauvais mot de passe et fichier altéré.
- Intégration du dépôt GitHub.

## 0.1.0-alpha

Première base fonctionnelle du moteur Rust et de l'interface desktop. SSH, SFTP en console, terminal local, favoris, groupes, thèmes, onglets, workspaces, écran partagé et installation utilisateur.
