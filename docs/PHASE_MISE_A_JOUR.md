# Grande mise à jour (cahier des charges Codex)

Nov 30, 2026 · @Tristan Faudé

## Mode d'emploi (pour toi)

Cette mise à jour complète le cahier des charges existant. Elle est découpée en 13 lots, chacun réalisé par Codex dans une tâche séparée, puis testé par toi avant le suivant.

1. Exporte ce document en Markdown et ajoute-le au dépôt sous le nom `docs/PHASE_MISE_A_JOUR.md`.
2. Ajoute cette ligne dans `AGENTS.md` : `- La phase en cours est décrite dans docs/PHASE_MISE_A_JOUR.md.`
3. Lance d'abord le lot 0 (état des lieux). Codex y vérifie ce qui existe déjà dans l'application, sans rien modifier. Les lots suivants s'appuient sur son rapport.
4. Lance ensuite les lots dans l'ordre de la section « Règles communes », un par tâche.
5. Après chaque lot, installe la version produite et coche ses critères de validation, sur une copie de quelques centaines de morceaux.
6. Avant les lots C2 et E, qui touchent au son, fais une sauvegarde de ta bibliothèque et de ta base Rekordbox.

Message pour le lot 0 :

```text
Lis AGENTS.md, docs/CAHIER_DES_CHARGES.md et docs/PHASE_MISE_A_JOUR.md.
Réalise uniquement le lot 0 (état des lieux) : ne modifie aucun code.
Remets un rapport en français qui indique, pour chaque fonction citée comme existante
dans la Phase, si elle existe, sous quel nom, et ce qui manque.
```

Message type pour les autres lots (remplace A1 par le lot voulu) :

```text
Lis AGENTS.md, docs/CAHIER_DES_CHARGES.md et docs/PHASE_MISE_A_JOUR.md.
Réalise uniquement le lot A1. Respecte les règles communes et tous les critères
de validation du lot. Termine par un rapport en français : ce qui est fait,
ce qui reste, et les étapes pour que je teste moi-même.
```

## Décisions après le lot 0 (30 novembre 2026)

Réponses de l'utilisateur au rapport `docs/LOT0_ETAT_DES_LIEUX.md`. Elles priment sur le reste de ce document.

1. **Fiche événement et déroulé, liste « à ne pas jouer », notes de transition : abandonnées.** Ne pas les créer. Retirer des lots tout ce qui s'y rattache :
   - C1 : pas de source « playlists d'une fiche événement » ;
   - D1 : pas d'action « Joindre à la fiche événement », pas de saisie du lien depuis une fiche ;
   - D2 : pas de lien avec une fiche événement ni de « set list par moment du déroulé » ; pas d'ajout automatique de la liste « à ne pas jouer » ; l'option « morceaux joués récemment au même lieu » devient « morceaux joués récemment » (historique d'écoute) ; pas d'enregistrement dans une fiche ;
   - E : la sauvegarde d'une transition est autonome (rattachée aux deux morceaux, retrouvable depuis chacun), sans notes de transition préexistantes.
2. **Le Studio (lot E) vient en complément** de l'essai d'enchaînement réglable des sets (version 0.9.11) et du DJ edit : il ne les remplace pas.
3. **Toutes les nouvelles données sont partagées entre les ordinateurs** d'un même utilisateur par la bibliothèque partagée de la version 0.9.14 (dossier cloud) : arbre des genres et propositions refusées, champ Langue, noms latins, raccourcis, filtres enregistrés, set lists générées et leurs versions, transitions du Studio, réglages de la lecture continue. Aucune connexion à un compte n'est demandée : le partage passe par le dossier cloud déjà ajouté sur chaque ordinateur. Chaque lot ajoute ses données à ce partage et le teste.
4. **Grilles et repères Rekordbox** : leur import (éléments `TEMPO` et `POSITION_MARK` du XML) est fait au début du lot C2, premier lot qui en a besoin ; le lot E les réutilise.

## Règles communes

*À partir d'ici, le texte s'adresse à Codex.*

Ajoute des outils de recherche, de préparation et d'écoute à une application déjà en service. Elle ne doit rien casser de l'existant.

**Principes inchangés.** Les 12 principes non négociables de `docs/CAHIER_DES_CHARGES.md` s'appliquent à chaque lot, en particulier : l'audio des fichiers n'est jamais modifié ; tout fonctionne hors connexion sauf ce qui interroge internet ; licences permissives uniquement ; textes en français et en anglais ; aucune interface figée.

**Fonctions existantes à réutiliser.** Plusieurs lots s'appuient sur des fonctions déjà livrées : liste de téléchargement (liste d'achats), fiche événement et déroulé, liste « à ne pas jouer », historique des soirées, énergie de 1 à 10, notes de transition, analyse du volume, import du XML Rekordbox, empreintes audio, lecteur. Le lot 0 vérifie leur présence et leur nom réel dans le code. Si l'une manque, signale-le dans le rapport au lieu d'en créer une seconde version.

**Briques partagées.** Construis-les une seule fois et réutilise-les partout.

| Brique | Créée dans | Utilisée par |
| --- | --- | --- |
| Registre d'actions : chaque action a un identifiant, un libellé FR/EN, une description, l'outil concerné, une portée et un raccourci | A1 | raccourcis, palette de commandes, menus, aide |
| Normalisation du texte (accents, casse, tirets, ligatures) | A2 | recherche, appariement, import, générateur |
| Arborescence de genres | A3 | filtres, langage courant, générateur |
| Modèle de filtres : une requête structurée unique | A4 | filtres rapides, langage courant, filtres intelligents, générateur |
| Appariement : relier un morceau extérieur à un fichier de la bibliothèque | B1 | recherche universelle, import de playlists |
| Moteur audio avec sortie principale et sortie casque facultative | C2 | lecture continue, Studio, extraits |
| Contenus d'aide (titre et texte court par fonction) | chaque lot | aide intégrée (F) |

**Ordre des lots**

1. Lot 0 — État des lieux, sans modification du code.
2. Lot A1 — Raccourcis clavier configurables.
3. Lot A2 — Recherche tolérante aux fautes et translittération.
4. Lot A3 — Arborescence de genres.
5. Lot A4 — Filtres rapides.
6. Lot B1 — Recherche universelle.
7. Lot B2 — Recherche en langage courant.
8. Lot C1 — Vue partagée.
9. Lot C2 — Lecture continue.
10. Lot D1 — Import de playlists externes.
11. Lot D2 — Générateur de set list.
12. Lot E — Studio, banc d'essai de transitions.
13. Lot F — Aide intégrée et visite guidée, en dernier, pour couvrir toutes les nouveautés.

