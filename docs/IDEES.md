# Idées hors phase

Idées notées en chemin, à discuter avant de les réaliser. Mise à jour pour la version 0.9.40 (les idées réalisées ont été retirées ; voir CHANGELOG.md).

- Phase 0 : barre de titre intégrée sous Windows, quand Tauri saura afficher les boutons natifs par-dessus le contenu (voir DECISIONS D-007).
- Phase 4 : export XML qui recrée les filtres intelligents comme « playlists intelligentes » de Rekordbox (format partiellement documenté).
- Phase 6 : affiner l'analyse de tonalité (modèle entraîné, sous licence permissive).
- Phase 8 : séparation des pistes accélérée par la carte graphique (DirectML sous Windows, CoreML sur Mac) ; fondu entre fenêtres de 7,8 s.
- Phase 8 : vérifier sur une copie de bibliothèque Rekordbox ce que l'import XML fait des repères d'un morceau déjà présent (y compris les repères d'enchaînement des sets, 0.9.40).
- Phase 8 : détection automatique des changements de tempo (aujourd'hui saisis à la main dans l'outil Structure) ; détection automatique du premier temps quand le morceau ne commence pas sur une mesure (à la main dans DJ Edit depuis 0.9.40).
- DJ edit : tenir compte des changements de tempo saisis dans l'outil Structure.
- Engine DJ : export direct dans sa base (aujourd'hui : M3U8), si un format d'import officiel existe.
- Cloud : retrait d'étiquettes partagé (aujourd'hui seulement les ajouts) ; connexion directe aux comptes (sans application du service) ; « libérer l'espace » pour Google Drive et Dropbox si ces services l'ouvrent aux autres applications.
- Mac : vérifier sur un vrai Mac l'installation de la mise à jour signée (0.9.37), les icônes par format (0.9.40), « libérer l'espace » avec iCloud Drive (0.9.40) ; renommer le fichier « DJ Library Manager.app » en « Noise.app » lors de la mise à jour (aujourd'hui seul le nom affiché change).
- Remaster et conversion : MP3 320 kbit/s en place depuis 0.9.37 (audio2mp3-core) ; à réévaluer si un encodeur permissif plus fidèle apparaît.
- Sécurité d'accès (demandée par l'utilisateur le 30/11/2026, à cadrer avant de développer) : une clé unique par utilisateur, activable sur 2 ordinateurs au plus en même temps. Demande un service en ligne qui compte les ordinateurs actifs (service de licences existant ou petit serveur à nous), un bouton « Libérer cet ordinateur », et un fonctionnement hors ligne garanti pendant les soirées (vérification périodique avec délai de grâce). Le code source est aujourd'hui public sur GitHub : à rendre privé, sinon n'importe qui peut recompiler l'application sans la vérification.
- Suppression du silence : prise en charge du M4A / OGG / OPUS (demande une coupe sans réencodage dans ces conteneurs).
- Archives .zip protégées par mot de passe (aujourd'hui laissées telles quelles ; voir DECISIONS D-934).
- Comptes de streaming : Apple Music (programme développeur Apple payant, clé MusicKit) à ajouter après essai sur un vrai compte ; vérifier que SoundCloud accepte l'adresse de retour 127.0.0.1 ; Google limite à 7 jours la connexion tant que le projet est « en test » (le publier évite de relier le compte chaque semaine) ; ajout de morceaux aux playlists Tidal (liste d'envies → playlist Tidal), SoundCloud et YouTube : demande des droits d'écriture (comptes à relier) et un essai sur de vrais comptes ; vérifier sur de vrais comptes Tidal, SoundCloud et YouTube la lecture des morceaux d'une playlist et le suivi des playlists (0.9.40).
- Discogs (0.9.40) : vérifier avec un vrai jeton (écrit d'après la documentation, essayé sur des réponses d'exemple).
