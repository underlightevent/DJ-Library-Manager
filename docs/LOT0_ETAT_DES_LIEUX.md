# Lot 0 — État des lieux (30 novembre 2026)

État de l'application en version 0.9.15, avant la phase décrite dans `docs/PHASE_MISE_A_JOUR.md`. Aucun code n'a été modifié pour ce lot.

## 1. Fonctions citées comme « existantes » par la phase

| Fonction citée | Existe ? | Nom réel dans l'application | Ce qui manque |
| --- | --- | --- | --- |
| Liste de téléchargement (liste d'achats) | **Oui** | « Liste d'envies » de la veille musicale (Sorties) ; table `wishlist`, commandes `wishlist_list` / `wishlist_count`, module `watch` | Rien pour B1 : elle garde déjà l'ISRC et une clé de rapprochement ; un morceau arrivé dans l'Inbox y est déjà reconnu et coché. À renommer « Liste de téléchargement » dans les textes si tu le souhaites. |
| Fiche événement et déroulé | **Non** | — | Aucune notion d'événement, de déroulé, de lieu ni de client. Les lots qui s'y rattachent (C1 sources de panneau, D1 « Joindre à la fiche événement », D2 « une set list par moment du déroulé », « joués récemment au même lieu ») ne pourront pas utiliser ce lien tant qu'elle n'existe pas. |
| Liste « à ne pas jouer » | **Non** | — | Aucune liste de morceaux bannis. D2 prévoit de l'ajouter automatiquement aux bannissements : impossible sans elle (les bannissements du formulaire D2 restent possibles). |
| Historique des soirées | **En partie** | Historique d'écoute importé de Rekordbox (Réglages › Outils du DJ › importer l'historique) ; table `plays` (date, source) ; filtre « Joué » de la bibliothèque | Pas de notion de soirée ni de lieu : chaque écoute est une date seule. Les morceaux joués par la future lecture continue (C2) pourront s'y inscrire. |
| Énergie de 1 à 10 | **Oui** | Analyse BPM / tonalité / énergie ; table `analysis`, colonne « Énergie » | Rien. C'est une estimation calculée. |
| Notes de transition | **Non** | — | Pas de notes ni de commentaires sur une transition. Le plus proche : les **réglages d'enchaînement** d'un set (version 0.9.11, table `set_mixes` : calage, longueur, BPM), sans note ni commentaire. Base possible pour E. |
| Analyse du volume | **Oui** | Volume perçu (LUFS) ; table `loudness` (volume intégré, crête vraie) | Rien pour C2. |
| Import du XML Rekordbox | **Oui** | Réglages › Rekordbox › « Réimporter le XML… » ; tables `rekordbox_tracks`, `rekordbox_import` ; badge « RB » ; mode protégé | **Les grilles (`TEMPO`) et repères (`POSITION_MARK`) du XML ne sont pas gardés** : seul le rapprochement des morceaux l'est. C2 (repères de fondu) et E (grilles, hot cues) en ont besoin. À ajouter à l'import. |
| Empreintes audio | **Oui** | Empreinte du flux audio (`tracks.audio_hash`, doublons) et empreinte acoustique AcoustID (table `fingerprints`) | Rien. Pas d'empreinte dans les dossiers cloud (choix de la version 0.9.14). |
| Lecteur | **Oui** | Lecteur du bas ; module `audio::player` (rodio / cpal), extraits de 30 s Deezer / Apple, boucles, écoute d'enchaînement | **Une seule sortie audio** (périphérique par défaut). La sortie casque séparée de C2 est entièrement à créer. |

## 2. Briques partagées de la phase

