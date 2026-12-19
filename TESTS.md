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
