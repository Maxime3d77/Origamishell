<p align="center">
  <img src="src-tauri/icons/icon.png" alt="Logo OrigamiShell" width="128" height="128">
</p>
<h1 align="center">OrigamiShell</h1>
<p align="center"><strong>Your infrastructure. Your freedom.</strong></p>
<p align="center">v0.7.7-alpha · GPL-3.0-or-later · Linux / Windows (alpha)</p>

Gestionnaire SSH/SFTP/RDP et terminal local open source, pour Linux et Windows (alpha).
Logiciel libre GPL-3.0-or-later, sans compte, sans télémétrie, sans abonnement.

Dépôt : [Maxime3d77/Origamishell](https://github.com/Maxime3d77/Origamishell) · [Téléchargements / Releases](https://github.com/Maxime3d77/Origamishell/releases) · [Compilations / Actions](https://github.com/Maxime3d77/Origamishell/actions).

![Aperçu du gestionnaire SFTP à deux panneaux](docs/images/sftp-preview.png)

*Aperçu de l'interface avec des données de démonstration.*

> Version alpha : utilisez des machines et secrets de recette. Les paquets sont construits sur GitHub Actions. Un test SSH de bout en bout sur les distributions cibles et un audit de sécurité restent nécessaires.

## Fonctions disponibles dans cette version

- Terminal interactif xterm.js connecté à un véritable PTY Linux, local ou OpenSSH.
- Authentification via mot de passe demandé par OpenSSH, clé existante et ssh-agent. Vérification interactive des empreintes des serveurs.
- SFTP graphique et console interactive (`ls`, `cd`, `get`, `put`, `lcd`).
- Ajout, modification, suppression des connexions ; dossiers, recherche, favoris, indicateurs d'environnement.
- Onglets, écran partagé (deux onglets), fermeture et reconnexion manuelle, recherche dans le terminal.
- Sauvegarde/restauration de workspaces (ensemble de connexions ; les processus distants ne sont pas restaurés).
- Neuf thèmes d'interface et de terminal ; police réglable ; couleurs ANSI et sémantiques adaptées à chaque palette.
- Configuration persistante dans le dossier utilisateur Tauri, fichier JSON à permissions 0600 sous Linux ou protégé par les ACL du profil utilisateur Windows. Les secrets sont exclus du fichier de configuration ; ils vont exclusivement dans le coffre chiffré.

## Windows 10/11 x64 — première alpha
- L’installateur Windows `OrigamiShell_0.7.7_x64-setup.exe` est généré par GitHub Actions (NSIS, installation pour l’utilisateur, sans élévation pour une installation standard). Windows peut afficher SmartScreen : l’EXE n’est pas signé. Vérifier la provenance et le SHA-256 publié.
- Terminal local PowerShell via ConPTY ; les mots de passe, clés locales/passphrases et l’agent OpenSSH peuvent utiliser le moteur SSH/SFTP intégré, même hors coffre. Le mode OpenSSH avancé utilise les binaires clients privés inclus dans le setup (MFA/configuration SSH). Onglets, duplication, snippets, thèmes et tmux distant restent accessibles.
- Coffre chiffré, trousseau Gestionnaire d’identifiants Windows et sauvegardes Nextcloud/dossier. Les chemins locaux doivent être adaptés à la machine. Avec ou sans compte du coffre, le moteur SSH intégré prend en charge les mots de passe, clés privées et passphrases sans les écrire sur disque ni les transmettre en arguments. Le terminal, le SFTP graphique, l’éditeur distant et la supervision partagent la connexion authentifiée. À la première connexion, comparer l’empreinte SHA-256 affichée à celle communiquée par l’administrateur ; une empreinte modifiée est refusée. Les empreintes de ce moteur sont enregistrées dans `%USERPROFILE%/.ssh/origamishell-hostkeys.json`, indépendamment d’OpenSSH. Le mode manuel OpenSSH reste disponible. La console SFTP native propose help, pwd, ls, cd, lpwd, lls, lcd, get, put, mkdir, lmkdir, rm, rename, exit ; chemins avec espaces entre guillemets, get/put avec source et destination explicites, transferts récursifs sans écrasement. Pas de glob, de shell ou de complétion ; fermer la session interrompt un transfert (vérifier les fichiers éventuellement partiels).
- RDP via `mstsc.exe`, fenêtre native intégrée à l’onglet ou séparée, presse-papiers, audio, multimoniteur, mise à l’échelle. Le compte de type mot de passe peut être sélectionné dans le coffre : le mot de passe est chiffré par DPAPI (utilisateur courant) dans un profil .rdp temporaire supprimé à la fermeture normale ; aucun mot de passe en clair dans les arguments ou le fichier. Windows peut imposer une saisie interactive selon sa politique. Le bouton Mot de passe manuel force une nouvelle saisie dans mstsc. Le mode intégré 0.7.6 rattache uniquement la fenêtre RDP du processus lancé par OrigamiShell, masque la zone lorsqu’un onglet ou dialogue la recouvre, et adapte sa taille. Une invite de certificat/identifiants peut rester dans une fenêtre Windows indépendante. La bascule fenêtre/onglet reconnecte ; le plein écran multi-écrans reste en mode séparé. Le partage ciblé d’un dossier n’est pas offert par mstsc : partager explicitement un lecteur. Les réglages FreeRDP spécifiques ne sont pas tous transposables. Le mode certificat « première confiance » correspond à la confirmation Windows, pas à l’épinglage FreeRDP.
- Mise à jour : sélection du nouvel installateur EXE, contrôle de taille et SHA-256 par GitHub, lancement de l’installateur après fermeture des sessions. Aucun changement du format Linux.

## Nouveautés 0.7.7-alpha — MFA natif Windows
- Le choix **Interactif / MFA (natif)** permet de dialoguer avec les serveurs SSH utilisant keyboard-interactive (PAM, OTP, challenges successifs). Après un mot de passe, une clé ou l’agent natif accepté partiellement, OrigamiShell poursuit avec keyboard-interactive si le serveur le propose.
- Le serveur est identifié par son empreinte avant toute demande de secret. Les réponses aux challenges sont éphémères, non enregistrées et transmises directement au transport SSH, pas au terminal ni à un autre processus. Les prompts apparaissent en texte simple, avec masquage demandé par le serveur ; les demandes sans prompt sont acquittées automatiquement.
- Une fois authentifiés, terminal, explorateur SFTP, éditeur et supervision utilisent la même connexion. Une fermeture ou annulation pendant le challenge interrompt la tentative ; la reconnexion automatique n’initie pas une étape interactive. Délai et nombre de challenges limités.
- OpenSSH avancé reste disponible pour les certificats serveur, JumpHost, FIDO et la configuration OpenSSH spécifique. Les enchaînements demandant d’autres méthodes après keyboard-interactive restent hors périmètre du moteur natif. Aucun audit de sécurité indépendant n’a été réalisé.

## Nouveautés 0.7.6-alpha — dépendances intégrées et parité Windows
- Windows : nouveau profil RDP en mode intégré par défaut ; les profils existants conservent leur mode choisi. Rattachement Win32 à l’onglet avec contrôle PID et classe de fenêtre, redimensionnement, masquage, mode séparé disponible. Les tests CI vérifient également le rattachement/masquage d’une véritable fenêtre d’un autre processus Windows ; cela ne remplace pas une recette RDP sur un serveur réel.
- HTTPS natif Rustls/AWS-LC commun à Linux et Windows : Nextcloud WebDAV/SSO et mises à jour GitHub, certificats racines système, redirections contrôlées, limites de taille. Le TLS hybride strict refuse tout repli classique ; le transport GitHub préfère l’hybride mais conserve la compatibilité serveur.
- Windows : authentification manuelle native (mot de passe, clé privée locale avec passphrase ou agent Windows actif). Les secrets manuels ne sont pas enregistrés, et doivent être ressaisis après une rupture ; utilisez le coffre pour la reconnexion automatique par mot de passe. Le mode OpenSSH avancé reste disponible pour les scénarios spécifiques (certificat serveur SSH ou configuration personnalisée) ; le mode interactif natif de la 0.7.7 prend en charge les challenges keyboard-interactive.
- Installation complète Windows : WebView2 hors ligne + OpenSSH client privé inclus, validation de leur présence par une installation silencieuse en CI. Aucun serveur OpenSSH.
- Limites restantes : politiques de sécurité et clients RDP Windows peuvent refuser le rattachement inter-processus, particulièrement avec une DPI différente ; utilisez alors la fenêtre séparée. Le partage de lecteur Windows n’est pas le partage de dossier ciblé Linux ; le mode OpenSSH CLI avancé ne fournit pas un canal graphique réutilisable pour toutes les authentifications interactives. Aucun audit de sécurité ni signature de code à ce stade.

## Nouveautés 0.6.1-alpha — duplication des sessions SSH

Clic droit sur un onglet SSH (ou Maj+F10) → Dupliquer la connexion SSH : un nouveau terminal indépendant est ouvert avec le même profil et le même mode d’authentification, à côté de l’original. Si tmux est actif, utilisez « Ouvrir la même session tmux » pour partager explicitement le shell distant ; la duplication normale ouvre un shell SSH distinct. Le menu permet aussi de reconnecter et de fermer les onglets.

## Nouveautés 0.6.0-alpha — espace de travail et SSH

- Palette Ctrl+K : recherche de serveurs, outils et snippets ; navigation au clavier.
- Bibliothèque de snippets SSH, exécution explicite sur une session authentifiée, résultat et code de sortie. Les commandes sont enregistrées dans la configuration (ne jamais y placer de secrets).
- Option tmux par profil SSH : retrouve une session nommée stable si tmux est installé sur le serveur. Ctrl+B puis D détache le client ; fermer l’onglet ne tue pas la session distante. Sans tmux, retour au shell classique.
- Clés privées au format OpenSSH chiffrées : phrase secrète facultative stockée dans le coffre, déchiffrement en mémoire puis chargement dans l’agent SSH privé. Pour les anciens formats PEM protégés, utiliser le mode manuel.
- Onglets réorganisables par glisser-déposer ou Alt+flèches, liste de connexions et écran partagé redimensionnables, sous-dossiers avec `/` dans le nom du groupe, mode compact et pictogrammes/badges d’OS personnalisables.
- Créateur de thèmes : fond, texte, accent et les 16 couleurs ANSI ; thèmes personnels persistants et utilisables sur chaque profil.
- RDP : mode intégré **expérimental X11/XWayland** via une zone native FreeRDP ; choix par profil et bascule fenêtre/onglet par reconnexion. Le plein écran et multi-écrans restent propres au mode fenêtre séparée. Wayland natif : utiliser le mode fenêtre séparée. La recette graphique sur FreeRDP 2/3 reste indispensable.

## Nouveautés 0.5.3-alpha — identité visuelle RDP

La fenêtre native FreeRDP reprend le logo OrigamiShell sur X11/XWayland, sans modifier FreeRDP ni installer un outil externe. Elle utilise aussi la classe de fenêtre de l’application pour faciliter le regroupement dans le dock ; ce regroupement dépend de l’environnement de bureau.

## Nouveautés 0.5.2-alpha — option de certificat RDP

Le sélecteur Certificat du serveur propose une vérification stricte (par défaut), TOFU ou Ignorer le certificat. Le dernier mode transmet explicitement `/cert:ignore` à FreeRDP et ne vérifie plus l’identité du serveur ; risque d’interception des identifiants, même si NLA/TLS reste configuré. Ce réglage est facultatif, propre à chaque profil et accompagné d’une confirmation et d’un avertissement visible. Préférez un certificat valide ou TOFU après vérification de l’empreinte.

## Nouveautés 0.5.1-alpha — profils RDP avancés et diagnostic

Le numéro de version affiché provient de la version de l’application. Les profils RDP proposent maintenant résolution initiale (fenêtre OrigamiShell, écran ou dimensions personnalisées), profondeur de couleur, clavier, réseau, sélection des écrans, microphone, compression, fond d’écran, notes et session console. La sécurité propose NLA, TLS ou négociation automatique NLA/TLS sans RDP historique. Le certificat reste vérifié par défaut.

En cas d’échec, le panneau indique la catégorie d’erreur reconnue par FreeRDP, sans exposer de logs bruts. Le bouton **Mot de passe manuel** permet de vérifier les identifiants sans changer le coffre. Pour un serveur Windows joint à Active Directory, vérifiez l'utilisateur, le domaine, la politique NLA et le certificat ; les codes numériques ne suffisent pas à eux seuls à identifier la cause. Les options de la fenêtre FreeRDP et des redirections restent à tester sur des serveurs réels.

## Nouveautés 0.5.0-alpha — bureaux distants RDP

Le formulaire de connexion propose SSH/SFTP ou RDP (port 3389). Les profils RDP sont compatibles avec les favoris, la recherche, les workspaces et le coffre-fort (comptes de type mot de passe). Le moteur graphique libre FreeRDP 2/3 ouvre une **fenêtre indépendante** pilotée par un onglet OrigamiShell ; il ne s'agit pas encore d'un rendu graphique intégré dans l'onglet.

- Résolution dynamique à la taille de la fenêtre, si le serveur prend en charge Display Control ; résolution initiale et mise à l'échelle de l'image en alternative.
- Presse-papiers bidirectionnel configurable, clavier/souris, plein écran, multi-écrans, audio de lecture, reconnexion automatique (trois tentatives).
- Domaine Active Directory, NLA par défaut ou TLS pour les serveurs compatibles xrdp.
- Vérification stricte du certificat par défaut ; TOFU explicite en alternative. Depuis 0.5.2, un mode « ignorer le certificat » est disponible sur choix explicite.
- Partage facultatif d'un seul dossier local, avec accès en écriture pour le serveur distant. Désactivé par défaut.
- Le mot de passe du coffre est transmis directement par un pipe privé au processus FreeRDP ; il n'est pas ajouté à la ligne de commande ni écrit dans le profil.

Sur Debian, Ubuntu ou Mint, le DEB déclare la dépendance `freerdp3-x11 | freerdp2-x11`. Avec l'AppImage, installer le moteur système si absent : `sudo apt install freerdp3-x11` (ou `freerdp2-x11` selon la distribution). Arch : `sudo pacman -S freerdp`. FreeRDP X11 utilise XWayland dans une session Wayland. Les connexions réelles Windows/xrdp, le redimensionnement, le presse-papiers, le partage et la reconnexion doivent être validés en recette. Selon le serveur, certaines redirections peuvent être bloquées par sa politique.

## Nouveautés 0.4.9-alpha — sauvegardes automatiques et rétention

- **Préférences → Sauvegarde cloud** : activez la sauvegarde automatique après modification des connexions, workspaces, préférences ou du coffre. Une surveillance toutes les 3 secondes regroupe les changements pendant environ 8 secondes. L'état de la dernière sauvegarde réussie est mémorisé localement pour reprendre après redémarrage sans recréer de version identique.
- Le coffre doit rester déverrouillé ; l'automatisation ne déverrouille jamais le coffre et ne repousse pas son délai d'inactivité. Pour Nextcloud, utilisez SSO ou mémorisez le mot de passe d'application. En cas d'erreur, les sauvegardes sont retentées après une minute, dès que le coffre est disponible et que l'application tourne.
- **Nombre maximum de versions** : de 1 à 500 ; 0 = conservation illimitée (défaut). Après confirmation de ce réglage, réussite d'une sauvegarde et vérification de son contenu par relecture, rotation des anciennes archives au format généré par OrigamiShell dans la destination actuelle. La nouvelle archive est conservée. Les répertoires, liens symboliques, noms non conformes et fichiers hors du dossier sont exclus ; côté WebDAV, les suppressions vérifient également l'ETag. Une erreur de rotation ne remet pas en cause la nouvelle sauvegarde.
- **Lister les sauvegardes** : choisissez une archive datée, locale ou Nextcloud, avant de lancer sa vérification/restauration. Les anciennes archives restent déchiffrables avec leur mot de passe maître.
- Il s'agit de snapshots chiffrés, pas de synchronisation bidirectionnelle ni de sauvegarde des fichiers distants ouverts par SFTP. Si l'application est fermée avant la sauvegarde, les changements persistés sont détectés et sauvegardés à la prochaine ouverture avec coffre déverrouillé. Un client cloud externe doit toujours synchroniser lui-même les fichiers d'un dossier local choisi.

## Nouveautés 0.4.8-alpha — liens de dossiers Nextcloud

- Le champ SSO accepte la racine HTTPS de Nextcloud ou le lien d'un dossier Fichiers copié depuis le navigateur, par exemple `https://cloud.example.org/apps/files/personal/12345`.
- Une fois autorisé, le client utilise WebDAV SEARCH sur l'identifiant du dossier dans l'espace du compte authentifié. Une réponse ambiguë, hors de l'espace du compte, ou qui pointe vers un fichier est refusée. Le dossier exact est utilisé sans en créer un autre.
- Si vous indiquez seulement l'adresse du serveur, le dossier OrigamiShell par défaut est créé comme auparavant. Les champs WebDAV manuels sont repliés dans les options avancées.

## Nouveautés 0.4.7-alpha — éditeur de code, trousseau Linux et cloud flexible

- **Préférences → Général → Déverrouiller automatiquement le coffre au démarrage** : opt-in, après une première saisie du mot de passe maître. La clé dérivée est stockée dans le service Secret Service de la session Linux via `secret-tool` (`libsecret-tools` Debian/Ubuntu, `libsecret` Arch). Aucun mot de passe maître en clair sur disque. Un trousseau verrouillé ou indisponible impose le mot de passe maître ; le verrouillage manuel et le délai d'inactivité restent prioritaires pendant l'exécution. Pour éviter le délai, sélectionnez « Uniquement à la fermeture ». Cette option confie la sécurité de l'accès automatique au trousseau utilisateur ; elle ne protège pas contre un processus malveillant disposant déjà de l'accès à ce trousseau.
- **SFTP → Éditer** : véritable fenêtre indépendante CodeMirror, coloration selon le thème, Bash/Shell, Perl, Python, JavaScript/TypeScript, Rust, HTML, CSS, SQL, YAML, JSON, TOML et configuration, détection par extension ou shebang. Sélection multiligne, commenter/décommenter, recherche/remplacement (Ctrl+F), annuler/rétablir, indentation et Ctrl+S. Sauvegarde distante avec contrôle de révision et copie précédente ; confirmation en cas de fermeture avec modifications. Conservez la session SSH ouverte pour enregistrer. Texte UTF-8 limité à 1 Mio.
- **Sauvegarde cloud → Dossier local ou synchronisé** : choisissez un dossier existant (Nextcloud Desktop, Syncthing ou autre client), exportez un fichier .osb chiffré sans fournir de compte cloud dans OrigamiShell. Le client de synchronisation en assure le transfert. Restauration depuis un fichier .osb local.
- **Sauvegarde cloud → Nextcloud** : adresse HTTPS + « Autoriser dans le navigateur (SSO / MFA) ». Login Flow v2 avec autorisation côté navigateur ; le mot de passe d'application dédié est stocké dans le coffre, le dossier OrigamiShell est créé. La configuration WebDAV manuelle reste disponible. Révoquez l'appareil côté Nextcloud pour supprimer son autorisation serveur.
- Les sauvegardes sont ponctuelles et versionnées, pas une base active mise en commun ni une synchronisation bidirectionnelle. Le trousseau local n'est jamais exporté ; le mot de passe maître permet la restauration sur un autre ordinateur.

## Nouveautés 0.4.6-alpha — gestion SFTP et sauvegarde Nextcloud

- Dans le panneau distant du gestionnaire SFTP : barre d'actions et menu contextuel (clic droit) pour créer un fichier/dossier, éditer, renommer, déplacer et supprimer. Le déplacement utilise la requête SFTP v3 standard, qui refuse une destination existante ; il se fait sur le même serveur. Les suppressions sont confirmées et les dossiers non vides sont refusés. Édition de texte UTF-8 jusqu’à 1 Mio, sauvegarde de l'ancien contenu et contrôle de conflit.
- Délai du coffre réglable dans **Préférences → Général** : 5, 15, 30, 60 minutes ou uniquement à la fermeture. Par défaut : 30 minutes sans utilisation du coffre. Un verrouillage manuel reste possible.
- **Préférences → Sauvegarde cloud** : sauvegarde à la demande sur Nextcloud via WebDAV HTTPS. Créez un dossier dans Nextcloud, indiquez son URL WebDAV (ex. `https://cloud.example.org/remote.php/dav/files/demo/OrigamiShell`), le compte et un mot de passe d'application généré dans Nextcloud. Celui-ci peut être mémorisé dans le coffre et est lié à l'URL et au compte exacts.
- Chaque sauvegarde `.osb` est une nouvelle version (pas d'écrasement demandé), chiffrée avec la clé du coffre (Argon2id et XChaCha20-Poly1305, nonce indépendant et domaine d'authentification distinct). Elle contient la configuration et le coffre chiffré. Le mot de passe d'application n'est jamais passé en argument de curl. Certificat TLS vérifié ; pas de redirection HTTP.
- Restauration : saisissez le nom du fichier `.osb` et le mot de passe maître utilisé lors de sa création. Le logiciel vérifie l'archive, prépare ses fichiers dans un dossier privé et propose de les appliquer après confirmation et fermeture des sessions. Une copie des fichiers locaux précédents est conservée.
- Sauvegarde ponctuelle et restauration, **pas encore de synchronisation bidirectionnelle ni de planification automatique**. Aucun fichier actif du coffre n'est partagé en écriture. Les clés SSH uniquement référencées par un chemin local ne sont pas incluses, seules les clés réellement enregistrées dans le coffre le sont. Utilisez des comptes de recette avant de sauvegarder des accès sensibles.

## Nouveautés 0.4.5-alpha — mise à jour en un clic

- Détection du format réel : AppImage lancée ou exécutable appartenant au paquet Debian `origami-shell`. Pas de sélection DEB/AppImage lorsque le format est connu.
- Depuis **Préférences → Mises à jour**, le bouton **Mettre à jour** télécharge automatiquement le paquet compatible, vérifie sa taille, son SHA-256 et (DEB) ses métadonnées.
- **DEB** : installation APT via l'autorisation graphique Polkit (`pkexec`), ou PackageKit si disponible. Si l'autorisation est annulée/refusée ou si aucun installateur graphique n'est présent, le DEB vérifié est conservé et peut être ouvert ou installé manuellement. OrigamiShell ne collecte jamais le mot de passe administrateur.
- **AppImage personnelle** : remplacement atomique de l'AppImage actuelle sans privilège, avec sauvegarde de la précédente. Les AppImages non modifiables doivent être déplacées dans un dossier personnel.
- **Redémarrer OrigamiShell** : disponible seulement lorsque l'installation a été confirmée. Aucun redémarrage imposé ; le logiciel avertit si des sessions sont ouvertes et refuse de redémarrer pendant un transfert SFTP.
- Une installation issue des sources ou un autre format n'est jamais remplacé en silence. Une AppImage portable peut être téléchargée séparément. Les releases actuelles sont x86_64.
- L'empreinte GitHub assure l'intégrité, mais ne constitue pas une signature indépendante. L'installation système reste soumise à l'autorisation du système.

## Nouveautés 0.4.4-alpha — comptes du coffre
- Sélection d'un compte dans les fiches SSH/SFTP, remplissage automatique de son utilisateur et association persistante par identifiant, sans secret dans la configuration.
- Déverrouillage du coffre à la demande. Les mots de passe utilisent le canal askpass local à usage unique d'OpenSSH ; les clés privées utilisables sans phrase secrète utilisent un agent SSH isolé et temporaire.
- Pour un serveur inconnu, vérifiez l'empreinte en connexion manuelle (bouton cadenas dans la barre du terminal), puis reconnectez-vous avec le coffre. Les mots de passe liés exigent une clé d'hôte déjà connue et n'utilisent pas la configuration SSH personnalisée ; le mode manuel conserve celle-ci.
- Les clés protégées par phrase secrète et les méthodes clavier-interactives ne sont pas encore prises en charge par l'association automatique. Utilisez le mode manuel.

## Nouveautés 0.4.3-alpha — démarrage et première version des mises à jour

- **Préférences → Ouvrir OrigamiShell à l'ouverture de session Linux** : création/suppression d'une entrée XDG dans le dossier utilisateur. Le logiciel démarre après connexion à un environnement graphique compatible ; aucun root requis. Conservez l'AppImage dans un dossier permanent.
- **Mises à jour** : interrogation automatique des Releases GitHub au démarrage puis toutes les six heures, vérification manuelle et indicateur visible dans la barre supérieure. Le canal inclut les préversions alpha.
- Téléchargement direct des paquets Linux x86_64 du dépôt Maxime3d77/Origamishell. Contrôle de la taille et de l'empreinte SHA-256 fournie par GitHub avant toute installation ou mise à disposition du fichier. Aucun jeton requis.
- AppImage lancée depuis un dossier personnel accessible en écriture au seul propriétaire : remplacement atomique après confirmation, ancienne AppImage conservée sous le nom `.previous-VERSION`. Fermez et relancez l'application quand vos sessions sont terminées.
- DEB : téléchargement vérifié puis ouverture possible via le gestionnaire de paquets système (xdg-open), ou installation manuelle avec `sudo apt install /chemin/OrigamiShell_VERSION_amd64.deb`. Une installation système nécessite une autorisation administrateur.
- Le contrôle SHA-256 protège contre l'altération du téléchargement, mais **ne remplace pas une signature indépendante du mainteneur**. L'installation silencieuse et les mises à jour signées ne sont pas activées. Aucune commande distante ni session SSH n'est interrompue automatiquement.
- Les vérifications et téléchargements GitHub utilisent le moteur HTTPS natif Rustls, sans curl. Pour ouvrir graphiquement le DEB, xdg-utils est nécessaire.

![Préférences et mises à jour GitHub](docs/images/updates-preview.png)

*Aperçu avec une version disponible simulée.*

## Nouveautés 0.4.2-alpha — Graphite Melon et profils

- **Graphite Melon** : thème anthracite mat, jaune melon chaud et contraste adapté aux couleurs du terminal.
- **Thème par connexion** : choisissez une palette dans la fiche d'un serveur. Les terminaux de ce profil utilisent cette palette, y compris en écran partagé, sans changer l'apparence générale de l'application.
- Sans thème spécifique, le terminal suit les préférences globales. Changer la palette d'une connexion affecte ses terminaux ouverts sans reconnecter. L'effet CRT respecte le thème de chaque terminal.

| Graphite Melon | Deux thèmes simultanés |
| :---: | :---: |
| ![Graphite Melon](docs/images/graphite-melon.png) | ![Deux terminaux, deux palettes](docs/images/session-themes.png) |

*Captures d'écran de démonstration ; les sorties terminal sont simulées.*

## Nouveautés 0.4.1-alpha — thèmes

Galerie de thèmes avec aperçu des couleurs, application immédiate sans fermer les sessions et sauvegarde des préférences.

- **Night Circuit** : violet profond, néons cyan et rose.
- **Phosphor 77** : ambiance terminal rétro-futuriste vert phosphore, alertes rouges et ambre.
- **Amber Relay** : terminal rétro ambré.
- **Deep Ocean** : bleu abyssal et turquoise.
- **Sakura Dusk** : prune et rose poudré.
- **Midnight**, **Nord**, **Clair** : les thèmes d'origine, actualisés.

Texture CRT facultative sur les thèmes sombres, sans animation ni scintillement. La coloration sémantique suit chaque palette, sans écraser les couleurs ANSI déjà définies par le programme distant.

| Night Circuit | Phosphor 77 |
| :---: | :---: |
| ![Night Circuit](docs/images/night-circuit.png) | ![Phosphor 77](docs/images/phosphor-77.png) |

![Galerie de thèmes](docs/images/themes.png)

*Captures d'écran de démonstration ; les sorties terminal sont simulées.*

## Nouveautés 0.4.0-alpha

- **Gestionnaire SFTP à deux panneaux** : ordinateur local et serveur distant, chemins, filtres, sélections multiples et dossiers.
- Envoi et téléchargement de fichiers et d'arborescences complètes, via les flèches ou par glisser-déposer entre panneaux. Sélection native de fichiers également disponible.
- File de transferts avec progression, taille totale, débit moyen, erreurs individuelles et annulation. Aucun écrasement ou fusion de dossiers existants.
- Préparation de chaque arborescence avant transfert (10 000 éléments, 64 niveaux par sélection ; liens symboliques, fichiers spéciaux et noms non UTF-8/contrôles refusés). Les fichiers et dossiers créés ont des permissions privées ; les attributs de la source ne sont pas reproduits.
- En cas d'annulation, d'échec ou de délai d'une heure par sélection, les données partielles restent en place afin de ne pas supprimer automatiquement des fichiers. Vérifiez-les avant de relancer. La reprise partielle n'est pas encore implémentée.
- Logo placé en haut du README GitHub. Préversion DEB et AppImage publiée automatiquement dans Releases après réussite des deux builds.

## Nouveautés 0.3.0-alpha

- Nouveau logo origami / terminal, icônes applicatives Linux en 32, 128, 256 et 512 pixels, source SVG.
- **Explorateur SFTP graphique** : navigation, filtres, transferts locaux / distants avec dialogue natif, création de dossiers. La console SFTP reste disponible dans la barre du terminal.
- **Éditeur distant** UTF-8 : jusqu'à 1 Mio, sauvegarde préalable dans un fichier `.origami-backup-…`, contrôle SHA-256 des modifications concurrentes, renommage POSIX atomique avec conservation des permissions et des UID/GID lorsque le serveur le permet. Les ACL/xattrs et l'identité inode ne sont pas préservés ; ne pas éditer les fichiers qui exigent ces métadonnées.
- **Coloration sémantique** : succès, erreurs, avertissements, utilisateurs, IP et commentaires. Décorations visuelles uniquement des cellules sans couleur ANSI explicite ; désactivable dans les préférences. N'affecte ni les données reçues ni les applications plein écran.
- **Reconnexion automatique**, option désactivée par défaut : jusqu'à trois tentatives avec délais progressifs, uniquement après un message de rupture de transport reconnu et code 255. Aucune commande n'est rejouée.
- **Exécution multiserveur** : sélection des sessions ouvertes, confirmation nominative, résultats et codes de sortie indépendants (jusqu'à quatre en parallèle, délai local 30 s). Une commande distante peut continuer après expiration du délai.
- **Supervision** : CPU (échantillonnage sur une seconde), RAM disponible, disque racine, charge à 1/5/15 minutes et uptime Linux.

L'explorateur, l'éditeur et les outils distants nécessitent une session SSH ouverte et authentifiée. Sous Linux, ils réutilisent le socket ControlMaster OpenSSH privé. Sous Windows, le moteur natif partage la connexion authentifiée (coffre, mot de passe manuel, clé locale ou agent). Le mode OpenSSH avancé peut utiliser une seconde connexion par clé/agent uniquement ; la saisie interactive MFA n’est pas partagée avec les canaux graphiques. Les transferts ne remplacent jamais un fichier existant ; après une rupture, vérifiez l'éventuel fichier partiel. Les noms non UTF-8 ou contenant des caractères de contrôle ne sont pas manipulés. L'édition de liens symboliques et fichiers setuid/setgid est refusée.

## Nouveautés 0.2.0-alpha

- Coffre-fort local : mots de passe, clés SSH privées et notes.
- Mot de passe maître (12 caractères minimum), Argon2id (64 MiB, 3 itérations, 1 voie), XChaCha20-Poly1305, sel et nonce aléatoires.
- Verrouillage manuel et automatique réglable (30 minutes par défaut).
- Révélation volontaire et temporaire ; insertion manuelle du mot de passe dans une session SSH en cours, sans retour à la ligne.
- Enregistrement atomique dans `vault.json` (permissions 0600), détection des modifications du fichier et d'une authentification invalide.

Dans l'application, ouvrez le bouton **Coffre-fort**, créez votre phrase secrète et ajoutez vos entrées. Conservez une copie sécurisée de la phrase secrète : elle ne peut pas être récupérée. Le fichier chiffré peut être sauvegardé lorsque le coffre est verrouillé et OrigamiShell fermé. Ne faites pas de synchronisation concurrente du fichier actif et ne lancez pas plusieurs instances modifiant le coffre simultanément.

**Attention :** l'insertion d'un mot de passe ne reconnaît pas automatiquement les invites. Vérifiez le serveur et son invite avant de l'utiliser, pour éviter d'afficher le secret dans le terminal. Cette fonction ne valide pas la commande. L'association automatique des clés protégées par phrase secrète est prévue ultérieurement. Les secrets révélés ou saisis peuvent transiter brièvement dans la mémoire de l'interface ; le coffre n'a pas encore fait l'objet d'un audit de sécurité. Utilisez des secrets de test jusqu'à validation complète.

## Installation et dépendances (0.7.7)

Téléchargez les fichiers depuis [Releases](https://github.com/Maxime3d77/Origamishell/releases). Aucun compilateur requis.

- **Debian / Ubuntu / Mint** : `sudo apt install ./OrigamiShell_0.7.7_amd64.deb` (adaptez le nom exact). APT résout les dépendances du DEB.
- **AppImage (Debian, Ubuntu, Mint, Arch et Fedora)** : placez `install-origamishell-linux.sh`, l’AppImage, `SHA256SUMS.txt` et éventuellement `origamishell.png` dans le même dossier. Lancez `bash install-origamishell-linux.sh ./OrigamiShell_0.7.7_amd64.AppImage SHA256SUMS.txt` (adaptez le nom). Le script vérifie la somme, demande les droits seulement pour les paquets système du dépôt de la distribution, puis installe l’application dans le compte courant. Ne lancez pas le script AppImage sous sudo. Les sommes ne remplacent pas une signature.
- **Windows x64** : lancez le setup NSIS complet. Il contient le runtime WebView2 hors ligne et le client Microsoft Win32-OpenSSH (10.4.0.0p1-Preview, archive épinglée et SHA-256 vérifié à la compilation). Aucun téléchargement supplémentaire d’OpenSSH, ajout au PATH, installation de service SSH ou règle pare-feu. Les outils privés sont installés avec l’application dans `openssh/`. L’installation et les mises à jour restent par utilisateur ; une politique de sécurité Windows peut néanmoins bloquer un EXE non signé. Pour compiler sous Windows depuis les sources, exécutez d’abord `scripts/prepare-openssh-windows.ps1`.
- **Dépendances** : contrôle des outils effectivement utilisés par OrigamiShell. Un service de trousseau Linux (GNOME Keyring ou équivalent Secret Service) doit être actif pour le souvenir du coffre ; le script ne remplace pas le trousseau existant. `tmux` doit être installé côté serveur distant si cette option est activée.

RDP Windows : le partage de lecteurs (ex. `D,E`) est désactivé par défaut et demande une confirmation à chaque connexion. Il rend le lecteur entier accessible au poste distant, pas un dossier précis. Les politiques Windows et serveur peuvent refuser la redirection. Le RDP peut être intégré ou séparé. Le bouton **Parcourir…** dans le panneau local SFTP ouvre le sélecteur natif de dossier (lecteurs, clés USB, chemins disponibles).

## Compiler sur Debian 12/13, Ubuntu 22.04/24.04 ou Mint compatible

Installer d'abord les dépendances système (nécessite root une fois seulement) :

```bash
sudo apt update
sudo apt install -y build-essential curl pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf openssh-client curl xdg-utils
```

Installer Node.js 22 LTS ou 24 LTS depuis une source de confiance ; installer Rust stable avec les instructions officielles de [rustup.rs](https://rustup.rs/). Vérifier que `node`, `npm`, `cargo` sont accessibles et relancer son shell après installation.

```bash
cd origamishell
./scripts/build.sh binary
./scripts/install-user.sh
~/.local/bin/origamishell
```

Le script installe un binaire compilé pour la distribution locale dans `~/.local/bin` et crée une entrée de menu. Le script demande les droits administrateur pour les dépendances système uniquement ; l’application reste installée dans le compte courant.

Pour produire les autres formats :

```bash
./scripts/build.sh appimage
./scripts/build.sh deb
./scripts/build.sh rpm
```

Les paquets sont dans `src-tauri/target/release/bundle/`. L'AppImage doit être compilée sur une distribution suffisamment ancienne pour les cibles visées ; elle dépend aussi de certains composants du système (FUSE si nécessaire, OpenSSH). Installer une AppImage locale (droits administrateur uniquement pour les dépendances) :

```bash
./scripts/install-user.sh /chemin/vers/OrigamiShell.AppImage
```

### Arch / Manjaro

```bash
sudo pacman -S --needed base-devel pkgconf webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg openssh patchelf nodejs npm
```

Installer Rust stable avec rustup, puis lancer les scripts ci-dessus en mode `binary` ou `appimage`. Les noms de certains paquets peuvent varier selon les dépôts actifs.

### Fedora

```bash
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libayatana-appindicator-gtk3-devel librsvg2-devel openssh-clients patchelf nodejs npm
```

Installer Rust stable, puis `./scripts/build.sh binary`. Les paquets exacts doivent être vérifiés selon la version Fedora.

## Développement

```bash
npm ci
npm run tauri dev
npm test
cargo test --locked --manifest-path core/Cargo.toml
```

`npm run dev` seul ouvre uniquement l'interface d'aperçu ; aucune connexion réelle ne peut être lancée dans un navigateur. Utiliser Tauri pour communiquer avec le moteur Rust.

## Sécurité / limites de l'alpha

- Le coffre-fort chiffré local est disponible. La prise en charge des clés protégées par phrase secrète, la synchronisation Nextcloud bidirectionnelle et les signatures indépendantes des mises à jour restent **non implémentées** dans cette version.
- OpenSSH utilise les réglages utilisateur et son fichier known_hosts. La vérification des empreintes est imposée en mode interactif ; vérifier l'empreinte auprès de l'administrateur avant d'accepter un serveur.
- Les données reçues sont affichées par xterm.js et ne sont jamais interprétées comme du HTML.
- Aucun historique de saisie n'est enregistré par OrigamiShell ; le shell distant peut enregistrer son propre historique.
- Le stockage de la liste des serveurs est local et non chiffré. Ne jamais renseigner de mot de passe dans le nom ou les autres métadonnées.
- Les couleurs ANSI explicites sont conservées ; les surlignages sémantiques sont une option visuelle locale.
- L'état « processus actif » ne garantit pas que l'authentification SSH est terminée.
- La reconnexion manuelle ou automatique ouvre une nouvelle session. Ni les commandes ni leur résultat ne sont rejoués.

## Roadmap

- 0.3 : SFTP graphique, édition distante, supervision, multiserveur, couleur intelligente.
- 0.4 : gestionnaire de fichiers à deux panneaux, transferts d'arborescences, file et progression.
- 0.5 : synchronisation Nextcloud/WebDAV bidirectionnelle, gestion des conflits et planification des sauvegardes.
- 0.6 : clés protégées par phrase secrète, bastions et tunnels, commandes enregistrées.
- 0.9 : signature indépendante des mises à jour GitHub, tests multi-distributions, version anglaise.

## Licence

GPL-3.0-or-later. Voir LICENSE. Les bibliothèques conservent leurs licences respectives.

## Télécharger un paquet déjà compilé

Consultez [Releases](https://github.com/Maxime3d77/Origamishell/releases) pour les préversions et leurs sommes SHA-256. Si la dernière compilation est encore en cours, utilisez une préversion précédente.

L'onglet [Actions](https://github.com/Maxime3d77/Origamishell/actions) génère les paquets Linux x86_64 DEB et AppImage à chaque commit sur `main`. Ouvrez le dernier build réussi, puis téléchargez l'artefact correspondant. GitHub distribue les artefacts sous forme de ZIP : extrayez le paquet avant installation.

Debian / Ubuntu / Mint :

```bash
sudo apt install ./OrigamiShell*.deb
```

AppImage (sans root si les dépendances d'exécution sont déjà présentes) :

```bash
chmod +x OrigamiShell*.AppImage
./OrigamiShell*.AppImage
```

Ces fichiers sont des préversions alpha : testez-les d'abord sur une machine de recette. Les sommes SHA-256 permettent de contrôler l'intégrité, mais ne remplacent pas une signature ; les paquets ne sont pas encore des mises à jour signées.

## Politique cryptographique post-quantique (0.7.6)
Le coffre et ses archives locales/cloud conservent XChaCha20-Poly1305 (256 bits) et Argon2id. Ce n’est ni une certification ni une garantie contre un poste compromis ou un mot de passe faible.
- Dans chaque profil **Échange de clés**, Préférer (par défaut) place les échanges hybrides disponibles en priorité et autorise un repli classique ; Obligatoire limite SSH/SFTP aux algorithmes hybrides ML-KEM ou SNTRUP. Un ancien client/serveur incompatible est refusé. Sous Windows, le moteur natif affiche l’échange initial réellement négocié ; avec OpenSSH, le badge représente la politique demandée, pas un résultat confirmé. L’authentification serveur/utilisateur RSA/Ed25519 n’est pas post-quantique.
- Nextcloud : dans Sauvegarde cloud, TLS post-quantique obligatoire impose TLS 1.3 et uniquement X25519MLKEM768 aux opérations WebDAV (Rustls/AWS-LC intégré, certificats racines du système, sans curl ni OpenSSL externe). Le serveur doit supporter le groupe. Autoriser Nextcloud AVANT d’activer l’option ou utiliser un mot de passe d’application. Le navigateur SSO et les clients de dossiers synchronisés ne peuvent pas être contrôlés par OrigamiShell. Aucun repli automatique en mode obligatoire.
- RDP : ni mstsc ni la configuration FreeRDP actuelle ne permettent de garantir ce groupe cryptographique. Obligatoire bloque la connexion avant authentification ; Préférer accepte RDP conventionnel. Le mode intégré 0.7.6 utilise le même client Windows, sans modifier la politique cryptographique RDP.
