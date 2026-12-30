# Décisions techniques

Choix non prévus par le cahier des charges, ou précisions, avec leur raison.

## Phase 0

### D-001 · Versions des outils
Tauri 2.12, React 19, Vite 8, i18next 27, lucide-react 1.81. TypeScript **5.9** plutôt que la 7.0 toute récente : la 5.9 est la plus éprouvée avec Vite et Vitest ; passer à la 7 plus tard ne demandera pas de changer le code.

### D-002 · Identifiants
- Nom technique : `dj-library-manager` (paquets npm et Rust, exécutable).
- Nom affiché : « DJ Library Manager ».
- Identifiant système : `com.dj-library-manager.desktop`. Il fixe l'emplacement des données de l'application : le changer plus tard déplacerait la base (prévoir une migration ce jour-là).

### D-003 · Migrations de la base
Écrites à la main dans `src-tauri/src/db.rs`, numérotées, version rangée dans `PRAGMA user_version`. Pas de bibliothèque de migrations : il y a peu de besoins et cela évite une dépendance.
- Chaque migration tourne dans sa propre transaction : une coupure au milieu laisse la base à l'étape précédente.
- Avant de migrer une base existante, une copie `library.before-vN.sqlite` est faite avec `VACUUM INTO`.
- Une base créée par une version plus récente de l'application est refusée (jamais modifiée).
- Mode WAL pour que les lectures ne bloquent pas les écritures.
- La sauvegarde quotidienne (7 copies) et l'export/import de la base arrivent en Phase 1, avec les premières vraies données.

### D-004 · Démarrage sans base
Si la base ne peut pas s'ouvrir, l'application démarre quand même et affiche un bandeau d'erreur en français, plutôt que de se fermer sans explication.

### D-005 · Journal local
Extension officielle `tauri-plugin-log` : fichier `dj-library-manager.log` dans le dossier de journaux du système, 2 Mo maximum par fichier, 5 anciens fichiers gardés. Les erreurs de l'interface et les plantages y sont aussi écrits. Le « rapport de diagnostic » reprend les 200 dernières lignes.

### D-006 · Réglages validés par le cœur
Le cœur n'accepte que des clés et des valeurs connues (`theme` : light/dark/system ; `language` : fr/en). Le thème est aussi gardé dans le stockage local de l'interface, uniquement pour éviter un éclair blanc au démarrage ; la base reste la référence.

### D-007 · Barre de titre
- macOS : barre de titre intégrée (`titleBarStyle: Overlay`), boutons natifs à gauche, au-dessus de la barre latérale.
- Windows : barre de titre native conservée pour l'instant. Tauri ne sait pas encore afficher les boutons natifs Windows par-dessus le contenu ; les redessiner nous-mêmes imiterait mal le système (accrochage des fenêtres de Windows 11, etc.). À revoir en Phase 4.
- Taille et position de la fenêtre mémorisées par l'extension officielle `tauri-plugin-window-state`.

### D-008 · Raccourcis du navigateur intégré
Désactivés : F5, Ctrl/Cmd+R (rechargement), Ctrl/Cmd + / − / 0 et Ctrl+molette (zoom), Ctrl/Cmd+P, S, U, G, J, Alt+flèches. Le zoom par raccourci est aussi coupé dans la configuration de la fenêtre. Menu contextuel du navigateur désactivé en version finale.