| Brique | Existe déjà ? | Point de départ | Ce qui manque |
| --- | --- | --- | --- |
| Registre d'actions (A1) | **Non** | Une liste d'actions avec identifiant et libellé existe pour le menu « … » et la palette de commandes (`App.tsx`, `CommandPalette`) ; les raccourcis sont codés à part dans environ 18 écouteurs clavier | Un registre unique (outil, portée, description, raccourcis modifiables), l'écran Réglages › Raccourcis, l'aide-mémoire. |
| Normalisation du texte (A2) | **En partie** | `tags::text::comparable` (minuscules, sans accents ni ponctuation) ; recherche plein texte SQLite FTS5 en `unicode61 remove_diacritics` (recherche par préfixe) | Ligatures (œ, ß), équivalences « & / and / et », « feat. / ft. », tolérance aux fautes (trigrammes, distance d'édition), « Vouliez-vous dire… », translittération et champ « Nom latin ». |
| Arborescence de genres (A3) | **En partie** | Catalogue des genres de la version 0.9.10 (Réglages › Genres, table `genres`) : liste **à plat**, saisie sans doublons, renommage / fusion avec correction des tags | Les niveaux (famille, genre, sous-genre), les propositions de rattachement à valider, le filtre « inclure les sous-genres ». L'arbre doit se greffer sur ce catalogue (comme le demande la phase). |
| Modèle de filtres (A4) | **En partie** | Règles des filtres intelligents (`Rules` / `Rule`, `playlists.rules`) ; filtres actuels de la bibliothèque (format, note, étiquette, joué, tri) | Un modèle unique couvrant tous les critères de A4 (année, genre en arbre, langue, BPM, tonalité, énergie, durée, qualité, date, lecture, divers), avec compteurs en direct et exclusions. |
| Appariement (B1) | **En partie** | Clé artiste + titre de la veille musicale (`watch::match_key`), reconnaissance des morceaux arrivés dans l'Inbox ; rapprochement des morceaux Rekordbox ; doublons | Une brique unique avec ISRC, artiste / titre / version normalisés, durée à 3 s près, score approché et les quatre statuts (Présent, Autre version, Incertain, Manquant). |
| Moteur audio à deux sorties (C2) | **Non** | Le lecteur actuel (une sortie) | Sortie principale + sortie casque, priorités entre lecture continue, Studio et lecteur. |
| Contenus d'aide (F) | **En partie** | Écran **Notice** (version 0.9.5) : le guide complet, sommaire et recherche sans accents | Visites guidées, bulles « ? », astuces, panneau Nouveautés, recherche tolérante aux fautes, boutons « Essayer ». |

## 3. Fonctions citées au passage dans les lots

| Fonction | État |
| --- | --- |
| Palette de commandes | Existe (Ctrl+K) |
| Mode protégé Rekordbox | Existe (pas de renommage ni de déplacement automatique d'un morceau présent dans Rekordbox) |
| Classement de qualité des fichiers | Existe (choix du fichier à garder dans les doublons ; contrôle qualité) |
| Liens magasins Beatport, Bandcamp, Juno | Existent (veille musicale) |
| Recherche en ligne Deezer + iTunes, extraits 30 s | Existent (recherche des tags et lecteur) ; pas de recherche universelle mêlant les trois sources |
| Règles de nettoyage des titres YouTube | Existent en partie (nettoyage des noms de fichiers : « Official Video », « [HD »…) — à vérifier sur des titres de vidéos en D1 |
| Générateur de set | **Existe** (Sets › Générer un set : durée, courbe d'énergie, tempo ; `prep::similar::generate`) : D2 doit **l'étendre**, pas en créer un second |
| Essai d'enchaînement de deux morceaux | **Existe** (version 0.9.11 : calage, longueur, BPM du mélange, réglages gardés par set) : E doit s'appuyer dessus |
| Étiquettes (« warm-up », « peak »…) | Existent (étiquettes personnelles) ; pas d'étiquettes de moment prédéfinies |
| Langue d'un morceau | **Non** comme champ : seule la langue des **paroles** trouvées en ligne est gardée (table `lyrics`, une langue). Le champ « Langue » multiple de A4 est à créer. |
| Explicite, provenance, champs personnalisés | N'existent pas |
| Module MIDI | N'existe pas |
| Lecture continue, Studio, vue partagée | N'existent pas (seule la séparation de fenêtres du système) |
| Grilles et repères | Les grilles sont **calculées** par l'analyse de structure (version 0.9.0) et exportées dans le XML ; celles **venant de Rekordbox** ne sont pas importées (voir § 1) |

## 4. Points qui demandent ta décision avant les lots concernés

1. **Fiche événement, liste « à ne pas jouer », notes de transition** n'existent pas. La phase dit de le signaler sans en créer une version. Choix possibles : un lot préalable pour les créer, ou retirer de C1, D1, D2 et E ce qui s'y rattache.
2. **Lot E et versions récentes** : l'essai d'enchaînement réglable (0.9.11) et le DJ edit couvrent une partie du besoin. E les remplacera-t-il, ou s'ajoutera-t-il à côté ?
3. **Import des grilles et repères Rekordbox** (nécessaire à C2 et E) : à intégrer dans le lot C2 ou dans un petit lot à part.
4. **Bibliothèque partagée (0.9.14)** : chaque nouvelle donnée (arbre des genres, langue, notes de transition, raccourcis ?) devra aussi être partagée entre ordinateurs : à préciser lot par lot.
