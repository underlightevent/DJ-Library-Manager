# Journal des versions

## 0.9.48 — Relancer un titre terminé, titres similaires, badge « complété en ligne »

- **Lecteur** : un titre terminé reste affiché, et **Lecture** (ou Espace) le relance depuis le début. Avant, le bouton ne faisait rien. Un clic sur la forme d'onde le relance à cet endroit.
- **Titres similaires** : nouveau bouton du lecteur. Il joue tout de suite, à la suite, jusqu'à 40 titres proches de celui en cours, d'après l'artiste, le genre (et les genres voisins) et l'année. Un second clic revient à la liste affichée.
- **Badge « Complété en ligne »** : un titre complété par la recherche en ligne et validé (automatiquement ou par vous) porte un petit globe vert dans la nouvelle colonne **En ligne** de la bibliothèque et dans son détail. La colonne se trie, et le filtre **En ligne** montre d'un clic les titres non validés. Il n'est plus relu quand la recherche porte sur plusieurs titres ; sélectionné seul, il l'est. Annuler la validation (Ctrl+Z) retire le badge. Les titres déjà validés avant cette version le reçoivent aussi.

## 0.9.47 — Tags qui refusaient d'être modifiés, « Ouvrir dans… » réparé

**Correction**
- Certains MP3 affichaient « ses tags actuels ne peuvent pas être relus sans risque » et ne pouvaient pas être modifiés, ni dans Noise ni dans l'Explorateur de fichiers. En cause : une date d'encodage mal écrite (une espace à la place du « T ») ou un numéro Beatport sans propriétaire. Noise répare maintenant ces deux défauts tout seul au moment de la modification. Le son et les autres informations ne changent pas, et c'est toujours vérifié avant de remplacer le fichier.
- L'outil **Réparer les tags abîmés…** (anciennement « Réparer les dates abîmées… ») corrige ces dates au lieu de les retirer, et retire aussi ces numéros sans propriétaire.
- **Recherche** : sur les résultats en ligne, **Ouvrir dans…** ne faisait rien (la fenêtre de recherche se refermait ou bloquait le choix). Un clic déplie maintenant les sites (Deezer ou Apple Music, Beatport, Bandcamp, Juno, Traxsource) ; un clic sur l'un d'eux l'ouvre dans le navigateur.

## 0.9.46 — Grosse mise à jour : fichiers mieux protégés, confirmations réparées, affichage et confort

**Corrections importantes**
- **Confirmations** : les questions « Voulez-vous vraiment… ? » ne s'affichaient pas dans l'application installée et la réponse était toujours « oui ». Elles s'affichent maintenant vraiment, et Échap ou Annuler arrête l'action.
- **Artistes** : taper plusieurs artistes pouvait retirer un « s » à leur nom. C'est corrigé, et l'écran **Santé de la bibliothèque** retrouve les noms abîmés : vous voyez la liste avant / après et choisissez ce qui est corrigé (annulable).
- **Identification par empreinte** et par code ISRC : MusicBrainz refusait toutes ces demandes. Davantage de morceaux devraient être reconnus. Ceux classés « Non identifié » peuvent être recherchés à nouveau.

**Fichiers et bibliothèque mieux protégés**
- Un fichier **renommé ou déplacé en dehors de Noise** (même disque) retrouve sa fiche, ses playlists et son historique.
- **Retirer un dossier puis le remettre** rend leurs playlists et étiquettes à ses morceaux ; ses fichiers en Quarantaine restent récupérables.
- **Playlists conservées** quand un morceau est converti ou remplacé par un doublon.
- **Annuler (Ctrl+Z)** : si une partie seulement a pu être annulée (disque débranché…), Noise le dit et propose de réessayer le reste.
- Les fichiers **en ligne seulement** (cloud) ne sont plus téléchargés par les analyses lancées sur toute la bibliothèque.
- **Inbox** : un fichier qui n'a pas pu être rangé y reste au lieu de disparaître de la liste.
- Une tâche interrompue par une erreur ne bloque plus les suivantes, et une action qui échoue affiche un message.