**Pour chaque lot :** tests automatiques au vert, compilation Windows et macOS au vert, textes FR/EN complets, actions inscrites au registre, contenus d'aide fournis, `CHANGELOG.md` et `docs/GUIDE_UTILISATEUR.md` mis à jour, rapport en français.

## Lot A1 — Raccourcis clavier configurables

**Objectif :** chaque action de l'application a un raccourci modifiable dans Réglages > Raccourcis, avec l'outil concerné clairement indiqué.

**Registre d'actions.** Toute action de l'application, existante ou nouvelle, y est inscrite : identifiant, libellé FR/EN, description d'une phrase, outil concerné, portée et raccourci par défaut. Les menus, la palette de commandes, les bulles d'aide et cet écran lisent tous ce registre : un raccourci modifié change partout à la fois.

**Écran Réglages > Raccourcis**

- Actions regroupées par outil : Général, Bibliothèque, Recherche, Filtres, Vue partagée, Lecteur, Lecture continue, Studio, Set list, Inbox, À valider, Doublons, Aide.
- Colonnes : Action ; Outil concerné ; Portée (« Partout » ou « Dans cet outil ») ; Raccourci ; Par défaut.
- Champ de recherche qui filtre par nom d'action ou par touche (taper « Ctrl+R » montre l'action qui l'utilise).
- Modifier : clic sur le raccourci, puis « Appuie sur la combinaison… ». Échap annule, Retour arrière efface. Deux raccourcis possibles par action.
- Conflit : si la combinaison est déjà prise dans la même portée, ou par une action « Partout », un message nomme l'autre action et propose Remplacer ou Annuler.
- Combinaisons réservées par le système refusées avec explication (par exemple Cmd+Q, Cmd+Tab, Alt+F4).
- Rétablir un raccourci, un outil ou tout. Export et import du profil de raccourcis en fichier JSON.

**Règles**

- Stockage avec une touche « Mod » : Cmd sur macOS, Ctrl sur Windows. Affichage avec les symboles natifs (⌘ ⌥ ⇧ sur Mac).
- Les raccourcis à une seule touche (Espace, 0 à 5 pour la note) sont inactifs quand le curseur est dans un champ de texte.
- Les touches multimédia du clavier (lecture/pause, suivant) sont prises en charge.
- Option « Raccourcis système », désactivée par défaut : quelques actions (lecture/pause, morceau suivant en lecture continue) fonctionnent même quand l'application n'est pas au premier plan. Selon le système, une autorisation peut être demandée.
- Les raccourcis s'affichent dans les menus, les infobulles et la palette.
- Un aide-mémoire s'ouvre avec Mod+/ et liste les raccourcis de l'outil affiché.

**Critères de validation**

- [ ] Toutes les actions du registre apparaissent dans l'écran, avec leur outil. Un test automatique échoue si une action n'a pas de libellé FR et EN.
- [ ] Un raccourci modifié fonctionne aussitôt dans tout l'outil concerné et reste après redémarrage.
- [ ] Un conflit est signalé avec le nom de l'autre action ; une combinaison réservée est refusée.
- [ ] Le même réglage s'affiche ⌘ sur Mac et Ctrl sur Windows.
- [ ] Taper « 5 » dans un champ de recherche ne note pas le morceau sélectionné.
- [ ] Un profil exporté puis réimporté sur une autre machine redonne les mêmes raccourcis.

## Lot A2 — Recherche tolérante aux fautes et translittération

**Objectif :** « beyonse » trouve Beyoncé et « kolsch » trouve Kölsch, sans se soucier des accents, des tirets ni de l'alphabet d'origine.

### Normalisation du texte

Une fonction unique, appliquée à la saisie comme aux données indexées :

- minuscules ; accents retirés (é → e, ö → o, ñ → n, ç → c) ; ligatures développées (œ → oe, æ → ae, ß → ss) ;
- tirets, points, apostrophes et espaces multiples unifiés : « Jay-Z », « jay z » et « jayz » se valent ;
- « & », « and » et « et » se valent ; « feat. », « ft. » et « featuring » aussi.

### Tolérance aux fautes

- Index par trigrammes sur les champs normalisés (le tokeniseur `trigram` de SQLite FTS5 convient) : titre, version, artistes, album, genre, noms latins (ci-dessous).
- Distance d'édition (Damerau-Levenshtein) tolérée par mot : 0 jusqu'à 3 lettres, 1 de 4 à 7 lettres, 2 au-delà.
- Confusions phonétiques courantes rapprochées : c/s/k, ph/f, y/i, lettres doublées.
- Classement : exact, puis début de mot, puis approché. Titre et artiste pèsent plus que l'album et le genre.
- Sans résultat exact, la ligne « Vouliez-vous dire… » propose la correction la plus probable.
- S'applique partout : recherche principale, palette de commandes, recherche universelle, filtres sur les artistes, appariement.
- Performance : résultats en moins de 150 ms sur 100 000 morceaux, mis à jour pendant la frappe.

### Translittération

Les artistes, titres et albums écrits en japonais, coréen, chinois, cyrillique, grec, arabe ou hébreu reçoivent un « nom latin » pour être retrouvés au clavier.

- **Sources, par priorité :** (1) les alias officiels de MusicBrainz quand le morceau est identifié et que l'on est en ligne ; (2) un calcul local : tables standard pour le cyrillique, le grec, l'arabe et l'hébreu, romanisation révisée pour le coréen, Hepburn pour les kana japonais, et une bibliothèque à licence permissive pour les idéogrammes (par exemple any\_ascii, licence à vérifier), dont le résultat est approximatif ; (3) la saisie manuelle de l'utilisateur, qui verrouille la valeur.
- **Stockage :** champ « Nom latin » dans la base, indexé pour la recherche. Il s'affiche en gris sous le nom d'origine dans le panneau de détail, et existe comme colonne facultative. Il n'est pas écrit dans les tags du fichier.
- **Origine visible :** « MusicBrainz », « automatique » ou « manuel ».
- **En lot :** action « Générer les noms latins » sur la bibliothèque. Recalcul automatique quand un tag change, sauf valeur verrouillée.

### Critères de validation