### D-009 · Une seule chaîne de compilation
Un seul fichier `.github/workflows/build.yml` : tests et installateurs à chaque modification, et publication dans Releases quand une étiquette `vX.Y.Z` est poussée. Installateurs : `.exe` (NSIS, installation pour l'utilisateur courant, sans droits administrateur) et `.msi` pour Windows ; `.dmg` universel pour macOS 12+.

### D-010 · Signature
- macOS : signature ad hoc (`signingIdentity: "-"`) tant qu'il n'y a pas de Developer ID.
- Signature officielle préparée dans la CI, activée automatiquement dès que les secrets existent (voir `docs/SIGNATURE.md`).

### D-011 · Contrôle des licences
Deux scripts vérifient à chaque compilation les licences de toutes les dépendances : `scripts/check-licenses.mjs` (JavaScript livré) et `scripts/check-rust-licenses.mjs` (toutes les crates Rust, toutes plateformes). La compilation échoue si une licence non permise apparaît.
Licences acceptées en plus de la liste du principe 12, toutes permissives et compatibles avec un partage de l'application : **MIT-0** et **0BSD** (variantes de MIT/BSD sans obligation de citation), **Apache-2.0 WITH LLVM-exception** (Apache avec une exception plus permissive), **Unicode-3.0** (données Unicode utilisées par la gestion des adresses web). SQLite, intégré à l'application, est dans le **domaine public**.

### D-012 · Pas de base lue en dehors du dossier de données
La base vit dans le dossier de données de l'application (`%APPDATA%\com.dj-library-manager.desktop\` sous Windows, `~/Library/Application Support/com.dj-library-manager.desktop/` sous macOS), jamais sur le disque de musique.

## Phase 1

### D-101 · Écriture WAV et AIFF au niveau des blocs
lofty ignore les entrées RIFF INFO qui ne sont pas en UTF-8 (fréquent pour des WAV tagués sous Windows) : les réécrire les ferait disparaître, contraire au principe 7. Pour WAV et AIFF, l'application relit et réécrit elle-même les blocs du fichier (`src-tauri/src/tags/chunks.rs`) : chaque bloc est recopié octet pour octet, seuls les blocs `LIST/INFO` et `id3` sont remplacés. Le bloc audio (`data`, `SSND`) n'est jamais modifié. Lecture des textes RIFF INFO : UTF-8 s'il est valide, sinon Windows-1252. Les WAV de plus de 4 Go (RF64) sont refusés à l'écriture.

### D-102 · Hash audio calculé après l'indexation
Le hash du flux audio oblige à lire le fichier entier : sur un disque USB, 10 000 WAV représentent plusieurs centaines de Go, impossible en 5 minutes. L'indexation ne lit donc que les en-têtes et les tags (rapide) ; les hash sont calculés ensuite, en tâche de fond, un fichier à la fois, avec progression et Annuler. Un fichier modifié (taille ou date) voit son hash recalculé. Le hash porte sur les paquets audio démultiplexés par Symphonia (sans décodage) : tags, pochettes et autres blocs n'y entrent pas.

### D-103 · Tableau virtualisé sans TanStack Table
Le tableau utilise TanStack Virtual (lignes virtualisées) avec une grille CSS écrite pour l'application, sans TanStack Table : le tri, les filtres et la recherche sont faits par la base SQLite (rapide sur 100 000 morceaux), et la grille doit seulement afficher, redimensionner et réordonner les colonnes. Le tableau ne charge que la liste ordonnée des identifiants, puis les lignes visibles par paquets de 400.

### D-104 · Préférences d'affichage du tableau
Largeur, ordre et visibilité des colonnes sont gardés dans le stockage local de l'interface : ce sont des préférences d'affichage, sans conséquence sur les fichiers. Les réglages qui comptent (thème, langue, densité, notation des tonalités) restent dans la base.

### D-105 · Identification des disques
Windows : numéro de série du volume (`GetVolumeInformationW`), qui ne change pas avec la lettre de lecteur. macOS : `VolumeUUID` donné par `diskutil`. Les chemins des morceaux sont enregistrés par rapport à la racine du disque. Les disques sont revérifiés toutes les 4 secondes ; un disque rebranché déclenche une réindexation incrémentale de ses dossiers. Les fichiers « ._ » créés par macOS sur les disques exFAT, les fichiers cachés et le dossier `_Quarantaine` sont ignorés.

### D-106 · Fichiers disparus
Un fichier absent lors d'une indexation complète est marqué « manquant », jamais effacé de la base (il garde ses informations et ses champs verrouillés). S'il réapparaît, il redevient normal. Si le parcours d'un dossier rencontre une erreur d'accès, rien n'est marqué manquant.

### D-107 · Recherche
Index plein texte FTS5 (titre, version, artistes, album, genre, nom de fichier), insensible aux accents. Chaque mot tapé est un début de mot, tous doivent être présents. Mesuré : quelques millisecondes sur 100 000 morceaux (test automatique).

### D-108 · Manifeste Windows
Le composant de boîte de dialogue « Choisir un dossier » exige un manifeste Windows (contrôles communs v6). Il est intégré par l'éditeur de liens à l'application et aux programmes de test (`src-tauri/windows-app-manifest.xml`), sinon les tests refusent de démarrer sous Windows.

### D-109 · Journal
Les bibliothèques audio (Symphonia, lofty) écrivent une ligne par fichier lu : seules leurs erreurs sont gardées dans le journal.

### D-110 · Variables de développement
Dans les versions de développement uniquement (jamais dans les installateurs) : `DJLM_DEV_DATA_DIR` utilise une base séparée et `DJLM_DEV_ADD_ROOT` ajoute un dossier au démarrage, pour les essais automatiques sans toucher aux données de l'utilisateur.

### D-111 · Fichiers audio de test
Les fichiers de test sont fabriqués par le code (`src-tauri/src/testdata.rs`) : WAV, AIFF et FLAC contiennent une onde synthétique ; le MP3 est une suite de trames valides de silence (aucun encodeur MP3 sous licence permise n'est disponible en Rust). Aucun fichier audio n'est stocké dans le dépôt.

### D-112 · Licences de la surveillance des dossiers (à confirmer)
`notify`, recommandé par le cahier des charges pour surveiller les dossiers, est sous licence **CC0-1.0** (domaine public) et utilise `xxhash-rust`, sous licence **BSL-1.0** (Boost). Ces deux licences ne figurent pas mot pour mot dans la liste du principe 12, mais elles sont permissives : aucune obligation de publier le code, partage et usage commercial permis, rien de comparable à la GPL. Elles sont donc acceptées par le contrôle automatique des licences. Si l'utilisateur préfère s'en tenir strictement à la liste, la solution de repli est une vérification périodique des dossiers (sans surveillance en temps réel), au prix d'une détection des changements moins rapide.

### D-113 · Déroulé d'une écriture de tags
1. Hash du flux audio de l'original. 2. Copie temporaire cachée (`.djlm-tmp-…`) dans le même dossier, modifiée : seuls les champs demandés sont touchés. 3. Relecture complète de la copie : chaque champ modifié doit être relu à l'identique, et le hash audio doit être le même. 4. Remplacement de l'original par la copie (`rename`, atomique sur le même disque). À la moindre erreur, la copie est supprimée et l'original n'a pas bougé. Les tags existants sont lus en mode strict : s'ils ne se relisent pas parfaitement, l'application refuse d'écrire plutôt que de risquer une perte. Une erreur interne de la bibliothèque de tags est interceptée et transformée en message, sans plantage.
Optimisation non appliquée : le hash de l'original est recalculé à chaque écriture (lecture complète du fichier). Pour un WAV de 100 Mo sur USB 3, compter environ une seconde par morceau. C'est le prix de la garantie « flux audio identique ».

### D-114 · Correspondance des champs par format
- ID3 (MP3 et WAV en v2.3, AIFF en v2.4), texte en UTF-16 : TIT2 (titre composé « Titre (Version) »), TIT3 (version), TPE1 (artistes), TPE4 (remixeur déduit de la version), TALB, TCON, année (TYER en v2.3, TDRC en v2.4), TBPM, TKEY, POPM (adresse « Windows Media Player 9 Series », échelle 1/64/128/196/255 ; les notes des autres logiciels sont conservées), APIC « Cover (front) ».
- RIFF INFO (WAV), écrit en même temps que l'ID3 : INAM, IART, IPRD, IGNR, ICRD. Encodage : UTF-8. Les autres entrées RIFF INFO (ICMT, ISFT…) sont recopiées octet pour octet. **À vérifier par l'utilisateur dans Rekordbox** avec des accents (é, ü, ñ) : si Rekordbox affiche mal les accents, passer à Windows-1252 (une ligne à changer).
- Vorbis (FLAC, OGG, Opus) : TITLE, SUBTITLE (version), REMIXER, ARTIST, ALBUM, GENRE, DATE, BPM, INITIALKEY, RATING (0–100, soit 20 par étoile), image « Cover (front) ».
- M4A : atomes iTunes via lofty. La note n'est pas écrite dans les M4A (aucun usage commun) : elle reste dans la base de l'application et partira vers Rekordbox par l'export XML (phase 4).
- Tonalité écrite dans la notation choisie dans les réglages (Camelot par défaut), BPM arrondi à l'entier par défaut.

### D-115 · Historique
Chaque action forme un « lot » (table `history_batches`) ; chaque fichier touché y ajoute l'état avant et après des seuls champs concernés, avec les cadenas. Les pochettes remplacées sont gardées dans la base (`history_blobs`) pour être remises à l'identique. Annuler ou rétablir réécrit les fichiers avec la même écriture sûre. Une nouvelle action efface la possibilité de rétablir les actions annulées (comportement habituel). Seuls les 2 000 derniers lots sont conservés.

### D-116 · Cadenas et liste d'exceptions
Une saisie manuelle verrouille les champs modifiés (pas la pochette). Les modifications automatiques (phase 2) passent par le même chemin avec la source « automatique », qui ignore les champs verrouillés. Quand l'utilisateur garde entier un nom d'artiste contenant un séparateur (« Duo & Compagnie »), ce nom est ajouté à la liste d'exceptions.

### D-117 · Pochettes en phase 1
Image décodée (JPEG, PNG, WebP, GIF, BMP), recadrée au carré si l'écart est de 10 % au plus, réduite à 1000 pixels (réglable), jamais agrandie, enregistrée en JPEG qualité 85 (abaissée si le fichier dépasse 1 Mo). Une image nettement rectangulaire est gardée entière : l'éditeur de recadrage arrive en phase 2.

### D-118 · Renommage
Modèle par défaut `{artiste_principal} - {titre}[ ({version})]`. Les variables portent des noms français (`{annee}`, `{tonalite}`…). L'aperçu est recalculé par le cœur au moment d'appliquer : l'application ne fait jamais confiance à un aperçu ancien. Un fichier n'est **jamais écrasé** : un nom déjà pris est signalé (option « ajouter (2) » ou « ne pas renommer »). Les échanges de noms (A ↔ B) passent par un nom temporaire caché. Comparaison des noms insensible à la casse et aux accents décomposés (NFC). Table de remplacement des caractères interdits : `:` → « - », `/` et `\` et `|` → « - », `"` → « ' », `?` `*` `<` `>` retirés (réglable plus tard, pas d'écran en phase 1).

### D-119 · Nettoyage et lecture des noms de fichier
Ces actions sont « semi-automatiques » : elles passent toujours par un aperçu, respectent les champs verrouillés et ne verrouillent rien. Les règles et le modèle choisis sont retenus dans les réglages.

### D-120 · Lecteur
Décodage par Symphonia (déjà utilisé pour les hash), sortie son par rodio/cpal, dans un fil dédié ; l'interface reçoit l'état 5 fois par seconde. La sortie son n'est ouverte qu'à la première lecture. Forme d'onde : 1 000 colonnes calculées à la première écoute puis gardées en base (invalidées si la taille ou la date du fichier change). Le calcul dès l'indexation, prévu en option par le cahier des charges, n'est pas encore proposé (voir IDEES).
**Écriture pendant la lecture** : le cahier des charges prévoyait de différer l'écriture. Test fait sous Windows (et vrai sous macOS par construction) : le remplacement atomique réussit même quand le lecteur a le fichier ouvert, et la lecture continue sans coupure sur l'ancienne version. Aucun report n'est donc nécessaire ; si un autre programme verrouille le fichier, l'erreur « fichier utilisé par un autre programme » s'affiche et l'original reste intact.

### D-121 · Glisser-déposer interne
Sous Windows, Tauri intercepte le glisser-déposer du système pour recevoir les fichiers venus de l'Explorateur, ce qui désactive le glisser-déposer HTML5 dans la fenêtre. Les déplacements internes (morceaux vers un dossier, ordre des colonnes, ordre des artistes) utilisent donc un petit module maison basé sur la souris (`src/core/dnd.ts`). Les fichiers venus de l'Explorateur ou du Finder restent gérés par Tauri : images → pochette de la sélection, dossiers → ajoutés à la bibliothèque.

### D-122 · Dossiers
L'arborescence est lue sur le disque quand il est branché, sinon reconstituée depuis la base. Créer, renommer et déplacer un dossier, ou y déplacer des morceaux, est inscrit dans l'historique et s'annule. Annuler une création ne supprime qu'un dossier resté vide. Le déplacement entre deux disques différents n'est pas proposé en phase 1 (il faudrait copier puis supprimer). La « fusion » de dossiers se fait en glissant les morceaux d'un dossier vers l'autre.

### D-123 · Sauvegardes de la base
Une copie par jour au démarrage (`backups/library-AAAA-MM-JJ.sqlite`, 7 gardées). Export par `VACUUM INTO` vers le fichier choisi. Import : le fichier est vérifié (base de l'application, version compatible), puis mis en place **au démarrage suivant**, après une copie de la base actuelle (`backups/avant-import-….sqlite`) — remplacer une base ouverte serait risqué.

### D-124 · Performance du tableau
Les lignes chargées sont gardées dans une table jamais recopiée ; chaque ligne est un composant mémorisé ; étoiles et vignette de pochette sont dessinées en texte et CSS plutôt qu'en icônes. Mesure sur 100 000 morceaux simulés : défilement à la molette à 60 images par seconde (16,7 ms par image) ; traversée complète de la liste en 4 secondes avec la barre de défilement : environ 30 images par seconde.

### D-125 · Édition dans le tableau
Le cahier des charges prévoit l'édition sur place dans les cellules (clic ou F2). En phase 1, F2 ouvre le panneau de détail sur le champ Titre du morceau sélectionné ; Tab passe au champ suivant, Entrée valide, Échap annule. L'édition directement dans la cellule est notée dans IDEES.

## Phase 2

### D-201 · Sources activées par défaut
MusicBrainz, Cover Art Archive et AcoustID sont activés ; **Deezer et iTunes sont désactivés** : leurs conditions interdisent ce que l'application en ferait (copie locale du contenu pour Deezer, pochettes hors promotion de l'iTunes Store pour Apple). Détail et sources dans `docs/SOURCES.md`. Aucune réponse Deezer n'est gardée en cache, aucune pochette Deezer n'est gardée sur l'ordinateur.

### D-202 · Réseau
Bibliothèque `ureq` avec la couche de chiffrement **du système** (SChannel sous Windows, Security sous macOS) et ses certificats : aucune liste de certificats embarquée (celle habituellement utilisée est sous une licence hors principe 12). Limites strictes par source : MusicBrainz et Cover Art Archive 1 appel / 1,1 s, AcoustID 1 / 0,5 s, Deezer 1 / 0,25 s, iTunes 1 / 3,1 s. Reprise après 429 / 502 / 503 / 504 : 2, 4, 8, 16 s (ou le délai demandé par le service). Chaque appel est inscrit dans la table `online_calls` ; Réglages › Recherche en ligne affiche le nombre maximal d'appels par fenêtre de temps, preuve du respect des limites.

### D-203 · Contact du User-Agent
MusicBrainz exige un contact dans l'en-tête User-Agent. Pour ne rien envoyer sur l'utilisateur sans son accord, ce contact est un réglage **vide par défaut** (« contact non renseigné » est alors envoyé). À confirmer par l'utilisateur.

### D-204 · Empreintes
rusty-chromaprint (licence MIT), réglage « test2 » (celui de l'outil officiel fpcalc), 120 premières secondes, empreinte compressée en base64 sans remplissage. Calculée une fois et gardée en base (table `fingerprints`, avec l'empreinte brute pour les doublons de la phase 3). Recalculée si le fichier change.

### D-205 · Score de confiance (0 à 100)
Empreinte jusqu'à 45 points ; titre 20 ; artiste principal 15 ; version identique +10, **version différente −60** ; durée à 3 s près +10, au-delà −2 par seconde (40 au plus) ; accord d'une autre source +5. Sans empreinte : +15 mais **plafond à 75**, donc jamais d'application automatique sur le seul nom. Le détail (« empreinte 0,96 · titre identique · durée +1 s ») est affiché dans la file. Seuils par défaut : 90 (automatique) et 60 (à valider), réglables. **Confirmé par l'utilisateur le 26 novembre 2026** : pas d'application automatique sans empreinte, même pour une correspondance parfaite par le nom ; ces morceaux passent par « À valider ».

### D-206 · Application automatique
Seuls les champs **vides et non verrouillés** sont remplis ; une valeur existante différente envoie le morceau dans « À valider » (sauf si « Remplacer aussi les valeurs existantes » est coché). Une pochette manquante est ajoutée (Cover Art Archive en priorité). L'application automatique passe par l'écriture sûre et l'historique ; elle ne verrouille rien. Une proposition acceptée par l'utilisateur dans la file verrouille les champs acceptés (c'est son choix).

### D-207 · Choix de la sortie MusicBrainz
Pour l'album et l'année, l'application préfère la sortie officielle d'origine (album, single, EP) aux compilations, mixes de DJ et « Various Artists », puis la plus ancienne. La recherche par nom peut ne trouver que des enregistrements parus sur des compilations : c'est une des raisons pour lesquelles elle n'est jamais appliquée seule.

### D-208 · File hors connexion
Les recherches sont rangées dans `online_queue`. Un fil de travail les traite une par une ; sans réseau, il réessaie toutes les 30 secondes et prévient (« Connexion retrouvée : N recherches faites ») quand la file est rattrapée. Trois échecs d'un même morceau (hors coupure) le sortent de la file avec l'état « erreur ».

### D-209 · Inbox
Un dossier ajouté comme « dossier d'arrivée » est indexé comme les autres ; chaque **nouveau** fichier y est inscrit dans l'Inbox et mis en file de recherche. Après une application automatique, il est renommé selon le modèle (réglage « Inbox seulement » par défaut). Le rangement vers la bibliothèque reste manuel (« Ranger… », le dernier dossier utilisé est proposé). La règle « Après validation, déplacer vers [dossier] » n'est pas encore proposée (voir IDEES) ; elle était prévue désactivée par défaut.

### D-210 · Recadrage
L'éditeur garde un carré (déplaçable, redimensionnable), pivote par quarts de tour et compare avant / après. Le recadrage est appliqué par le cœur sur l'image d'origine (pas sur l'aperçu). Les images presque carrées (écart de 10 % au plus) sont recadrées automatiquement, sans ouvrir l'éditeur.

## Phase 3 — Doublons et qualité

### D-301 · Emplacement de la quarantaine
Le cahier des charges place `_Quarantaine` « à la racine du même disque ». Sur le disque interne d'un Mac, la racine (`/` ou `/System/Volumes/Data`) n'est pas modifiable sans mot de passe administrateur, et la racine de `C:\` peut l'être aussi sur certains Windows. Le dossier `_Quarantaine` est donc créé **en haut du dossier de bibliothèque** qui contient le fichier (par exemple `E:\Musique\_Quarantaine\…`). Quand ce dossier de bibliothèque est la racine du disque, c'est exactement la racine du disque. Les garanties demandées restent vraies : même disque, déplacement instantané (simple renommage, aucune copie), arborescence d'origine gardée, dossier jamais indexé, rien n'est écrasé (un nom déjà pris reçoit « (2) »).

### D-302 · Fiche d'un morceau en quarantaine
Le morceau garde sa fiche en base (état « quarantined ») : ses verrous, son historique et ses résultats en ligne reviennent avec lui à la restauration. Il est caché de la bibliothèque, des compteurs et des recherches. Une nouvelle indexation ne le marque jamais « manquant ». Mise en quarantaine, restauration et leurs annulations passent par l'historique (opération « quarantine »), même après redémarrage. « Vider la quarantaine » (après confirmation affichant le nombre et la taille) envoie chaque fichier dans la corbeille du système avec la bibliothèque `trash` (licence MIT), un fichier à la fois, puis retire sa fiche ; cette dernière étape n'est plus annulable dans l'application (le fichier reste récupérable depuis la corbeille). Les fichiers d'un disque débranché sont laissés de côté.

### D-303 · Recherche des doublons
- **Copies exactes** : même hash du seul flux audio (calculé à l'indexation).
- **Même enregistrement** : présélection par artiste principal et titre normalisés (sans accents, sans ponctuation ; nom de fichier si le titre manque), écart de durée de 2 s au plus, versions compatibles (« Original » = « Original Mix »…). Les empreintes Chromaprint de la phase 2 (gardées en base) sont alors comparées sur l'ordinateur : part des bits identiques au meilleur décalage (± 5 s). Seuil : **0,85** (deux morceaux différents donnent environ 0,5 ; un WAV et son MP3 320 plus de 0,9).
- Deux versions connues différentes ne sont **jamais** regroupées, même avec des empreintes proches (test automatique). Lors de la fusion des paires en groupes, chaque nouveau membre est vérifié contre tous les autres.
- « Ce ne sont pas des doublons » enregistre toutes les paires du groupe (table `not_duplicates`) : elles ne seront plus proposées. Un « À garder » choisi à la main est conservé aux recherches suivantes.
- La recherche se lance à la demande (bouton « Rechercher les doublons ») : elle peut calculer beaucoup d'empreintes, donc lire beaucoup de fichiers.

### D-304 · Meilleure version
Ordre : 1. sans perte non suspect (WAV, AIFF, FLAC, ALAC dans l'ordre réglable, puis la plus haute résolution) ; 2. avec perte d'au moins 320 kbit/s ; 3. fichier suspect (faux sans perte, gonflé), donc derrière un vrai MP3 320 ; 4. avec perte sous 320 kbit/s, par débit décroissant. À égalité : tags les plus complets, puis pochette, puis note. Le réglage propose les six ordres possibles des trois formats sans perte (liste fermée, validée par le cœur).

### D-305 · Traitement d'un groupe
Aperçu obligatoire. Le fichier gardé reçoit **uniquement ce qui lui manque** (champs vides), pris dans le meilleur des autres fichiers, ainsi que la note la plus haute du groupe et une pochette s'il n'en a pas. Ce report se fait comme une automatisation : un champ verrouillé n'est jamais écrasé. Puis les autres fichiers partent en quarantaine. Tout est dans **un seul lot d'historique** : une seule annulation remet tags et fichiers en place. Si le report échoue (fichier verrouillé, disque plein…), les autres fichiers du groupe **ne sont pas écartés**.

### D-306 · Analyse spectrale
Chaque fichier est décodé en entier (Symphonia). Une fenêtre de 4 096 échantillons (Hann, FFT `rustfft`, licence MIT / Apache-2.0) est analysée toutes les 0,25 s ; les passages silencieux sont ignorés. Le spectre moyen est découpé en bandes de 250 Hz. On cherche la bande la plus haute dont le niveau dépasse « niveau du médium (1 à 6 kHz) − 50 dB », puis on vérifie que la chute est **nette** (au moins 25 dB entre juste en dessous et juste au-dessus) : une atténuation progressive (vieil enregistrement) n'est pas une coupure.
- WAV, AIFF, FLAC, ALAC avec une coupure nette sous **20,5 kHz** : « suspect (faux sans perte) ».
- MP3 ou AAC annoncé à 256 kbit/s ou plus, avec une coupure sous **17,5 kHz** : « suspect (gonflé) ».
Aucune action automatique. Le spectrogramme est calculé à la demande (image de 600 × 256 points) et n'est pas gardé, pour ne pas alourdir la base.

### D-307 · Fichiers abîmés ou tronqués
Pendant la même lecture : un paquet audio impossible à décoder est compté (il était déjà sauté sans couper le son du lecteur) ; une fin de fichier inattendue, ou une durée lue inférieure de plus de 2 s et de 5 % à la durée annoncée, signale un fichier **tronqué**. Le contrôle qualité se lance à la demande (« Santé de la bibliothèque › Lancer le contrôle qualité ») ou pour un morceau (panneau de détail). Les résultats sont gardés en base et refaits seulement si le fichier change.

### D-308 · Compteurs de santé
Les compteurs sont calculés par le cœur et filtrent la bibliothèque avec exactement la même règle (test automatique : chaque compteur ouvre une liste du même nombre de morceaux). « Pochette trop petite » : moins de 500 px de large. « Débit faible » : MP3, AAC, OGG, Opus sous le seuil réglable (320 kbit/s par défaut ; un M4A sans perte ALAC n'est pas compté). « Chemins trop longs » : plus de 250 caractères avec le point de montage connu. « Caractères interdits » : `< > : " \ | ? *`, caractères de contrôle, espace ou point en fin de nom, noms réservés de Windows. « Noms non conformes » : le nom ne correspond pas au modèle de renommage actuel (un suffixe « (2) » est toléré ; un morceau aux tags insuffisants n'est pas compté).

### D-309 · Corrections proposées
Toujours avec aperçu ou validation : recherche en ligne (les cas incertains vont dans « À valider »), renommage (fenêtre de renommage habituelle), resynchronisation des WAV (liste des fichiers puis confirmation ; seule la partie RIFF INFO est réécrite d'après l'ID3 ; l'annulation ne recrée pas l'ancien désaccord, qui était une erreur), fichiers manquants retrouvés dans un dossier choisi.

### D-310 · Fichiers manquants retrouvés
Recherche dans le dossier choisi : même nom et même taille, sinon même son (hash du flux audio, pour un fichier dont les tags ont changé). Aperçu, puis la fiche d'origine est rattachée au nouvel emplacement (verrous, historique et résultats en ligne gardés). Si le fichier avait déjà été indexé à sa nouvelle place, cette fiche en double est retirée. Aucun fichier n'est déplacé.

## Phase 4 — Rekordbox et finitions

### D-401 · Reconnaissance des morceaux du XML Rekordbox
L'attribut `Location` (`file://localhost/…`, caractères spéciaux encodés) est décodé puis comparé au chemin complet des fichiers indexés (sans tenir compte des majuscules). Si le disque a changé de lettre ou de point de montage depuis l'export, le chemin relatif au disque est comparé (avec le nom du disque sous macOS, `/Volumes/NOM/…`) ; si plusieurs morceaux pourraient correspondre, aucun n'est choisi (on ne devine pas). Un nouvel import remplace entièrement les badges. Le fichier XML n'est jamais modifié. Bibliothèque `quick-xml` (licence MIT), déjà utilisée par Tauri.

### D-402 · Mode protégé
Réglage `rekordbox_protected`, activé par défaut. Il empêche le renommage automatique de l'Inbox pour un morceau badgé (seule automatisation qui renomme ; aucune ne déplace). Les aperçus de renommage, de déplacement, de traitement des doublons, de mise en quarantaine et de conversion affichent une alerte quand un morceau badgé est concerné. L'alerte s'affiche même si le mode protégé est désactivé : elle informe sans bloquer.

### D-403 · Journal des chemins
Chaque renommage, déplacement (de morceaux ou de dossier), mise en quarantaine et restauration inscrit (ancien chemin complet ; nouveau chemin complet ; présent dans Rekordbox ; date) dans la table `path_journal`, y compris les annulations. Export CSV : séparateur « ; » et BOM UTF-8 pour qu'Excel en français l'ouvre correctement ; option « seulement les morceaux présents dans Rekordbox » (cochée par défaut).

### D-404 · « À recharger »
Toute écriture de tags réussie (y compris une annulation) sur un morceau badgé l'inscrit dans `rekordbox_reload`. Export en M3U8 (UTF-8, `#EXTINF` avec durée, artistes et titre, chemins complets). Les morceaux d'un disque débranché sont laissés de côté et comptés. Le cahier des charges demande de vérifier le comportement de « Reload Tag » sur une copie de bibliothèque Rekordbox : **je n'ai pas pu le faire** (Rekordbox n'est pas disponible ici) ; c'est un test du rapport de phase.

### D-405 · Export XML vers Rekordbox
Format `DJ_PLAYLISTS` 1.0.0 : `COLLECTION` (TrackID = identifiant interne, Name = titre écrit comme dans les fichiers selon le réglage « version dans le titre », Artist = artistes séparés par « , », Mix = version, Tonality = notation musicale « Am », Rating 0 / 51 / 102 / 153 / 204 / 255, Location encodée, Kind, Size, TotalTime, BitRate, SampleRate, Year, AverageBpm, Remixer, Label, DateAdded = jour de l'export) puis `PLAYLISTS` (ROOT › dossier « DJ Library Manager » › une playlist par playlist ou filtre intelligent, filtres exportés avec leurs morceaux du moment). Fichier écrit dans un fichier temporaire puis renommé. Comportement de Rekordbox pour les morceaux déjà présents dans sa collection (mise à jour de la note ?) : **non vérifié** (pas de Rekordbox ici), à tester par l'utilisateur après sauvegarde ; l'aide le dit.

### D-406 · Mises à jour
« Mise à jour automatique » : l'application demande au démarrage à l'API publique de GitHub la dernière version publiée (aucune donnée de l'utilisateur envoyée), la compare à la sienne et, si elle est plus récente, propose « Télécharger » qui ouvre la page de la version dans le navigateur. Désactivable (réglage `update_check`, activé par défaut parce que le cahier des charges demande les mises à jour automatiques ; c'est un accès réseau en plus des sources de recherche, signalé dans le README). L'installation entièrement automatique (module « updater » de Tauri) exige une clé de signature des mises à jour à créer et à garder secrète : elle est préparée dans `docs/SIGNATURE.md` et reste inactive. L'ouverture de page passe par le cœur, qui n'accepte que les adresses du dépôt du projet.

### D-407 · Playlists et filtres intelligents
Tables `playlists` et `playlist_tracks`. Une playlist garde l'ordre d'ajout et refuse les doublons. Un filtre intelligent est un ensemble de règles (champ, condition, valeur ; « toutes » ou « au moins une ») traduit en SQL à partir d'une **liste fermée** de champs et de conditions (aucune injection possible ; règle invalide refusée à l'enregistrement). « contient » ne distingue pas majuscules et minuscules pour les lettres sans accent (limite de SQLite). Supprimer une playlist ne touche ni aux morceaux ni aux fichiers. Les morceaux en quarantaine n'apparaissent dans aucune playlist.

### D-408 · Conversion WAV → AIFF
Seulement les WAV PCM entiers (8, 16, 24, 32 bits, y compris WAVE_FORMAT_EXTENSIBLE) : un WAV en virgule flottante demanderait un AIFF-C, moins bien lu ; il est refusé et signalé. Les échantillons sont recopiés en changeant l'ordre des octets (8 bits : non signé → signé, même valeur). Le tag ID3 du WAV (avec les données Serato, Rekordbox, etc.) est recopié tel quel, puis tous les champs (RIFF INFO compris) et la pochette sont réécrits par l'écriture sûre habituelle (ID3v2.4 dans l'AIFF). Vérification : les deux fichiers sont décodés et comparés échantillon par échantillon ; au moindre écart, le fichier temporaire est supprimé et le WAV reste intact. L'AIFF reprend les cadenas et les playlists du WAV ; le WAV part en quarantaine. Annulation : l'AIFF part en quarantaine (jamais effacé) et le WAV revient. Un AIFF du même nom déjà présent bloque la conversion de ce fichier.

### D-409 · Captures d'écran du guide
Prises avec Microsoft Edge sans fenêtre (`--headless`, 1 400 × 900) sur l'aperçu de l'interface avec des données de démonstration (`?demo`, `?view=…`, `?theme=dark`, options qui n'existent que dans l'aperçu navigateur, jamais dans l'application installée). Elles montrent donc l'interface réelle avec des morceaux fictifs.

### D-410 · Artiste dans le titre (demande de l'utilisateur, hors cahier des charges)
Les platines n'affichent souvent que le titre dans les playlists exportées par Rekordbox. Nouveau réglage `artist_in_title` (désactivé par défaut), combiné avec `version_in_title` : l'interface propose 4 présentations (titre ; titre (version) ; artiste principal - titre ; artiste principal - titre (version)). Seul le **champ titre du fichier** change (et `Name` dans l'export XML Rekordbox) : la base garde titre, version et artistes séparés. À la relecture d'un fichier, « Artiste principal - » est retiré du début du titre s'il correspond au premier artiste (séparateurs « - », « – », « — »), pour que la recherche en ligne, les doublons et le renommage voient le vrai titre. Quand l'artiste change et que le réglage est actif, le titre est réécrit aussi. « Appliquer aux fichiers existants » écrit le texte exact du titre (`raw_title`) dans un seul lot d'historique : l'état d'avant garde le texte exact précédent, donc Ctrl+Z le remet tel quel. Les fichiers déjà écrits ainsi, sans titre, manquants, illisibles ou en quarantaine sont laissés de côté. Cette réécriture est une modification automatique mais elle n'est pas bloquée par un cadenas sur le titre : la valeur du titre ne change pas, seule sa présentation change.

### D-411 · Tri par note
Le tri par note existait par clic sur la colonne. Ajout d'un menu « Trier par » dans la barre de filtres (préréglages : ordre d'ajout, note 5 étoiles d'abord, sans note d'abord, ajoutés récemment, artiste principal, titre ; à note égale, tri par artiste puis titre). La colonne Note trie du mieux noté au moins bien noté au premier clic.

### D-412 · MP3 marqués « illisible » à tort
Constat sur la bibliothèque de l'utilisateur (`E:\MUSICS\ALL`, 3 273 fichiers, vérification en lecture seule) : 44 MP3 lisibles par tous les lecteurs étaient refusés par lofty, pour deux raisons :
1. un **tag APE de fin abîmé** (en-tête « APETAGEX » qui annonce 4 éléments mais ne contient que des zéros), placé devant l'ID3v1 : lofty abandonne le fichier entier ;
2. des **octets vides entre l'ID3v2 et le premier bloc de son** : lofty ne devine pas le type du fichier.

Lecture : si lofty échoue, on réessaie avec le type donné par l'extension ; pour un MP3, en dernier recours, les tags sont lus sur une copie **en mémoire** réduite à l'ID3v2, au début du son et à l'ID3v1, et les propriétés (durée, débit) sur le fichier entier sans les tags. Rien n'est écrit pendant la lecture.
Écriture : si la lecture stricte échoue, l'ID3v2 est relu à part (toujours en mode strict, donc refus si lui-même est douteux) et seul l'ID3v2 est réécrit ; la fin du fichier (APE abîmé, ID3v1) reste octet pour octet identique et le son est vérifié comme d'habitude. Le tag APE abîmé n'est pas supprimé (il ne contient rien, mais on ne retire jamais un tag de nous-mêmes).
Indexation : un fichier « illisible » est relu à chaque indexation, même s'il n'a pas changé, pour profiter des corrections ; s'il est dans un dossier d'arrivée, il entre dans l'Inbox dès qu'il devient lisible.
Un test reproduit le cas réel. Un diagnostic en lecture seule d'un dossier reste disponible pour les développeurs (`DJLM_DIAG_DIR=… cargo test diag_dossier -- --ignored --nocapture`).

### D-413 · MP3 au gros tag ID3 refusés par le moteur de son
Constat sur `E:\MUSICS\ALL` (lecture seule) : 67 MP3 sur 3 273 étaient mal ouverts par Symphonia, le moteur de décodage :
- 48 avec un tag ID3v2 de plus de 1 Mo (grandes pochettes, données de logiciels DJ) : Symphonia ne cherche le début du son que dans le premier Mo et refuse le fichier (« no suitable format reader found ») ; marqués « illisible » et muets ;
- 19 dont la pochette contient des octets qui ressemblent à un en-tête AAC : Symphonia prend la pochette pour le son (« unsupported audio codec » à l'écoute, empreinte du son calculée sur la pochette) ;
- 1 avec deux tags ID3v2 à la suite, le premier annonçant une taille un peu trop courte.

Correction (`audio/source.rs`) : avant de passer le fichier à Symphonia, l'application lit l'en-tête ID3v2, saute le ou les tags (un second tag est cherché dans les 4 Kio qui suivent) et présente à Symphonia le fichier à partir du premier octet de son. Lecture seule. Vérifié sur la bibliothèque de l'utilisateur : 3 273 fichiers sur 3 273 s'ouvrent ; sur un échantillon de 321 fichiers déjà lisibles, l'empreinte du son est identique dans 320 cas (le dernier était l'un des fichiers décodés de travers).
Migration 8 : pour les MP3, l'empreinte du son, l'empreinte acoustique, la forme d'onde et l'analyse de qualité sont effacées pour être recalculées (automatiquement pour l'empreinte du son ; à la demande pour le reste). Coût : un nouveau calcul des empreintes des MP3 en tâche de fond au premier démarrage, et le contrôle qualité des MP3 à relancer.

### D-414 · « La vérification après écriture a échoué » en modifiant un titre
Constat (copies des fichiers de `E:\MUSICS\ALL`, originaux seulement lus) : beaucoup de titres d'origine sont écrits « Artiste - Titre (Version) ». Trois défauts liés :
1. la vérification après écriture comparait le titre **relu et découpé** (sans « Artiste - », sans « (Version) ») au titre voulu : toute écriture d'un titre commençant par l'artiste, ou finissant par une version sans champ Version, était refusée. Elle compare maintenant le **texte exact** relu dans le fichier à celui qu'on voulait écrire ; la version n'est contrôlée que si elle est renseignée ;
2. « Appliquer aux fichiers existants » (artiste dans le titre) ajoutait l'artiste une seconde fois quand le titre en base le contenait encore (« 113 - 113 - Au Summum (Extended) ») : l'artiste n'est plus jamais ajouté s'il est déjà en tête, et la lecture retire « Artiste - » autant de fois qu'il apparaît ;
3. la base gardait les titres lus avant D-410 pour les fichiers inchangés : migration 9, chaque fichier est relu une fois au prochain scan (sans recalcul des empreintes ; les champs verrouillés ne sont pas touchés).
Les fichiers déjà doublés se corrigent en relançant « Appliquer aux fichiers existants » (ou Ctrl+Z sur ce lot).
Autre cas trouvé : certains MP3 (octets vides après l'ID3v2) ne pouvaient pas être enregistrés, lofty ne reconnaissant pas le type du fichier au moment d'enregistrer ; le tag ID3v2 du début est alors remplacé directement, puis le son vérifié comme toujours. Restent refusés par sécurité (environ 0,5 %) les fichiers dont un champ de date ID3 est mal formé (voir docs/IDEES.md).
Sur un échantillon de 819 copies : 815 titres modifiés sans erreur, 4 refusés (dates mal formées).

## Phase 5 — Veille musicale

### D-501 · Sources choisies
Gratuites et sans compte : Apple Music (seule source publique de classements **par pays**), Deezer (classements par genre), MusicBrainz (seule source gratuite permettant de chercher les sorties **par label** et **par pays** sur une période). Beatport, Shazam et Bandcamp n'ont pas d'accès public ; Discogs demanderait une clé et ne trie pas par date de sortie. Chaque source est désactivée par défaut (même règle que la recherche en ligne). Les classements Deezer ne sont jamais mis en cache (conditions de Deezer).

### D-502 · Liste d'envies
Table `wishlist` (migration 10). Rapprochement avec la bibliothèque par « artiste principal | titre » normalisés (sans accents, ponctuation, version, « feat. » ou « with ») : une Extended Mix achetée satisfait une envie repérée en Radio Edit. L'état « trouvé » est recalculé à chaque affichage de la liste et du badge (pas de tâche de fond). Retirer une envie la masque (`deleted = 1`) pour permettre « Annuler » ; ce n'est pas une donnée audio, l'historique général n'est pas utilisé.

### D-503 · Liens vers les boutiques
Liens de **recherche** (Beatport, Bandcamp, Juno Download, Traxsource) construits avec « artiste titre » : rien n'est envoyé tant que l'utilisateur ne clique pas. Le cœur n'ouvre que les adresses de ces boutiques, des sources et de Spotify.

### D-504 · Compte Spotify
OAuth 2 avec PKCE (RFC 7636, aucune clé secrète dans l'application) et identifiant client créé par l'utilisateur : depuis février 2026, chaque application Spotify en mode développement appartient à un compte Premium et accepte 5 comptes. Retour sur `http://127.0.0.1:43821/callback` (Spotify refuse « localhost » et accepte l'adresse de bouclage en http) : l'application écoute ce port seulement pendant la connexion (3 minutes au plus) et vérifie le paramètre `state`. Jeton de renouvellement dans le trousseau du système (comme la clé AcoustID), jeton d'accès en mémoire. Recherche par ISRC si connu, puis « track:… artist:… », puis texte libre ; le résultat retenu doit avoir le même titre et le même artiste principal, la version comptant en plus. L'utilisateur voit les correspondances et peut les décocher avant l'ajout. Points d'accès de février 2026 : `POST /me/playlists`, `POST /playlists/{id}/items` (100 titres par appel).
Non vérifié faute de compte : la connexion et l'ajout réels (test de l'utilisateur).

### D-505 · Tidal reporté
Tidal propose une API récente (OAuth, écriture des playlists), mais ses conditions et son fonctionnement n'ont pas pu être vérifiés sur la documentation officielle pendant cette phase. Noté dans docs/IDEES.md.

### D-506 · Écoute d'extraits dans l'écran Veille (demande de l'utilisateur)
Bouton ▶ sur chaque titre (classements, sorties, liste d'envies) : extrait de 30 secondes de Deezer (par défaut) ou d'Apple Music (réglage `watch_preview`, « désactivés » possible). L'adresse de l'extrait est demandée **au clic seulement** (recherche « artiste titre version », même règle de choix que pour Spotify : titre et artiste principal identiques) ; pour un titre d'un classement Deezer, l'extrait fourni par le classement est utilisé directement. Le son est lu par l'interface directement depuis les serveurs du service (élément audio du navigateur intégré) : rien n'est téléchargé ni gardé, ce qui respecte les conditions de Deezer (pas de copie locale) et d'Apple ; jamais de cache (les adresses Deezer expirent). Le lecteur de la bibliothèque se met en pause pendant l'extrait. Les morceaux entiers ne sont pas proposés : Spotify n'autorise plus la lecture hors de ses applications pour les applications en mode développement, et aucune source gratuite ne le permet.
La règle de sécurité de l'interface (CSP) n'autorisait aucune image ni aucun son extérieur : elle autorise maintenant les pochettes d'Apple (`*.mzstatic.com`), de Deezer (`*.dzcdn.net`) et de Cover Art Archive (`coverartarchive.org`, `archive.org`), et les extraits de Deezer et d'Apple (`media-src`), rien d'autre. Sans cela, les pochettes de l'écran Veille ne s'affichaient pas dans l'application installée (seulement dans l'aperçu).

### D-507 · Site d'ouverture des titres
Réglage `watch_open_with` : page de la source (par défaut), Apple Music, Deezer, Spotify, YouTube, YouTube Music, SoundCloud ou Beatport. Si le titre vient du site choisi, sa page s'ouvre directement ; sinon une recherche « artiste titre » est ouverte sur le site choisi. Rien n'est envoyé avant le clic ; le cœur n'ouvre que les adresses de ces sites.

### D-508 · Extraits dans le lecteur du bas
Les extraits ne sont plus lus par l'interface mais par le lecteur de l'application (même moteur que les fichiers) : l'extrait (≈ 0,5 Mo en MP3 pour Deezer, ≈ 1 Mo en AAC pour Apple) est téléchargé **en mémoire** au clic, décodé par Symphonia depuis la mémoire et joué ; il n'est jamais écrit sur le disque et disparaît à l'extrait suivant. La barre du bas affiche pochette, titre, artistes et « Extrait Deezer / Apple Music » ; précédent / suivant et l'enchaînement de fin parcourent la liste affichée (un titre sans extrait est sauté, 6 essais au plus). Vérifié : extraits Deezer (MP3) et Apple (AAC) décodés entièrement (30,0 s).
Recherche de l'extrait sur plusieurs plateformes : service choisi, puis l'autre ; Apple en France puis aux États-Unis ; titre sans « (feat. …) » ; avec puis sans la version. Sans connexion, la recherche s'arrête tout de suite.
Le bouton ▶ est sur la pochette (toujours visible, plus marqué au survol et pendant la lecture).

### D-509 · Labels par défaut et favoris
Liste d'environ 70 grands labels dans l'interface (électro, majors, rap français, afro, latino), complétée par les labels ajoutés (réglage `watch_labels_custom`) ; favoris dans `watch_labels_fav` (listes JSON). « Tous mes favoris » envoie une seule requête MusicBrainz `label:("A" OR "B" …)` (40 labels au plus), au lieu d'une requête par label (1 par seconde). Un label ajouté devient favori.

### D-510 · « Veille » renommé « Sorties »
À la demande de l'utilisateur. L'onglet « Nouvelles sorties » devient « Nouveautés » pour éviter « Sorties › Nouvelles sorties ». Les noms internes (`watch_…`) ne changent pas, pour garder les réglages déjà enregistrés.

### D-511 · Disque interne du Mac présenté depuis « / »
Sur les Mac récents, les fichiers de l'utilisateur sont sur la partie « données » du disque interne, montée à `/System/Volumes/Data` et visible depuis `/` par les liens du système (firmlinks : /Users, /private…). L'application construisait des chemins `/System/Volumes/Data/Users/…` : les fichiers étaient trouvés, mais ces chemins n'auraient pas correspondu à ceux de Rekordbox (export XML, import, journal) ni à ce que l'utilisateur connaît. Le point de montage présenté pour ce volume est maintenant `/`. Les chemins relatifs enregistrés et l'identifiant du volume (UUID) ne changent pas. Repéré grâce au test de quarantaine sur la machine macOS de GitHub (0.6.1).

## Phase 6 — Outils du DJ

### D-601 · Sets
Un set est une playlist de type `set` (même table `playlists`, ordre gardé par `position`) : réutilise l'ajout, le retrait, l'export M3U8 et l'export XML vers Rekordbox. Compatibilité harmonique sur la roue Camelot : même tonalité, ±1, relative (A ↔ B), +2 (« montée d'énergie »), sinon « risque de sonner faux ». Écart de BPM en % en tenant compte du demi et du double tempo. Suggestions : tonalité compatible, BPM dans l'écart choisi (3, 6 ou 10 %), +15 points pour le même genre, 30 au plus. Réordonnancement par le glisser-déposer interne de l'application (le glisser-déposer HTML ne fonctionne pas dans la fenêtre sous Windows, voir core/dnd.ts) et par les flèches.

### D-602 · Étiquettes personnelles
Tables `user_tags` et `track_user_tags` (migration 11). Gardées dans la base, pas écrites dans les fichiers : les logiciels DJ les liraient mal et un tag de plus dans les fichiers n'apporte rien ici. Filtre de la bibliothèque, règle des filtres intelligents (« Étiquette contient… »), colonne et panneau de détail.

### D-603 · Historique de jeu
Table `plays` (morceau, date, source ; unique) : une soirée compte une fois par morceau et réimporter ne double rien. Sources : XML de Rekordbox (listes du dossier « HISTORY », « Historique », ou dont le nom contient une date) et listes exportées en M3U8 / TXT (date prise dans le nom du fichier, sinon sa date de modification). Rapprochement par chemin complet, sinon par nom de fichier s'il est unique. Le lecteur de l'application ne compte pas comme un passage.

### D-604 · Sauvegarde et copie USB
Copie dans un fichier temporaire, comparaison BLAKE3 du fichier entier avec l'original, puis renommage ; la copie reprend la date de modification de l'original, ce qui permet la seconde passe incrémentale (même taille et même date à 2 s près, à cause de FAT/exFAT). Rien n'est jamais effacé dans la destination : une ancienne copie différente est renommée « nom (ancienne AAAA-MM-JJ).ext ». Destination refusée si elle est dans un dossier de la bibliothèque. Sauvegarde rangée par nom de disque d'origine ; copie USB à plat, par playlist ou en arborescence, avec M3U8 à chemins relatifs. Rappel au démarrage (réglage `backup_remind`, désactivé par défaut).

### D-605 · Volume perçu (LUFS)
Bibliothèque `ebur128` (licence MIT) : volume intégré EBU R128 et crête vraie. Table `loudness` (gardée par taille et date du fichier). Seuils des compteurs : au-dessus de −5 LUFS « très fort », en dessous de −14 LUFS « faible » (les masters de club sont vers −10 à −6). Vérifié sur un sinus de référence (−20 dBFS → −20 LUFS à 0,7 LU près, conforme au test de l'EBU).

### D-606 · Analyse BPM, tonalité et énergie
Ajoutée au périmètre à la demande de l'utilisateur. Programme maison, sans bibliothèque externe (rustfft déjà présent) :
- BPM : enveloppe des attaques **des graves seuls** (grosse caisse, sous 150 Hz ; tout le spectre en secours), autocorrélation, peigne sur 1, 2 et 4 périodes (pas 3, qui faisait gagner les 2/3 du tempo), période la plus rapide bien marquée, ramenée entre 78 et 185 BPM par doublements et moitiés. Testé sur des rythmes synthétiques (90, 124, 128, 140, 174 BPM) et sur la bibliothèque de l'utilisateur (lecture seule) : 33 sur 34 identiques aux BPM de ses tags, 1 au double.
- Tonalité : chromagramme 65 Hz – 2,1 kHz, profils de Krumhansl. Sur la bibliothèque : 25 sur 44 exactes, 8 voisines. Les profils « EDMA » et d'autres réglages du chromagramme ont été essayés et donnaient moins bien (23 et 21).
- Énergie (1–10) : volume moyen, brillance, densité d'attaques ; estimation, gardée dans la base seulement.
Les résultats sont gardés dans la table `analysis` puis proposés ; seules les valeurs **manquantes** sont écrites (modification automatique : champs verrouillés jamais touchés ; annulable).

### D-607 · Réparation des dates ID3
Les trames de date mal formées (TDRC, TDEN, TDOR, TDRL, TDTG, TYER, TDAT, TIME, TRDA, TORY) sont remplacées par du remplissage : même taille de tag, même taille de fichier, autres trames et son identiques (empreinte du son vérifiée, relecture stricte exigée). Les octets d'origine du tag sont gardés dans l'historique (kind `raw_tag`) : l'annulation les remet exactement, si le fichier n'a pas changé entre-temps. Tags désynchronisés, à en-tête étendu, compressés ou chiffrés : non touchés.

### D-608 · Vignettes, glisser-déposer, mises à jour, Tidal
Vignettes : colonne optionnelle, pochette en 64 px chargée à l'affichage de la ligne, gardée en mémoire pour la session. Glisser des morceaux du tableau sur « Playlists » ou « Sets » dans la barre latérale ouvre le choix de la playlist ou du set. Installation automatique des mises à jour : toujours préparée mais inactive, elle exige une clé de signature des mises à jour que seul l'utilisateur peut créer et garder (docs/SIGNATURE.md) ; la vérification et le lien de téléchargement restent en place. Tidal : non fait dans cette phase (documentation officielle non vérifiée), noté dans docs/IDEES.md.

## Phase 7 — Remaster

### D-701 · Export en WAV seulement, original jamais modifié
Choix de l'utilisateur : export WAV seulement (pas d'encodeur MP3, dont les meilleurs sont sous licence LGPL, ni FLAC). WAV PCM 24 bits, même fréquence d'échantillonnage que l'original, écrit dans un fichier temporaire puis renommé en « … (Remaster).wav » à côté de l'original (« (Remaster 2) »… si le nom est pris ; jamais d'écrasement). Tags et pochette recopiés par l'écriture sûre habituelle ; version complétée de « Remaster » pour que le doublon avec l'original ne soit pas proposé (versions différentes). L'original est seulement lu (vérifié octet pour octet par un test). Annulation : le nouveau fichier part en quarantaine (même mécanisme que la conversion WAV → AIFF). Réglages gardés par morceau (table `remaster`, migration 12).

### D-702 · Chaîne de traitement
Programme maison (pas de bibliothèque externe, aucune licence nouvelle) : passe-haut 2ᵉ ordre ; égaliseur 5 bandes (biquads de R. Bristow-Johnson : plateau grave 90 Hz, cloches 250 Hz / 1 kHz / 3,5 kHz, plateau aigu 10 kHz) ; mono / stéréo en milieu / côtés (largeur = gain du côté ; graves en mono = passe-haut 24 dB/octave sur le côté, sous la fréquence choisie) ; compresseur à détection de crête liée sur les deux canaux, genou doux de 6 dB ; gain ; limiteur à anticipation de 5 ms (minimum glissant des gains exigés, lissage, plafond strict en dernier recours : la crête ne dépasse jamais le plafond). Tests : réponse de l'égaliseur à 0,3 dB près, passe-haut, graves en mono, compresseur, plafond du limiteur, neutralité quand tout est à zéro.

### D-703 · Volume cible
Le gain avant limiteur est cherché par plusieurs passes de mesure (EBU R128) : sans limiteur, puis avec, par la méthode de la sécante (le limiteur « mange » une partie du gain), jusqu'à 0,3 LU de la cible ou 7 passes. Si la cible n'est pas atteignable sans écraser le son, le volume réellement obtenu est affiché. Essais sur des copies de deux morceaux de l'utilisateur : −9,2 LUFS pour une cible de −9, crête à −1,0 dB, 7 à 9 s par morceau.

### D-704 · Mode automatique
Mesure du volume, de la dynamique (crête moins niveau moyen) et de l'équilibre en 5 zones (énergie par octave relative aux médiums). Référence : médiane mesurée sur 82 morceaux de la bibliothèque de l'utilisateur (le 28/11/2026). Correction prudente : un tiers de l'écart, ±3 dB au plus, graves jamais retirés de plus de 1,5 dB ; compression légère (1,5:1 ou 2:1) ; graves en mono sous 120 Hz ; volume cible −9 LUFS (préréglages : Club fort −7, Punch −8, Doux −12 sans compression, Chaud, Brillant).

### D-705 · Écoute avant / après
Le traitement s'applique en direct dans le lecteur de l'application (réglages pris en compte au bloc suivant). « Avant » joue l'original avec le gain qui le met au même volume perçu que le résultat (différence des LUFS mesurés), pour juger la qualité et non le volume ; le volume est recalculé une seconde après le dernier changement de réglage.

## Version 0.8.1 — Perfectionnements (Remaster, bibliothèque, lecteur)

### D-706 · Coupe et fondus du Remaster
Nouveaux réglages : début et fin gardés (au dixième de seconde ; fin 0 = jusqu'au bout), fondu d'entrée et de sortie (en secondes). La coupe est faite **avant** le traitement (le compresseur et le volume cible ne tiennent compte que de la partie gardée) ; les fondus **après** le limiteur (courbe douce en quart de sinus), pour que le compresseur ne « remonte » pas le fondu. Fondu de sortie sans fin précisée : la longueur exacte est comptée par un décodage complet (la durée annoncée par certains MP3 est approximative). À l'écoute en direct, le lecteur saute au début gardé, s'arrête à la fin gardée et applique les fondus (la longueur annoncée suffit pour l'écoute). Tests : coupe exacte au dixième, silence au tout début et à la toute fin, milieu intact.

### D-707 · Préréglages de l'utilisateur et précision
Préréglages enregistrés dans le réglage texte `remaster_presets` (liste JSON nom + réglages ; plafond des réglages texte porté de 20 000 à 100 000 caractères). Un préréglage garde le son et les fondus, **pas la coupe** (propre à chaque morceau) ; il s'applique sans analyse, y compris en lot. Les préréglages intégrés, eux, ne touchent ni à la coupe ni aux fondus. Chaque curseur a un champ chiffré modifiable (virgule ou point, flèches ↑ ↓, Maj = ×10) ; pas plus fins (égaliseur 0,1 dB, seuil 0,1 dB, taux 0,05, attaque 0,1 ms, relâchement 1 ms, plafond 0,05 dB, largeur 1 %) ; fréquence de chaque bande modifiable ; coupe des infra-graves, graves en mono et volume cible deviennent des curseurs (au lieu de listes).

### D-708 · Pochette dans le tableau
La colonne « Pochette » affiche l'image (vignette 24 px chargée seulement pour les lignes visibles, gardée en mémoire pendant la session) ; un point orange reste affiché quand il n'y a pas de pochette. La colonne « Vignette » de la 0.7.0, en double, est retirée (la largeur enregistrée de « Pochette » est portée à 44 px au besoin).

### D-709 · Fenêtres qui remontaient en haut
Cause : chaque rafraîchissement de la fenêtre principale (par exemple le lecteur qui avance) relançait la mise en place des fenêtres de dialogue, qui redonnait le focus à leur premier champ — d'où le retour en haut de la liste des résultats — et la recherche manuelle recochait les champs par défaut (les choix de l'utilisateur étaient perdus). Correction générale dans la fenêtre de dialogue (mise en place une seule fois) et dans la comparaison des résultats (cases recalculées seulement au changement de proposition).

### D-710 · Contrôle qualité individuel
La ligne « Qualité » du panneau de détail se relit à chaque changement de la bibliothèque (dont la fin de l'analyse) et affiche « Analyse en cours… » entre-temps : plus besoin de changer de morceau.

### D-711 · Modes du lecteur
Trois boutons, gardés dans les réglages : **aléatoire** (sans rejouer un morceau déjà passé tant que tout n'a pas été joué ; « précédent » revient aux morceaux réellement joués), **répétition** (désactivée → toute la liste → ce morceau en boucle), **lecture à la suite** (activée par défaut, comme avant ; désactivée, la lecture s'arrête à la fin du morceau). « Répéter tout » enchaîne même si « à la suite » est désactivé, et repart du début de la liste après le dernier. La liste suivie est l'ordre du tableau affiché (tri et filtres compris) ; pour les extraits de l'écran Sorties, la boucle d'un extrait et l'arrêt à la fin sont respectés, l'aléatoire ne s'applique pas.

## Version 0.8.2 — Remaster : réglages en pleine largeur, comparaison en direct

### D-712 · Disposition des réglages
Demande de l'utilisateur : chaque réglage sur sa propre ligne, sur toute la largeur, pour des curseurs longs et précis ; la saisie chiffrée est gardée. Les cartes (Égaliseur, Mono / stéréo, Compresseur, Volume et limiteur, Coupe et fondus) sont empilées ; la fréquence de chaque bande devient un curseur à échelle logarithmique (20 Hz – 20 kHz), plus naturel à l'oreille, avec saisie exacte en Hz.

### D-713 · Comparaison original / résultat en direct
Le spectre est recalculé 0,4 s après chaque changement de réglage (case « En direct », sinon bouton « Actualiser »). Pour que ce soit rapide (environ 0,3 à 1,5 s sur un morceau de l'utilisateur), la mesure se fait sur un **extrait de 45 s au milieu de la partie gardée**, décodé une seule fois en mémoire (saut direct à l'extrait, une seconde de mise en route pour les filtres) ; avec un volume cible, le gain est cherché sur l'extrait lui-même. 48 bandes de 30 Hz à 18 kHz (FFT de 16 384 points, recouvrement de moitié) au lieu de 24.
Trois vues : **Spectre** (original en zone grise, résultat en couleur), **Écart** (barres : ce que les réglages ajoutent ou retirent, fréquence par fréquence), **Stéréo** (part de stéréo par fréquence : on voit les graves passer en mono). « Même volume » aligne l'original sur le volume perçu du résultat (écart des LUFS mesurés) pour comparer l'équilibre et non le volume. Survol : valeurs exactes de la bande. Tableau : volume, crête, dynamique (crête − niveau moyen), largeur stéréo (énergie stéréo / centre au-dessus de 150 Hz : sous 150 Hz, la grosse caisse et la basse, au centre, faussaient la mesure), et écart par zone (infra-graves, graves, bas-médiums, médiums, aigus). Le graphique peut rester visible en haut de l'écran pendant les réglages (épingle).

### D-714 · Poussée maximale dans le limiteur
Trouvé en testant sur une copie d'un morceau de l'utilisateur (déjà très fort : −9,8 LUFS, crêtes à +0,6 dB) : pour atteindre −9 LUFS, la recherche du volume poussait jusqu'à **+17 dB** dans le limiteur, ce qui écrase le son pour moins d'un point de volume gagné. Le gain est désormais plafonné à **6 dB au-delà** de celui qui suffirait sans limiteur (à l'export, à l'écoute et dans la comparaison). Si la cible n'est pas atteignable sans écraser le son, le volume réellement obtenu est affiché (sur ce morceau : −10,1 LUFS au lieu de −9,2, avec +7,9 dB au lieu de +17). Les morceaux moins forts atteignent toujours la cible (test automatique : −7 LUFS atteint).

## Phase 8 — Préparation avancée, édition et séparation (version 0.9.0)

### D-801 · Structure des morceaux
Analyse maison (aucune bibliothèque nouvelle) : énergie des graves (< 150 Hz) toutes les ~5,8 ms ; tempo du tag s'il existe (Rekordbox est la référence), sinon celui de l'analyse de la phase 6 ; tempo affiné à ±0,3 BPM et grille calée sur les attaques de tout le morceau ; premier temps fort = premier temps où le son commence (la musique de club démarre presque toujours sur le premier temps d'une mesure) ; sections par blocs de 8 mesures selon l'énergie globale et celle des graves, rapportées au 80e centile du morceau (intro, montée, drop, break, outro). Netteté de la grille = score de la grille / score d'une grille décalée d'un demi-temps. Résultats en base (table `structure`, migration 13), jamais dans les fichiers. Mesuré en lecture seule sur 14 morceaux de l'utilisateur : ~0,5 s par morceau ; grille juste quand le BPM du tag existe ; sans tag, l'analyse peut se tromper (moitié ou double) : « grille incertaine » affichée. Test de synthèse : tempo exact, premier temps à 5 ms près, sections exactes.

### D-802 · Repères pour Rekordbox
Export XML seulement (`TEMPO` et `POSITION_MARK`), réglage désactivé par défaut : pour un morceau déjà présent dans Rekordbox, l'import XML peut remplacer les repères que l'utilisateur a posés lui-même. Morceaux à grille incertaine (netteté < 0,15) exclus. Repères directs proposés : A début, B premier drop, C premier break après le drop, D outro ; un repère mémoire au début de chaque section. Étiquettes personnelles dans « Commentaire » en option (« #mariage #cocktail »).

### D-803 · Morceaux similaires et générateur de set
Score de ressemblance : tempo 30 % (écart en % avec demi / double tempo), tonalité 20 % (roue Camelot), énergie 15 %, genre 10 %, couleur du son 25 % (profil spectral de 12 bandes mesuré par l'analyse de structure) ; une donnée manquante compte comme neutre. Générateur : choix glouton du meilleur suivant (tonalité 35 %, tempo 30 %, énergie proche de la courbe 30 %, couleur 5 %) parmi les morceaux affichés, jusqu'à la durée voulue, en comptant 45 s de mélange entre deux morceaux ; résultat enregistré comme set modifiable.

### D-804 · Essai d'enchaînement
Source audio dédiée dans le lecteur : A depuis 8 mesures avant le point de mélange, puis B entre en fondu à puissance constante sur 16 ou 32 mesures. B est lu plus ou moins vite pour suivre le tempo de A (comme une platine sans « master tempo » : la hauteur suit ; ±8 % au plus, sinon refus). Point de mélange : début de l'outro de A s'il laisse la place, sinon la dernière mesure qui permet un mélange complet ; B entre sur son premier temps fort. Pour un calage exact, le décodeur sait maintenant reprendre à la trame près après un saut (les paquets MP3 / FLAC ne tombent pas pile) : vérifié par un test sur FLAC et WAV.

### D-805 · DJ edit et fichiers dérivés
Le DJ edit est décrit comme une suite de plages de l'original (début, boucle d'intro × N, morceau, boucle d'outro × N, fin) ; aux raccords discontinus, fondu enchaîné de 256 trames (~6 ms) à puissance constante : test « aucun saut plus grand que dans le son d'origine ». Le code commun « nouveau fichier fabriqué à partir d'un morceau » (écriture temporaire, tags et pochette recopiés, nom libre « … (Libellé).wav », ajout à la bibliothèque, annulation par quarantaine) sert désormais au Remaster, au DJ edit et à la séparation (`prep/derive.rs`) ; les tests du Remaster passent toujours.

### D-806 · Conversion sans perte généralisée
WAV → AIFF garde la copie octet par octet (le plus sûr). Les autres cas (FLAC, ALAC, AIFF, WAV vers AIFF ou WAV) passent par le décodage puis une réécriture en entiers 16 ou 24 bits, exacte jusqu'à 24 bits : l'audio décodé est comparé échantillon par échantillon avant de garder le fichier. Seul un passage à une profondeur plus faible, choisi par l'utilisateur, arrondit : la vérification tolère alors un pas de quantification. MP3 / AAC refusés (convertir un fichier avec perte en « sans perte » ne rend pas la qualité perdue). L'original part en quarantaine comme avant.

### D-807 · Séparation des pistes : Demucs et ONNX Runtime
Modèle : Demucs v4 « hybrid transformer » (Meta, code et poids sous licence MIT), dans une conversion pour ONNX Runtime publiée sur Hugging Face (dépôt `gentij/htdemucs-ort`, fichier de 209 884 896 octets, empreinte SHA-256 fixée dans le code). Note honnête : ce dépôt de conversion n'affiche pas de licence ; il s'agit des poids MIT de Meta convertis. Moteur : ONNX Runtime 1.23.2 (Microsoft, MIT), pris dans le paquet officiel NuGet ; le dépôt GitHub de Microsoft n'était pas joignable au moment du développement (adresse introuvable). Pour ne pas télécharger les 123 Mo du paquet, l'application lit seulement le fichier de l'ordinateur à l'intérieur du paquet par requêtes partielles (5 à 11 Mo selon le système) ; empreintes SHA-256 fixées pour Windows x64, Mac Apple Silicon et Mac Intel. Rien n'est inclus dans l'installateur (pas d'alourdissement) ; tout se télécharge à la première utilisation, avec l'accord de l'utilisateur. Crate `ort` 2.0.0-rc.11 (MIT / Apache-2.0) en mode « chargement dynamique ». Traitement identique à la conversion d'origine (son + spectre en entrée, son + spectre en sortie additionnés), fenêtres de 7,8 s centrées sur la partie gardée. Essai réel sur un morceau de l'utilisateur (« Levitating », lu sans modification) : 2 min 36 s sur cet ordinateur sans carte graphique ; instrumental + voix redonnent le morceau à −37 dB près ; voix à −7,8 dB sous le mélange.

### D-808 · Détection des voix
Part de l'énergie de la piste « voix » sur trois extraits de 7,8 s (30, 50 et 70 % du morceau), ~10 s par morceau. Au-dessus de 12 % : étiquette « Avec voix » ; en dessous de 4 % : « Instrumental » ; entre les deux, pas d'étiquette (incertain). Étiquettes personnelles ordinaires, retirables. Résultat gardé en base (table `vocals`).

### D-809 · Contrôle d'une clé USB
Lecture seule. Profils prudents d'après les manuels Pioneer DJ / AlphaTheta (anciens lecteurs sans FLAC / ALAC et jusqu'à 48 kHz ; NXS2 et CDJ-3000 avec FLAC / ALAC jusqu'à 96 kHz ; exFAT seulement pour la génération CDJ-3000 ; NTFS jamais). Système de fichiers lu par le système (Windows : GetVolumeInformationW ; Mac : statfs). Les profils restent des repères : l'aide renvoie au manuel du matériel en cas de doute.

### D-810 · Dossier de téléchargements surveillé
Règle créée par l'utilisateur, désactivée par défaut (principe 9). Passage toutes les 20 s ; un fichier est pris quand sa taille n'a pas changé depuis le passage précédent et qu'il n'a pas été modifié depuis 15 s (téléchargement terminé). Copie vérifiée vers l'Inbox (jamais d'écrasement), puis l'original part dans la corbeille du système (récupérable), jamais effacé directement. Les archives .zip (Bandcamp) ne sont pas ouvertes (noté dans IDEES).

## Version 0.9.1 — Clic droit et DJ edit à zones choisies

### D-811 · Menu du clic droit
Clic droit sur un morceau : les actions les plus utilisées (lire, rechercher en ligne, ajouter à une playlist, étiquettes, copier vers une clé USB, afficher dans l'Explorateur / le Finder, morceaux similaires, essayer l'enchaînement, Remaster, DJ edit, séparer, mettre en quarantaine en dernier, en rouge). Ce sont les mêmes actions que le menu « … », qui garde tout le reste. Un clic droit sur une ligne déjà sélectionnée garde la sélection (actions en lot) ; sur une autre ligne, il ne sélectionne qu'elle. Clavier : flèches et Échap.

### D-812 · DJ edit : zones de boucle choisies, écoute en boucle, batterie seule
La boucle d'intro et celle d'outro se placent n'importe où dans le morceau (clic ou glisser sur la forme d'onde), ramenées à la mesure la plus proche de la grille, et toujours entières dans la musique. « Écouter la boucle » joue la zone 8 fois avec exactement les mêmes raccords qu'à l'export (fondu de 256 trames), pour juger la fluidité. « Écouter le début / la fin du DJ edit » calcule le fichier complet dans le dossier de travail de l'application (jamais à côté de la musique) et le joue depuis le début ou 8 mesures avant la boucle d'outro. Option « batterie seule » : la piste batterie du passage est séparée avec le modèle Demucs, avec 4 s de contexte de chaque côté, puis remise à la fréquence et au nombre de canaux du morceau ; gardée en mémoire entre l'écoute et l'export. Essai réel sur un morceau de l'utilisateur (lu sans modification) : 18 s pour 8 mesures.

## Version 0.9.2 — DJ edit précis et sélection des fichiers créés

### D-813 · DJ edit : passages libres ou par mesure, batterie d'un autre passage
Chaque ajout (intro, outro) a deux passages indépendants : une boucle principale (son complet) et une batterie (pistes séparées) prise n'importe où dans le morceau. Sélection « par mesure » (calée sur la grille) ou « libre » (à la milliseconde, champs chiffrés début / fin), avec zoom jusqu'à ×128 (Ctrl + molette, boutons, « zoomer sur le passage »), numéros de mesure et, au fort zoom, les temps. Répétitions de ×1 à ×16 : la boucle principale fixe la durée ; la batterie se répète sur cette durée (raccords en fondu) et s'ajoute par-dessus avec son propre volume (−18 à +6 dB), une limite douce au-delà de 0,9 évitant toute saturation ; sans boucle principale, la batterie seule est répétée. « Écouter l'ajout » joue l'ajout tel qu'il sera inséré (au moins 4 répétitions). Points d'insertion inchangés : premier temps (intro) et fin de la dernière mesure complète (outro ; fin de la musique si la grille est incertaine). Les batteries calculées sont gardées en mémoire (6 passages) entre écoutes et export.

### D-814 · Fichiers créés sélectionnés
Après un DJ edit ou une séparation, les nouveaux fichiers sont sélectionnés, la bibliothèque s'affiche et défile jusqu'à eux (signal `tracks:created` du cœur, aussi pour la séparation lancée en tâche de fond). S'ils sont masqués par une recherche ou un filtre, un message propose « Tout afficher ». Exception : le Remaster garde son écran ouvert (sinon il passerait au nouveau fichier) et son message propose « Voir ».

## Version 0.9.3 — Enchaînement corrigé, DJ edit plus clair

### D-815 · Message de l'essai d'enchaînement
Le refus « tempos trop éloignés » s'affichait comme « Ce réglage n'a pas pu être enregistré » : le cœur envoie le détail sous la forme « réglage … : tempo », que l'écran ne reconnaissait pas. L'écran lit maintenant le dernier élément du détail, pour toutes les erreurs de la phase 8. L'écart de tempo accepté passe de ±8 % à ±16 % (plage large des platines) ; au-delà, le message donne les deux tempos.

### D-816 · Boucle sans fin et touche Espace
L'écoute d'un passage de DJ edit est une vraie boucle, jouée jusqu'à l'arrêt, avec le même fondu aux raccords que le fichier final (source dédiée dans le lecteur, testée sans clic). Un repère de lecture avance sur la forme d'onde. Quand le passage est ajusté pendant l'écoute, la boucle reprend avec le nouveau passage. Fenêtre ouverte : les raccourcis du lecteur (Espace, flèches) ne s'appliquent plus au morceau en arrière-plan ; dans le DJ edit, Espace lance / arrête la boucle du passage choisi.

### D-817 · Fenêtre DJ edit en trois étapes
1. Passages : quatre onglets (boucle et batterie, intro et outro) qui disent s'ils sont utilisés ; sélection par mesure ou libre ; poignées sur les bords pour ajuster début et fin, déplacement en glissant l'intérieur, simple clic pour déplacer le passage, double-clic pour l'écouter ; boutons explicites « Déplacer » et « Longueur » (une mesure, ou 10 ms en mode libre) ; « Ne pas utiliser ». 2. Ajouts : résumé de ce qui sera inséré, répétitions, volume de la batterie, écoute de l'ajout complet en boucle. 3. Vérification : écoute du début / de la fin du DJ edit calculé, puis création.

## Version 0.9.4 — Repères du DJ edit, batterie en cache, BPM

### D-818 · Reprise de la musique et début de l'outro
Deux repères réglables dans le DJ edit : « Reprise de la musique » (où le morceau reprend après l'ajout d'intro ; ce qui précède dans l'original est retiré) et « Début de l'outro » (où commence l'ajout d'outro ; la suite de l'original est retirée et le morceau finit par un fondu de 30 ms pour éviter un clic). Par défaut : premier temps et fin de la dernière mesure, comme avant. La reprise doit précéder le début de l'outro (sinon message clair). Longueur d'un passage réglable en mesures (calculée avec le tempo du morceau, par pas de 1 ou de 0,25 mesure en sélection libre), la fin restant ajustable.

### D-819 · Batterie séparée en cache
Dès qu'un passage de batterie est utilisé dans le DJ edit, la batterie de tout le morceau est séparée en tâche de fond dans le dossier de travail de l'application (1 à 3 minutes) ; ensuite chaque écoute ou export lit directement le passage voulu (instantané). Le fichier est effacé à la fermeture de la fenêtre (export fait ou annulé), et les fichiers oubliés (application fermée en cours) sont effacés à la préparation suivante. En attendant, une écoute sépare seulement le passage (comme avant).

### D-820 · BPM automatique et outil BPM
Après une analyse (structure ou BPM / tonalité), le BPM trouvé est écrit automatiquement dans les morceaux qui n'en ont pas (demande de l'utilisateur ; jamais de remplacement, champ verrouillé respecté, annulable en un lot « le BPM trouvé par l'analyse »). Pour l'analyse de structure, seulement quand la grille est nette (netteté ≥ 0,35) : sur les morceaux de l'utilisateur, les erreurs de moitié / double avaient une netteté inférieure à 0,15. Sinon, l'« Outil BPM » (bouton BPM du lecteur, ou menu …) : gros bouton à taper en rythme (ou Espace, Entrée, T), BPM en direct (moyenne des 16 derniers intervalles, remise à zéro après 2,5 s de pause), régularité affichée, ÷ 2 / × 2, arrondi ; « Enregistrer le BPM » l'écrit dans le morceau en lecture (modification manuelle : champ verrouillé, annulable).

## Version 0.9.5 — Notice, arrangeur, Remaster moderne

### D-821 · Notice dans l'application
Écran « Notice » : le guide utilisateur (docs/GUIDE_UTILISATEUR.md) intégré à la compilation et affiché par rubriques, avec sommaire et recherche (sans accents ni majuscules, mots surlignés). Une seule source : le guide est tenu à jour à chaque version, l'écran suit. Les captures d'écran du guide ne sont pas reprises.

### D-822 · Pochette d'un WAV dans Rekordbox
Pas de correction possible côté application : Rekordbox ne lit aucune pochette dans un WAV (seulement 5 champs RIFF INFO), et l'export XML ne transporte pas de pochette. La pochette trouvée en ligne est bien écrite dans le fichier (ID3). Le message l'explique désormais et propose directement « Convertir en AIFF… » (son identique au bit près, pochette lue par Rekordbox).

### D-823 · Tonalité automatique et bilan d'analyse
L'analyse BPM / tonalité écrit maintenant aussi la tonalité quand elle manque (même règle que le BPM : jamais de remplacement, verrous respectés, un lot annulable « le BPM trouvé par l'analyse »). Un bilan s'affiche à la fin : valeurs ajoutées, morceaux sans BPM ou sans tonalité trouvables (ou au BPM incertain pour l'analyse de structure), avec « Voir ces morceaux ». La tonalité automatique est exacte environ 6 fois sur 10 (mesure de la phase 6) : signalé dans la notice.

### D-824 · Remaster : égaliseur sur le spectre, boutons rotatifs
Six points d'égalisation (plateau grave 80 Hz, cloches 220 / 700 / 2 000 / 4 500 Hz, plateau aigu 11 kHz) au lieu de cinq ; les anciens réglages à 5 points sont convertis (chaque point reprend le gain de la bande la plus proche). Le graphique montre le spectre de l'original et du résultat (mesures partagées avec la comparaison détaillée : un seul calcul) et la courbe d'égalisation calculée dans l'interface avec les mêmes formules que le cœur. Les curseurs sont remplacés par des boutons rotatifs (glisser vertical, molette, double-clic : valeur par défaut, case chiffrée en dessous).

### D-825 · DJ edit en arrangeur
Le DJ edit devient un arrangement d'extraits (comme les pistes d'un logiciel de musique) : chaque extrait a une origine (son complet, batterie, instrumental, voix), un passage, une position, des répétitions, un volume, des fondus (5 ms par défaut, contre les clics) et peut être coupé. Toutes les pistes sont mixées (limite douce contre la saturation). Les répétitions s'enchaînent avec le même fondu de 256 trames qu'à l'écoute en boucle. Les trois pistes séparées sont calculées une fois pour tout le morceau dans le dossier de travail (1 à 3 minutes) et effacées à la fermeture de la fenêtre ; un extrait de piste séparée n'est utilisable qu'une fois ce calcul fini. Le rendu se fait par blocs, en lisant les sources à la suite (pas d'audio complet en mémoire). Écoute : depuis le repère (2 minutes au plus, fichier de travail) ou boucle sans fin d'un extrait. Remplace les repères « reprise » / « début d'outro » de la 0.9.4, qui deviennent simplement la position et la longueur des extraits.

## Version 0.9.6 — Précision du DJ edit

### D-826 · BPM propre au DJ edit
Le BPM de la fenêtre DJ edit se modifie (saisie, ±0,1, ÷2 / ×2, tap) sans toucher au fichier original : il ne change que la grille, l'aimantation et le calcul en mesures. Il est envoyé avec l'arrangement et écrit seulement dans le nouveau fichier (tags recopiés de l'original, sauf ce BPM ; limité à 40–250, arrondi au centième). Le premier temps reste celui de l'analyse (le caler à la main : docs/IDEES.md). Les extraits déjà posés gardent leur position en millisecondes : les déplacer d'office risquerait de casser un arrangement réglé à l'oreille.

### D-827 · Clic à côté d'une fenêtre
Le fond des fenêtres (composant Modal, et la confirmation de retrait d'un dossier) ne ferme plus la fenêtre : on ne perd plus un DJ edit ou un réglage en cours par un clic de travers. Fermeture : ×, Annuler ou Échap. Les menus (clic droit, « … »), la palette de commandes et le panneau des tâches gardent la fermeture au clic à côté, comme partout ailleurs.

### D-828 · Forme d'onde en 3 bandes
Calculée à l'ouverture du DJ edit (lecture seule du fichier, pas de cache : un décodage complet, comme la forme d'onde simple) : signal mis en mono, séparé par filtres en cascade (2 × 12 dB/octave) à 200 Hz et 2 500 Hz, crête par colonne de 10 ms. Échelle commune aux trois bandes, médiums × 1,6 et aigus × 3 (naturellement plus faibles), racine carrée pour garder visibles les passages calmes. Dessin superposé graves (bleu), médiums (orange), aigus (clair en thème sombre, foncé en thème clair). Sans ces données, l'ancienne forme d'onde simple s'affiche.

### D-829 · Grille plus lisible
Forme d'onde et arrangeur : la grille est dessinée par-dessus le son, avec trois niveaux (phrase de 4 mesures marquée, mesure, temps selon le zoom) et une bande teintée une phrase sur deux.

## Version 0.9.7 — Raccourcir les extraits de l'arrangeur

### D-830 · Bords des extraits
Comme dans un logiciel de musique : le bord gauche d'un extrait raccourcit son début (le son restant ne bouge pas dans le temps), le bord droit raccourcit sa fin ; en mode Par mesure, calé sur les temps de la grille du morceau, au milliseconde en mode Libre ; minimum un temps (ou 50 ms). Avec des répétitions, c'est la longueur de chaque répétition qui change (pas de répétition coupée en cours : le moteur ne la gère pas, et la boucle resterait propre). La répétition passe sur une petite poignée ↻ en haut à droite. Champ « Longueur (mesures) » dans les réglages de l'extrait. Une piste vide se retire (« − ») ; une piste qui contient des extraits ne peut pas l'être, pour ne rien perdre.

## Version 0.9.8 — Paroles, DJ edit plus simple

### D-831 · Langue et paroles (Whisper)
Modèle de reconnaissance de la parole libre Whisper « small » (OpenAI, licence MIT), dans la conversion ONNX quantifiée d'onnx-community (licence Apache 2.0) : encodeur 92 Mo, décodeur 156 Mo, vocabulaire 1 Mo, empreintes SHA-256 fixées, téléchargés à la première utilisation avec accord (même moteur ONNX Runtime que la séparation). « small » : compromis entre taille et qualité (« base », plus petit, est moins fiable sur le chant ; « large » est trop lourd : 1 à 1,5 Go). La voix est d'abord isolée (Demucs, morceau entier), ramenée en mono 16 kHz (filtre passe-bas puis rééchantillonnage), découpée en passages de 30 s ; les passages sans voix sont sautés. Langue : sur les 3 passages où la voix est la plus forte (probabilités additionnées). Transcription : décodage glouton sans horodatage, jetons interdits de la configuration d'origine. Passages écartés : « pas de parole » probable avec confiance faible, confiance moyenne trop basse, boucle de répétition, phrases parasites connues (génériques de sous-titres). Vérifié sur des voix de synthèse française et anglaise (langue juste à 99 %, texte exact) et sur deux morceaux chantés de la bibliothèque, en lecture seule (« On avance » : français à 92 %, paroles très proches ; « Someone Like You » : anglais à 91 %, paroles très proches ; 4 à 6,5 minutes par morceau, dont 3 à 4 pour la séparation). Le modèle (~400 Mo de mémoire) est libéré à la fin de la tâche.

### D-832 · Écriture du commentaire
Nouveau champ écrit : le commentaire principal (ID3 COMM sans description, en UTF-16, langue « eng » ; Vorbis COMMENT ; M4A ©cmt ; WAV : ID3 et RIFF ICMT). Les commentaires des autres logiciels (avec une description : iTunes, Serato…) ne sont pas touchés. Relecture de contrôle comme les autres champs, annulation (l'ancien commentaire est gardé dans l'historique). Les paroles sont ajoutées après l'ancien commentaire (« ancien | Paroles (langue) : … ») ; une transcription précédente de l'application est remplacée ; les données techniques hexadécimales (iTunNORM) ne sont pas reprises ; paroles limitées à 1 500 caractères (coupées sur un mot). Le mot « Paroles » et le nom de la langue suivent la langue de l'interface. Modification automatique : un champ verrouillé n'est pas modifié. Langue, confiance et paroles sont aussi gardées en base (migration 14), affichées dans le détail.

### D-833 · DJ edit plus simple à prendre en main
Rappel des trois étapes en haut, cadres numérotés, réglages rangés en groupes nommés. Défilement de la forme d'onde par une vraie barre de défilement (comme l'arrangeur). Aimantation propre à l'arrangeur (Mesure / Temps / Libre), indépendante de la sélection du haut. Arrangement vide au départ, avec modèles rapides (morceau entier, intro répétée, outro répétée) : l'intro répétée n'est plus imposée. Annuler / rétablir (100 étapes, Ctrl+Z / Ctrl+Y ; un glisser compte pour une étape s'il a changé quelque chose). Repère : début, ±1 mesure (Maj : 4), Début / Fin, y compris pendant l'écoute (elle reprend à la nouvelle position). « Retour en arrière / en avant rapide » a été compris comme ces deux fonctions à la fois (annuler / rétablir et recul / avance du repère).

## Version 0.9.9 — Séparation par passages, arrangeur plus visuel

### D-834 · Pistes séparées calculées par passages
Le modèle Demucs rend toujours les 4 pistes ensemble : n'en demander qu'une ne serait pas plus rapide. Le gain vient de ne traiter que les fenêtres de 3,9 s qui couvrent les extraits utilisés (avec 0,5 s de marge), au lieu du morceau entier. Les 4 pistes sont gardées dans 4 fichiers de travail bruts (f32 stéréo 44,1 kHz, à zéro hors des passages calculés), de sorte que changer de son sur un passage déjà calculé est immédiat. Mesuré sur « On avance » : 43 s pour un passage de 16 s la première fois (chargement du modèle compris), contre 3 à 4 minutes pour le morceau entier ; ensuite instantané. Écoute, boucle et export calculent d'eux-mêmes ce qui manquerait. Progression envoyée à la fenêtre (`stems:progress`), bandeau en haut de la fenêtre avec temps restant, message « prêt » ou « échec » (avec « Réessayer »).

### D-835 · Source « Instruments »
Nouvelle origine d'extrait : basse + autres (ni batterie, ni voix). « Instrumental » est renommé « Instrumental + batterie » pour lever l'ambiguïté.

### D-836 · Arrangeur plus visuel
Chaque extrait affiche la forme d'onde en 3 bandes du morceau sur son passage (répétée) — y compris pour une piste séparée, dont la forme propre n'existe qu'une fois calculée : les kicks restent au même endroit, ce qui suffit pour caler. Pistes plus hautes (64 px). Zoom par Ctrl + molette comme sur la forme d'onde, le repère d'écoute gardant sa place à l'écran (au centre s'il était hors de vue) ; molette seule : défilement. Fondus réglables à la souris par des poignées aux coins du haut (au plus la moitié de l'extrait, calés sur les temps sauf en mode Libre), pente dessinée ; la poignée de répétition passe en bas à droite.

## Version 0.9.10 — Analyse unique, paroles en ligne, genres

### D-837 · Une seule fenêtre d'analyse
« … › Analyser… » remplace les actions séparées (BPM / tonalité, volume, structure, voix) et ajoute la qualité audio et les paroles : cases à cocher, lancées ensemble (chaque analyse reste une tâche de fond distincte, avec sa propre garde « déjà en cours »). Choix gardé dans le navigateur intégré (préférence d'affichage). Les boutons rapides du panneau de détail (qualité, structure) restent.

### D-838 · Paroles cherchées en ligne au lieu de la transcription
La transcription par Whisper (0.9.8–0.9.9) est retirée : lente (2 à 6 minutes par morceau) et imparfaite sur le chant. Les paroles sont cherchées dans LRCLIB (lrclib.net : base libre et gratuite, sans clé, recherche par titre et artiste ; réponse en environ 1 s, mise en cache 30 jours comme les autres sources). Seuls l'artiste principal et le titre sans version sont envoyés. Résultat retenu : même titre (sans parenthèses, crochets ni « feat. ») et même artiste ; paroles non vides en priorité, sinon « instrumental » si la base l'indique. Langue déduite du texte par les mots les plus courants (7 langues : français, anglais, espagnol, allemand, italien, portugais, néerlandais ; « non reconnue » sinon). Paroles gardées dans une table dédiée (migration 15), affichées dans le détail même si l'écriture du fichier a échoué, et ajoutées au commentaire (règles de D-832, paroles mises sur une ligne avec « / »). Le dossier de l'ancien modèle de transcription (~250 Mo), s'il existe, est effacé à la première recherche. Raison de l'absence des paroles dans le détail en 0.9.8 : elles n'étaient affichées qu'avec une analyse de voix valide pour le fichier exact ; désormais, ligne « Paroles » toujours présente (avec « Chercher les paroles »).

### D-839 · Catalogue des genres
Table `genres` (nom unique sans tenir compte des majuscules), remplie à la migration avec les genres de la bibliothèque, l'écriture la plus fréquente gardée. Réglages › Genres : ajouter, renommer / fusionner (option : corriger les tags des morceaux qui portent l'ancien nom, en une action annulable), retirer (les morceaux gardent leur genre). Saisie manuelle dans le détail : l'écriture du catalogue est appliquée (comparaison sans majuscules ni accents) ; un genre absent n'est pas écrit, un message propose de l'ajouter puis de l'appliquer. Les genres venus des recherches en ligne ne passent pas par le catalogue (à voir : docs/IDEES.md).

### D-840 · Note WAV réduite
Une ligne courte avec l'icône ⓘ ; explication et bouton « Convertir en AIFF… » au clic seulement.

## Version 0.9.11 — Réglage des enchaînements d'un set, exports vers les logiciels DJ

### D-841 · Enchaînements réglables
Le moteur d'essai d'enchaînement accepte des réglages : point de mélange dans A et entrée de B (en mesures depuis le premier temps), décalage fin de B (±250 ms), longueur (4 à 64 mesures), mesures de A écoutées avant, tempo du mélange (les deux morceaux y sont ramenés, demi / double tempo compris) et tempo de B après le mélange (atteint linéairement sur 8 mesures). Les deux morceaux sont rééchantillonnés comme des platines sans « master tempo » (±16 % au plus). Sans réglage : calage automatique d'avant (début de l'outro, premier temps de B). Réglages gardés par set et par paire de morceaux (table `set_mixes`, migration 16) ; supprimés quand ils reviennent à « tout automatique ». Le panneau est dans l'écran Sets (pas d'écran à part) pour ajuster la liste en même temps. Écoute seulement : aucun fichier n'est créé.

### D-842 · Exports vers les logiciels DJ
Choix des logiciels dans les réglages (`dj_software`, Rekordbox par défaut). Formats :
- Serato : crate binaire (`vrsn`, `osrt`, `ovct`, puis `otrk`/`ptrk` en UTF-16 gros-boutiste), chemins relatifs à la racine du disque ; écrite dans `<disque>\_Serato_\Subcrates` (disque système : `Musique\_Serato_`), une par disque ; dossier `_Serato_` jamais créé par l'application (s'il manque, Serato n'a pas ce disque : message).
- Traktor : NML version 19 (collection des morceaux + playlist par clé « volume/:dossier/:fichier »), fichier choisi par l'utilisateur.
- VirtualDJ : M3U dans `Documents\VirtualDJ\Playlists` (ou OneDrive, ou macOS Application Support), sinon emplacement choisi.
- Engine DJ : M3U8 choisi par l'utilisateur. Écrire dans la base d'Engine DJ (SQLite) a été écarté : risque d'abîmer sa bibliothèque ; Engine DJ lit aussi les bibliothèques Rekordbox et Serato.
Protection : un fichier d'export existant n'est remplacé que si son empreinte est celle de notre dernier export (table `export_files`), sinon « nom (2) ». **Non vérifié dans les logiciels eux-mêmes** (aucun n'est installé sur l'ordinateur de développement) : formats écrits d'après leurs descriptions publiques ; à valider par l'utilisateur.

## Version 0.9.12 — Nouveau logo

### D-843 · Logo et icônes
Logo fourni par l'utilisateur (casque et onde aux couleurs violet → bleu → orange, fond transparent). Deux usages :
- logo entier (recadré sur son contenu) : écran d'accueil, Notice, README ;
- icône de l'application et de l'installateur : le casque et le départ des ondes, agrandis sur un carré arrondi sombre (la forme d'onde entière, très large, serait illisible en 16 à 32 px et le fond transparent disparaîtrait sur une barre des tâches claire). Fichier source : `src-tauri/icons/logo-source.png` ; tailles générées par `tauri icon` (Windows, macOS ; les dossiers Android et iOS générés sont retirés, sans usage).

## Version 0.9.13 — Icône définitive

### D-844 · Icône de l'application
L'icône fournie ensuite par l'utilisateur (marque géométrique noire, deux carrés imbriqués) remplace celle tirée du logo au casque (D-843) : icône de l'application et de l'installateur sur un carré arrondi blanc (visible sur une barre des tâches claire ou sombre), et marque seule dans la barre latérale (passée en blanc en thème sombre). Le logo au casque reste le logo complet : écran d'accueil, Notice, README.

## Version 0.9.14 — Dossiers cloud et bibliothèque partagée (phase 9)

### D-845 · Passer par les applications officielles des services
Choix validé par l'utilisateur : la musique reste dans le cloud et l'application y accède par le dossier que crée l'application officielle du service (Google Drive pour ordinateur, OneDrive, Dropbox, iCloud Drive) ou par un NAS monté comme un disque. Une connexion directe aux comptes aurait demandé un compte développeur chez chaque fournisseur (et la vérification de Google). Avantages : tous les services d'un coup, lecture en continu assurée par le service, aucun mot de passe dans l'application.

### D-846 · Indexation sans téléchargement
Fichier « en ligne seulement » reconnu par ses attributs (Windows : OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS ; macOS : SF_DATALESS) : jamais ouvert pendant l'indexation, enregistré avec son nom (statut `cloud`, badge « Cloud »), puis complété par la bibliothèque partagée. Empreintes audio non calculées dans les dossiers cloud (elles liraient tout le fichier). Un service qui n'utilise pas ces attributs (Google Drive en mode diffusion, NAS) est lu normalement : seules les parties utiles du fichier sont lues pour les tags. **Non vérifié avec de vrais fichiers en ligne seulement** (OneDrive de l'ordinateur de développement : fichiers tous présents) ; vérifié par tests automatiques.

### D-847 · Bibliothèque partagée par fichiers, un par ordinateur
Une base SQLite dans un dossier synchronisé s'abîme si deux ordinateurs l'utilisent ; chaque ordinateur écrit donc seulement son fichier `.djlm/partage-<ordinateur>.json` (identifiant d'ordinateur créé une fois) et lit ceux des autres : aucun conflit d'écriture. Morceaux désignés par l'identifiant du dossier partagé (`.djlm/racine.json`) et leur chemin dans ce dossier : le dossier peut être à des endroits différents selon l'ordinateur. Fusion : morceau repris s'il n'a pas pu être lu ici (ou déjà repris et plus récent), pour le même fichier (taille, date à 2 s près) ; étiquettes ajoutées, jamais retirées (limite connue) ; playlists et sets identifiés (nouvel identifiant, date de modification tenue par la base) : le plus récent l'emporte, suppressions retenues ; analyses et paroles reprises si absentes ici. Écriture seulement quand le contenu a changé (empreinte), synchronisation chaque minute. Morceaux des playlists hors dossiers cloud : ni partagés, ni retirés. Migration 17.

## Version 0.9.15 — Logo définitif

### D-848 · Un seul logo partout
Logo définitif fourni par l'utilisateur (marque géométrique en dégradé rouge → orange, fond transparent), utilisé partout et remplaçant D-843 et D-844 : icône de l'application et de l'installateur (fond transparent, la marque occupe 88 % du carré ; le dégradé reste visible sur une barre des tâches claire ou sombre), barre latérale, écran d'accueil, Notice, README. Fichier source : `src-tauri/icons/logo-source.png`.

## Phase « Grande mise à jour » — décisions après le lot 0

### D-849 · Périmètre de la phase
Fiche événement, liste « à ne pas jouer » et notes de transition ne sont pas créées (inutiles à l'utilisateur) ; les lots C1, D1, D2 et E sont adaptés en conséquence (détail dans `docs/PHASE_MISE_A_JOUR.md`, « Décisions après le lot 0 »). Le Studio complète l'essai d'enchaînement et le DJ edit. Toutes les nouvelles données passent par la bibliothèque partagée (D-847), sans connexion à un compte. Import des grilles et repères Rekordbox au début du lot C2.

## Lot A1 — Raccourcis clavier configurables (version 0.9.16)

### D-850 · Registre d'actions et écoute unique du clavier
Registre dans l'interface (`src/core/actions.ts`) : identifiant, outil, portée, raccourcis par défaut (deux au plus), libellé et description FR/EN (`shortcuts.actions.*`, `shortcuts.desc.*`, vérifiés par un test), identifiant d'aide `action:<id>` pour le lot F. Une seule écoute du clavier (`src/core/keys.ts`) remplace la vingtaine d'écouteurs dispersés ; chaque écran branche ses actions (`useAction`) tant qu'il est affiché. Règles : une action « Dans cet outil » passe avant une action « Partout » ; les outils en fenêtre (DJ edit, outil BPM) ne gênent pas l'écran derrière (pas de conflit entre eux, et seuls leurs raccourcis marchent quand la fenêtre est ouverte, plus l'aide-mémoire) ; une touche seule ne fait rien dans un champ de texte (seules quelques combinaisons avec Ctrl / Cmd y marchent : palette, recherche, détail, aide). Les raccourcis de navigation dans les listes (flèches, page, Ctrl+A, Entrée) et le choix 1 à 9 d'À valider restent fixes, affichés « non modifiables ».

### D-851 · Notation des combinaisons
Enregistrées avec « Mod » (Cmd sur macOS, Ctrl sous Windows) : un même profil marche sur les deux, affiché avec ⌘ ⌥ ⇧ sur Mac. Clavier AZERTY : la rangée des chiffres (« & é " … » sans Maj) compte comme 0 à 9 ; un signe obtenu avec Maj (« / ») ne compte pas Maj. Combinaisons refusées : celles du système (Alt+F4, Alt+Tab, Ctrl+Alt+Suppr, Cmd+Q, Cmd+Tab, Cmd+Espace, Cmd+H, Cmd+M…), la touche Windows, Tab.

### D-852 · Raccourcis système
Option décochée par défaut, avec le module officiel `tauri-plugin-global-shortcut` (MIT ou Apache-2.0) : lecture / pause, suivant et précédent. Seules les combinaisons avec Ctrl, Alt ou Cmd, et les touches multimédia, sont inscrites (une touche seule hors de l'application gênerait tout le système) ; une combinaison déjà prise par une autre application est signalée.

### D-853 · Partage et réglage oublié
Les raccourcis sont un réglage partagé entre ordinateurs (bibliothèque partagée, le plus récent l'emporte) ; un réglage repris d'un autre ordinateur est relu aussitôt. Au passage : le réglage « Mes logiciels DJ » (0.9.11) n'était pas dans la liste des réglages autorisés et n'était donc pas gardé après redémarrage ; corrigé.

## Lot A2 — Recherche tolérante et noms latins (version 0.9.17)

### D-854 · Index de recherche en mémoire plutôt que l'index trigramme de SQLite
Le cahier des charges suggérait l'index trigramme de SQLite (FTS5 trigram). Retenu à la place : un index en mémoire, dans le cœur (`src-tauri/src/search.rs`) : vocabulaire de mots normalisés, morceaux de chaque mot avec le poids du champ, trigrammes de chaque mot (candidats approchés), forme « sonore » de chaque mot. Raisons : la distance de Damerau-Levenshtein par mot, les seuils 0 / 1 / 2 selon la longueur, les confusions de sons et le classement exact > début de mot > approché demandent de travailler mot par mot, ce que FTS5 ne fait pas ; le vocabulaire d'une bibliothèque (quelques dizaines de milliers de mots) tient en mémoire. L'index est construit au démarrage, en tâche de fond (environ 1,5 s pour 100 000 morceaux, mesuré en version optimisée ; recherche la plus lente : 25 ms). Ensuite, des déclencheurs SQLite notent chaque morceau ajouté, supprimé ou dont un texte cherchable change (`search_log`, migration 18) : seuls ces morceaux sont relus, dans un petit index ajouté au grand ; au-delà de 3 000 morceaux modifiés, l'index est reconstruit. L'ancien index FTS5 reste en place (inutilisé par la recherche, sans risque).

### D-855 · Normalisation commune
Une seule fonction (`search::words`) : décomposition Unicode et retrait des accents, minuscules, ligatures (œ → oe, æ → ae, ß → ss, ø → o…), apostrophes et points collent les lettres (« O'Neil » → oneil, « D.J. » → dj), autre ponctuation = espace ; « & / + / and / et / und / y » → « and », « feat / ft / featuring » → « feat ». Deux mots qui se suivent sont aussi indexés collés (« jay z » → « jayz »). Forme sonore : ph → f, ck / qu → k, c / s / q / z → k, y → i, w → v, lettres doublées réduites. Classement : exact 100, début de mot 60, approché 30, multiplié par le poids du champ (titre, artistes, nom latin 3 ; version 2 ; album, genre, fichier 1) ; tous les mots cherchés doivent répondre. « Vouliez-vous dire » : quand aucun morceau ne répond exactement à tous les mots, chaque mot sans réponse exacte est remplacé par le mot approché le plus fréquent de la bibliothèque.

### D-856 · Noms latins
Colonnes `latin`, `latin_source` (auto, musicbrainz, manual), `latin_at`, `latin_dirty` (migration 18). Un déclencheur marque « à recalculer » quand le titre, les artistes ou l'album changent ; le recalcul se fait dans le cœur juste avant la recherche (pas de fonction Rust dans SQLite : une connexion sans elle ne pourrait plus écrire). Un nom manuel n'est jamais recalculé ni remplacé (ni par MusicBrainz, ni par un autre ordinateur plus ancien). Calcul local : bibliothèque `any_ascii` (licence ISC) pour toutes les écritures ; elle suit les translittérations usuelles (cyrillique, grec, arabe, hébreu, coréen révisé, kana en Hepburn) ; les idéogrammes sont approximatifs. Format : « artistes – titre – album », seulement si l'un d'eux n'est pas en lettres latines. MusicBrainz (action « Générer les noms latins ») : recherche de l'artiste principal (`/ws/2/artist?query=artist:"…"`), retenu seulement si le nom correspond exactement (score ≥ 90) ; alias principal en lettres latines, sinon nom de tri retourné (« Utada, Hikaru » → « Hikaru Utada ») ; une requête par artiste, 1 par seconde. Partage : les noms manuels et MusicBrainz partent dans la photo partagée avec leur date, le plus récent l'emporte ; les noms automatiques sont recalculés sur chaque ordinateur.

### D-857 · Portée de la recherche tolérante
Appliquée à la case de recherche du tableau et à la palette (même commande). Les filtres par artiste et l'appariement (matching) du cahier des charges n'existent pas encore sous forme de saisie libre : la fonction de normalisation est prête pour eux (lots suivants).

## Lot A3 — Arborescence de genres (version 0.9.18)

### D-858 · L'arbre greffé sur le catalogue, rangé comme réglage partagé
L'arbre se greffe sur le catalogue des genres de la version 0.9.10 (table `genres`, inchangée) : il est rangé dans le réglage `genre_tree` (JSON genre → parent), et les refus dans `genre_refused`. Raisons : l'arbre est petit (quelques centaines de genres) ; ces deux réglages s'ajoutent aux réglages partagés de la bibliothèque partagée (le plus récent l'emporte), sans nouvelle table ni nouveau format d'échange. Trois niveaux au plus ; une boucle est refusée. Comparaison des noms sans majuscules ni accents ni ponctuation (normalisation du lot A2). Un renommage ou une fusion met l'arbre à jour.

### D-859 · Propositions
Pour chaque genre de la bibliothèque sans parent : d'abord la taxonomie de départ (`resources/genre_taxonomy.json`, copiée au premier usage dans le dossier de l'application sous `genre_taxonomy.json`, modifiable), sinon le nom (le plus long genre connu qui termine ou commence le nom : « Deep Tech House » → « Tech House »). Les propositions sont recalculées à chaque affichage : un genre nouveau en donne une aussitôt. Un refus est mémorisé (paire genre › parent). Rien n'est appliqué sans clic.

### D-860 · Fusion
La fusion réutilise le renommage du catalogue : écriture sûre des tags et historique (Ctrl+Z). L'aperçu est le message de confirmation qui annonce le nombre de morceaux corrigés.

## Lot A4 — Filtres rapides (version 0.9.19)

### D-861 · Modèle de filtres commun
La requête de la bibliothèque (`Query`) devient le modèle commun : les filtres rapides s'y ajoutent (année, genres et exclusions avec ou sans sous-genres, langues, BPM, clés Camelot, énergie, durée, formats exclus, qualité suspecte, date d'ajout, pas joué depuis, artistes). Une seule fonction construit les conditions SQL (`query::conditions`), utilisée par le tableau, les compteurs, les filtres intelligents enregistrés, et ensuite par la recherche en langage courant (B2) et le générateur (D2). Compteurs : pour chaque filtre, un regroupement SQL avec tous les autres filtres actifs (méthode habituelle des filtres à facettes), calculé à part du tableau pour ne pas le ralentir.

### D-862 · Filtre enregistré
« Enregistrer » crée un filtre intelligent avec une règle spéciale `filters` qui contient la requête (JSON) : elle est recalculée à chaque affichage, donc à jour. Dans l'éditeur de filtres intelligents, cette règle s'affiche « Filtres rapides enregistrés » (non modifiable, supprimable).

### D-863 · Champ Langue et date d'ajout
Colonnes `languages` (codes ISO 639-1 séparés par des virgules), `languages_at` (partage, le plus récent l'emporte) et `added_at` (date d'ajout ; pour les morceaux déjà là, la date de leur dernière lecture des tags) — migration 19. Les langues restent dans l'application : pas d'écriture dans les tags (le tag TLAN n'est pas lu par les logiciels DJ). Jamais devinées : la langue des paroles trouvées est proposée, jamais appliquée seule. Provenance, « explicite » et champs personnalisés n'existent pas dans la bibliothèque : la puce Divers l'indique.

### D-864 · Tonalité
Les tonalités sont rangées en notation musicale (« Am ») ou telles que lues ; le filtre compare en Camelot après normalisation (`normalize_key` puis `to_camelot`).

## Lots B1 et B2 — Recherche universelle et langage courant (version 0.9.20)

### D-865 · Appariement
Brique `library/matching.rs`, partagée par la recherche universelle et l'import de playlists (D1) : 1) ISRC identique ; 2) titre sans version ni « feat. », artiste principal (ou l'un des artistes) et famille de version (« Original Mix », « Album Version » et rien = même version ; « Radio Edit » et « Edit » ; « Extended » et « Club Mix »…) avec une durée à 3 s près → « présent », le meilleur fichier (sans perte d'abord, puis débit) ; même version mais durée éloignée → « à confirmer » ; autre version → « autre version » ; 3) sinon le premier résultat de la recherche tolérante, avec un score selon les mots du titre en commun → « à confirmer » à partir de 55 sur 100, sinon « manquant ». Les candidats viennent de l'index de recherche du lot A2 : rapide même sur 100 000 morceaux. L'ISRC des fichiers est maintenant lu et gardé (migration 20) ; les morceaux déjà indexés le reçoivent quand ils sont relus.

### D-866 · Recherche universelle
Panneau sous la case de recherche du haut (une seule barre). Deezer (`/search?q=`) et iTunes Search (`/search?entity=song`) sont interrogés en parallèle à partir de 3 caractères, 300 ms après la dernière frappe ; doublons fusionnés par artiste, titre et famille de version normalisés. iTunes : réponses gardées 24 h, un appel toutes les 3,1 s au plus (environ 20 par minute). Deezer : aucune réponse gardée sur le disque (ses conditions interdisent la copie locale, déjà noté pour la phase 2) : la phase demandait 24 h, ce point est volontairement écarté pour Deezer. Les extraits réutilisent l'écoute de la veille musicale (adresse cherchée au moment de l'écoute, son en mémoire seulement).

### D-867 · Langage courant
Analyseur local (`library/natural.rs`) : motifs chiffrés (BPM, années, note, tonalité, durée, lecture, ajout) puis groupes de mots les plus longs reconnus parmi les genres de la bibliothèque (arbre compris), les synonymes et le vocabulaire (`resources/nl_vocabulary.json`, copié au premier usage dans le dossier de l'application, modifiable). Les genres passent avant les langues (« variété française » est un genre). « sans X » où X n'est pas un genre : exclut les sous-genres du genre choisi qui contiennent ce mot (« techno sans hard » → sauf Hard Techno). « warm-up », « peak », « closing » utilisent l'étiquette du même nom si elle existe, sinon une plage d'énergie. Le résultat est une requête du modèle de filtres commun : la ligne « Rechercher avec filtres » l'applique sur demande seulement.

## Lot C1 — Vue partagée (version 0.9.21)

### D-868 · Deux panneaux, deux sélections
Le premier panneau est l'écran Bibliothèque existant ; le second (`SplitPanel`) a sa source, sa requête (modèle de filtres commun), son tri et ses colonnes (rangées à part). L'application garde une sélection par panneau ; « la sélection » utilisée par le détail, le menu « … » et les raccourcis est celle du panneau actif. Disposition gardée dans le navigateur intégré (comme les colonnes) : elle reste propre à chaque ordinateur.

### D-869 · Dépôts
Le glisser-déposer interne (`core/dnd.ts`) transmet maintenant la position de la souris : la ligne visée se calcule depuis la hauteur des lignes. Dans une playlist ou un set, l'endroit visé est « avant le morceau affiché à cette ligne », dans l'ordre de la playlist (nouvelle fonction `playlists::insert_at`, qui sert aussi à réordonner). Une playlist ne peut pas contenir deux fois le même morceau : le choix proposé est donc « déplacer » ou « laisser ». Vers un dossier : la boîte de déplacement existante (aperçu, mode protégé Rekordbox, historique). **Copie avec Alt / Option : non réalisée** (l'application n'a pas de fonction de copie de fichier vers un dossier de la bibliothèque) ; un message le dit et le déplacement est proposé. Source « playlists d'une fiche événement » retirée (fiche abandonnée, décision après le lot 0). Source « Set list » : les set lists générées (lot D2) sont des sets, donc proposées avec les playlists.

## Lot C2 — Lecture continue (version 0.9.22)

### D-870 · Grilles et repères Rekordbox
L'import du XML lit maintenant, pour chaque piste de la collection, les éléments `TEMPO` (début, BPM, mesure, temps) et `POSITION_MARK` (nom, type 0 repère / 1 fondu d'entrée / 2 fondu de sortie / 3 chargement / 4 boucle, début, fin, numéro -1 mémoire ou 0, 1, 2… hot cues). Ils sont rangés en JSON dans la table `rekordbox_cues` (migration 21), remplacés à chaque import, jamais renvoyés à Rekordbox.

### D-871 · Moteur de la lecture continue
Un mélangeur indépendant (`audio/continuous.rs`) calcule le son par blocs à 44,1 kHz stéréo ; la sortie (rodio, sur son propre fil) le tire. Un contrôleur sur un autre fil (`audio/queue.rs`) tient la file, prépare le suivant et reçoit les demandes de l'interface : une interface figée ne coupe pas le son. Chaque morceau est **décodé entièrement en mémoire** dès que le précédent commence (bien plus de 30 s avant son départ ; environ 50 à 100 Mo par morceau, deux ou trois à la fois au plus) : un disque débranché n'arrête pas le morceau en cours ni le suivant, et une écriture de tags sur un morceau de la file ne touche pas au son déjà en mémoire (les écritures n'ont donc pas besoin d'être différées). Conversion de fréquence par interpolation cubique (les fichiers à 48 kHz ; la plupart des fichiers DJ sont à 44,1 kHz et ne sont pas convertis). Fondu à puissance constante (cosinus / sinus), exact à l'échantillon près. Silences : seuil d'environ −50 dBFS au début et à la fin, remplacé par les repères Rekordbox de fondu quand ils existent. Volume : gain vers la cible (−9 LUFS par défaut, réglable) borné à +6 dB (−12 dB au plus en baisse), limiteur de crête à −0,26 dBFS. Un fichier illisible est sauté : le suivant de la file est préparé aussitôt, pendant que le morceau en cours joue.

### D-872 · Priorités et sortie casque
Un aiguillage commun (`audio/route.rs`) : pendant la lecture continue, le lecteur (et donc les extraits, les essais d'enchaînement, le DJ edit, puis le Studio) s'ouvre sur la sortie casque choisie, sinon il refuse de jouer (message). Sorties choisies par leur nom ; une sortie introuvable donne la sortie par défaut. Sortie perdue en cours de lecture : signalée par la carte son, la lecture se rebranche sur la sortie par défaut.

### D-873 · Veille, fermeture, historique
Mise en veille empêchée : `SetThreadExecutionState` sous Windows, `caffeinate` sous macOS, le temps de la lecture. Fermer la fenêtre pendant la lecture continue demande une confirmation. Chaque morceau qui commence est inscrit dans `plays` (source « continuous »).

### D-874 · Test de 8 heures
Le test long simule 8 heures de lecture hors temps réel (morceaux de 40 à 100 s, un fichier sur dix illisible) : jamais plus d'une seconde de silence, trois morceaux en mémoire au plus. Il tourne en version optimisée (`cargo test --release`) ; une version de 20 minutes tourne avec les autres tests.

## Lot D1 — Import de playlists externes (version 0.9.23)

### D-875 · Services
Conditions vérifiées d'après la phase (novembre 2026) et notées dans `docs/SOURCES.md`. Deezer : `/playlist/{id}` puis `/playlist/{id}/tracks` page par page, sans clé ni cache. YouTube : `playlists` et `playlistItems` (50 par page, 1 unité de quota par page) avec la clé API de l'utilisateur, rangée dans le trousseau (`youtube_api_key`). Spotify : compte lié existant (veille musicale), `/playlists/{id}/items` (nouveau nom de février 2026, avec repli sur `/tracks`) ; un refus (403 / 404) donne l'explication « collaborateur ou copie ». Apple Music : non réalisé (jeton du programme développeur payant) ; l'adresse est reconnue et la solution de repli expliquée. Le point « playlistes partagées via `globalId` » n'est pas testé, faute de jeton.

### D-876 · Nettoyage, appariement, réimport
Titres de vidéos : retrait des mentions entre crochets ou parenthèses contenant « official, officiel, video, clip, lyrics, paroles, audio, visualizer, HD, HQ, 4K… », de ce qui suit « | » et des mots-dièse, puis découpage « Artiste - Titre » et séparation de la version. Appariement : brique du lot B1 (ISRC, artiste / titre / version, durée). Chaque import d'un lien (ou d'un fichier) est gardé (table `playlist_imports`, migration 22) pour montrer les ajouts et retraits au réimport. Rapport : CSV (Excel l'ouvre directement) ; **pas de rapport PDF** (le CSV suffit à l'envoi ; la phase demandait « CSV ou PDF »). Action « Joindre à la fiche événement » retirée (fiche abandonnée).

## Lot D2 — Générateur de set list (version 0.9.24)

### D-877 · Extension du générateur existant
Nouveau module `prep/setlist.rs` à côté du générateur rapide de la phase 8 (gardé pour l'écran Sets). Réserve : modèle de filtres commun (genres de l'arbre, années, langues, note, exclusions, qualité, pas joués depuis N jours), playlists sources, titres bannis, morceaux surjoués (nombre d'écoutes), fichiers lisibles sur un disque branché, durée d'au moins une minute. Courbe : énergie visée (Progressive 3 → 9 ; Dynamique = Progressive ± 1,8 en vagues de 20 à 60 min ; Stable 6 ; Personnalisée = points dessinés), BPM visé = position de l'énergie dans la plage de BPM (choisie, sinon du 10e au 90e centile de la réserve). Recherche en faisceau : 20 suites gardées, 12 prolongements par suite, candidats pris dans la fenêtre de BPM du morceau précédent (± écart maximal) et filtrés par l'harmonie stricte, la diversité et la durée (jamais plus de 3 min au-delà) ; au-delà de 1 200 candidats, un échantillon tiré avec la graine. Si rien ne convient, les contraintes sont relâchées avec une pénalité et une alerte. Graine : petit bruit reproductible sur les scores (même graine, même liste). Titres « doit être joué » absents de la meilleure suite : insérés à la position où tempo et énergie conviennent le mieux, en retirant au besoin un morceau ordinaire ; sinon alerte.

### D-878 · Enregistrement et versions
Une set list enregistrée est un **set** (playlist « set », déjà partagée entre ordinateurs). Ses critères et ses versions sont rangés dans la colonne `rules` du set (inutilisée pour un set) : ils voyagent avec lui. Chaque morceau d'une version garde artiste et titre pour être retrouvé sur un autre ordinateur. Export : la fenêtre « Exporter vers… » existante ; PDF : impression du navigateur intégré (mise en page d'impression dédiée). « Exclure les versions explicites » : non réalisé, le marqueur « explicite » n'existe pas dans la bibliothèque. Lien avec une fiche événement : retiré (fiche abandonnée).

## Lot E — Studio (version 0.9.25)

### D-879 · Changement de tempo : timestretch plutôt que Signalsmith Stretch
La phase proposait Signalsmith Stretch (module Rust, MIT) et, en alternative, `timestretch`. Le module Rust de Signalsmith compile du C++ et génère ses liaisons avec `bindgen`, qui exige libclang (absent de cet ordinateur, et des compilations Windows / macOS habituelles). Retenu : `timestretch` 0.17 (MIT, 100 % Rust, pensé pour la musique électronique), en calcul « portable » (même résultat partout, exports identiques). Contrôle sur un son de test : 440 Hz accéléré de 6 % reste à 440 Hz (à moins de 1 %).

### D-880 · Moteur du Studio
Mélangeur indépendant (`audio/studio.rs`) : deux platines lisant leur son en mémoire, égaliseur 3 bandes par séparation (passe-bas 250 Hz, passe-haut 3,5 kHz, le reste en médiums ; gain de 0 = coupure totale), filtre unique (passe-bas de 20 kHz à 200 Hz, passe-haut de 20 Hz à 5 kHz), crossfader à puissance constante ou sec, limiteur général. Tempo avec tonalité gardée : le morceau entier est recalculé en tâche de fond à chaque nouveau tempo (quelques secondes) ; en attendant, la platine accélère l'ancien son (tonalité qui suit, brièvement). Synchronisation : tempo de B = BPM actuel de A / BPM de B, puis décalage de B d'une fraction de temps pour aligner les phases (grilles Rekordbox, manuelles ou du tag). Gestes : réglages horodatés à l'échantillon près depuis le départ de la pré-écoute, rejoués à l'identique ; le rendu exporté passe par le même calcul. Pré-écoute au casque : seconde sortie (sortie casque des réglages), voies marquées « casque ».

### D-881 · Données et limites
Tables `studio_grids` (grilles réglées à la main) et `studio_transitions` (morceaux, points, tempo, gestes, note, commentaire) : migration 23. Les transitions suivent sur les autres ordinateurs (photo partagée, le plus récent l'emporte). Il n'existait pas de « notes de transition » (abandonnées après le lot 0) : la transition sauvegardée est autonome. **Non réalisé** : export MP3 (aucun encodeur MP3 à licence permissive dans l'application ; WAV seulement), affectation MIDI (pas de module MIDI dans l'application).

## Lot F — Aide intégrée et visite guidée (version 0.9.26)

### D-882 · Visites, bulles, astuces
Contenus dans `src/core/help.ts` (étapes, bulles, astuces) et les fichiers de traduction (`help.tours`, `help.bubbles`, `help.tips`). Une visite par écran de la barre latérale, plus la vue partagée, la recherche universelle, l'import de playlist, les genres et les raccourcis. Une étape vise un élément par son sélecteur ; s'il n'est pas affiché, la bulle se place au centre. Visites vues et astuce suivante gardées dans le navigateur intégré (propres à chaque ordinateur) ; « Ne plus afficher » est un réglage (`tours_off`, `tips_off`). Les astuces liées à une action affichent le raccourci réglé (registre). Tests automatiques : chaque écran a une visite complète en français et en anglais, chaque fonction marquée avancée a sa bulle et sa rubrique, au moins 50 astuces, raccourci personnalisé affiché.

### D-883 · Centre d'aide et Nouveautés
Le centre d'aide reste l'écran Notice (le guide). Sa recherche reprend les règles du lot A2 en TypeScript (normalisation, Damerau-Levenshtein 0 / 1 / 2 fautes selon la longueur, début de mot), titres d'abord. Nouveautés : tirées de `CHANGELOG.md` (inclus dans l'application), montrées une seule fois par version ; à la toute première installation, rien n'est montré.

### D-884 · Studio : présentation revue (version 0.9.27)
À la demande de l'utilisateur (écran pas assez fluide, commandes difficiles à repérer). Formes d'onde dessinées à chaque image (requestAnimationFrame) avec une position calculée entre deux nouvelles du cœur (toutes les 150 ms) : défilement fluide sans surcharger le cœur ; la vue générale est dessinée une fois puis recopiée. Clic ou glissé sur une forme d'onde : déplacement de la lecture. Couleur par platine (A bleue, B orange) sur l'en-tête, le bouton Lecture, les curseurs et la voie de la table ; commandes groupées (lecture, tempo, puis onglets « Sauts et boucles » et « Grille ») ; boutons rotatifs de Remaster sur deux colonnes, fader à côté ; étapes numérotées ; bibliothèque intégrée en bas (glisser ou double-clic). Mise en page qui s'adapte à la largeur réellement disponible (requêtes de conteneur) ; panneau de détail masqué sur cet écran.

### D-885 · Studio : recalage en direct, BPM à la main, analyse au chargement (version 0.9.28)
Recalage : tant que le bouton est maintenu, la platine lit 2 % plus vite ou plus lentement (6 % avec Maj), sans toucher au tempo réglé ; au relâchement, retour immédiat au tempo réglé. C'est le geste « pousser / freiner le disque » des DJ, plus naturel que les petits sauts de ±10 ms (gardés). Le BPM se règle aussi par pas de 0,1 ou en le tapant (tempo = BPM voulu / BPM d'origine, entre 50 % et 150 %). Au chargement, si le morceau n'a ni BPM ni tonalité dans ses tags et pas encore d'analyse, l'analyse de l'application (celle de « Analyser BPM et tonalité ») se lance en tâche de fond ; le résultat est rangé dans la table d'analyse (jamais écrit dans le fichier) et affiché dès qu'il est prêt (« analyse… » en attendant). La grille vient alors de ce BPM (« grille : analyse »).

### D-886 · Lecture continue : types de transition et calage des tempos (version 0.9.28)
Quatre transitions, calculées dans le mélangeur : fondu de volume (à puissance constante, comme avant) ; filtre (le sortant perd ses basses par un passe-haut qui monte de 20 Hz à 3 kHz pendant que le suivant s'ouvre par un passe-bas de 300 Hz à 20 kHz) ; écho (le dernier temps du sortant part dans un écho de 3/4 de temps, réinjecté à 55 %, et le suivant démarre net à plein volume) ; coupure nette. Calage des BPM : pendant la transition, le morceau entrant est lu à la vitesse qui donne le tempo du sortant (demi et double tempo compris) si l'écart est de 8 % au plus ; au-delà, rien n'est calé (un écart plus grand s'entendrait). Une fois le sortant terminé, la vitesse revient au tempo d'origine en 8 secondes environ, sans à-coup. La vitesse change aussi la hauteur du son (comme une platine sans verrouillage de tonalité) : c'est léger à 8 % au plus, et le calcul reste assez simple pour une lecture de plusieurs heures sans risque de coupure. BPM : tag, sinon analyse. Réglages partagés : `continuous_transition` et `continuous_match_bpm`.

### D-887 · Lecture continue : bibliothèque entière et suggestions ; Sets regroupés (version 0.9.28)
La petite recherche (8 résultats) est remplacée par le tableau complet de la bibliothèque (le même que partout, avec tri et colonnes), la ligne survolée étant nettement surlignée pour éviter les erreurs de clic. Idées pour la suite : les 6 morceaux les plus proches du dernier morceau de la file (même calcul que « Similaires » : tempo, tonalité, énergie, genre, son), hors morceaux déjà en file. Le panneau de détail est masqué sur cet écran. Sets et Set list : un seul écran « Sets » avec deux onglets (« Mes sets », « Générer une set list ») ; les deux écrans restent séparés dans le code et l'ancien lien vers la set list (visites guidées, Notice) ouvre directement le second onglet.

## Retours de l'utilisateur (version 0.9.29)

### D-888 · Lecteur par défaut des fichiers audio
Associations de fichiers déclarées dans la configuration de l'installateur (mp3, wav, flac, aif, aiff, m4a, ogg, opus) : l'application apparaît dans « Ouvrir avec » et peut être choisie comme lecteur par défaut. Depuis Windows 10, une application ne peut pas se déclarer lecteur par défaut d'elle-même (Windows l'interdit, pour protéger le choix de l'utilisateur) : le bouton ouvre la page « Applications par défaut » de Windows, avec les étapes. Un seul exemplaire de l'application à la fois (module officiel « single-instance » de Tauri, licence MIT / Apache) : un fichier ouvert pendant qu'elle tourne lui est transmis, et deux exemplaires ne travaillent jamais en même temps sur la même base. Le fichier ouvert est seulement lu : s'il est dans la bibliothèque (même chemin complet), il est lu comme un morceau de la bibliothèque ; sinon il est lu directement, sans être ajouté ni modifié. Mac : fichiers reçus du Finder par l'événement d'ouverture de Tauri (non essayé ici, Mac différé).

### D-889 · Progression des tâches au milieu de l'écran
Carte centrée, sans voile : l'écran reste utilisable autour. Elle reprend les tâches de fond déjà suivies (même source que la liste des tâches en haut). Elle apparaît après 1,2 s de travail, pour que les tâches très courtes ne fassent pas clignoter l'écran. « Réduire » la cache pour les tâches en cours (elles restent dans la liste du haut). Réglage `task_overlay` (activé par défaut) pour la désactiver. Les traitements qui ont déjà leur propre indicateur sur leur écran (Remaster, export du Studio, générateur de set list) ne passent pas par cette carte.

### D-890 · Lecteur : titre défilant, BPM et tonalité
Le titre et les artistes défilent en aller-retour (pause au début et à la fin, arrêt au survol) seulement s'ils dépassent la place ; le défilement est coupé si l'ordinateur demande moins d'animations. BPM et tonalité (notation choisie dans les réglages) dans deux pastilles fixes à côté.

### D-891 · Studio : formes d'onde en couleurs
Toutes les 10 ms, le cœur calcule la crête (hauteur) et l'énergie de trois bandes : graves sous 200 Hz, aigus au-dessus de 2,5 kHz, médiums entre les deux (filtres simples à un pôle). Médiums ×1,6 et aigus ×3 pour compenser leur énergie naturellement plus faible. Couleur : la bande dominante à fond, les autres en proportion (courbe qui accentue l'écart), avec un minimum pour ne jamais tomber au noir. Rouge = graves, vert = médiums, bleu = aigus, comme le standard des logiciels DJ. Tests automatiques : un son grave sort rouge, un médium vert, un aigu bleu.


## Retours de l'utilisateur (version 0.9.30)

### D-892 · Icônes des fichiers audio
Icônes fournies par l'utilisateur pour MP3, WAV, FLAC et M4A (`src-tauri/icons/filetypes/source`). AIFF (et .aif), OGG et OPUS sont dessinées dans le même style par un petit outil (`tools/filetype-icons`, à relancer si un modèle change) : fond recoloré, lettres carrées redessinées aux mêmes mesures, logo conservé ; une couleur distincte par format. Chaque icône est un fichier .ico de 16 à 256 px. Une association par format (classe « DJLibraryManager.<ext> ») au lieu d'une seule pour tous, puisqu'une classe n'a qu'une icône. Tauri ne sait pas donner une icône par association : un petit script ajouté à l'installateur .exe (`src-tauri/windows/hooks.nsh`) inscrit l'icône de chaque classe, ajoute l'application à « Ouvrir avec » de chaque format sans retirer les autres, et prévient l'Explorateur ; la désinstallation retire ces entrées. L'installateur .msi garde l'icône de l'application. Mac : pas encore (différé, noté dans les idées).

### D-893 · Mise à jour en un clic (Windows)
Complète D-406 : l'installation reste un geste de l'utilisateur, mais se fait sans passer par le navigateur. L'adresse est relue auprès de GitHub au moment du clic (jamais fournie par l'interface) et doit être un fichier publié du dépôt de l'application ; le fichier n'est lancé que si sa taille et son empreinte SHA-256 sont exactement celles publiées par GitHub (sinon il est supprimé). Le téléchargement passe par les tâches (progression au milieu de l'écran, annulable). L'installateur est ensuite lancé et l'application se ferme pour qu'il puisse la remplacer. Refusé pendant la lecture continue. L'application n'étant pas signée, Windows peut afficher son avertissement habituel. Mac : la page de téléchargement s'ouvre (le .dmg ne s'installe pas tout seul).


## Correction (version 0.9.31)

### D-894 · Lecteur : une file de lecture neuve par morceau
Cause : le lecteur gardait la même file de lecture (rodio) d'un morceau à l'autre. Un morceau décodé au fil de l'eau ne dit pas à l'avance la longueur de ses blocs ; la conversion vers la sortie son restait donc réglée sur la fréquence (et le nombre de voies) du premier morceau joué. Un morceau à 48 kHz après un morceau à 44,1 kHz était lu environ 8 % trop lentement, un morceau mono après un stéréo deux fois trop lentement. Le Studio et la lecture continue convertissent eux-mêmes chaque morceau à une fréquence fixe : ils n'étaient pas touchés. Correction : une file neuve à chaque morceau, dont la conversion se règle sur ce morceau. Test automatique : cinq sons de fréquences et de voies différentes à la suite gardent chacun leur durée exacte.


## Retours de l'utilisateur (version 0.9.32)

### D-895 · Playlist intelligente sur mesure
Demande : la création d'une playlist intelligente doit chercher les titres qui respectent les règles et créer une playlist sur mesure. La fenêtre cherche les titres pendant la saisie (attente de 0,3 s après la dernière frappe, seule la dernière recherche est affichée) avec les mêmes règles que les filtres (`rules_sql`, liste fermée de champs). Les règles dont la valeur n'est pas encore tapée sont ignorées, pour que la liste ne soit ni vide ni en erreur pendant la saisie. La nouvelle commande `playlist_find` ne modifie rien ; la création passe par la commande existante (playlist normale remplie avec les titres retenus), donc rien de nouveau dans la base. Limites : nombre de titres, durée totale (un titre trop long est sauté, un plus court peut encore entrer), un titre par artiste principal. Par défaut « playlist sur mesure » ; « filtre qui se met à jour tout seul » reste au choix, et un filtre existant se modifie comme avant. Les morceaux en quarantaine sont exclus, comme partout.

### D-896 · Feuille de route imprimée plus lisible
À l'impression, les couleurs de l'écran (gris clairs pensés pour le thème sombre) donnaient un texte pâle et fin. Pour l'impression seulement : fond blanc, tout le texte en noir (aucune transparence), épaisseur 600 (titres, heures et noms de morceaux 800), taille 12,5 pt (noms 13,5 pt), badges entourés de noir, un trait sous chaque ligne, une ligne n'est jamais coupée entre deux pages. L'affichage à l'écran ne change pas.


## Retours de l'utilisateur (version 0.9.33)

### D-897 · Genres : choix dans la liste, plus de saisie libre
Demande : les genres ne doivent pas être en saisie libre (modification d'un morceau, création des playlists) ; la liste se modifie uniquement dans Réglages › Genres. Le champ Genre du panneau de détail devient une liste déroulante (« aucun genre » + la liste des Réglages) ; plusieurs morceaux de genres différents affichent « valeurs différentes » ; un genre de fichier absent de la liste s'affiche « hors liste » sans être modifiable tant qu'on ne choisit rien. La proposition « L'ajouter et l'appliquer » est retirée : un genre hors liste n'est jamais écrit (garde-fou conservé). Dans les règles de playlist, le champ Genre propose la même liste, avec « est » par défaut (au lieu de « contient ») pour une correspondance exacte. Non concernés : les outils de nettoyage et la recherche en ligne, qui corrigent des tags existants avec leurs propres aperçus.


## Retours de l'utilisateur (version 0.9.34)

### D-898 · Remaster : export WAV, AIFF ou FLAC ; MP3 en attente
Le rendu reste un WAV 24 bits (fichier temporaire). Pour AIFF et FLAC, il est recopié dans le format voulu (AIFF : réécriture en entiers 24 bits, comme la conversion ; FLAC : codeur `flacenc` 0.5, licence Apache-2.0, pur Rust, lu au fil de l'eau), puis le son des deux fichiers est comparé échantillon par échantillon ; au moindre écart, rien n'est gardé. Le WAV intermédiaire est effacé (fichier temporaire de l'application, jamais un fichier de l'utilisateur). Correctif : flacenc inscrit dans l'en-tête une taille de bloc minimale qui compte le dernier bloc (plus court), ce que notre lecteur (Symphonia) refuse ; la taille minimale est ramenée à la taille maximale, conformément à la norme FLAC. Format inconnu refusé par le cœur. Le format choisi est gardé dans le navigateur de l'application (préférence d'affichage) et sert aussi au remaster en lot. Test : les trois exports d'un même morceau ont un son identique, aucun fichier temporaire ne reste, l'original est intact.
**MP3 non réalisé** : les encodeurs MP3 de qualité reconnue (LAME, shine) sont sous licence LGPL, exclue par le cahier des charges (licences permissives seulement). Il existe de petits encodeurs récents sous licence MIT / Apache (rusty_mp3, audio2mp3-core, chelys-mp3), mais peu éprouvés : à évaluer (qualité à l'écoute, débit 320 kbit/s) avant de les proposer. Noté dans les idées.

### D-899 · Fichiers introuvables : retirés de la bibliothèque, listés dans la Quarantaine
Demande : les fichiers introuvables doivent passer en quarantaine automatiquement et pouvoir être retirés de la bibliothèque, au lieu de rester visibles. Un fichier introuvable ne peut pas être déplacé dans `_Quarantaine` (il n'existe plus) : sa fiche est donc cachée de la bibliothèque, des playlists et des filtres (comme une fiche en quarantaine) et listée dans l'écran Quarantaine, section « Fichiers introuvables ». Le compteur « fichiers manquants » de la Santé continue de les compter. Actions : « Retrouver dans un dossier… » (outil existant de la Santé) et « Retirer de la bibliothèque » (confirmation ; efface uniquement les fiches à l'état « introuvable », jamais un morceau présent ; les données liées suivent par les règles de la base). Le marquage reste celui de l'indexation (un disque débranché n'est jamais « introuvable », il est « hors ligne »). Pas d'annulation par Ctrl+Z pour ce retrait : il n'y a aucun fichier en jeu, la confirmation l'explique.

### D-900 · Tâche réduite réaffichable
« Réduire » range la carte de progression dans une pastille en bas à droite (nom de la tâche, pourcentage, nombre d'autres tâches) ; un clic la réaffiche au centre. Le bouton « Réafficher la progression » de la liste des tâches fait de même (événement `tasks:overlay-show`).

### D-901 · Indicateur « Travail en cours »
Tous les appels au moteur passent par `src/core/invoke.ts`, qui compte les appels en cours. Si le plus ancien dure plus d'une seconde, `BusyIndicator` affiche une barre animée en haut et une étiquette avec le temps écoulé (mis à jour 4 fois par seconde). Raison : couvrir d'un coup toutes les opérations longues qui n'ont pas de carte de progression, sans toucher chaque écran. L'indicateur laisse passer les clics et ne s'imprime pas.

### D-902 · Pochette en ligne transmise prête à écrire
Les vignettes proposées viennent des 5 premiers résultats, mais le moteur ne cherchait la pochette choisie que dans le résultat retenu pour les textes : choisie ailleurs, elle était ignorée sans message. L'interface télécharge maintenant la pochette choisie, la prépare (`cover_prepare`) et l'envoie prête à écrire ; un échec de téléchargement affiche une erreur et n'applique rien.


### D-903 · Genre en ligne ramené au catalogue
Un genre trouvé en ligne n'est écrit que s'il correspond à un genre de Réglages › Genres : même nom (sans majuscules, accents ni ponctuation), sinon un parent (arborescence de l'utilisateur, puis taxonomie de départ), sinon le plus long genre du catalogue contenu dans le nom, sinon au moins la moitié des mots en commun. Rien de proche : le genre n'est pas écrit (`library::genres::nearest`). Raison : la règle de la 0.9.33 (aucun genre hors liste écrit) valait aussi pour la recherche en ligne.

### D-904 · Application automatique élargie
Demande de l'utilisateur : appliquer tout seul ce qui peut l'être. Un résultat au score « à valider » (60 à 89) est appliqué automatiquement si le fichier porte déjà le même titre, le même artiste (et la même version) que le résultat et que celui-ci ne fait que remplir des champs vides (aucune valeur existante différente). L'identité étant sûre, il n'y a rien à décider. Le reste ne change pas : une valeur existante différente part toujours dans À valider. Annulable comme toute application automatique.

### D-905 · Suppression du silence : son identique, ancien fichier en quarantaine
Exception au principe 1 (l'audio n'est jamais modifié), demandée explicitement par l'utilisateur et lancée à la main, morceau par morceau. Le son gardé n'est jamais recalculé : WAV et AIFF sont coupés octet par octet dans le bloc audio (les autres blocs, donc tous les tags, sont recopiés) ; FLAC est recompressé sans perte (codeur flacenc, même profondeur) avec ses blocs de métadonnées recopiés ; MP3 est coupé trame par trame (tag ID3 recopié, trame Xing/Info mise à jour : nombre de trames et d'octets, table de saut, CRC LAME), en gardant 3 trames d'amorce avant le premier son (réservoir de bits du décodeur). Chaque fichier produit est décodé et comparé à l'original échantillon par échantillon (MP3 : après les trames d'amorce) ; au moindre écart, rien n'est remplacé. Seuil par défaut −50 dBFS mesuré par fenêtres de 10 ms, marge de 10 ms gardée. Remplacement : l'original est renommé dans la quarantaine, le nouveau fichier prend son nom et sa fiche (playlists, notes, historique gardés) ; l'original obtient une fiche en quarantaine, restaurable à côté sous « … (Avec silence) ». L'annulation passe par la Quarantaine (pas par Ctrl+Z). Une structure modifiée à la main est recalée, une structure automatique est oubliée. M4A, OGG et OPUS ne sont pas pris en charge (pas de coupe sans réencodage ni d'encodeur libre).

### D-906 · Structure modifiée à la main
Champ `edited` dans la structure enregistrée (JSON). Une structure modifiée n'est plus jamais refaite par l'analyse (ni en lot ni sur demande) : seul « Revenir à l'analyse automatique » l'efface. À l'enregistrement, les sections sont recalées sur la grille et ne se chevauchent plus ; les repères sont triés. Raison : sinon toute modification de tag (qui change la date du fichier) aurait fait relancer l'analyse et perdre le travail.

### D-907 · Outils DJ Edit, Silence et Structure dans la barre de gauche
Les trois outils travaillent sur un morceau : le premier morceau sélectionné dans la bibliothèque, sinon une recherche dans l'outil (`ToolTrackPicker`). DJ Edit garde sa fenêtre existante, ouverte depuis l'outil.

### D-908 · Analyse « qualité et structure » regroupée
Le panneau de détail montre une seule ligne pour le contrôle qualité et la structure ; le bouton **Analyser** lance seulement les analyses qui manquent. Le menu clic droit lance les deux pour la sélection (`analyzeQualityAndStructure`).


## Grosse mise à jour (version 0.9.37)

### D-909 · Mises à jour signées (module officiel de Tauri)
Le module `tauri-plugin-updater` (MIT / Apache-2.0) vérifie chaque mise à jour avec une signature (clé publique intégrée à l'application, clé privée gardée hors du dépôt : dossier « DJ Library Manager - cle de mise a jour » dans Documents, et secrets GitHub `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). La compilation automatique ne produit le fichier `latest.json` et les fichiers signés que si le secret existe (`src-tauri/tauri.updater.conf.json`). L'application essaie d'abord la mise à jour signée (Windows et Mac), sinon garde la méthode de D-893. Téléchargement suivi dans les tâches et annulable ; installation Windows en mode « passif » (barre de progression, sans questions), puis relance.

### D-910 · Édition dans les cellules
Clic lent (plus de 0,45 s) sur une cellule d'un morceau qui était déjà le seul sélectionné, ou Maj+F2 (F2 garde le panneau de détail). Seules les colonnes de texte simples sont modifiables ; le genre se choisit dans la liste de Réglages › Genres. Les valeurs passent par la même écriture que le panneau de détail (historique, Ctrl+Z, mode protégé) ; année 1000 à 2999 et BPM 20 à 400, sinon refus avec un message.

### D-911 · ISRC dans la recherche en ligne
L'ISRC du fichier est d'abord cherché sur MusicBrainz puis sur Deezer. Un ISRC identique ajoute 25 points et lève le plafond de 75 appliqué sans empreinte audio : c'est un identifiant de l'enregistrement lui-même.

### D-912 · Déplacement entre deux disques
Un simple renommage est impossible d'un disque à l'autre. Trois étapes : copie sous un nom temporaire, écriture forcée sur le disque, comparaison octet par octet, puis renommage à la place finale ; l'original part ensuite en Quarantaine sur son propre disque (raison « déplacé »), jamais supprimé. En cas d'échec à n'importe quelle étape, la copie est effacée et l'original reste en place. Pas d'annulation par Ctrl+Z pour l'instant (restauration depuis la Quarantaine), noté dans IDEES.

### D-913 · Lecteur d'archives ZIP intégré
Les archives Bandcamp sont des ZIP simples (« stored » ou « deflate »). Un lecteur court, écrit dans l'application avec `flate2` déjà présent, évite une nouvelle dépendance. Chaque fichier est vérifié (CRC32, taille) ; seuls les sons et images sont extraits, avec des noms nettoyés (aucun chemin ne peut sortir du dossier). L'extraction se fait dans un dossier temporaire renommé à la fin ; l'archive est rangée dans « Archives ouvertes », jamais supprimée. ZIP64 et archives chiffrées : laissées telles quelles.

### D-914 · Encodeur MP3 : audio2mp3-core
Évalué sur des copies de deux morceaux réels à 320 kbit/s : rapport signal / bruit de 34,5 et 35,5 dB pour audio2mp3-core (MIT ou Apache-2.0, écrit sans reprendre de code LAME, shine ni FFmpeg) contre 30,9 et 31,7 dB pour rusty_mp3, aigus conservés pour les deux. rusty_mp3 écarté (qualité plus faible, provenance moins claire, versions changeant chaque jour), chelys-mp3 écarté (marqué expérimental). Chaque MP3 écrit est relu en entier (même fréquence, mêmes canaux, durée à 80 ms près). Le MP3 reste un format avec perte : proposé pour les clés USB et vieux lecteurs, pas comme format de travail.

### D-915 · Doublons sans tags
La recherche approfondie compare tous les morceaux dont la durée diffère de moins de 2 secondes, avec un tri rapide préalable sur l'empreinte (paires trop différentes écartées). Bouton séparé car plus long.

### D-916 · Tempo variable
Les changements de tempo sont saisis dans l'outil Structure (moment et nouveau BPM). Chaque changement est calé sur le temps le plus proche ; l'export Rekordbox écrit un repère de tempo par section (avec le numéro du temps dans la mesure).

### D-917 · Compte Tidal
Même principe que Spotify : connexion OAuth avec PKCE sur la page officielle de Tidal (le mot de passe n'est jamais tapé dans l'application), identifiant client créé gratuitement par l'utilisateur sur developer.tidal.com, jeton de renouvellement dans le trousseau du système. Première étape : lier, délier, voir ses playlists.

### D-918 · Bulle des tâches en bas à droite
La fenêtre des tâches en cours est maintenant une bulle fixe en bas à droite, au-dessus du lecteur, qui ne cache plus le centre de l'écran. L'indicateur « Travail en cours » se place à sa gauche quand les deux sont visibles.


## Nouveau nom (version 0.9.38)

### D-919 · « Noise » : ce qui change, ce qui ne change pas
Changent : nom affiché (fenêtre, menus, installateur, Notice), nom du programme (`noise.exe`), dossier d'installation, classes d'association des fichiers (`Noise.<ext>`), en-tête envoyé aux services en ligne (`noise/<version>`), exports (dossier « Noise » dans le XML Rekordbox, noms de fichiers proposés), fichier journal (`noise.log`). Ne changent pas, pour ne rien perdre : l'identifiant de l'application (`com.dj-library-manager.desktop`, qui désigne le dossier des données : bibliothèque, réglages, historique, quarantaine), le nom du trousseau (clés et comptes liés), les dossiers cachés `.djlm` (partage entre ordinateurs, fichiers temporaires), le nom du paquet Rust, le dépôt GitHub et la clé de signature des mises à jour. Comme l'installateur Windows range l'application sous son nom, l'ancienne serait restée installée à côté : l'installateur de Noise la retire (désinstallation silencieuse, qui ne supprime jamais les données), recrée les raccourcis (une mise à jour automatique n'en crée pas) et rend les formats audio à Noise (`src-tauri/windows/hooks.nsh`). Si Windows avait « DJ Library Manager » comme lecteur par défaut choisi par l'utilisateur, ce choix est à refaire une fois (Windows interdit à un programme de le faire). Mac : la mise à jour automatique remplace l'application à son emplacement ; le nom affiché devient « Noise », le fichier peut garder l'ancien nom dans le dossier Applications (noté dans IDEES).

### D-920 · Logo, icônes et créateur
Logo fourni par l'utilisateur (noir sur fond transparent, `docs/images/nouveau`), préparé par `tools/filetype-icons` (`--bin brand`) : mot « NOISE » recadré pour l'interface et le README, en blanc dans le thème sombre (sinon invisible) ; icône de l'application : « N » noir sur un carré blanc arrondi (un logo noir sur fond transparent disparaîtrait sur une barre des tâches sombre), tailles produites par `tauri icon`. Icônes des formats : celles fournies (MP3, WAV, FLAC, M4A, AIFF) ; OGG et OPUS redessinées sur le modèle WAV. Créateur « Underlight Événementiel » : éditeur de l'installateur Windows, droits d'auteur (Mac, Windows), auteur du paquet, Notice, écran d'accueil (bulle sur le logo de la barre de gauche), README, en-tête des exports Rekordbox.

### D-921 · Comptes développeur : SoundCloud et YouTube, les autres écartés
L'utilisateur veut que chaque plateforme acceptant un compte développeur (gratuit ou payant) soit proposée, toujours en option. État vérifié en décembre 2026 : SoundCloud (libre-service, mais réservé aux abonnés Artist Pro), YouTube (console Google Cloud, gratuit ; les playlists YouTube Music sont celles du compte YouTube) → ajoutés, avec la même connexion que Spotify et Tidal (page officielle du service, adresse de retour locale `http://127.0.0.1:43821/callback`, PKCE). Un module commun `watch/accounts.rs` décrit chaque service (adresses, secret obligatoire ou non, en-tête d'autorisation, lecture des playlists) : ajouter un service = ajouter une description. Le secret client (obligatoire chez SoundCloud) est rangé dans le trousseau, jamais dans les réglages. Écartés : Deezer (création d'applications fermée), Amazon Music, Beatport, Qobuz (accès réservé aux partenaires). Apple Music reporté : il faut un programme développeur payant et une clé privée, et sa documentation n'a pas pu être lue en détail ; à faire sur un vrai compte. Sans risque pour les fichiers audio : lecture seule des playlists.

### D-923 · Nouvelle adresse du dépôt GitHub
Le dépôt a été renommé de « app-player » en « DJ-Library-Manager » (décembre 2026). GitHub redirige l'ancienne adresse, mais l'ancienne méthode de mise à jour n'acceptait que les téléchargements de « app-player » : les deux noms sont désormais acceptés (`update::allowed_download`, `allowed_page`), la nouvelle adresse passe en premier pour le fichier de mise à jour signée et l'ancienne reste en second choix. Seuls ces deux dépôts du compte sont acceptés.

### D-924 · Import des playlists des comptes liés
L'import réutilise celui des liens et fichiers (lot D1) : même appariement à la bibliothèque, même écran de résultat, même suivi des morceaux ajoutés ou retirés depuis le dernier import (source « account:<service>:<identifiant> »). Une commande commune liste les comptes liés et leurs playlists. Tidal : format JSON:API, morceaux puis noms des artistes par lots de 20, pays du compte pour la disponibilité ; sans noms d'artistes, titre, ISRC et durée suffisent souvent. SoundCloud : « Artiste - Titre » dans le titre, sinon artiste de l'éditeur ou compte qui publie. YouTube : même nettoyage des titres de vidéos que l'import par lien. Les pages suivantes ne sont suivies que sur l'adresse du service. Lecture seule : rien n'est écrit chez le service, aucun fichier audio touché. Non essayé sur de vrais comptes Tidal, SoundCloud, YouTube (noté dans IDEES).

### D-925 · Signaler un bug par e-mail
L'application ouvre la messagerie de l'utilisateur (lien « mailto: ») avec l'objet et le message préremplis vers contact@underlightevent.com (adresse choisie par le créateur). Écarté : l'envoi direct par l'application, qui demanderait un mot de passe de messagerie ou une clé de service d'envoi rangés dans l'application, donc lisibles par n'importe qui (le code est public) et utilisables pour envoyer des courriels indésirables. Avec la messagerie de l'utilisateur, il relit avant d'envoyer et sait ce qui part. Le lien est limité à environ 1 500 caractères (au-delà, Windows ou la messagerie le coupent) : le diagnostic y est raccourci (version, système, 12 dernières lignes du journal) et « Copier le rapport complet » donne tout, aussi pour ceux qui écrivent depuis un site (Gmail…). Le diagnostic peut contenir des chemins de fichiers : l'utilisateur en est prévenu et peut le décocher.

### D-926 · Roue de Camelot
Outil à part (barre de gauche), dessiné par l'application (SVG, sans bibliothèque ni image externe). Code Camelot, notation anglaise (écriture courante des logiciels DJ, autre écriture en info-bulle : A♭m / G♯m) et française (Do, Ré, Mi…). Compatibilités « sûres » : même numéro, ±1, relative (A ↔ B) — les mêmes que le filtre « compatible avec » de la bibliothèque. « Audacieuses », en option : +2, +7 (un demi-ton au-dessus) et diagonale (nA → (n+1)B, nB → (n−1)A). La liste des titres passe par le filtre de tonalité de la bibliothèque (codes Camelot), 500 titres au plus, le reste via « Ouvrir dans la bibliothèque ». Lecture seule : rien n'est écrit dans les fichiers.

### D-922 · Saisie manuelle dans À valider
Plutôt qu'un formulaire à part, la saisie manuelle est une proposition comme les autres (« Saisie manuelle », score 0), pré-remplie avec les valeurs du fichier : elle passe par le même tableau de comparaison, les mêmes cadenas et la même écriture vérifiée. Elle est toujours présente, y compris quand la recherche ne trouve rien. La tonalité, jusque-là jamais fournie par les services en ligne, devient un champ proposable ; elle est normalisée (notation Camelot ou Open Key acceptée) et une valeur illisible n'est jamais écrite. La pochette peut venir d'une image de l'ordinateur, préparée comme une pochette trouvée en ligne.


## Grosse mise à jour (version 0.9.40)

### D-927 · ⌘ sur Mac dans les textes
Les traductions écrivent les raccourcis « Ctrl+… ». Plutôt que de doubler chaque texte, l'interface les transforme au chargement sur Mac (« Ctrl+Z » → « ⌘Z », « Ctrl+clic » → « ⌘-clic ») : `core/platformText.ts`. Les raccourcis eux-mêmes étaient déjà ceux du système (`core/keys.ts`).

### D-928 · Morceau en cours de lecture dans le tableau
Le morceau joué est partagé par un petit magasin (`core/nowPlaying.ts`, `useSyncExternalStore`) : seules les deux lignes concernées (ancienne et nouvelle) se redessinent, pas tout le tableau. Repère sans couleur d'accent (gras et barres animées de la couleur du texte), immobile si l'utilisateur a demandé moins d'animations.

### D-929 · Formes d'onde à l'indexation
Option désactivée par défaut (le premier calcul lit chaque fichier en entier, long sur un disque USB). Le calcul suit celui des empreintes audio, un fichier à la fois, en tâche annulable, et reprend la même mise en cache (taille et date du fichier) que le calcul à la première écoute. Lecture seule.

### D-930 · Table des caractères interdits
Seuls les 9 caractères interdits sous Windows sont réglables ; un remplacement ne peut contenir ni caractère interdit ni caractère de contrôle, 10 caractères au plus (sinon le nom resterait invalide) : vérifié par l'interface et par le cœur, qui refuse un réglage invalide. La table est gardée en mémoire (`rename::template::replacements`), chargée au démarrage et à chaque modification.

### D-931 · Pochette depuis un navigateur
Le glisser-déposer d'une image depuis un navigateur n'est pas possible tel quel : le glisser-déposer natif de Tauri (nécessaire pour les fichiers de l'Explorateur et du Finder) ne transmet pas les images ni les adresses venant d'une page web. Deux chemins couvrent le besoin : « Copier l'image » dans le navigateur puis Coller (existait déjà), et maintenant « Copier l'adresse de l'image » puis Coller : l'application télécharge l'adresse (http/https seulement, 20 Mo au plus, contenu vérifié comme image lisible) puis la prépare comme toute pochette.

### D-932 · Enchaînements des sets en repères Rekordbox
Option désactivée par défaut. Pour chaque paire de morceaux d'un set exporté, le calage de l'écoute (réglages enregistrés, sinon automatique) donne deux repères mémoire : début du mélange sur le morceau qui sort, entrée sur celui qui entre. Seules les analyses de structure déjà faites sont utilisées (l'export n'analyse rien). Un même repère n'est écrit qu'une fois. Repères mémoire seulement, pour ne jamais occuper les repères directs (A, B, C…) de l'utilisateur.

### D-933 · Conversion FLAC
Le codeur FLAC était déjà dans l'application (export des DJ Edit). La conversion vers FLAC suit le même chemin qu'AIFF/WAV : fichier provisoire, tags et pochette réécrits, son comparé échantillon par échantillon à l'original, puis l'original en Quarantaine, le tout annulable. Profondeur gardée (16 ou 24 bits ; un fichier 32 bits devient 24 bits, arrondi vérifié).

### D-934 · Archives ZIP64 ; archives protégées écartées
ZIP64 ajouté au petit lecteur ZIP maison (pas de nouvelle dépendance) : « localisateur » de fin, tailles et positions sur 64 bits, table des fichiers limitée à 64 Mio. Archives protégées par mot de passe : écartées de cette version. Il faudrait demander le mot de passe pour chaque archive (l'Inbox les ouvre sans personne devant l'écran), et le chiffrement AES demande plusieurs dépendances de cryptographie ; aucune boutique de musique connue ne livre d'archives protégées. Elles restent laissées telles quelles, avec un message.

### D-935 · Ctrl+Z de la suppression du silence et du déplacement entre disques
Annulation par échange de place : le fichier en place part en Quarantaine et l'autre revient, par simples renommages sur un même disque (aucune copie, rien d'effacé). La fiche du morceau (playlists, notes, historique de jeu) suit le fichier remis en place ; l'analyse de structure d'avant est remise. Rétablir refait l'échange. Si l'un des fichiers a été déplacé ou restauré entre-temps depuis la Quarantaine, l'annulation est refusée avec un message (rien ne bouge). En écrivant le test, un défaut ancien est apparu : la copie vers un autre disque était forcée sur le disque avec un fichier ouvert en lecture seule, ce que Windows refuse (« Accès refusé ») ; le déplacement entre disques échouait donc toujours sous Windows, sans rien abîmer. Corrigé (ouverture en écriture).

### D-936 · Inbox : rangement automatique après validation
Désactivé par défaut (cahier des charges : rien n'est déplacé automatiquement sans l'accord de l'utilisateur ; ici l'utilisateur l'active et choisit le dossier). Même déplacement que « Ranger… » (annulable, jamais d'écrasement, copie vérifiée vers un autre disque), après le renommage automatique éventuel. Le mode protégé de Rekordbox est respecté.

### D-937 · Premier temps à la main dans DJ Edit
« Le premier temps est ici » recale la grille de l'analyse de structure sur le début de la sélection (ramené dans la première mesure). La grille est marquée « modifiée à la main » : une nouvelle analyse automatique ne l'écrase pas. Le fichier n'est pas touché. La détection automatique du premier temps et des changements de tempo reste à faire (voir IDEES).

### D-938 · Échange des basses (bass swap)
Option par enchaînement, enregistrée avec ses autres réglages. Séparation des basses par un filtre passe-bas du 2e ordre à 160 Hz : basses + reste redonnent exactement le signal, si bien qu'un morceau dont on garde les basses n'est pas modifié. Basculement au milieu du mélange, en douceur (4 % du mélange) pour éviter un clic. Écoute seulement.

### D-939 · Playlists suivies
Seules les sources relisables peuvent être suivies (liens web, playlists des comptes liés). La liste est un réglage (JSON) : source, playlist locale, morceaux déjà ajoutés. Relecture 2 minutes après le lancement puis toutes les 6 heures, hors ligne sautée. Seuls les morceaux présents dans la bibliothèque sont ajoutés ; un morceau retiré à la main n'est jamais remis (liste des morceaux déjà ajoutés). Si la playlist locale a été supprimée, rien n'est recréé.

### D-940 · Discogs
Jeton personnel (gratuit, compte Discogs), rangé dans le trousseau, envoyé dans l'en-tête et jamais dans l'adresse (les adresses sont gardées en cache). Discogs complète MusicBrainz pour les nouveautés par label (10 labels au plus par recherche, 1 requête par seconde) ; Discogs ne donnant que l'année, sont gardées les sorties de l'année de début de la période. Les doublons avec MusicBrainz sont retirés. Les pages ouvertes sont limitées à www.discogs.com.

### D-941 · Libérer l'espace des dossiers cloud
Windows : l'application change seulement l'attribut « épinglé / non épinglé » du fichier, comme le menu « Libérer de l'espace » de l'Explorateur ; OneDrive (et les services qui utilisent le même mécanisme de Windows) retire la copie locale quand il le peut. Mac : iCloud Drive seulement (`brctl evict`, commande du système). Le contenu du fichier n'est jamais ouvert ni modifié ; le morceau en cours de lecture et les morceaux hors dossier cloud sont laissés. Google Drive et Dropbox n'offrent pas ce réglage à une autre application : non pris en charge (message).

### D-942 · Icônes Mac par format
Tauri ne sait pas donner une icône par type de document. Un `Info.plist` (fusionné par Tauri à celui qu'il écrit) déclare la liste complète des types (extensions, rôle, rang, icône) et `bundle.macOS.files` place les fichiers .icns (produits par `tauri icon` depuis les icônes Windows) dans l'application. À garder en accord avec `bundle.fileAssociations`. Non vérifié sur un vrai Mac (noté dans IDEES).

### D-943 · Écartés de cette grosse mise à jour
Système de clés de licence (demande des choix et un service en ligne, et le code devrait devenir privé) ; Apple Music (programme développeur payant) ; export direct Engine DJ (pas de format d'import officiel) ; playlists intelligentes de Rekordbox (format non documenté) ; détection automatique des changements de tempo, du premier temps et modèle de tonalité entraîné (travail de recherche) ; séparation des pistes par la carte graphique ; barre de titre intégrée sous Windows (limite de Tauri) ; suppression du silence pour M4A / OGG / OPUS (coupe sans réencodage dans ces conteneurs) ; ajout à des playlists Tidal, SoundCloud ou YouTube (demande des droits d'écriture, de relier les comptes, et un essai sur de vrais comptes) ; archives protégées par mot de passe (D-934) ; renommage « Noise.app » sur Mac et vérifications sur un vrai Mac ; retrait d'étiquettes partagé entre ordinateurs.

### D-944 · Annuler une tâche de fond
L'arrêt demandé était bien transmis, mais la fin d'une indexation lançait le calcul des empreintes, puis celui des formes d'onde : une nouvelle tâche apparaissait aussitôt. Un indicateur « calculs de fond arrêtés » empêche ces relances automatiques jusqu'à une action de l'utilisateur (Réindexer, ajout d'un dossier, activation des formes d'onde) ou au prochain démarrage. L'interface affiche « Arrêt en cours… » dès le clic (le moteur termine d'abord le fichier en cours) ; une tâche annulée qui renvoie une erreur est marquée « Annulée ».

### D-945 · Éléments à télécharger
Un seul élément aujourd'hui (moteur ONNX Runtime + modèle Demucs, environ 210 Mo), proposé au 3e écran du premier lancement et dans Réglages, jamais téléchargé sans clic. La suppression n'efface que ces deux fichiers dans les données de l'application (aucun fichier audio). La liste est prévue pour accueillir d'autres éléments plus tard.

### D-946 · AIFF, format recommandé et de référence
Demande de l'utilisateur. Rekordbox lit tous les tags et la pochette d'un AIFF (seulement 5 champs et aucune pochette pour un WAV), pour un son identique. Les fichiers créés par l'application (pistes séparées, DJ Edit, Remaster, transition du Studio) sont rendus en WAV temporaire puis recopiés en AIFF 24 bits, son comparé échantillon par échantillon avant de garder le fichier. L'ordre par défaut des doublons devient AIFF > WAV > FLAC. Les choix déjà faits par l'utilisateur (format du Remaster, ordre des doublons) ne sont pas modifiés. Les WAV existants ne sont jamais convertis sans demande.

### D-947 · Défilement rapide du tableau
Mesure : 400 lignes sur 100 000 morceaux se lisent en 2 ms dans la base ; la lenteur venait de l'affichage. (1) Les demandes de lignes s'empilaient pendant un défilement rapide et celles de l'endroit final passaient en dernier : une seule demande à la fois, toujours pour la dernière position, lignes visibles d'abord puis 150 de part et d'autre. (2) Chaque vignette relisait le fichier audio (parfois sur un disque USB ou un cloud), même pour des lignes déjà sorties de l'écran : file d'attente (3 à la fois, les plus récentes d'abord, retirées si la ligne disparaît, lancées après 120 ms d'affichage) et vignettes gardées dans le dossier « thumbs » des données de l'application (un fichier par morceau, en-tête taille + date du fichier audio pour savoir si la pochette a changé).

### D-948 · « Travail en cours » interminable
Constat dans le journal : une image iTunes demandée toutes les 3,1 s (limite de débit) pendant plus de 10 minutes, pour 3 images nouvelles seulement. La fenêtre de recherche manuelle recevait un nouvel objet à chaque rafraîchissement de l'écran et relançait toutes les pochettes ; les anciennes demandes n'étaient jamais abandonnées. Corrections : liste de résultats comparée par son contenu, pochettes demandées un résultat à la fois (arrêt dès que l'écran change), adresses en double retirées. Reproduit avec un faux moteur, 40 rafraîchissements : 41 demandes avant, 3 après. L'indicateur affiche le nom de l'opération (`src/core/busy.ts`) et ignore les appels d'arrière-plan ou qui ont déjà leur signe d'attente. Les opérations de plus de 30 s sont écrites dans le journal, sans donnée personnelle.

### D-949 · À valider : le titre affiché ne change plus tout seul
L'écran retenait une place dans la liste (« le premier »), pas un morceau ; le moteur renvoie les plus récents d'abord, donc chaque arrivée décalait l'affichage. Désormais le morceau est retenu par son numéro (`src/core/reviewQueue.ts`) : il reste affiché, inchangé, même s'il est réanalysé pendant ce temps (sa version à jour est relue quand on le quitte). Il quitte l'écran seulement s'il est accepté, rejeté, complété automatiquement ou supprimé de la bibliothèque. L'ordre de la liste est figé pendant la visite et les nouveaux vont à la fin ; changer d'onglet ou rouvrir l'écran redonne l'ordre « plus récents d'abord ». Défaut trouvé en même temps : « Accepter » gardait en mémoire une ancienne version des corrections tapées. Comparaison avec un faux moteur : avant, « Xyz complet » tapé, ancien titre enregistré ; après, « Xyz complet » enregistré.

### D-950 · Clic sur le titre en lecture
Demande de l'utilisateur. Le clic sélectionne le morceau et l'amène au centre du tableau (panneau principal en vue partagée). S'il est masqué, la recherche et les filtres sont retirés tout de suite (le tri est gardé), avec un bouton pour revenir : un clic doit suffire à voir le morceau. Le déplacement n'a lieu qu'une fois ; auparavant la liste revenait sur le dernier fichier montré à chaque rafraîchissement.

### D-951 · Essai local avant publication
Demande de l'utilisateur : chaque version est d'abord fabriquée en installateur Windows sur son ordinateur et essayée par lui. La mise en ligne n'a lieu qu'après son accord.

### D-952 · MusicBrainz : demandes par empreinte et par ISRC refusées
Constat dans le journal : 3 082 réponses « 400 » le 15/12 contre 1 108 réussies. La consultation d'un enregistrement demandait le complément « labels », réservé aux sorties : toute la demande était refusée, depuis la phase 2. Complément retiré. Même refus pour la page « /isrc/ » (« release-groups ») : remplacée par la recherche `recording?query=isrc:…`. Vérifié contre le vrai service. Conséquence : le label ne vient plus que de Deezer et d'iTunes quand ils le donnent (il n'arrivait déjà pas), et des morceaux peuvent désormais atteindre 90 points et être complétés automatiquement, comme prévu par le cahier des charges (champs vides seulement, annulable).

### D-953 · Glisser des morceaux vers l'Explorateur
Demande de l'utilisateur. Bibliothèque `drag` 2.1.1 (auteurs de Tauri, MIT ou Apache-2.0) ; version figée, la 2.2.0 étant sortie la veille. Seule la COPIE est proposée au système : l'original ne peut pas être déplacé, même avec la touche Maj. Le glissement interne (playlists, dossiers) est inchangé ; il est confié au système seulement quand le pointeur passe au-dessus d'une autre application (fenêtre identifiée par Windows, donc aussi quand l'Explorateur est posé par-dessus Noise ; bord de la fenêtre sur Mac). Si les morceaux reviennent sur l'application, ils sont traités comme un dépôt interne, jamais comme des fichiers à ajouter.

### D-954 · Fenêtres de question de l'application
`window.confirm` et `window.prompt` ne s'affichent pas dans l'application installée : la confirmation répondait toujours « oui ». Remplacés partout par `askConfirm` / `askText` (`src/core/dialogs.ts`). Le premier bouton, qui reçoit le focus, est toujours Annuler.

### D-955 · Artistes ayant perdu un « s »
Le séparateur saisi au clavier retirait un « s » final (0.9.37 à 0.9.45). La réparation s'appuie sur l'historique (artistes d'avant) et sur les autres morceaux, montre avant / après, et n'écrit que ce que l'utilisateur garde coché. Jamais automatique : un nom peut être juste sans « s ».

### D-956 · Remplacement d'un fichier dans les playlists
`library/refs.rs` : conversion et doublons font passer playlists, sets et étiquettes d'une fiche à l'autre, dans l'historique (annulable). Les playlists d'un dossier retiré sont retenues par chemin (`root_memory`) et rendues si le dossier revient.

### D-957 · Fichier renommé ou déplacé hors de Noise
Rattaché automatiquement seulement si : même disque, même taille, même date, ancien fichier disparu, un seul candidat ; si le nom a changé, le son est comparé. Dans le doute, rien n'est rattaché. Aucun fichier audio n'est modifié.

### D-958 · Annulation partielle
Chaque opération d'un lot retient si elle a été annulée. Un lot partiellement annulé ne rejoue que ce qui reste.

### D-959 · Couleurs et taille du texte
L'accent choisi est éclairci ou foncé juste assez pour rester lisible (contraste 4,5) ; bordures, survol et texte secondaire sont calculés à partir du fond et du texte. La taille du texte agrandit toute l'interface (zoom du moteur d'affichage, autorisation `core:webview:allow-set-webview-zoom`) : icônes et lignes suivent, ce que de simples tailles de police ne feraient pas.

### D-960 · Vert et orange d'état du thème clair
#16A34A et #D97706 (palette de départ) n'atteignent pas le contraste 4,5 en petit texte sur blanc : remplacés par #15803D et #B45309. Thème sombre inchangé. Taille minimale des textes : 11 px.

### D-961 · Pluriels
Les textes gardent « morceau(x) » dans les fichiers de traduction ; au chargement, la marque est reliée au nombre qui précède (`src/core/plurals.ts`). Évite de dédoubler une cinquantaine de textes, et traite ceux qui contiennent plusieurs nombres.

### D-962 · Service en ligne occupé
Après une réponse 429, 502, 503 ou 504, toutes les demandes vers ce service attendent (avant : seulement celle refusée, les autres continuaient et étaient refusées à leur tour). Ces refus passagers ne remplissent plus le journal ; ils restent comptés dans Réglages › Recherche en ligne.

### D-963 · Publication sans essai préalable
Pour la 0.9.46, l'utilisateur a demandé de tout publier d'un coup. La règle D-951 reste valable pour les suivantes.

### D-964 · Réparation automatique des tags abîmés avant modification
Sur 3 266 titres, 14 MP3 refusaient toute modification (mode strict de lofty) : date d'encodage TDEN écrite « 2014-12-10 17:33:33 » au lieu de « 2014-12-10T17:33:33 » (11), ou UFID sans propriétaire, contenant un numéro Beatport « track-… » (3). Quand la relecture stricte échoue, l'écriture répare le tag **dans la copie de travail seulement** : une date dont le seul défaut est l'espace est corrigée sur place (même longueur), un UFID sans propriétaire est remplacé par du remplissage ; puis la relecture stricte est refaite. Les contrôles habituels (relecture, empreinte du son) restent faits avant de remplacer l'original. Le commentaire actuel est lu de la même façon, en mémoire. L'outil D-607 suit les mêmes règles.
Limites : les MP3 étant réécrits en ID3v2.3 (cahier des charges), TDEN, propre à l'ID3v2.4, n'y est pas gardé, comme pour toute modification d'un MP3 ; l'annulation d'une modification remet les valeurs des champs, pas la date d'encodage ni l'UFID retiré. Essai sur des copies des 14 fichiers : tous modifiables, son identique, autres tags identiques.

### D-965 · « Ouvrir dans… » en boutons
La liste déroulante native des résultats en ligne ne pouvait pas s'ouvrir : la fenêtre de recherche bloque les clics souris pour garder le curseur dans le champ, et se referme quand le champ le perd. Remplacée par un bouton qui déplie une rangée de boutons (un par site), utilisables sans quitter le champ. Les liens d'Apple Music en « itunes.apple.com » sont aussi acceptés. Avec la demande de l'utilisateur de publier directement, comme D-963.

### D-966 · Relancer un titre terminé
À la fin d'un titre, la file du moteur audio est vide : « Lecture » n'avait plus rien à reprendre. Le dernier son chargé est gardé et rechargé par Lecture ou par un clic sur l'onde. Le chemin d'un morceau de la bibliothèque est relu à ce moment-là, car il a pu être renommé ou déplacé.

### D-967 · Bouton « Titres similaires » du lecteur
Seulement l'artiste (45 %), le genre (35 %) et l'année (20 %), comme demandé ; la fenêtre « Similaires » du détail garde ses critères de mix (tempo, tonalité, son). Il faut un artiste en commun, ou un genre identique ou voisin dans l'arbre des genres. Un titre du même artiste sur trois, pour ne pas écouter que lui ; un même titre n'est proposé qu'une fois ; disques branchés seulement. La liste s'enchaîne même si « Lecture à la suite » est désactivée. Lancer un titre hors de la liste rend la suite au tableau.

### D-968 · Marque « complété en ligne »
Date `done_at` dans `online_results` (migration 25), à part de l'état : une nouvelle recherche ne l'efface pas. Posée quand un résultat est appliqué automatiquement en entier ou validé à la main ; un titre encore « À valider » ne l'a pas. Retirée et remise par Annuler / Rétablir ; suit un fichier converti. Une demande sur un seul titre compte comme manuelle et le relit ; une demande sur plusieurs titres (bibliothèque, Inbox, Santé) saute les titres marqués et le dit. Le badge a sa propre colonne « En ligne », triable, avec un filtre rapide validés / non validés (demande de l'utilisateur). « Non validé » regroupe les titres jamais recherchés, à valider, rejetés et non identifiés. Une colonne nouvelle prend sa place habituelle dans un tableau déjà personnalisé, au lieu d'aller à la fin, souvent hors de l'écran.