**Nouveau**
- **Copier des morceaux en les glissant** vers un dossier, le Bureau, une clé USB ou un autre logiciel : les originaux ne bougent jamais.
- **Ajouter un artiste** à plusieurs morceaux d'un coup, sans effacer ceux déjà présents.
- **À valider** : onglet **Rejetés** (rien n'est perdu après un refus), bouton pour annuler un rejet, et une seule annulation pour « Accepter tout l'album ».
- **DJ Edit** : un brouillon est gardé tout seul ; fermer la fenêtre ne fait plus perdre le travail.
- **Coller les tags** : choisissez les champs à coller.
- **Réglages** : sommaire et recherche. **Taille du texte** de 90 à 130 %. **Couleurs** : 8 couleurs d'accent ou la vôtre, fond, panneaux et texte, avec une alerte si le texte devient illisible.
- **Menu « … »** rangé par thème ; **Réglages** toujours visible en bas de la barre de gauche.

**Affichage**
- Petites fenêtres : plus rien ne dépasse de l'écran ; le panneau de détail se pose par-dessus le tableau au lieu de l'écraser.
- Studio, vue partagée, À valider et générateur de set list remis d'aplomb ; plus de texte minuscule, couleurs mieux lisibles.
- Un nom coupé s'affiche en entier au survol ; « 1 morceau », « 3 morceaux » au lieu de « morceau(x) ».
- MusicBrainz : quand le service est occupé, Noise patiente au lieu d'insister.

## 0.9.44 — À valider : le titre en cours reste à l'écran ; clic sur le titre en lecture

- **Corrigé** : quand de nouveaux titres arrivaient dans À valider, l'écran passait tout seul à un autre titre. Le titre sur lequel vous travaillez reste maintenant affiché, avec vos corrections, jusqu'à ce que vous l'acceptiez, le rejetiez ou en choisissiez un autre.
- **Les nouveaux titres s'ajoutent à la fin de la liste**, qui ne bouge plus sous la souris. Après une validation, on passe au titre suivant de la liste.
- **Nouveau** : un clic sur le titre (ou la pochette) du lecteur du bas montre le morceau dans la bibliothèque. S'il était masqué par une recherche, un filtre ou une playlist, toute la bibliothèque s'affiche et « Revenir à ma liste » remet l'affichage d'avant.
- **Corrigé** : après avoir montré un fichier créé, la bibliothèque pouvait revenir dessus toute seule à chaque mise à jour de la liste.
- **Corrigé** : dans À valider, une correction tapée à la main pouvait ne pas être enregistrée (ou l'être incomplète) quand on cliquait sur Accepter.

## 0.9.43 — « Travail en cours » ne reste plus affiché sans raison, et dit ce qu'il fait

- **Corrigé** : la recherche en ligne d'un morceau (depuis le panneau de détail) redemandait les mêmes pochettes à chaque rafraîchissement de l'écran. Les demandes s'empilaient et « Travail en cours » restait affiché pendant de longues minutes, même fenêtre fermée. Les pochettes ne sont plus demandées qu'une fois, apparaissent au fur et à mesure, et tout s'arrête quand on ferme ou change de morceau.
- **Corrigé** : dans cette même fenêtre et dans À valider, un rafraîchissement de l'écran pouvait effacer les corrections tapées à la main.
- **L'indicateur nomme l'opération** (« Recherche en ligne… », « Rangement des fichiers… », « Connexion au compte (en attente du navigateur)… ») et ne s'affiche plus pour les petits chargements d'arrière-plan.
- Une opération de plus de 30 secondes est notée dans le journal (son nom seulement), pour pouvoir trouver la cause si cela se reproduit.

## 0.9.42 — L'AIFF devient le format recommandé et de référence ; défilement rapide plus fluide

- **Défilement rapide dans la bibliothèque** : les titres de l'endroit où vous vous arrêtez sont chargés en premier (les positions dépassées ne font plus attendre), avec une plus grande avance de part et d'autre. Les vignettes de pochette arrivent ensuite, quelques-unes à la fois, et sont gardées sur l'ordinateur : elles ne relisent plus le fichier audio à chaque passage. Un fichier cloud non téléchargé n'est pas téléchargé pour sa vignette.
- **Nouveaux fichiers en AIFF 24 bits** : pistes séparées (voix, instrumental, 4 pistes), DJ Edit et export Remaster sont maintenant créés en AIFF par défaut (son identique au bit près, vérifié ; pochette lue par Rekordbox). Le Remaster garde votre choix si vous aviez déjà choisi un autre format.
- **Conversion** : AIFF est proposé en premier et marqué « recommandé ».
- **Studio** : l'export d'une transition propose un fichier AIFF.
- **Doublons** : l'ordre de préférence par défaut des formats sans perte devient AIFF > WAV > FLAC (si vous l'aviez changé, votre choix est gardé).
- Les textes d'aide recommandent l'AIFF partout.

## 0.9.41 — « Annuler » fiable, éléments à télécharger, mises à jour en fin de Réglages

- **« Annuler » une tâche** : le bouton affiche tout de suite « Arrêt en cours… ». Une indexation, un calcul d'empreintes ou de formes d'onde annulé ne relance plus aussitôt la tâche suivante (ce qui donnait l'impression que rien ne s'arrêtait) ; ils reprennent au prochain démarrage, à « Réindexer » ou à l'ajout d'un dossier. Une tâche annulée n'est plus affichée « en erreur ».
- **Éléments à télécharger** : nouvel écran à l'accueil du premier lancement et nouvelle section dans Réglages. Le moteur de séparation des pistes (voix / instrumental, acapella, 4 pistes, DJ Edit) s'y télécharge d'un clic, avec la progression ; il peut être supprimé pour libérer de la place, puis retéléchargé.
- **Mises à jour** : la section est maintenant tout à la fin des Réglages, avec la version installée et « Vérifier maintenant » (qui ouvre la fenêtre de mise à jour, avec installation en un clic).

## 0.9.40 — Grosse mise à jour : FLAC, Ctrl+Z partout, playlists suivies, Discogs, bass swap… (à valider)

- **Tableau** : le morceau en cours de lecture est repéré (texte en gras et petites barres animées, sans la couleur d'accent). Sur Mac, tous les raccourcis s'affichent avec « ⌘ » au lieu de « Ctrl+ ».
- **Formes d'onde dès l'indexation** (Réglages, option désactivée par défaut) : calculées en tâche de fond pour toute la bibliothèque au lieu d'attendre la première écoute.
- **Caractères interdits dans les noms de fichiers** (Réglages › Écriture) : la table de remplacement est modifiable (« : » remplacé par « - », etc.), avec retour à la table par défaut.
- **Pochettes** : taille minimale d'une pochette correcte réglable (300 à 1 400 px, 500 par défaut) pour le tableau de bord ; « Coller la pochette » accepte aussi une **adresse d'image copiée dans un navigateur** (l'image est téléchargée puis préparée comme d'habitude).
- **Rekordbox** : option « Sets : exporter les enchaînements comme repères mémoire » (« Mix → … » sur le morceau qui sort, « Entrée ← … » sur celui qui entre), avec vos réglages d'enchaînement.
- **Conversion sans perte vers FLAC** (en plus d'AIFF et WAV), son vérifié identique, annulable.
- **Archives .zip de plus de 4 Go (ZIP64)** ouvertes dans l'Inbox.
- **Ctrl+Z** annule maintenant la **suppression du silence** (l'original revient à sa place, même fiche, mêmes playlists) et le **déplacement vers un autre disque** (l'original revient, la copie part en Quarantaine). Rien n'est jamais effacé.
- **Correction importante** : sous Windows, le déplacement vers un autre disque échouait toujours (« Accès refusé ») au moment de la vérification de la copie. Les originaux n'avaient jamais été touchés.
- **Inbox : « Après validation, ranger automatiquement dans [dossier] »** (désactivé par défaut) : chaque morceau validé est déplacé dans le dossier choisi, comme avec « Ranger… ».
- **DJ Edit** : bouton « Le premier temps est ici » pour caler la grille des mesures sur le début de la sélection.
- **Enchaînements des sets** : option **« Échange des basses »** (bass swap) : les basses du morceau qui entre restent coupées pendant la première moitié du mélange, puis on coupe celles du morceau qui sort. Aussi dans « Écouter le set enchaîné ».
- **Playlists suivies** : à l'import d'une playlist (lien ou compte lié), « Suivre cette playlist » : elle est relue toutes les 6 heures et ses nouveaux morceaux déjà présents dans votre bibliothèque rejoignent votre playlist. « Ne plus suivre » dans la fenêtre d'import.
- **Discogs** (Sorties, en option) : avec un jeton personnel gratuit, les nouveautés par label sont complétées par Discogs. Le jeton est rangé dans le trousseau du système.
- **Dossiers cloud** : « Libérer de l'espace (dossier cloud) » au clic droit, et option « libérer l'espace après l'écoute » : le morceau redevient « en ligne seulement » (OneDrive et services compatibles sous Windows, iCloud Drive sur Mac). Le fichier n'est jamais modifié.
- **Mac** : une icône par format de fichier audio dans le Finder (comme sous Windows).

## 0.9.39 — Roue de Camelot, import des playlists des comptes de streaming, signalement de bug (à valider)

- **Nouvel outil « Roue de Camelot »** (barre de gauche, sous Sets) : les 24 tonalités avec code Camelot, notation anglaise et notation française, et le nombre de titres de votre bibliothèque dans chacune. Cliquez une tonalité : les tonalités compatibles s'allument (même tonalité, un cran au-dessus ou en dessous, relative majeure/mineure ; en option les enchaînements audacieux : +2, demi-ton, diagonale), chacune expliquée en une phrase. En dessous, la liste des titres de cette tonalité (ou de toutes les compatibles), triée par BPM, à écouter d'un clic ou à ouvrir dans la bibliothèque. Bouton pour partir de la tonalité du morceau sélectionné.

- **Importer une playlist depuis un compte lié** (Spotify, Tidal, SoundCloud, YouTube / YouTube Music) : dans « Importer une playlist », partie « Depuis mes comptes de streaming », choisir le compte, « Voir mes playlists », puis « Importer ». Aussi depuis Réglages › Sorties : bouton « Importer » à côté de chaque playlist. Chaque morceau est recherché dans votre bibliothèque (présent, autre version, incertain, manquant) ; vous pouvez créer une playlist avec les présents et envoyer les manquants dans la liste de téléchargement. Rien n'est modifié chez le service.
- **Lien de playlist YouTube** : lu avec le compte YouTube lié quand aucune clé API Google n'est enregistrée.
- **Signaler un bug** (Notice, ou menu « Plus d'actions ») : décrivez le problème, votre messagerie s'ouvre avec un message prêt pour contact@underlightevent.com, diagnostic joint si vous le voulez. Rien n'est envoyé sans votre clic sur « Envoyer ». « Copier le rapport complet » pour écrire depuis Gmail ou un site web.
- **Correction** : dans Réglages › Sorties, les champs d'identifiant de Tidal, SoundCloud et YouTube affichaient « Client ID Spotify », et « Lié au compte Spotify » s'affichait pour tous les comptes.
- **Nouvelle adresse du projet sur GitHub** (« DJ-Library-Manager ») pour les mises à jour ; l'ancienne reste acceptée.

## 0.9.38 — L'application s'appelle maintenant « Noise » (à valider)

- **Nouveau nom : Noise**, créée par **Underlight Événementiel** : fenêtre, menu Démarrer, Bureau, installateur, « Applications et fonctionnalités » de Windows (éditeur : Underlight Événementiel), exports Rekordbox (dossier de playlists « Noise »), noms de fichiers proposés.
- **Nouveau logo** : le mot « NOISE » dans la barre de gauche, à l'accueil et dans la Notice (en blanc dans le thème sombre) ; icône de l'application : le « N » sur un carré blanc arrondi.
- **Nouvelles icônes des fichiers audio** (MP3, WAV, FLAC, M4A, AIFF fournies ; OGG et OPUS dessinées dans le même style).
- **Notice** : créateur, version et droits d'auteur affichés sous le logo.
- **Passage en douceur** : la mise à jour installe « Noise », reprend les raccourcis (menu Démarrer, Bureau) puis retire l'ancienne « DJ Library Manager ». Bibliothèque, réglages, historique, quarantaine et comptes liés sont gardés tels quels ; aucun fichier audio n'est touché.
- **À valider : saisie manuelle.** Une ligne « Saisie manuelle » est toujours proposée, même quand aucune proposition n'est trouvée : titre, version, artistes, album, année, genre, BPM et **tonalité** se tapent directement (la tonalité accepte aussi la notation Camelot, « 8A » devient « Am »), et la pochette peut venir d'une **image de l'ordinateur**. Le cadenas des champs et les vérifications habituelles restent appliqués.
- **Comptes développeur (optionnels)** dans Réglages › Sorties, pour chaque plateforme qui en accepte : **SoundCloud** (demande l'abonnement Artist Pro, payant) et **YouTube / YouTube Music** (gratuit, compte Google), en plus de Spotify et Tidal. Lier, délier, voir ses playlists. Le secret client est rangé dans le trousseau. Deezer, Amazon Music, Beatport et Qobuz n'acceptent pas de nouveaux développeurs ; Apple Music viendra après vérification.
- **Correction** : le lien vers le site développeur de Tidal s'ouvre de nouveau.

## 0.9.37 — Grosse mise à jour : mises à jour signées, édition dans le tableau, playlists, ISRC, Tidal… (à valider)

- **Mises à jour en un clic signées** (Windows et Mac) : chaque nouvelle version est signée avec une clé propre à l'application ; « Télécharger et installer » vérifie cette signature, installe puis relance l'application. Sans signature publiée, l'ancienne méthode (installateur vérifié par empreinte, Windows) reste utilisée.
- **Tableau** : vraies **vignettes de pochette** (agrandies au survol) ; **édition directe dans les cellules** (artiste, titre, version, artistes, album, année, genre, BPM) : clic lent sur une cellule d'un morceau déjà sélectionné, ou Maj+F2 ; Entrée valide, Échap annule, Tab passe à la cellule suivante.
- **Playlists dans la barre de gauche** : glisser des morceaux dessus pour les ajouter ; réordonner par glisser dans la playlist (si un tri est actif, un message propose de l'enlever).
- **Playlists intelligentes** : nouvelles règles **ajouté il y a (jours)** et **résultat du contrôle qualité**.
- **Recherche en ligne par ISRC** quand le fichier en contient un (MusicBrainz et Deezer) : un ISRC identique compte fortement dans le score.
- **À valider** : bouton **Extrait en ligne** pour écouter l'extrait Deezer / iTunes du résultat proposé et le comparer au fichier.
- **Inbox** : contrôle qualité fait automatiquement pendant l'identification, avec un badge de résultat par morceau.
- **Archives .zip (Bandcamp)** déposées dans l'Inbox : ouvertes automatiquement (sons et pochette dans un dossier au nom de l'archive), archive rangée dans « Archives ouvertes ». Une archive abîmée ou incomplète n'est pas touchée.
- **Suppression du silence en lot** : mesure de plusieurs morceaux, choix de ceux à traiter, résultat ligne par ligne.
- **Sets** : **écouter le set enchaîné** (toutes les transitions à la suite, arrêt possible).
- **Déplacer vers un autre disque** : copie vérifiée octet par octet, puis l'original part en Quarantaine sur son disque (restaurable).
- **Doublons** : **recherche approfondie** qui compare le son de tous les morceaux de même durée, même sans tags (plus long).
- **Export MP3 320 kbit/s** (Remaster et conversion), vérifié après écriture (relecture complète, durée).
- **Outil Structure** : **changements de tempo** (morceaux joués par des musiciens), écrits dans la grille exportée vers Rekordbox.
- **Compte Tidal** (Réglages › Sorties) : lier son compte (connexion sur la page officielle de Tidal) et voir ses playlists.
- **Bulle des tâches en cours** toujours en bas à droite de la fenêtre, au-dessus du lecteur.

## 0.9.36 — Suppression du silence, outil Structure, À valider enrichi (à valider)

- **À valider** : bouton **Écouter** sur chaque morceau ; les valeurs proposées se **corrigent à la main** avant d'accepter ; le **genre** se choisit dans la liste de Réglages › Genres, avec le plus proche déjà présélectionné (« Afro House » trouvé en ligne → « House » si c'est ce que contient votre liste). Un genre sans équivalent n'est jamais écrit.
- **Application automatique** élargie : en plus des résultats très sûrs (score de 90 ou plus), un résultat est appliqué tout seul quand le fichier porte déjà le même titre et le même artiste et qu'il ne fait que remplir des champs vides. La règle est expliquée en haut de l'écran À valider.
- **Nouvel outil « Suppression du silence »** (barre de gauche) : silence ou son très faible au début et à la fin, forme d'onde avec les zones retirées, écoute de l'original ou du résultat à n'importe quel moment. À la validation, le nouveau fichier remplace l'ancien (même nom, mêmes playlists) et l'ancien part dans la Quarantaine ; case « Garder aussi l'ancien fichier » pour garder les deux. Son gardé identique au bit près (WAV, AIFF, FLAC ; MP3 coupé sans réencodage), tags et pochette gardés.
- **Nouvel outil « Structure »** : corriger à la main le tempo, le premier temps, les sections et les repères (A à H, mémoire), avec écoute. Une structure modifiée n'est jamais remplacée par une nouvelle analyse.
- **DJ Edit** accessible directement depuis la barre de gauche.
- **Panneau de détail** : « Contrôle qualité » et « Structure » regroupés en une ligne **Analyse (qualité et structure)** avec un seul bouton **Analyser** ; aussi dans le menu clic droit de la bibliothèque. **Canaux** affiche « Mono » ou « Stéréo ».

## 0.9.35 — Indicateur « Travail en cours », pochettes en ligne toujours appliquées (à valider)

- **Travail en cours** : quand une opération dure plus d'une seconde sans fenêtre de progression (export, remaster, recherche, conversion…), une fine barre animée apparaît en haut de la fenêtre et une étiquette « Travail en cours… » au centre en haut, avec les secondes qui défilent. Le compteur qui avance montre que le logiciel travaille et n'a pas planté. Elle ne bloque rien et disparaît d'elle-même à la fin.
- **Pochette trouvée en ligne** (À valider, recherche manuelle) : la pochette choisie est maintenant toujours appliquée, même si elle vient d'un autre résultat que celui choisi pour les textes (avant, elle était alors ignorée sans prévenir, quel que soit le format : AIFF, MP3, WAV…). Si elle ne peut pas être téléchargée, un message le dit et rien n'est modifié.

## 0.9.34 — Remaster en AIFF ou FLAC, fichiers introuvables, tâche réduite réaffichable (à valider)

- **Remaster** : choix du format d'export : **WAV**, **AIFF** ou **FLAC** (24 bits, sans perte). AIFF et FLAC sont vérifiés : leur son est identique au WAV au bit près. Le choix sert aussi au remaster en lot. MP3 : pas encore (voir le journal des décisions).
- **Fichiers introuvables** (supprimés ou déplacés en dehors de l'application) : ils ne s'affichent plus dans la bibliothèque ni dans les playlists. Ils sont listés dans l'écran **Quarantaine › Fichiers introuvables**, avec **Retrouver dans un dossier…** et **Retirer de la bibliothèque** (après confirmation ; aucun fichier n'est touché).
- **Tâche réduite** : une pastille en bas à droite montre la tâche et son pourcentage ; un clic réaffiche la progression au milieu de l'écran. Aussi : **Réafficher la progression** dans la liste des tâches (en haut).

## 0.9.33 — Genres choisis dans la liste (à valider)

- Le **genre** d'un morceau (panneau de détail) se choisit maintenant dans une liste déroulante : la liste de **Réglages › Genres**. Plus de saisie libre.
- Dans les règles des **playlists intelligentes**, le genre se choisit aussi dans cette liste (« Genre est … » par défaut).
- La liste des genres s'ajoute, se renomme et se retire uniquement dans **Réglages › Genres**. Un genre déjà présent dans un fichier mais absent de la liste reste affiché, marqué « hors liste ».

## 0.9.32 — Playlist intelligente sur mesure, feuille de route plus lisible (à valider)

- **Nouvelle playlist intelligente** cherche les titres pendant que vous tapez les règles et les montre (nombre, durée totale, liste avec BPM et tonalité).
- Par défaut, elle crée une **playlist sur mesure** avec ces titres : ordre au choix (artiste, BPM croissant ou décroissant, meilleure note, derniers ajoutés, hasard), nombre de titres au plus, durée au plus, un seul titre par artiste. La playlist s'ouvre aussitôt.
- L'ancien fonctionnement reste au choix : « un filtre qui se met à jour tout seul ».
- **Feuille de route imprimée** (Set list › Imprimer) : texte noir franc, plus épais et plus grand, lignes séparées par un trait ; plus lisible sur papier.

## 0.9.31 — Correction : morceaux lus au ralenti (à valider)

- Lecteur du bas : un morceau dont la fréquence diffère du morceau écouté avant (par exemple 48 kHz après 44,1 kHz, ou mono après stéréo) était lu au ralenti. Chaque morceau est maintenant lu à sa vraie vitesse.

## 0.9.30 — Icônes des fichiers audio et mise à jour en un clic (à valider)

- Fichiers audio avec leur propre icône dans Windows quand l'application est le lecteur par défaut : une couleur par format (MP3 rouge, WAV vert, FLAC orange, M4A turquoise, AIFF violet, OGG rose, OPUS bleu).
- **Rechercher une mise à jour** dans le menu « … » : version installée, dernière version, nouveautés ; sous Windows, **Télécharger et installer** (fichier vérifié avant d'être lancé).
- Pastille « Mise à jour » en haut de la fenêtre quand une nouvelle version est trouvée au démarrage.

## 0.9.29 — Lecteur par défaut, progression visible, lecteur plus parlant, Studio en couleurs (à valider)

- L'application peut devenir le **lecteur par défaut** des fichiers audio : un double-clic sur un fichier l'écoute ici (Réglages › Lecteur par défaut).
- Les **tâches** (indexation, analyse, écriture des tags…) affichent leur progression **au milieu de l'écran**, avec le temps restant ; « Réduire » la range en haut.
- **Lecteur** : titre et artistes qui défilent s'ils sont longs ; **BPM et tonalité** toujours visibles.
- **Studio** : formes d'onde **en couleurs** (rouge : graves, vert : médiums, bleu : aigus) pour lire le son d'un coup d'œil et caler plus facilement.

## 0.9.28 — Studio, Lecture continue et Sets (à valider)

- Studio : boutons **Ralentir** / **Accélérer** à maintenir pendant la lecture pour recaler à l'oreille (Maj : plus fort), BPM réglable à la main (−0,1 / +0,1, saisie, retour à l'origine).
- Studio : BPM et tonalité analysés automatiquement au chargement d'un morceau qui n'en a pas.
- Lecture continue : toute la bibliothèque en bas de l'écran, ligne surlignée au survol ; « Lire ensuite », « Ajouter à la fin » ou double-clic.
- Lecture continue : choix de la transition (fondu de volume, filtre, écho sur le dernier temps, coupure nette).
- Lecture continue : BPM calés pendant la transition, puis retour en douceur au tempo d'origine.
- Lecture continue : idées pour la suite du dernier morceau de la file.
- Sets et Set list regroupés dans un seul écran **Sets** à deux onglets.

## 0.9.27 — Studio repensé (à valider)

- Écran plus lisible : platine A bleue, B orange, table de mixage au centre ; commandes regroupées ; boutons rotatifs sur deux colonnes.
- Formes d'onde fluides ; un clic sur la forme d'onde déplace la lecture à cet endroit.
- Les 4 étapes d'une transition (charger, préparer, enregistrer / rejouer, sauvegarder) numérotées, l'étape en cours mise en avant.
- Bibliothèque intégrée en bas : chercher, puis glisser sur une platine ou double-cliquer.

## 0.9.26 — Aide intégrée et visite guidée (lot F, à valider)

- Visite guidée à la première ouverture de chaque écran (Suivant, Précédent, Passer, clavier), relançable depuis le menu « … ».
- Bulles « ? » sur les réglages avancés, avec « En savoir plus ».
- Astuce au démarrage (plus de 50 astuces, avec vos vrais raccourcis).
- Notice : recherche qui pardonne les fautes, boutons « Essayer », liste complète des raccourcis.
- Panneau Nouveautés après chaque mise à jour.
- Studio : gain, égaliseur, filtre et volume général en boutons rotatifs comme dans Remaster (valeurs en dB, double-clic = neutre, molette, Maj = réglage fin) ; curseurs au même style.
- Générateur de set list plus rapide (10 h sur 50 000 morceaux en moins de 3 s).

## 0.9.25 — Studio, banc d'essai de transitions (lot E, à valider)

- Nouvel écran « Studio » : deux platines (formes d'onde générale et zoomée alignées, grille et mesures, BPM, tonalité et compatibilité), SYNC, tempo ±8 / 16 / 50 % avec verrouillage de tonalité, cue, sauts, boucles, grille à caler (premier temps, ±10 ms, tap tempo).
- Table de mixage : gain, égaliseur 3 bandes avec coupure, filtre, faders, crossfader (doux ou sec), volume général avec limiteur, vumètres, pré-écoute au casque.
- Préparer la transition (points suggérés d'après les repères Rekordbox), Rejouer, Enregistrer les gestes, sauvegarder (note, commentaire), export WAV identique d'un rendu à l'autre ; « Tester cette transition » depuis la set list.

## 0.9.24 — Générateur de set list (lot D2, à valider)

- Nouvel écran « Set list » : de 15 min à 10 h, genres (avec répartition), années, langues, note, playlists sources, artistes et titres favoris (« doit être joué » / « à privilégier »), bannissements, rythme (progressive, dynamique, stable, courbe dessinée), remixes, versions, BPM, harmonie Camelot, diversité, graine, poids avancés.
- Résultat expliqué : heure de passage, transitions, raisons des choix, graphique BPM / énergie sur la courbe visée, alertes.
- Ajustements : verrouiller et régénérer autour, 5 alternatives, réordonner, retirer, ajouter ; versions enregistrées et comparées ; lecture continue, export, impression / PDF.

## 0.9.23 — Import de playlists externes (lot D1, à valider)

- « … › Importer une playlist… » (ou coller le lien dans la recherche) : Deezer, YouTube (clé API Google gratuite), Spotify (playlists dont vous êtes propriétaire ou collaborateur), Apple Music (solution de repli expliquée) ; liste collée ; fichiers CSV, TXT, M3U.
- Statut de chaque morceau (présent, autre version, à confirmer, manquant), correction à la main, ajout des manquants à la liste de téléchargement, création d'une playlist avec les présents, rapport CSV, différences au réimport.

## 0.9.22 — Lecture continue (lot C2, à valider)

- Nouvel écran « Lecture continue » : une file lue sans interruption avec fondu (0 à 12 s), silences ignorés, volumes harmonisés, limiteur ; morceau en cours en grand, suivant, file réordonnable, heure de fin prévue, plein écran.
- Protections : double-clic ailleurs → « Lire ensuite / Ajouter à la fin » ; le lecteur et les extraits passent au casque ou sont bloqués ; Passer en fondu, Arrêter en fondu de 3 s avec confirmation ; Espace désactivé ; confirmation pour quitter ; pas de mise en veille ; bascule si la carte son disparaît.
- Fichier illisible ou manquant : sauté et signalé. Morceaux joués inscrits dans l'historique.
- Import du XML Rekordbox : grilles de temps et repères gardés (utilisés par la lecture continue et le Studio).
- Réglages › Lecture continue, avec sortie principale et sortie casque.

## 0.9.21 — Vue partagée (lot C1, à valider)

- Bouton « Vue partagée » (Ctrl+Alt+S) : un second panneau avec sa source (bibliothèque, Inbox, liste de téléchargement, playlist, set, filtre, dossier), sa recherche, ses filtres, son tri et ses colonnes.
- Panneau actif entouré ; le détail suit sa sélection ; séparateur réglable (double-clic : 50/50) ; empilement automatique sous 1 280 pixels ; échanger, afficher dans l'autre panneau ; disposition gardée.
- Glisser-déposer entre panneaux : ajout à l'endroit visé dans une playlist ou un set, réordonner, déplacer vers un dossier (confirmation, Ctrl+Z).

## 0.9.20 — Recherche universelle et langage courant (lots B1 et B2, à valider)

- La case de recherche ouvre un panneau en trois sections : bibliothèque, liste de téléchargement, en ligne (Deezer et iTunes) ; badges « Déjà dans ta bibliothèque », « Autre version possédée », « À confirmer », « Manquant » ; extrait 30 s, ajout à la liste de téléchargement (Ctrl+D), liens magasins ; hors connexion sans erreur.
- Nouvelle brique d'appariement (ISRC, artiste / titre / version, durée), réutilisée par l'import de playlists.
- Phrases comprises : « house francophone 2010-2015 », « techno sans hard 130-135 bpm »… → « Rechercher avec filtres » (Entrée), en français et en anglais, hors connexion.

## 0.9.19 — Filtres rapides (lot A4, à valider)

- Nouvelle ligne de filtres : année (décennies, plage), genre (arbre, sous-genres compris ou non), langue, note, BPM, tonalité (roue Camelot, compatibles), énergie, durée, format et qualité, date d'ajout, lecture, divers.
- Compteurs en direct, exclusion d'une valeur (« sauf »), Tout effacer, Enregistrer en filtre intelligent qui se met à jour seul.
- Nouveau champ Langues (détail, et « … › Langues… » en lot), jamais deviné ; partagé entre vos ordinateurs.
- Tri par année, genre, langue, BPM ou aléatoire.

## 0.9.18 — Arbre des genres (lot A3, à valider)

- Réglages › Genres devient un arbre (famille, genre, sous-genre) : glisser-déposer, nombre de morceaux sous-genres compris, fusion annulable, export / import.
- Propositions de rattachement à valider (d'après le nom ou une taxonomie de départ modifiable), refus mémorisés, badge sur « Réglages ».
- L'arbre et les refus sont partagés entre vos ordinateurs.

## 0.9.17 — Recherche tolérante aux fautes et noms latins (lot A2, à valider)

- La recherche pardonne les accents, la ponctuation, les fautes de frappe et les sons proches (« beyonse » → Beyoncé, « jay z » → JAY-Z, « rufus du sol » → RÜFÜS DU SOL) ; « & / and / et » et « feat. / ft. / featuring » sont équivalents.
- Résultats classés : exact, puis début de mot, puis approché ; titre et artiste d'abord.
- « Vouliez-vous dire … ? » quand rien ne répond exactement.
- Noms latins pour les morceaux en cyrillique, grec, arabe, hébreu, coréen, japonais, chinois (« kino » trouve Кино, hors connexion) : ligne grise dans le détail, colonne « Nom latin », action « Générer les noms latins » (MusicBrainz), saisie à la main verrouillée, partage entre ordinateurs.

## 0.9.16 — Raccourcis clavier configurables (lot A1, à valider)

- Réglages › Raccourcis clavier : toutes les actions, rangées par outil, avec leur portée ; modifier, deux raccourcis par action, conflits signalés, combinaisons du système refusées, rétablir, exporter / importer.
- Aide-mémoire Ctrl+/ (Cmd+/) ; raccourcis affichés dans la palette et le menu « … » ; touches multimédia ; option « Raccourcis système ».
- Raccourcis partagés entre vos ordinateurs.
- Correction : le choix « Mes logiciels DJ » est maintenant gardé après redémarrage.

## 0.9.15 — Logo définitif (à valider)

- Logo définitif partout : icône de l'application et de l'installateur, barre latérale, écran d'accueil, Notice, README.

## 0.9.14 — Dossiers cloud et bibliothèque partagée (à valider)

- Dossiers › Ajouter un dossier cloud… : musique dans Google Drive, OneDrive, Dropbox, iCloud Drive ou un NAS, parcourue sans téléchargement, écoutée en continu.
- Bibliothèque partagée entre ordinateurs : informations des morceaux, étiquettes, playlists et sets, réglages d'enchaînement, analyses et paroles, échangés automatiquement.

## 0.9.13 — Icône définitive (à valider)

- Nouvelle icône de l'application et de l'installateur (marque géométrique) ; même marque dans la barre latérale. Le logo au casque reste sur l'écran d'accueil, la Notice et le README.

## 0.9.12 — Nouveau logo (à valider)

- Nouveau logo : icône de l'application et de l'installateur, barre latérale, écran d'accueil, Notice.

## 0.9.11 — Enchaînements d'un set et exports DJ (à valider)

- Sets : panneau « Régler les enchaînements » : calage automatique ou manuel (mesures, décalage fin), longueur, BPM du mélange et après, écoute immédiate, réglages gardés avec le set, navigation d'un enchaînement à l'autre.
- Exports : Réglages › Mes logiciels DJ (Rekordbox, Serato DJ, Traktor, VirtualDJ, Engine DJ) ; boutons d'export dans les sets et « … › Exporter vers… » pour la sélection.

## 0.9.10 — Analyse unique, paroles en ligne, genres (à valider)

- « Analyser… » : une seule fenêtre pour toutes les analyses (BPM et tonalité, structure, qualité, volume, paroles, voix), au choix.
- Paroles : cherchées sur internet (LRCLIB) au lieu de la transcription par IA ; visibles dans le détail (ligne Paroles) et ajoutées au commentaire ; message quand rien n'est trouvé.
- Réglages › Genres : liste des genres ; la saisie utilise la liste et refuse les doublons.
- Note WAV du détail réduite à une ligne (détails au clic sur ⓘ).

## 0.9.9 — Séparation par passages, arrangeur plus visuel (à valider)

- DJ edit : les pistes séparées ne sont calculées que sur les passages utilisés (quelques dizaines de secondes au lieu de plusieurs minutes), avec un bandeau d'avancement et un message de fin bien visibles.
- DJ edit : nouveau son « Instruments » (sans batterie ni voix) ; « Instrumental + batterie » pour tout sauf la voix.
- Arrangeur : forme d'onde dans chaque extrait, zoom Ctrl + molette centré sur le repère, fondus réglables à la souris.

## 0.9.8 — Paroles et DJ edit plus simple (à valider)

- Détecter les voix : option « langue et paroles » ; les paroles sont retranscrites sur l'ordinateur (modèle libre Whisper) et ajoutées au commentaire du fichier (annulable) ; langue et paroles visibles dans le détail.
- DJ edit : présentation par étapes et groupes nommés, barre de défilement sous la forme d'onde, aimantation Mesure / Temps / Libre dans l'arrangeur, arrangement vide avec modèles rapides (morceau entier, intro répétée, outro répétée), annuler / rétablir (Ctrl+Z / Ctrl+Y), recul / avance du repère (boutons, ← →, Maj, Début / Fin).

## 0.9.7 — Raccourcir les extraits de l'arrangeur (à valider)

- DJ edit : raccourcir (ou rallonger) un extrait en tirant son bord gauche ou droit ; longueur en mesures dans ses réglages.
- DJ edit : la répétition passe sur la poignée ↻ en haut à droite de l'extrait ; une piste vide peut être retirée.

## 0.9.6 — Précision du DJ edit (à valider)

- DJ edit : grille plus visible (phrases de 4 mesures, mesures, temps), sur la forme d'onde et dans l'arrangeur.
- DJ edit : BPM modifiable pour l'edit seulement (saisie, ±0,1, ÷2 / ×2, tap) ; l'original n'est pas modifié, le nouveau fichier reçoit ce BPM.
- DJ edit : forme d'onde en 3 couleurs (graves, médiums, aigus).
- Un clic à côté d'une fenêtre ouverte ne la ferme plus.

## 0.9.5 — Notice, arrangeur du DJ edit, Remaster moderne (à valider)

- Nouvel écran **Notice** : le guide complet dans l'application, avec recherche.
- WAV et Rekordbox : explication de la pochette non lue et bouton « Convertir en AIFF… ».
- Analyse : la tonalité est aussi écrite quand elle manque ; bilan des valeurs ajoutées et introuvables.
- Remaster : égaliseur à 6 points directement sur le spectre, boutons rotatifs à la place des curseurs.
- DJ edit : arrangeur à pistes (extraits en son complet, batterie, instrumental ou voix ; déplacer, répéter, superposer, volume, fondus).

## 0.9.4 — Repères du DJ edit, batterie en cache, BPM (à valider)

- DJ edit : repères « Reprise de la musique » et « Début de l'outro » ; longueur des passages en mesures (d'après le tempo), fin ajustable.
- Batterie séparée une fois pour tout le morceau, en tâche de fond : écoutes instantanées ; effacée à la fermeture.
- BPM écrit automatiquement après l'analyse quand il manque ; nouvel outil BPM (taper en rythme sur un gros bouton) avec enregistrement sur le morceau en lecture.

## 0.9.3 — Enchaînement corrigé, DJ edit plus clair (à valider)

- Essai d'enchaînement : message clair quand les tempos sont trop éloignés (au lieu de « Ce réglage n'a pas pu être enregistré ») ; écart accepté porté à ±16 %.
- DJ edit en trois étapes : onglets des passages, poignées pour ajuster début et fin, boutons explicites, boucle sans fin avec repère de lecture (Espace), reprise automatique quand on ajuste.
- Fenêtre ouverte : Espace et les flèches n'agissent plus sur le morceau en arrière-plan.

## 0.9.2 — DJ edit précis (à valider)

- Sélection des passages par mesure ou libre (au millième), zoom jusqu'à ×128, numéros de mesure, réglage fin début / fin.
- Batterie prise sur un autre passage, ajoutée par-dessus la boucle (volume réglable) ou seule ; répétitions de ×1 à ×16 ; écoute de chaque ajout tel qu'il sera inséré.
- Les fichiers créés (DJ edit, séparation) sont sélectionnés et montrés dans la bibliothèque.

## 0.9.1 — Clic droit et DJ edit à zones choisies (à valider)

- Clic droit sur les morceaux : les actions du quotidien (playlist, Explorateur, copie USB, similaires, Remaster, DJ edit, séparation, quarantaine…).
- DJ edit : passage à répéter choisi sur la forme d'onde (calé sur les mesures), écoute en boucle de la zone, écoute du résultat avant création, option « batterie seule » grâce aux pistes séparées.

## 0.9.0 — Phase 8 : préparation avancée, édition et séparation (à valider)

- Structure des morceaux : grille, sections (intro, montée, drop, break, outro), repères, silences ; affichés dans le détail et sur la forme d'onde ; export des repères vers Rekordbox (option).
- Morceaux similaires ; générateur de set (durée, courbe d'énergie, tempo) ; essai d'un enchaînement calé dans le lecteur.
- DJ edit : intro / outro allongées sans clic, nouveau WAV.
- Séparation voix / instrumental / 4 pistes (Demucs, sur l'ordinateur ; modèle téléchargé avec accord) ; détection des voix (étiquettes).
- Contrôle d'une clé USB avant une soirée ; conversion sans perte FLAC / ALAC / AIFF / WAV vers AIFF ou WAV (16 / 24 bits).
- Dossier de téléchargements surveillé (vers l'Inbox, copie vérifiée) ; étiquettes personnelles dans le commentaire Rekordbox (option) ; compteur « long silence » dans Santé de la bibliothèque ; « Couper les silences » dans Remaster.

## 0.8.2 — Remaster : réglages en pleine largeur et comparaison en direct (à valider)

- Chaque réglage du Remaster sur sa ligne, en pleine largeur (curseurs longs et précis, saisie chiffrée gardée) ; fréquences de l'égaliseur au curseur.
- Comparaison original / résultat recalculée en direct : spectre détaillé (48 bandes), vue des écarts, vue stéréo par fréquence, valeurs au survol, tableau volume / crête / dynamique / largeur stéréo / zones ; graphique gardé visible en haut pendant les réglages.
- Protection du son : sur un morceau déjà très fort, le volume cible n'est plus atteint à n'importe quel prix (le limiteur n'écrase plus le son) ; le volume réellement obtenu est affiché.

## 0.8.1 — Perfectionnements (à valider, avec les phases 6 et 7)

- Remaster : curseurs plus précis avec case chiffrée modifiable, fréquence de chaque bande réglable ; **préréglages personnels** (enregistrer, appliquer, supprimer, en lot) ; **coupe du début / de la fin** au dixième de seconde ; **fondus** d'entrée et de sortie.
- Bibliothèque : la colonne **Pochette** montre l'image de la pochette.
- Contrôle qualité d'un morceau : le résultat s'affiche dès la fin de l'analyse.
- Recherche en ligne d'un morceau : la liste des résultats ne remonte plus en haut toute seule, et les cases cochées ne sont plus remises à zéro.
- Lecteur : **aléatoire**, **répétition** (toute la liste ou un morceau en boucle), **lecture à la suite** activable.

## 0.8.0 — Phase 7 : Remaster (à valider, avec la phase 6)

- Écran Remaster : égaliseur 5 bandes, coupe des infra-graves, largeur stéréo et graves en mono, compresseur, volume cible en LUFS, limiteur (jamais de saturation).
- Mode automatique et préréglages (Automatique, Club fort, Chaud, Brillant, Punch, Doux), calés sur la bibliothèque.
- Écoute en direct dans le lecteur, comparaison avant / après au même volume, spectre avant / après.
- Export dans un nouveau fichier WAV 24 bits (l'original n'est jamais modifié), tags et pochette recopiés, annulable ; traitement en lot.

## 0.7.0 — Phase 6 : outils du DJ (à valider)

- Écran Sets : ordre d'un set, compatibilité de tonalité (Camelot) et de BPM de chaque enchaînement, suggestions du morceau suivant, export M3U8, Rekordbox et clé USB.
- Étiquettes personnelles (mariage, cocktail, dancefloor…) : filtre, règle de filtre intelligent, colonne.
- Historique de jeu importé de Rekordbox : passages, dernier passage, « jamais joué ».
- Sauvegarde vérifiée et incrémentale de la bibliothèque ; copie vérifiée vers une clé USB avec M3U8.
- Volume perçu (LUFS) mesuré ; compteurs « très fort » / « faible ».
- Analyse BPM, tonalité et énergie pour les morceaux qui n'en ont pas (aperçu avant écriture).
- Écran Statistiques.
- Réparation des dates ID3 abîmées (annulable) ; vignettes des pochettes ; glisser des morceaux sur Playlists et Sets.

## 0.6.2 — Correction pour le Mac (à valider)

- Sur Mac, les chemins du disque interne s’écrivaient « /System/Volumes/Data/Users/… » au lieu de « /Users/… » (problème pour Rekordbox et à l’affichage). Aucun changement pour Windows.

## 0.6.1 — Correction de la compilation (à valider)

- Même contenu que la 0.6.0. Un test de la quarantaine comparait les chemins comme du texte et échouait sur les machines de compilation de GitHub (lien /var sous macOS, nom court sous Windows). L'application n'était pas en cause.

## 0.6.0 — Phase 5 : veille musicale (à valider, avec les phases 3 et 4)

- Écran Sorties : classements par pays (Apple Music) et par genre (Deezer), nouvelles sorties d'un label ou d'un pays (MusicBrainz). Sources désactivées par défaut.
- Liste d'envies : ajout depuis les classements et les sorties, « trouvé » automatique quand le morceau arrive dans la bibliothèque, liens de recherche vers Beatport, Bandcamp, Juno et Traxsource, export CSV.
- Compte Spotify lié (optionnel) : ajout des titres de la liste d'envies à une playlist Spotify, avec aperçu des correspondances.
- Écoute d'extraits de 30 secondes dans le lecteur du bas, en cliquant sur la pochette ; recherche automatique sur Deezer puis Apple Music (ou l'inverse).
- Liste des grands labels, labels favoris et « Tous mes favoris » ; ajout de labels dans les réglages.
- L'écran « Veille » s'appelle maintenant « Sorties ».
- Réglage du site d'ouverture des titres : source, Apple Music, Deezer, Spotify, YouTube, YouTube Music, SoundCloud ou Beatport.

## 0.5.0 — Phase 4 : Rekordbox et finitions (à valider, avec la phase 3)

- Rekordbox, uniquement par le fichier XML officiel : import de la collection, badge « RB » sur les morceaux retrouvés, rappel si l'import a plus de 7 jours.
- Mode protégé (activé par défaut) : pas de renommage automatique d'un morceau présent dans Rekordbox ; alerte avant tout renommage, déplacement, mise en quarantaine ou conversion manuel.
- Liste « À recharger dans Rekordbox » (tags modifiés) et export M3U8 pour « Reload Tag ».
- Journal des chemins (ancien ; nouveau) exportable en CSV.
- Export XML vers Rekordbox : notes, tags, version, tonalité, label, remixeur et playlists.
- Playlists et filtres intelligents (règles sur genre, note, BPM, année, format, présence dans Rekordbox…), export M3U.
- Conversion WAV vers AIFF à la demande : son identique vérifié échantillon par échantillon, tags et pochette recopiés, WAV d'origine en quarantaine, annulation en une fois.
- Vérification des mises à jour au démarrage (désactivable) avec lien de téléchargement.
- Guide utilisateur complet, avec captures d'écran.
- Réglage « Titre écrit dans les fichiers » : titre seul, titre et version, artiste principal et titre, ou artiste principal, titre et version (pour les platines qui n'affichent que le titre), avec « Appliquer aux fichiers existants… » annulable.
- Correction : des MP3 lisibles partout étaient marqués « illisible » (tag APE de fin de fichier abîmé, ou octets vides entre les tags et le son). Ils sont maintenant lus normalement, et leurs tags peuvent être modifiés sans toucher à la fin du fichier ni au son. Les fichiers illisibles sont relus à chaque indexation.
- Correction : des MP3 avec un gros tag (grandes pochettes) étaient « illisibles » et muets, ou décodés de travers. Le tag est maintenant sauté avant la lecture du son. Les empreintes des MP3 sont recalculées au premier démarrage ; le contrôle qualité des MP3 est à relancer.
- Correction : modifier le titre d'un morceau dont le titre commence par l'artiste (« Artiste - Titre ») échouait avec « la vérification après écriture a échoué ». L'artiste n'est plus ajouté deux fois par « Appliquer aux fichiers existants ». Tous les fichiers sont relus une fois au premier démarrage.
- Bibliothèque : menu « Trier par » (dont « Note : ★★★★★ d'abord ») ; la colonne Note trie les mieux notés en premier.

## 0.4.0 — Phase 3 : doublons et qualité (à valider)

- Doublons : copies exactes (même son) et même morceau dans un autre format ou une autre qualité (empreintes comparées sur l'ordinateur, durées à 2 s près). Deux versions différentes ne sont jamais regroupées.
- Écran Doublons : fichiers côte à côte (format, qualité, durée, taille, emplacement, tags, pochette, écoute), badge « À garder », meilleure version proposée (WAV > AIFF > FLAC, puis débit ; un fichier suspect passe derrière un vrai MP3 320), « Ce ne sont pas des doublons » mémorisé, report de la note, des tags et de la pochette vers le fichier gardé, traitement en lot après aperçu, une seule annulation pour tout.
- Quarantaine : fichiers déplacés (jamais copiés ni effacés) dans « _Quarantaine » sur le même disque, restauration en un clic, « Vider la quarantaine » vers la corbeille du système après confirmation (nombre et taille). Aussi disponible depuis le menu « … » pour la sélection.
- Contrôle qualité : faux sans perte et fichiers gonflés (analyse spectrale, spectrogramme consultable), fichiers abîmés ou tronqués, débit faible (seuil réglable).
- Santé de la bibliothèque : 17 compteurs cliquables (pochettes, année, genre, note, à valider, non identifiés, doublons, qualité, noms, chemins, caractères interdits, WAV désynchronisés, fichiers manquants ou illisibles) et boutons « Corriger » avec aperçu ; fichiers manquants retrouvés dans un dossier.

## 0.3.0 — Phase 2 : recherche en ligne et Inbox (validée sous Windows le 27 novembre 2026)

- Empreintes audio calculées sur l'ordinateur ; AcoustID, MusicBrainz et Cover Art Archive (Deezer et iTunes disponibles mais désactivés par défaut, voir docs/SOURCES.md).
- Score de confiance détaillé ; application automatique prudente (champs vides seulement, jamais sans empreinte, jamais entre deux versions différentes) ; file « À valider » avec comparaison champ par champ, choix du candidat et de la pochette, raccourcis clavier, acceptation d'un album entier ; liste « Non identifiés » ; taux d'identification affiché.
- Recherche manuelle depuis le panneau de détail.
- Pochettes : grille de choix, recadrage, rotation, comparaison avant/après.
- Recherches mises en file hors connexion, reprises au retour du réseau ; limites de débit strictes et journal des appels ; cache de 30 jours.
- Inbox : nouveaux fichiers du dossier d'arrivée traités automatiquement, puis « Ranger… ».
- Palette de commandes (Ctrl+K), recherche en ligne de la sélection (Ctrl+L).
- Clés AcoustID dans le trousseau du système.

## 0.2.0 — Phase 1 : bibliothèque et édition hors connexion (validée sous Windows le 26 novembre 2026)

- Dossiers de bibliothèque, disques externes reconnus même si la lettre ou le point de montage change, morceaux grisés quand le disque est débranché.
- Indexation en tâche de fond (WAV, MP3, FLAC, AIFF, M4A, OGG, Opus), incrémentale, avec progression et annulation ; surveillance des changements faits hors de l'application ; fichiers illisibles et manquants signalés.
- Tableau virtualisé (100 000 morceaux à 60 images/s) : recherche instantanée, tri multi-colonnes, filtres rapides, colonnes réglables.
- Panneau de détail modifiable pour un ou plusieurs morceaux : titre, version, artistes (ordre, artiste principal), album, année, genre, BPM, tonalité, note, pochette ; champs verrouillés.
- Écriture sûre des tags (copie, relecture de contrôle, remplacement atomique) ; WAV RIFF INFO + ID3 identiques ; données Serato, Rekordbox et Beatport conservées ; son jamais modifié.
- Historique persistant : Ctrl+Z / Ctrl+Maj+Z, même après redémarrage.
- Pochettes depuis un fichier, le presse-papiers ou un glisser-déposer.
- Renommage par modèle avec aperçu, conflits, noms sûrs pour Windows, macOS et clés USB ; nettoyage des tags ; tags depuis le nom de fichier ; échanger artiste et titre ; copier/coller les tags.
- Lecteur avec forme d'onde cliquable et raccourcis clavier.
- Gestion des dossiers : arborescence, création, renommage, déplacement de morceaux par glisser-déposer, affichage dans l'Explorateur / le Finder.
- Premier lancement en 3 écrans ; sauvegarde quotidienne de la base, export et import.

## 0.1.0 — Phase 0 : fondations (validée le 26 novembre 2026)

- Fenêtre principale avec ses cinq zones : barre latérale repliable, barre du haut, centre, panneau de détail (Ctrl+I), lecteur.
- Thèmes clair et sombre, option « Suivre le système », changement immédiat.
- Français et anglais, changement immédiat sans redémarrage.
- Réglages enregistrés dans une base SQLite locale, avec migrations et copie de sécurité avant migration.
- Journal d'erreurs local avec rotation, bouton « Copier le rapport de diagnostic ».
- Taille et position de la fenêtre mémorisées.
- Compilation automatique Windows et macOS, installateurs `.exe`, `.msi` et `.dmg` universel.
- Vérification automatique des licences de toutes les dépendances.
- Aucun fichier audio n'est lu ni modifié dans cette version.