- [ ] « beyonse » → Beyoncé ; « kolsch » → Kölsch ; « jay z » → JAY-Z ; « sebastien tellier » → Sébastien Tellier ; « rufus du sol » → RÜFÜS DU SOL.
- [ ] Une recherche sur plusieurs champs (« daft punk one more time ») remonte le bon morceau en premier.
- [ ] « kino » trouve « Кино » hors connexion ; « eleni » trouve « Ελένη ».
- [ ] Un nom latin saisi à la main n'est jamais remplacé par un calcul automatique.
- [ ] Moins de 150 ms par recherche sur une base de test de 100 000 morceaux.

## Lot A3 — Arborescence de genres

**Objectif :** les genres s'organisent en arbre, et choisir « House » englobe ses sous-genres. Aucun rattachement ne se fait sans la validation de l'utilisateur.

**Structure.** Trois niveaux au plus : famille, genre, sous-genre. Exemple :

- House
  - Deep House
  - Tech House
  - Afro House
  - Progressive House
- Techno
  - Melodic Techno
  - Hard Techno

**Construction sur validation**

- L'application part des genres présents dans la bibliothèque. Elle propose des rattachements à partir du nom (« Afro House » va sous « House ») et d'une taxonomie de départ fournie avec l'application, dans un fichier modifiable.
- Les propositions s'affichent dans un panneau « Propositions », une ligne par rattachement avec Accepter et Refuser, et un bouton « Tout accepter ». Rien n'est rattaché sans clic. Un refus est mémorisé et la proposition ne revient pas.
- Un genre nouveau, arrivé par l'Inbox ou une édition, déclenche une nouvelle proposition, signalée par un badge.

**Édition de l'arbre** (Réglages > Genres, ou panneau Genres des filtres)

- Glisser-déposer pour déplacer un genre, créer un parent, renommer, fusionner deux genres (« Tech-House » et « Tech House »).
- Renommer ou fusionner modifie le tag Genre des fichiers concernés. Cette action passe par un aperçu, l'écriture sûre et l'historique, donc elle s'annule.
- Si un référentiel de genres existe déjà dans l'application, l'arbre s'y greffe au lieu de le dupliquer.
- Export et import de l'arbre en JSON.

**Règles**

- Le fichier garde son genre précis (« Deep House ») : l'arbre n'existe que dans l'application.
- Filtrer sur un parent inclut ses descendants par défaut. Une case « Inclure les sous-genres » permet de les exclure.
- Chaque nœud affiche son nombre de morceaux, sous-genres compris.
- L'arbre sert aux filtres (A4), à la recherche en langage courant (B2), au générateur de set list (D2), aux filtres intelligents et aux statistiques.

**Critères de validation**

- [ ] Au premier lancement, les rattachements proposés apparaissent et aucun n'est appliqué sans validation.
- [ ] Filtrer sur House montre les morceaux Deep House, Tech House et Afro House ; décocher « Inclure les sous-genres » ne montre que House.
- [ ] Fusionner deux genres met à jour les tags après aperçu, et l'annulation restaure les valeurs d'origine.
- [ ] Un genre arrivé par l'Inbox déclenche une proposition.
- [ ] Un refus ne réapparaît pas au lancement suivant.

## Lot A4 — Filtres rapides

**Objectif :** affiner une liste en quelques clics par année, genre, note, langue et autres critères, puis trier le résultat.

**Barre de filtres** sous le champ de recherche, sous forme de puces cliquables :

| Filtre | Forme |
| --- | --- |
| Année | plage avec curseur, et raccourcis par décennie (80s, 90s, 2000s…) |
| Genre | arbre du lot A3 avec cases à cocher |
| Note | au moins n étoiles |
| Langue | liste des langues présentes |
| BPM | plage |
| Tonalité | roue Camelot, plus « compatibles avec… » |
| Énergie | plage de 1 à 10 |
| Durée | plage |
| Format et qualité | WAV, AIFF, FLAC, MP3 ; suspect ou non |
| Date d'ajout | période |
| Lecture | jamais joué, pas joué depuis…, joué récemment |
| Divers | provenance, explicite, présent dans Rekordbox, avec ou sans pochette, champs personnalisés s'ils existent |

**Règles**

