# Idées hors phase

Idées notées en chemin, à discuter avant de les réaliser.

- Phase 0 : afficher le raccourci réel (Ctrl ou Cmd) dans les infobulles selon le système. Aujourd'hui l'infobulle du panneau de détail indique toujours « Ctrl+I ».
- Phase 0 : barre de titre intégrée sous Windows, quand Tauri saura afficher les boutons natifs par-dessus le contenu (voir DECISIONS D-007).
- Phase 1 : option « calculer les formes d'onde dès l'indexation ».
- Phase 1 : écran de réglage de la table de remplacement des caractères interdits.
- Phase 1 : indicateur « en cours de lecture » dans le tableau (sans utiliser la couleur d'accent).
- Phase 2 : règle « Après validation, déplacer vers [dossier] » pour l'Inbox (désactivée par défaut selon le cahier des charges).
- Phase 2 : glisser une image depuis un navigateur web vers la pochette (aujourd'hui : fichier, presse-papiers, Explorateur / Finder).
- Phase 3 : réglage de la taille minimale d'une pochette correcte (aujourd'hui 500 px).
- Phase 4 : installation automatique des mises à jour (module « updater » de Tauri ; demande une clé de signature des mises à jour, voir docs/SIGNATURE.md).
- Phase 4 : export XML qui recrée les filtres intelligents comme « playlists intelligentes » de Rekordbox (format partiellement documenté).
- Réparer les champs de date ID3 abîmés (TDRC, TDEN… mal formés, environ 0,5 % des fichiers de l'utilisateur) : aujourd'hui l'écriture des tags de ces fichiers est refusée par sécurité. Idée : action « Réparer » avec aperçu, qui remplace seulement ces dates illisibles.
- Veille musicale (demandée par l'utilisateur le 27/11/2026, à cadrer avant de développer) : classements par pays (flux RSS d'Apple Music, classements Deezer), nouvelles sorties par label (MusicBrainz, Discogs) ou par pays (Apple Music), ajout à une « liste d'envies » avec lien d'achat ; un morceau de la liste arrivé dans l'Inbox serait reconnu et coché. Le téléchargement de musique lui-même reste hors périmètre (cahier des charges) : seulement des liens vers les boutiques.
- Phase 5 : Tidal (compte lié depuis 0.9.37, import de playlists depuis 0.9.39) : liste d'envies et ajout à une playlist Tidal comme pour Spotify ; Discogs pour les sorties de label (clé gratuite).
- Phase 6 : écrire les étiquettes personnelles dans le champ « commentaire » pour Rekordbox (en option) ; affiner l'analyse de tonalité (modèle entraîné, sous licence permissive).
- Phase 8 : séparation des pistes accélérée par la carte graphique (DirectML sous Windows, CoreML sur Mac) ; fondu entre fenêtres de 7,8 s.
- Phase 8 : vérifier sur une copie de bibliothèque Rekordbox ce que l'import XML fait des repères d'un morceau déjà présent.
- Phase 8 : détection automatique des changements de tempo (aujourd'hui saisis à la main dans l'outil Structure) ; détection du premier temps quand le morceau ne commence pas sur une mesure.
- DJ edit : caler le début de la grille à la main (« le premier temps est ici »), en plus du BPM de l'edit ; tenir compte des changements de tempo saisis dans l'outil Structure.
- Sets : coupure des basses pendant le mélange (« bass swap ») ; export des réglages d'enchaînement vers les repères des logiciels DJ.
- Engine DJ : export direct dans sa base (aujourd'hui : M3U8), si un format d'import officiel existe.
- Cloud : retrait d'étiquettes partagé (aujourd'hui seulement les ajouts) ; libérer l'espace d'un morceau après écoute (le remettre « en ligne seulement ») ; connexion directe aux comptes (sans application du service).
- Mac : icônes par format de fichier audio (fichiers .icns et déclaration dans Info.plist) ; vérifier sur un vrai Mac l'installation de la mise à jour signée (0.9.37).
- Remaster et conversion : MP3 320 kbit/s en place depuis 0.9.37 (audio2mp3-core) ; à réévaluer si un encodeur permissif plus fidèle apparaît. Conversion sans perte vers FLAC (le codeur est maintenant dans l'application).
- Sécurité d'accès (demandée par l'utilisateur le 30/11/2026, à cadrer avant de développer) : une clé unique par utilisateur, activable sur 2 ordinateurs au plus en même temps. Demande un service en ligne qui compte les ordinateurs actifs (service de licences existant ou petit serveur à nous), un bouton « Libérer cet ordinateur », et un fonctionnement hors ligne garanti pendant les soirées (vérification périodique avec délai de grâce). Le code source est aujourd'hui public sur GitHub : à rendre privé, sinon n'importe qui peut recompiler l'application sans la vérification.
- Suppression du silence : prise en charge du M4A / OGG / OPUS (demande une coupe sans réencodage dans ces conteneurs) ; annulation par Ctrl+Z (aujourd'hui : restauration depuis la Quarantaine).
- Déplacement entre deux disques : annulation par Ctrl+Z (aujourd'hui : l'original reste restaurable depuis la Quarantaine).
- Archives .zip : prise en charge des archives ZIP64 (plus de 4 Go) et des archives protégées par mot de passe (aujourd'hui laissées telles quelles).
- Mac : renommer le fichier « DJ Library Manager.app » en « Noise.app » lors de la mise à jour (aujourd'hui seul le nom affiché change) ; vérifier sur un vrai Mac.
- Comptes de streaming : Apple Music (programme développeur Apple payant, clé MusicKit) à ajouter après essai sur un vrai compte ; vérifier que SoundCloud accepte l'adresse de retour 127.0.0.1 ; Google limite à 7 jours la connexion tant que le projet est « en test » (le publier évite de relier le compte chaque semaine) ; ajout de morceaux aux playlists SoundCloud / YouTube (l'import existe depuis 0.9.39) ; vérifier sur de vrais comptes Tidal, SoundCloud et YouTube la lecture des morceaux d'une playlist (écrite d'après les documentations, essayée seulement sur des réponses d'exemple) ; réimport automatique d'une playlist suivie (morceaux ajoutés depuis la dernière fois).
