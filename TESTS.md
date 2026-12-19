# Vérifications de l'alpha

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