- Chaque valeur affiche son nombre de morceaux, recalculé en direct selon les autres filtres actifs.
- Entre filtres différents : ET. Entre valeurs d'un même filtre : OU. Chaque valeur peut être exclue d'un clic (par exemple « Genre sauf Hip-Hop »).
- Tri par menu « Trier par » (année, genre, note, langue, BPM, date d'ajout, aléatoire) ou par clic sur une colonne. Tri sur plusieurs niveaux possible.
- Bouton « Tout effacer ». Bouton « Enregistrer » qui crée un filtre intelligent, mis à jour automatiquement.
- En vue partagée (C1), chaque panneau garde ses propres filtres.
- Tous les filtres reposent sur le modèle de filtres commun, réutilisé par B2 et D2.
- **Champ Langue :** s'il n'existe pas encore, l'ajouter. Il accepte plusieurs langues par morceau (codes ISO, noms affichés en clair). Il se remplit à la main, en lot, ou par suggestion issue des données en ligne, jamais deviné en silence.
- Mise à jour des résultats en moins de 200 ms sur 100 000 morceaux.

**Critères de validation**

- [ ] Années 2010-2015, genre House et 4 étoiles ou plus combinés donnent le bon résultat, et les compteurs changent en direct.
- [ ] « Genre sauf Hip-Hop » exclut bien ces morceaux.
- [ ] Un filtre enregistré se met à jour quand un nouveau morceau correspond.
- [ ] Les deux panneaux de la vue partagée gardent des filtres indépendants.
- [ ] Moins de 200 ms par changement de filtre sur 100 000 morceaux.

## Lot B1 — Recherche universelle

**Objectif :** une seule barre cherche à la fois dans la bibliothèque, la liste de téléchargement et le catalogue en ligne. Un morceau absent s'écoute en extrait et s'ajoute à la liste de téléchargement en un clic.

**Résultats en trois sections**

1. **Dans ta bibliothèque :** recherche tolérante du lot A2, résultats instantanés.
2. **Dans ta liste de téléchargement :** morceaux déjà notés à acheter.
3. **En ligne :** catalogue Deezer (source principale), complété par iTunes Search. Doublons fusionnés par ISRC ou par artiste, titre et version normalisés. Hors connexion, la section affiche « Hors ligne — résultats locaux uniquement ».

**Chaque résultat en ligne** affiche pochette, titre, version, artistes, album, année, durée et source, avec :

- un badge « Déjà dans ta bibliothèque » ou « Autre version possédée », calculé par l'appariement ;
- ▶ pour écouter l'extrait de 30 secondes dans le lecteur de l'application ;
- « + Liste de téléchargement », qui enregistre titre, artistes, version, ISRC, lien source et pochette ;
- « Ouvrir dans le magasin », avec les liens de recherche Beatport, Bandcamp et Juno déjà en place.

**Appariement (brique partagée créée ici).** Pour relier un morceau extérieur à un fichier :

1. ISRC identique : correspondance sûre.
2. Sinon, artiste principal, titre et version normalisés, avec une durée à 3 secondes près.
3. Sinon, correspondance approchée (lot A2) avec un score.

Résultat : « Présent » (avec le meilleur fichier selon le classement de qualité), « Autre version » (par exemple Extended possédée, Radio Edit demandée), « Incertain » (à confirmer) ou « Manquant ».

**Règles**

- Recherche en ligne à partir de 3 caractères, 300 ms après la dernière frappe. Limites de débit respectées (iTunes Search : environ 20 appels par minute, [source](https://performance-partners.apple.com/search-api)). Réponses gardées en cache 24 heures.
- Les liens d'extrait Deezer expirent : les récupérer au moment de l'écoute, sans les stocker.
- Si la lecture continue (C2) est active, l'extrait passe sur la sortie casque si elle existe ; sinon il est bloqué avec un message.
- Seul le texte de la recherche part sur internet.
- Clavier : flèches pour passer d'une section à l'autre ; Entrée lit le morceau local ou l'extrait ; un raccourci du registre ajoute à la liste de téléchargement.
- Quand le fichier acheté arrive dans l'Inbox, il est reconnu et coché dans la liste, comme aujourd'hui.

**Critères de validation**

- [ ] Une recherche montre les trois sections, et les morceaux possédés portent le bon badge.
- [ ] L'extrait se lance en moins de 2 secondes sur une connexion normale.
- [ ] Un clic ajoute le morceau à la liste de téléchargement avec son ISRC quand il existe.
- [ ] Hors connexion, aucune erreur : seules les sections locales s'affichent.
- [ ] Sur un jeu de 50 morceaux connus, aucun morceau possédé n'est marqué « Manquant ».

## Lot B2 — Recherche en langage courant

**Objectif :** taper « house francophone 2010-2015 » pose automatiquement les filtres Genre House, Langue français et Années 2010 à 2015.

**Fonctionnement : hors connexion, sans IA.** Un analyseur local traduit la phrase dans le modèle de filtres commun (A4). Il reconnaît :

| Catégorie | Exemples reconnus |
| --- | --- |
| Genres et sous-genres | « house », « deep », « afro house », « rap », « variété française » (arbre A3 et synonymes) |
| Langue | « francophone », « en français », « anglophone », « espagnol » |
| Années | « 2010-2015 », « entre 2010 et 2015 », « années 80 », « 90s », « après 2020 », « avant 2000 » |
| BPM | « 124 bpm », « 120-126 bpm », « lent » et « rapide » (plages réglables) |
| Tonalité | « 8A », « compatible 8A » |
| Note | « 4 étoiles », « mes favoris » |
| Énergie et moments | « calme », « énergique », « warm-up », « peak », « closing », si ces étiquettes existent |
| Artistes | noms présents dans la bibliothèque (« de Daft Punk ») |
| Exclusions | « sans », « pas de », « sauf » |
| Durée et lecture | « moins de 4 minutes », « jamais joué », « pas joué depuis 6 mois », « ajouté ce mois-ci » |

Les mots non reconnus restent une recherche texte classique.

**Interface**

- Dès qu'une phrase contient des éléments reconnus, une ligne s'affiche en tête des résultats : « Rechercher avec filtres : House · Français · 2010-2015 ». Entrée l'applique. Les filtres ne s'appliquent jamais par surprise.
- Les filtres posés apparaissent en puces modifiables. Les mots non compris sont signalés en gris.
- Le résultat peut être enregistré en filtre intelligent.

**Règles**

- Vocabulaire en français et en anglais, rangé dans un fichier de synonymes modifiable.
- Aucune donnée ne quitte l'ordinateur. Une version avec IA en ligne est hors périmètre de cette phase.

**Critères de validation**

- [ ] « house francophone 2010-2015 » donne Genre House (sous-genres compris), Langue français, Années 2010 à 2015.
- [ ] « techno sans hard 130-135 bpm » donne Techno, sauf Hard Techno, BPM 130 à 135.
- [ ] « années 80 en français 4 étoiles » et « deep house calme jamais joué » sont bien compris.
- [ ] Les mêmes phrases en anglais (« french house 2010-2015 ») fonctionnent.
- [ ] Une recherche simple (« daft punk ») n'ajoute aucun filtre non voulu.

## Lot C1 — Vue partagée

**Objectif :** deux panneaux côte à côte, par exemple la bibliothèque et la playlist de soirée, ou deux dossiers, pour préparer par simple glisser-déposer.

**Affichage**

- Un bouton et un raccourci du registre ouvrent ou ferment la vue partagée. Deux panneaux au plus.
- Séparateur redimensionnable ; un double-clic remet le partage à 50/50. Disposition côte à côte par défaut, empilée en option. Sous 1 280 pixels de large, l'empilement est automatique.
- Chaque panneau choisit sa source : bibliothèque, playlist, set list, dossier, Inbox, liste de téléchargement, résultats de recherche, playlists d'une fiche événement.
- Chaque panneau a sa propre recherche, ses filtres (A4), son tri et ses colonnes.
- Le panneau actif est entouré de la couleur d'accent. Le panneau de détail et le lecteur suivent la sélection du panneau actif. Des raccourcis du registre passent d'un panneau à l'autre.
- Boutons : échanger les panneaux, « Afficher dans l'autre panneau », fermer un panneau.
- La disposition est mémorisée d'une session à l'autre.

**Glisser-déposer entre panneaux**

| Depuis | Vers | Effet |
| --- | --- | --- |
| Bibliothèque ou résultats | Playlist ou set list | ajoute le morceau, à l'endroit du dépôt |
| Playlist | Autre playlist | ajoute (copie de la référence) |
| Playlist | Même playlist | réordonne |
| Dossier | Autre dossier | déplace le fichier, après confirmation ; avec Alt ou Option, copie |
| N'importe quel panneau | Liste de téléchargement | refusé, sauf pour un résultat en ligne |

- Indicateur visuel de l'endroit du dépôt ; sélection multiple possible.
- Un morceau déjà présent dans la playlist cible déclenche un avertissement : ajouter quand même ou ignorer.
- Le déplacement de fichiers respecte le mode protégé Rekordbox, l'aperçu et l'historique ; il s'annule.

**Critères de validation**

- [ ] Bibliothèque à gauche, playlist à droite : glisser 20 morceaux les ajoute dans l'ordre, à l'endroit visé.
- [ ] Les filtres et le tri d'un panneau n'affectent pas l'autre.
- [ ] Le panneau de détail suit bien le panneau actif.
- [ ] Déplacer un fichier entre deux dossiers demande confirmation, puis s'annule avec Ctrl+Z.
- [ ] La disposition revient à l'identique après redémarrage.

## Lot C2 — Lecture continue

**Objectif :** l'application lit une file de morceaux sans interruption, avec un fondu entre chaque, pour couvrir une panne ou un changement de matériel sans casser la dynamique de la soirée. Une fois lancée, rien ne doit pouvoir l'interrompre brutalement par erreur.

**Moteur audio (brique partagée créée ici).** Un seul moteur, sur un fil d'exécution audio dédié, indépendant de l'interface. Il gère une sortie principale (la salle) et une sortie casque facultative (une carte son à 4 sorties ou un second périphérique). Ordre de priorité sur la sortie principale : lecture continue, puis Studio, puis lecteur et extraits.

**Lancer et alimenter la file**

- « Lancer en lecture continue » depuis une playlist, une set list ou une sélection.
- La file s'affiche dans un panneau dédié : morceau en cours en grand, morceau suivant, liste à venir, temps restant et heure de fin prévue (« fin prévue à 23 h 42 »).
- Ajout en temps réel : glisser des morceaux dans la file à n'importe quelle position, ou menus « Lire ensuite » et « Ajouter à la fin ». Les morceaux à venir se réordonnent et se retirent ; le morceau en cours ne se retire pas.

**Fondus**

- Durée réglable de 0 à 12 secondes, 6 par défaut, courbe à puissance constante.
- Les silences de début et de fin sont ignorés : le fondu démarre sur la fin audible du morceau, et le suivant démarre sur son premier son.
- Si le XML Rekordbox contient des repères de fondu d'entrée ou de sortie pour un morceau, ils sont utilisés. Le format XML prévoit ces types de repères : Cue = 0, Fade-In = 1, Fade-Out = 2 ([source](https://pyrekordbox.readthedocs.io/en/stable/formats/xml.html)).
- Les volumes sont harmonisés à la lecture grâce à l'analyse de volume existante (gain limité à +6 dB), avec un limiteur en sortie. Les fichiers ne sont jamais modifiés.
- Il ne s'agit pas d'un automix calé sur les temps : c'est hors périmètre.

**Protection contre les erreurs**

- Tant que la lecture continue est active, un double-clic ou Entrée sur un morceau ailleurs dans l'application ne le lance pas. Un petit menu s'affiche : « Lecture continue active — Lire ensuite / Ajouter à la fin / Annuler ».
- Le lecteur standard, le Studio et les extraits en ligne ne peuvent pas jouer sur la sortie principale. Si une sortie casque est configurée, ils jouent dessus ; sinon ils sont bloqués avec un message.
- « Passer au suivant » déclenche un fondu, jamais une coupure.
- « Arrêter » demande une confirmation, puis arrête avec un fondu de 3 secondes.
- La barre Espace est désactivée pendant la lecture continue (réglable). Un cadenas « Commandes verrouillées », activé par défaut, impose une confirmation pour tout arrêt.
- Quitter l'application pendant la lecture continue demande une confirmation.

**Fiabilité**

- Le morceau suivant est décodé et gardé en mémoire au moins 30 secondes avant son départ.
- Un fichier illisible ou manquant est sauté avec un fondu, signalé et journalisé. Jamais plus d'une seconde de silence.
- Disque débranché : la lecture continue avec ce qui est en mémoire et les morceaux encore accessibles.
- La mise en veille de l'ordinateur est empêchée pendant la lecture.
- Si la sortie audio disparaît (carte son débranchée), bascule sur la sortie par défaut avec une notification (réglable).
- Une interface figée n'affecte pas le son. Les écritures de tags sur les morceaux de la file sont différées.
- Les morceaux joués s'inscrivent dans l'historique de la soirée.

**Mode plein écran.** Grands caractères sur fond sombre : morceau en cours, suivant, temps restant, gros boutons « Passer » et « Arrêter », recherche pour ajouter un morceau.

**Critères de validation**

- [ ] Test automatique de 8 heures : aucun silence de plus d'une seconde, mémoire stable.
- [ ] Un double-clic sur un morceau de la bibliothèque ne coupe pas la lecture et affiche le menu d'ajout.
- [ ] Un morceau ajouté en « Lire ensuite » passe bien au morceau suivant.
- [ ] Un fichier supprimé pendant la lecture est sauté avec un fondu et signalé.
- [ ] La durée de fondu réglée est respectée à 100 ms près, sans saturation en sortie.
- [ ] Avec une sortie casque configurée, l'extrait d'un résultat en ligne joue au casque sans toucher la salle.

## Lot D1 — Import de playlists externes

**Objectif :** coller le lien d'une playlist Deezer, YouTube, Spotify ou Apple Music. L'application liste ses morceaux, indique ce qui est déjà dans la bibliothèque, et envoie les manquants vers la liste de téléchargement.

**Accès par service** (vérifié en novembre 2026) :

| Service | Ce que permet l'API | Ce qu'il faut | Conséquence |
| --- | --- | --- | --- |
| Deezer | lecture des playlists publiques | rien | import direct |
| YouTube et YouTube Music | les requêtes sans connexion lisent les données publiques ; lire une page d'une playlist coûte 1 unité de quota ([source](https://developers.google.com/youtube/data/reference/rest/v3/playlistItems/list)), sur un quota par défaut de 10 000 unités par jour ([source](https://developers.google.com/youtube/v3/determine_quota_cost)) | une clé API Google gratuite | import direct ; titres de vidéos à nettoyer |
| Spotify | depuis février 2026, une nouvelle application en mode développement ne lit que les playlists dont l'utilisateur est propriétaire ou collaborateur, et son propriétaire doit avoir Spotify Premium ([source](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide)) | un compte Premium et une application développeur personnelle, avec connexion du DJ | le client ajoute le DJ comme collaborateur, ou le DJ copie la playlist dans son propre compte |
| Apple Music | chaque requête exige un jeton réservé aux membres du programme développeur Apple ([source](https://developer.apple.com/documentation/applemusicapi/generating-developer-tokens.md)) | une adhésion payante à ce programme | module facultatif, désactivé tant qu'aucun jeton n'est fourni |

Vérifie ces conditions au moment du développement et consigne-les dans `docs/SOURCES.md`. Pour les playlists partagées par un utilisateur Apple Music, un développeur indique qu'il faut passer par l'identifiant `globalId` de la playlist ([source](https://developer.apple.com/forums/thread/123894)) : à tester.

**Solutions de repli, toujours disponibles :** coller une liste de texte (une ligne « Artiste - Titre » par morceau) ; importer un fichier CSV, TXT ou M3U. Pour chaque service, une aide intégrée explique comment exporter la playlist quand l'API ne le permet pas.

**Déroulé d'un import**

1. Coller le lien dans la barre de recherche, dans « Importer une playlist », ou dans les demandes d'une fiche événement. Le service est reconnu à l'adresse.
2. Lecture de la playlist : titre, artistes, durée, et ISRC quand le service le fournit.
3. Pour YouTube, nettoyage des titres de vidéos avec les règles existantes (« Artiste - Titre (Official Video) \[HD\] »). Une chaîne « Artiste - Topic » donne l'artiste.
4. Appariement avec la bibliothèque (brique créée en B1) : Présent, Autre version, Incertain ou Manquant.
5. Écran de résultat : un tableau avec le statut, le fichier trouvé et une correction manuelle possible (chercher et choisir un autre fichier).

**Actions sur le résultat :** « Ajouter les manquants à la liste de téléchargement » ; « Créer une playlist avec les morceaux présents » ; « Joindre à la fiche événement » ; rapport CSV ou PDF à envoyer au client (présents, manquants). Réimporter le même lien plus tard montre les morceaux ajoutés et retirés depuis.

**Règles :** clés et jetons rangés dans le trousseau du système ; limites de débit respectées ; cache des réponses ; seul le lien de la playlist part sur internet.

**Critères de validation**

- [ ] Une playlist Deezer publique de 50 morceaux est entièrement listée, avec les bons statuts.
- [ ] Une playlist YouTube est listée et ses titres sont nettoyés.
- [ ] Une playlist Spotify dont le DJ est propriétaire s'importe. Pour une playlist d'un tiers, un message clair explique les deux solutions (collaborateur ou copie).
- [ ] Sans jeton Apple, le lien Apple Music affiche la solution de repli au lieu d'une erreur.
- [ ] Une liste collée en texte donne le même résultat qu'un lien.
- [ ] Un ISRC identique donne toujours le statut Présent ; un Radio Edit demandé face à une Extended possédée donne Autre version.

## Lot D2 — Générateur de set list

**Objectif :** construire automatiquement une set list de 15 minutes à 10 heures à partir de critères (genres, années, favoris, bannis, rythme de soirée). Les morceaux sont choisis et ordonnés selon le tempo (BPM) et la tonalité, pour des enchaînements cohérents. Le DJ ajuste ensuite le résultat.

### Critères de départ (formulaire « Nouvelle set list »)

- **Durée :** de 15 minutes à 10 heures, par pas de 5 minutes. Heure de début facultative, pour afficher l'heure de passage de chaque morceau. Lien facultatif avec une fiche événement : une set list par moment du déroulé.
- **À inclure :** genres (arbre A3), avec répartition facultative en pourcentage (par exemple 60 % House, 40 % Disco) ; plage d'années ; langues ; note minimale ; playlists sources facultatives ; artistes favoris ; titres favoris. Chaque titre favori est marqué « doit être joué » ou « à privilégier ».
- **À bannir :** genres, artistes et titres. S'y ajoutent automatiquement la liste « à ne pas jouer » de l'événement et, en options activées par défaut, les fichiers de qualité faible ou suspecte, les morceaux joués récemment au même lieu et les morceaux surjoués. Option pour exclure les versions explicites.

### Options

| Option | Choix | Par défaut |
| --- | --- | --- |
| Rythme de la soirée | Progressive (montée régulière du BPM et de l'énergie) ; Dynamique (vagues de montées et de respirations, période réglable de 20 à 60 minutes) ; Stable ; Personnalisée (courbe dessinée à la souris) | Progressive |
| Remixes | Éviter ; Neutre ; Favoriser | Neutre |
| Versions | Extended ; Radio Edit ; Indifférent | Indifférent |
| Plage de BPM | minimum et maximum | selon les genres choisis |
| Écart de BPM entre deux morceaux | maximum en pourcentage | 6 % |
| Harmonie | Stricte (même clé Camelot, ±1, passage A/B) ; Souple (accepte ±2 et les clés non compatibles, pénalisées) ; Ignorée | Stricte |
| Diversité | même artiste au plus une fois tous les N morceaux ; même genre au plus N fois d'affilée | 10 ; 4 |
| Variation | graine aléatoire, pour obtenir d'autres propositions avec les mêmes critères | automatique |

### Construction

1. **Réserve de candidats :** application des filtres et des bannissements. Seuls les fichiers lisibles et accessibles sont retenus. Un morceau sans BPM ou sans tonalité reste possible, avec une pénalité et une alerte.
2. **Courbe cible :** pour chaque instant de la set list, un BPM et une énergie visés, déduits du rythme choisi et de la plage de BPM.
3. **Assemblage :** recherche en faisceau (environ 20 suites gardées à chaque pas). Le score d'un morceau ajouté après le précédent combine : compatibilité harmonique ; écart de BPM ; écart à la courbe cible ; note ; bonus favoris ; préférence remix et version ; respect de la répartition des genres ; pénalités de diversité. Les poids sont réglables dans un panneau avancé.
4. **Titres « doit être joué » :** placés là où leur BPM et leur énergie conviennent le mieux. Leur présence est garantie ; si c'est impossible, une alerte l'explique.
5. **Arrêt :** quand la durée totale atteint la cible à 3 minutes près. Option « durée en mix » : retirer n secondes par transition pour tenir compte des chevauchements.
6. **Explications :** chaque transition affiche son état (clé compatible, approchée ou non ; écart de BPM) ; chaque morceau indique pourquoi il a été choisi (favori, courbe, genre).

### Ajustement du résultat

- Verrouiller des morceaux, puis « Régénérer autour des morceaux verrouillés ».
- « Proposer 5 alternatives » pour un morceau, compatibles avec ses voisins.
- Glisser pour réordonner, avec recalcul immédiat des alertes ; supprimer ; insérer depuis la vue partagée.
- Comparer plusieurs versions de la set list (v1, v2…).

### Affichage

- Frise avec l'heure de passage de chaque morceau.
- Graphique : BPM et énergie réels superposés à la courbe cible.
- Liste des alertes : transitions faibles, durée non atteinte, favoris non placés.

### Liens avec le reste de l'application

- « Tester cette transition » ouvre la paire de morceaux dans le Studio (lot E).
- « Lancer en lecture continue » (lot C2).
- Export en playlist, XML Rekordbox, M3U8 et setlist PDF ; enregistrement dans la fiche événement.

### Critères de validation

- [ ] Une set list de 10 heures sur une bibliothèque de 50 000 morceaux se génère en moins de 5 secondes.
- [ ] Aucun genre, artiste ou titre banni n'apparaît jamais (test automatique sur 100 générations).
- [ ] Tous les titres « doit être joué » sont présents, ou une alerte explique pourquoi.
- [ ] La durée obtenue est à 3 minutes près de la cible.
- [ ] En harmonie stricte, toutes les transitions respectent les règles Camelot, sauf celles signalées par une alerte.
- [ ] Le rythme Progressive donne une courbe de BPM globalement montante ; Dynamique donne des vagues visibles sur le graphique.
- [ ] Mêmes critères et même graine donnent la même set list ; une autre graine en donne une différente.
- [ ] « Favoriser les remixes » augmente nettement la part de remixes par rapport à « Neutre ».

## Lot E — Studio : banc d'essai de transitions

**Objectif :** un écran « Studio » avec deux platines virtuelles et une table de mixage simple, pour tester, régler, rejouer et enregistrer une transition entre deux morceaux pendant la préparation. C'est un outil de préparation : le mix en direct de secours est hors périmètre.

### Grilles de temps et repères : rien à analyser

- Les grilles viennent du XML Rekordbox déjà importé : éléments `TEMPO` (début de grille en secondes, BPM, mesure, temps dans la mesure), plusieurs par morceau si le tempo varie.
- Les repères viennent des éléments `POSITION_MARK` : mémoire = -1, hot cues A, B, C = 0, 1, 2…, fondus d'entrée et de sortie, boucles ([source](https://pyrekordbox.readthedocs.io/en/stable/formats/xml.html)).
- Morceau sans grille : grille déduite du BPM du tag, à caler à la main (clic sur le premier temps, décalage par pas de 10 ms, tap tempo). Cette grille reste dans l'application et n'est jamais envoyée à Rekordbox automatiquement.
- Morceau sans BPM : synchronisation désactivée, avec un message.

### Deux platines (A et B)

- Pochette, titre, BPM d'origine et BPM actuel, tonalité Camelot, temps écoulé et restant. Un indicateur montre la compatibilité harmonique entre A et B.
- Forme d'onde générale et forme d'onde zoomée défilante, avec temps et mesures marqués ; les deux formes d'onde zoomées sont alignées l'une sous l'autre.
- Lecture/pause, cue, synchronisation (même tempo et temps alignés), tempo ±8, ±16 ou ±50 %, verrouillage de tonalité (activé par défaut), petits décalages, sauts de 1, 4, 16 ou 32 temps, boucles de 1 à 32 temps calées sur la grille.
- **Changement de tempo sans changer la tonalité :** Signalsmith Stretch via son module Rust, sous licence MIT ([source](https://lib.rs/crates/signalsmith-stretch)). La bibliothèque Rust `timestretch`, sous licence MIT et pensée pour la musique électronique ([source](https://docs.rs/crate/timestretch/0.6.0)), est à évaluer en alternative. Note le choix dans `docs/DECISIONS.md`.

### Table de mixage

- Par platine : gain, égaliseur 3 bandes avec coupure totale, filtre passe-haut/passe-bas sur un seul bouton, fader de voie.
- Crossfader avec courbe douce ou sèche ; volume général avec limiteur ; vumètres.
- Sortie principale pour le mix. Pré-écoute au casque si une sortie casque est configurée (moteur audio du lot C2) ; sinon la fonction est grisée avec une explication.
- Si la lecture continue est active, le Studio ne joue que sur la sortie casque, ou reste bloqué.

### Préparer, rejouer, enregistrer

- **Points suggérés :** sortie de A au repère de fondu de sortie, à défaut au dernier repère mémoire, à défaut 32 mesures avant la fin audible. Entrée de B au repère de fondu d'entrée, à défaut au premier repère mémoire, à défaut au premier temps.
- **« Préparer la transition » :** charge A et B, les synchronise, place A au point de sortie moins une pré-écoute de 8 mesures (réglable), et arme B pour partir sur la mesure.
- **« Rejouer » :** recommence depuis la pré-écoute, autant de fois que voulu.
- **Enregistrement des gestes :** quand « Enregistrer » est actif, les mouvements du crossfader, des faders, de l'égaliseur et du filtre sont mémorisés sur une frise, et rejoués à l'identique. Pour modifier, on réenregistre.
- **Sauvegarde d'une transition :** morceaux, points, tempo, verrouillage de tonalité, gestes, note de 1 à 5 et commentaire. Elle est rattachée aux notes de transition existantes et retrouvable depuis chaque morceau.
- **Export audio :** rendu hors temps réel de la transition (pré-écoute, transition, puis 8 mesures) en WAV ou MP3 dans un dossier « Transitions », pour la réécouter sur téléphone. Les fichiers d'origine ne sont pas touchés.

### Accès

- Entrée « Studio » dans la barre latérale, pour garder l'écran principal épuré.
- « Tester cette transition » depuis une set list (D2), les suggestions de morceau suivant ou une paire de la vue partagée. Glisser un morceau sur une platine.
- Toutes les commandes sont dans le registre d'actions et ont un raccourci. Si un module MIDI existe déjà, ces actions y sont assignables.

**Hors périmètre :** mode mix en direct, automix calé sur les temps, effets autres que l'égaliseur et le filtre, séparation de pistes, écriture vers Rekordbox des grilles ou repères modifiés.

### Critères de validation

- [ ] Deux morceaux importés de Rekordbox se synchronisent : les temps restent alignés pendant 32 mesures sans correction.
- [ ] Changer le tempo de ±6 % avec verrouillage de tonalité ne change pas la tonalité perçue (contrôle sur un son de test à fréquence connue).
- [ ] « Préparer la transition » puis « Rejouer » redonne exactement la même transition, gestes compris.
- [ ] Le rendu exporté est identique d'un export à l'autre (même contenu audio).
- [ ] Aucune coupure audible pendant 30 minutes d'utilisation avec les deux platines et le verrouillage de tonalité actifs, sur un ordinateur portable courant.
- [ ] Avec la lecture continue active et sans sortie casque, le Studio refuse de jouer et l'explique.

## Lot F — Aide intégrée et visite guidée

**Objectif :** l'application est devenue riche. L'utilisateur doit pouvoir découvrir et retrouver chaque fonction sans quitter l'application ni lire un manuel.

**Visite guidée par écran**

- À la première ouverture de chaque écran : 3 à 6 étapes. Chaque étape met un élément en surbrillance avec un texte court, et propose Suivant, Précédent et Passer.
- Relançable à tout moment : menu Aide > « Revoir la visite de cet écran ».
- Option globale « Ne plus afficher les visites ».
- Écrans couverts : tous les écrans existants, plus Studio, Set list, Lecture continue, Vue partagée, Recherche universelle, Import de playlist, Genres et Raccourcis.

**Bulles d'aide**

- Une icône « ? » à côté des fonctions avancées. Elle ouvre 1 à 3 phrases et un lien « En savoir plus » vers la bonne section du guide.
- Fonctions concernées au minimum : options du générateur (rythme, harmonie, remixes, diversité), protection de la lecture continue, synchronisation et verrouillage de tonalité du Studio, translittération, rattachements de genres, portée des raccourcis, statuts d'appariement.

**Astuce au démarrage**

- Une astuce par lancement, tirée d'une liste d'au moins 50 astuces liées aux fonctions et aux raccourcis. Le raccourci affiché est toujours celui réellement réglé dans le registre.
- Fenêtre discrète qui ne bloque rien, avec « Astuce suivante » et « Ne plus afficher ».

**Centre d'aide intégré**

- Accessible hors connexion, en français et en anglais. Son contenu vient de `docs/GUIDE_UTILISATEUR.md`.
- Recherche avec la tolérance aux fautes du lot A2.
- Chaque article peut proposer un bouton « Essayer » qui lance l'action correspondante du registre.
- Liste complète des raccourcis, à jour.

**Nouveautés.** Après chaque mise à jour, un panneau résume en langage simple ce qui a changé (tiré de `CHANGELOG.md`). Un bouton lance la visite de chaque nouvelle fonction.

**Règles**

- Tous les textes sont dans les fichiers de traduction.
- Chaque action du registre a un identifiant d'aide.
- Visites utilisables au clavier : flèches pour avancer, Échap pour fermer. Elles respectent le réglage « réduire les animations » du système.

**Critères de validation**

- [ ] Chaque écran a sa visite. Un test automatique échoue si un écran n'en a pas, ou si une fonction marquée « avancée » n'a pas de bulle d'aide.
- [ ] Une astuce affiche le raccourci personnalisé, pas celui par défaut.
- [ ] Le centre d'aide trouve « lecture continu » malgré la faute, hors connexion.
- [ ] Le panneau Nouveautés apparaît une seule fois après une mise à jour.
- [ ] Visites et bulles sont complètes en français et en anglais.

## Tests, documentation et points à confirmer

**Tests transversaux**, en plus des critères de chaque lot :

- Performance sur une base de test de 100 000 morceaux : recherche, filtres et vue partagée restent fluides.
- Jeu de playlists de test aux réponses connues, pour mesurer l'appariement : aucun morceau possédé classé « Manquant » quand l'ISRC est connu.
- Test longue durée de 8 heures de la lecture continue, lancé avant chaque version.
- Registre d'actions complet : libellés FR/EN, outil, identifiant d'aide.
- Non-régression : les critères des phases précédentes restent validés.

**Documentation à mettre à jour à chaque lot :** `docs/GUIDE_UTILISATEUR.md`, `CHANGELOG.md`, `docs/DECISIONS.md`, `docs/SOURCES.md` (nouvelles API et leurs conditions), `THIRD_PARTY_LICENSES.md` (bibliothèque de changement de tempo, translittération…).

**Points à confirmer par l'utilisateur.** Tant qu'un point n'est pas tranché, Codex applique la valeur par défaut indiquée.

- [ ] La demande initiale disait « en fonction du tartine » : compris comme « en fonction du tempo (BPM) et de la tonalité ». À corriger si c'était autre chose.
- [ ] Spotify : accepter le fonctionnement par compte Premium et application développeur personnelle, avec la solution collaborateur ou copie pour les playlists des clients.
- [ ] Apple Music : adhérer au programme développeur Apple (payant), ou s'en tenir à la solution de repli. Par défaut : solution de repli.
- [ ] YouTube : créer une clé API Google gratuite.
- [ ] Recherche en langage courant : hors connexion uniquement pour l'instant. Une version avec IA en ligne pourra venir plus tard.
- [ ] Durée du fondu de la lecture continue. Par défaut : 6 secondes.
- [ ] Écart de BPM maximal entre deux morceaux du générateur. Par défaut : 6 %.
- [ ] Taxonomie de genres de départ fournie avec l'application. Par défaut : oui, toujours soumise à validation.

## Sources

- [Spotify : guide de migration de février 2026 pour le mode développement](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide)
- [YouTube Data API : lecture des éléments d'une playlist et coût en quota](https://developers.google.com/youtube/data/reference/rest/v3/playlistItems/list)
- [YouTube Data API : quotas par défaut](https://developers.google.com/youtube/v3/determine_quota_cost)
- [Apple Music API : jetons développeur](https://developer.apple.com/documentation/applemusicapi/generating-developer-tokens.md)
- [Forum Apple : lire la playlist partagée d'un autre utilisateur](https://developer.apple.com/forums/thread/123894)
- [iTunes Search API : limites](https://performance-partners.apple.com/search-api)
- [Format XML Rekordbox : grilles, repères et types de repères (pyrekordbox)](https://pyrekordbox.readthedocs.io/en/stable/formats/xml.html)
- [signalsmith-stretch, module Rust sous licence MIT](https://lib.rs/crates/signalsmith-stretch)
- [timestretch, bibliothèque Rust sous licence MIT](https://docs.rs/crate/timestretch/0.6.0)
