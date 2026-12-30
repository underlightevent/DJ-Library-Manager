# Guide utilisateur

Ce guide explique chaque fonction pas à pas. Les captures montrent l'application avec des morceaux de démonstration.

**Sommaire :** [Installer](#installer-lapplication) · [Premier lancement](#premier-lancement) · [La fenêtre](#la-fenêtre) · [Ajouter votre musique](#ajouter-votre-musique) · [Le tableau](#le-tableau) · [Modifier les informations](#modifier-les-informations) · [Annuler](#annuler) · [Renommer](#renommer-les-fichiers) · [Nettoyer](#nettoyer-les-tags) · [Écouter](#écouter) · [Dossiers](#dossiers) · [Recherche en ligne](#recherche-en-ligne) · [Inbox](#inbox-dossier-darrivée) · [Doublons](#doublons) · [Quarantaine](#quarantaine) · [Santé de la bibliothèque](#santé-de-la-bibliothèque) · [Playlists et filtres](#playlists-et-filtres-intelligents) · [Rekordbox](#rekordbox) · [WAV et AIFF](#convertir-des-wav-en-aiff) · [Mises à jour](#mises-à-jour) · [Réglages](#réglages)

> **Avant tout essai :** travaillez sur une **copie** de quelques dizaines de morceaux, jamais sur votre vraie bibliothèque, tant que la phase n'est pas validée.

## Installer l'application

Voir le [README](../README.md) : téléchargement, installation et ouverture malgré l'alerte de sécurité.

## Premier lancement

![Premier lancement](images/premier-lancement.png)

Trois écrans :
1. **Langue et thème.**
2. **Vos dossiers** : choisissez le dossier de votre musique (branchez d'abord votre disque externe). Le dossier d'arrivée (Inbox) est facultatif.
3. **Recherche en ligne et Rekordbox** : explications et conseils.

Tout reste modifiable ensuite.

## La fenêtre

| Zone | Où | À quoi elle sert |
| --- | --- | --- |
| Barre latérale | à gauche | les écrans, et l'arborescence de vos dossiers sous « Dossiers ». Le bouton en haut la replie. |
| Barre du haut | en haut | rechercher (Ctrl+F), renommer (Ctrl+R), « Plus d'actions » (…), voir les tâches en cours, thème clair/sombre. |
| Centre | au milieu | le tableau de vos morceaux. |
| Panneau de détail | à droite | les informations du ou des morceaux sélectionnés, modifiables. **Ctrl+I** le masque ou l'affiche. |
| Lecteur | en bas | écouter, avec la forme d'onde cliquable. |

Sur Mac, **Cmd** remplace **Ctrl**.

![La fenêtre principale](images/bibliotheque.png)

Le thème sombre (bouton lune en haut à droite, ou Réglages › Apparence) :

![Thème sombre](images/theme-sombre.png)

## Ajouter votre musique

- Bibliothèque vide : bouton **Ajouter un dossier**. Ou glissez un dossier depuis l'Explorateur / le Finder sur la fenêtre.
- L'indexation se fait en tâche de fond : vous pouvez travailler pendant ce temps. Le bouton des tâches (en haut à droite) montre la progression et permet d'annuler.
- Ensuite, l'application calcule une « empreinte » de chaque fichier (elle sert aux doublons) ; c'est plus long et cela ne gêne rien.
- Les fichiers ajoutés, supprimés ou renommés en dehors de l'application sont repérés tout seuls.

## Disque externe

- Votre disque est reconnu même si sa lettre change (E: devient F:) ou si son point de montage change sur Mac.
- Disque débranché : un bandeau « Disque … déconnecté » s'affiche, les morceaux restent visibles en grisé et ne sont plus modifiables. Rebranchez-le : tout revient seul.
- Pour un disque utilisé sur Windows et sur Mac, le format **exFAT** est recommandé.

## Le tableau

- **Rechercher** : tapez dans la barre du haut (titre, artistes, album, genre, nom de fichier ; les accents sont ignorés).
- **Filtres rapides** au-dessus du tableau : format, sans pochette, fichiers à problème, note minimale. Un dossier choisi dans l'arborescence filtre aussi le tableau (puce « Dossier : … », cliquez dessus pour l'enlever).
- **Trier** : menu **Trier par** au-dessus du tableau (par exemple **Note : ★★★★★ d'abord**, puis par artiste et titre à note égale), ou cliquez sur un en-tête (une deuxième fois pour inverser ; la colonne **Note** met les mieux notés en premier dès le premier clic). Maj + clic ajoute une colonne de tri.
- **Colonnes** : clic droit sur les en-têtes pour en afficher ou masquer ; glissez un en-tête pour changer l'ordre ; tirez son bord droit pour la largeur. Tout est retenu.
- **Sélection** : clic, Ctrl + clic (ajouter), Maj + clic (plage), Ctrl+A (tout), flèches du clavier.
- Badges de la colonne État : hors ligne, manquant, illisible (le message exact s'affiche dans le panneau de détail ; un fichier illisible est relu à chaque indexation, donc au démarrage ou avec **Dossiers › Réindexer**), cadenas, **RB** (le morceau est dans Rekordbox ; **RB ↻** : ses tags ont changé, à recharger dans Rekordbox), WAV, tags désaccordés.

## Modifier les informations

Sélectionnez un ou plusieurs morceaux, puis modifiez dans le panneau de détail :
- Un clic à côté d'une fenêtre ouverte ne la ferme pas (pour ne rien perdre par erreur) : fermez-la avec **×**, **Annuler** ou **Échap**.
- Un champ se valide avec **Entrée** ou en le quittant ; **Échap** annule. **F2** place le curseur dans le titre.
- **Plusieurs morceaux** : un champ aux valeurs différentes affiche « Valeurs multiples » et n'est changé que si vous y touchez.
- **Artistes** : chaque artiste est une étiquette. L'étoile marque l'artiste principal (cliquez sur l'étoile d'un autre pour le mettre en premier). Glissez les étiquettes pour changer l'ordre. × pour retirer, champ « Ajouter un artiste… » puis Entrée.
- **Note** : cliquez sur les étoiles, ou tapez **0 à 5** au clavier quand le tableau a le focus.
- **Tonalité** : tapez-la comme vous voulez (Am, A minor, 8A…), elle est reconnue. Affichage et écriture en Camelot par défaut (Réglages).
- **Cadenas** : tout champ modifié à la main est verrouillé. Aucune automatisation (nettoyage, recherche en ligne de la phase 2) ne le modifiera. Cliquez sur le cadenas pour déverrouiller.
- **Pochette** : survolez la pochette du panneau → « Choisir une image… », « Coller » (ou **Ctrl+V**), « Retirer ». Vous pouvez aussi glisser une image depuis l'Explorateur sur la fenêtre. L'image est mise au carré si elle l'est presque, réduite à 1000 pixels et enregistrée en JPEG.
- **Plus d'actions** (…) : échanger artiste et titre, copier les tags d'un morceau puis les coller sur d'autres.

Chaque modification affiche une notification avec **Annuler**.

### Ce que l'application garantit à chaque écriture
Le son n'est jamais modifié. L'application écrit dans une copie, relit cette copie (tags et son), puis remplace l'original. Au moindre problème, l'original reste intact et un message explique pourquoi. Les données des autres logiciels (Serato, Rekordbox, Beatport, commentaires…) sont conservées.

### Fichiers WAV et Rekordbox

Dans le panneau de détail, un WAV montre une ligne courte « Fichier WAV : pochette non lue par Rekordbox » ; cliquez sur l'icône ⓘ pour l'explication et le bouton **Convertir en AIFF…**.

Pourquoi le message « Rekordbox lira titre, artiste… mais pas la pochette » sur un WAV ? C'est une limite de Rekordbox : il ne lit pas la pochette d'un fichier WAV, même si elle y est bien enregistrée (l'application et les autres logiciels la voient). Le bouton **Convertir en AIFF…** à côté du message règle le problème : en AIFF, le son reste identique au bit près et Rekordbox lit la pochette.
Les WAV reçoivent deux blocs de tags identiques (RIFF INFO, lu par Rekordbox, et ID3). Rekordbox n'affiche que titre, artiste, album, genre et commentaire d'un WAV, et **pas la pochette**.

## Annuler

- **Ctrl+Z** annule la dernière action, **Ctrl+Maj+Z** la rétablit. Cela marche aussi après avoir fermé et rouvert l'application.
- Une action sur plusieurs morceaux s'annule en une fois. Si une partie n'a pas pu être annulée (disque débranché, fichier ouvert ailleurs), un message le dit : **Réessayer** ne refait que ce qui reste.

## Renommer les fichiers

1. Sélectionnez les morceaux, puis **Renommer** (ou Ctrl+R).
2. Le modèle par défaut est `{artiste_principal} - {titre}[ ({version})]` : par exemple « Artiste A - Titre (Extended Mix).wav ». Cliquez sur une variable pour l'insérer. Ce qui est entre crochets disparaît si le champ est vide.
3. L'aperçu montre chaque nom avant/après. Les problèmes sont signalés : nom déjà pris, nom interdit par Windows, champ vide, chemin trop long pour Rekordbox sur Mac.
4. Choisissez quoi faire si deux fichiers visent le même nom, puis **Renommer N fichiers**. **Aucun fichier n'est jamais écrasé.**
5. « Enregistrer ce modèle sous un nom » pour le retrouver plus tard.

Le panneau de détail montre aussi le nom que donnerait le modèle (« Nom selon le modèle »).

> Un morceau déjà importé dans Rekordbox et renommé ici y apparaîtra comme manquant. Si vous avez importé votre collection Rekordbox (voir [Rekordbox](#rekordbox)), l'aperçu l'annonce en clair avant de renommer, et le journal des chemins vous aide à relocaliser les fichiers.

## Nettoyer les tags

**Plus d'actions › Nettoyer les tags…** : cochez les règles (mentions parasites, numéros de piste, « _ », « feat. » vers les artistes, version séparée du titre, casse des versions…) et ajoutez vos propres règles rechercher / remplacer. L'aperçu montre chaque changement avant d'appliquer. Les champs verrouillés ne sont jamais touchés.

## Tags depuis le nom de fichier

**Plus d'actions › Tags depuis le nom de fichier…** : pour les fichiers sans tags. Choisissez la forme des noms (`{artistes} - {titre}`, `{piste}. {artistes} - {titre}`…) ou écrivez la vôtre. Par défaut seuls les champs vides sont remplis.

## Écouter

- Double-clic ou **Entrée** sur un morceau pour le lancer. **Espace** : lecture / pause.
- Cliquez sur la **forme d'onde** pour aller à cet endroit. Flèches gauche/droite : reculer / avancer de 10 secondes. Maj + flèches : morceau précédent / suivant (dans l'ordre du tableau).
- La lecture continue même si vous modifiez le morceau en cours.
- À gauche du lecteur : le **titre** et les **artistes** (ils défilent doucement s'ils sont trop longs ; le survol arrête le défilement), puis le **BPM** et la **tonalité** du morceau en lecture, toujours visibles pour comparer avec un autre morceau.
- Trois boutons à droite de lecture / pause (allumés quand ils sont actifs) :
  - **Aléatoire** : le morceau suivant est tiré au hasard dans le tableau affiché (sans repasser deux fois le même) ; « précédent » revient au morceau joué avant.
  - **Répétition** : un clic = toute la liste (après le dernier, on repart du premier), deux clics = **ce morceau en boucle**, trois clics = désactivée.
  - **À la suite** : à la fin d'un morceau, le suivant démarre tout seul. Désactivé, la lecture s'arrête à la fin du morceau.

## Lecteur par défaut de l'ordinateur

L'application peut ouvrir les fichiers audio de l'ordinateur (.mp3, .wav, .flac, .aiff, .m4a, .ogg, .opus) :
- **Windows** : Réglages › **Lecteur par défaut** › **Choisir les applications par défaut…**, puis « Choisir les applications par défaut par type de fichier » et, pour chaque type, « Noise ». Windows ne laisse pas une application faire ce choix toute seule. Sans ce réglage, l'application est quand même proposée dans « Ouvrir avec » (clic droit sur un fichier).
- **Mac** : dans le Finder, clic droit sur un fichier › Lire les informations › Ouvrir avec : Noise, puis « Tout modifier… ».

**Icônes** : après l'installation, les fichiers audio pris en charge par l'application ont leur propre icône dans l'Explorateur, une couleur par format : **MP3** rouge, **WAV** vert, **FLAC** orange, **M4A** turquoise, **AIFF** violet, **OGG** rose, **OPUS** bleu. Elles s'affichent pour les formats dont l'application est le lecteur par défaut (avec l'installateur .exe ; l'installateur .msi garde l'icône de l'application).

Un double-clic sur un fichier l'écoute dans le lecteur du bas (si l'application est déjà ouverte, c'est elle qui le lit : pas de seconde fenêtre). Si le fichier est dans votre bibliothèque, il est lu comme d'habitude (et sélectionné) ; sinon il est lu directement, **sans être modifié ni ajouté** à la bibliothèque. Pendant la lecture continue, il passe au casque, comme le reste.

## Progression des tâches

Quand l'application travaille (indexation, analyse, écriture des tags, doublons, conversion…), la progression s'affiche **au milieu de l'écran** : nom de la tâche, fichier en cours, pourcentage, nombre traité et temps restant. Les tâches très courtes (moins d'une seconde) ne s'affichent pas. **Annuler** arrête la tâche ; **Réduire** range la carte dans une **pastille en bas à droite** (nom de la tâche et pourcentage) : un clic sur la pastille réaffiche la progression au milieu de l'écran. **Réafficher la progression**, dans la liste des tâches (en haut à droite), fait de même. Vous pouvez continuer à utiliser l'application pendant ce temps. Pour ne plus afficher cette carte : Réglages › Aide.

Pour les opérations sans carte de progression (export, remaster, conversion, recherche…), une **fine barre animée** en haut de la fenêtre et une étiquette **Travail en cours… N s** apparaissent si l'opération dure plus d'une seconde : les secondes qui défilent montrent que le logiciel travaille et n'a pas planté.

## Dossiers cloud et bibliothèque partagée

Pour travailler depuis plusieurs ordinateurs sans avoir la musique sur chacun :
1. Mettez la musique dans votre cloud (Google Drive, OneDrive, Dropbox, iCloud Drive) ou sur votre NAS, avec l'application officielle du service installée sur chaque ordinateur. Réglez le dossier en **« fichiers en ligne seulement »** (OneDrive : « Libérer de l'espace » ; Dropbox : « Rendre accessible en ligne uniquement » ; Google Drive pour ordinateur : « Diffuser les fichiers » ; NAS : lecteur réseau).
2. Dans **Dossiers › Ajouter un dossier cloud…**, choisissez ce dossier et le service (proposé automatiquement). Le dossier est parcouru **sans rien télécharger** ; les morceaux encore inconnus portent le badge **Cloud** (titre tiré du nom du fichier).
3. Sur chaque autre ordinateur, ajoutez le même dossier de la même façon. La **bibliothèque partagée** (encadré sous la liste des dossiers) échange automatiquement, chaque minute : informations des morceaux (les badges « Cloud » se remplissent sans téléchargement), étiquettes, playlists et sets, réglages d'enchaînement, analyses et paroles. **Synchroniser maintenant** force l'échange.
4. Les modifications de tags se font depuis n'importe quel ordinateur : elles sont écrites dans le fichier, que le service transmet aux autres. Évitez de modifier le même morceau au même moment sur deux ordinateurs (le service garderait deux copies).
5. L'écoute lit le morceau en continu depuis le cloud (il faut internet). Les analyses longues (structure, séparation, qualité) lisent le morceau entier.

Un petit dossier caché **.djlm** est créé dans le dossier de musique : il contient un fichier par ordinateur. Ne le supprimez pas ; aucun fichier audio n'est modifié par le partage.

## Dossiers

- Dans la barre latérale, sous « Dossiers » : l'arborescence de vos dossiers, avec le nombre de morceaux. Cliquez sur un dossier pour n'afficher que ses morceaux.
- Survolez un dossier : nouveau sous-dossier, renommer, afficher dans l'Explorateur / le Finder.
- **Déplacer des morceaux** : glissez-les depuis le tableau sur un dossier. Un aperçu s'affiche ; rien n'est écrasé. Tout s'annule.
![Écran Dossiers](images/dossiers.png)

- L'écran **Dossiers** (barre latérale) liste les dossiers suivis : ajouter, retirer (aucun fichier n'est touché), réindexer.
- **Ctrl+Maj+R** affiche le fichier sélectionné dans l'Explorateur ou le Finder.

## Recherche en ligne

### Préparer (une fois)
1. **Réglages › Recherche en ligne**.
2. Créez vos deux clés AcoustID gratuites (les étapes sont écrites à l'écran) et collez-les, puis « Enregistrer ». Elles vont dans le trousseau de votre ordinateur. Sans clé, l'application cherche seulement par artiste et titre, et n'applique alors **jamais** rien automatiquement.
3. Renseignez le **contact** demandé par MusicBrainz (adresse d'un site ou e-mail).
4. « Tester la connexion ».

### Lancer une recherche
- Sélectionnez des morceaux puis **Rechercher en ligne** (ou **Ctrl+L**). Le témoin en haut à droite montre combien de recherches attendent.
- Hors connexion, les recherches attendent et partent seules au retour du réseau ; une notification le confirme.
- Selon la certitude :
  - **90 et plus** : les champs vides sont remplis et la pochette manquante ajoutée, automatiquement (rien n'est remplacé, rien de verrouillé n'est touché). Tout s'annule avec Ctrl+Z.
  - **60 à 89** : le morceau part dans **À valider**.
  - **moins de 60** : **Non identifiés**.

### À valider

![À valider](images/a-valider.png)

- À gauche les morceaux, à droite les propositions numérotées (score, source, détail : « empreinte 0,96 · titre identique · durée +1 s »).
- Pour chaque champ : valeur actuelle, valeur proposée, case à cocher. Choisissez la pochette dans la grille (dimensions et source affichées). Une pochette pas carrée ouvre l'éditeur de recadrage. La pochette choisie est appliquée même si elle vient d'un autre résultat que celui choisi pour les textes ; si elle ne peut pas être téléchargée, un message le dit et rien n'est modifié.
- **Écouter** (à côté du nom du fichier) lance le morceau dans le lecteur du bas ; un second clic le met en pause.
- **Corriger à la main** : la colonne « Proposé » se modifie directement (titre, version, artistes séparés par des virgules, album, année, BPM). Le **genre** se choisit dans la liste de Réglages › Genres ; le plus proche du genre trouvé en ligne est déjà choisi (ce dernier reste affiché en petit). Une valeur corrigée est cochée d'office.
- **Quand un titre est-il appliqué automatiquement ?** Quand le score atteint le seuil des réglages (90 par défaut), ou quand le fichier porte déjà le même titre et le même artiste et que le résultat ne fait que remplir des champs vides. Une valeur existante différente part toujours dans À valider.
- Clavier : **Entrée** accepte, **Échap** rejette (retrouvable dans l'onglet **Rejetés**), **↑ ↓** changent de morceau, **1 à 9** choisissent une proposition.
- « Accepter tout l'album » accepte d'un coup tous les morceaux de la même sortie.
- En haut : le **taux d'identification** de tout ce qui a été recherché.

### Recherche manuelle
Dans le panneau de détail (un seul morceau sélectionné) : **Rechercher en ligne…**, tapez l'artiste et le titre, puis appliquez tout ou partie du résultat. Aussi disponible dans À valider pour les morceaux mal reconnus.

### Saisie manuelle (À valider)
Si la recherche s'est trompée ou n'a rien trouvé, choisissez **Saisie manuelle** (dernière ligne des propositions) : tapez vous-même titre, version, artistes, album, année, genre, BPM et tonalité (« Am » ou « 8A »), et prenez une pochette avec **Image de l'ordinateur…**. Cochez les champs à écrire, puis **Accepter**.

### Recadrer une pochette
Glissez le carré, tirez son coin pour l'agrandir, « Pivoter » si besoin, « Comparer avant / après », puis « Utiliser ce recadrage ».

## Inbox (dossier d'arrivée)

![Inbox](images/inbox.png)

- Choisissez votre dossier de téléchargements (Beatport, Bandcamp…) au premier lancement ou dans l'écran **Inbox**.
- Chaque nouveau fichier y est identifié, tagué, pourvu d'une pochette et renommé automatiquement **quand c'est sûr** ; sinon il passe par À valider.
- Quand les morceaux sont prêts : **Ranger…** puis cliquez sur le dossier de destination (le dernier utilisé est proposé).
- Un morceau traité dans l'Inbox avant son import dans Rekordbox n'y aura jamais de lien cassé.

## Doublons

![Écran Doublons](images/doublons.png)

L'application repère deux sortes de doublons :
- les **copies exactes** : le même son, même si les tags ou le nom diffèrent ;
- le **même morceau dans un autre format ou une autre qualité** (par exemple le WAV et le MP3 320) : le son est comparé sur votre ordinateur, sans internet, et les durées doivent être à 2 secondes près.

Deux **versions différentes** (Original Mix et Extended Mix, Radio Edit, remix) ne sont **jamais** regroupées.

1. Ouvrez **Doublons** dans la barre latérale, puis **Rechercher les doublons**. La recherche tourne en tâche de fond (elle peut être longue la première fois : chaque morceau concerné est écouté une fois).
2. Chaque groupe est une carte : les fichiers côte à côte, avec format, qualité, durée, taille, emplacement, tags et pochette. Le bouton ▶ permet d'écouter chaque fichier.
3. Le fichier conseillé porte le badge **À garder**. L'ordre : WAV, puis AIFF, puis FLAC (la plus haute résolution d'abord), puis les fichiers avec perte du plus haut débit au plus bas. Un fichier « suspect » (voir [Santé de la bibliothèque](#santé-de-la-bibliothèque)) passe derrière un vrai MP3 320. À égalité : les tags les plus complets, puis la pochette, puis la note. Cet ordre se change dans **Réglages › Doublons et qualité**.
4. **Garder celui-ci** pour choisir un autre fichier. Votre choix est retenu.
5. **Ce ne sont pas des doublons** : le groupe disparaît et ne sera plus proposé.
6. **Traiter…** (un groupe) ou **Traiter les N groupes…** (tous) : un aperçu montre ce qui sera reporté vers le fichier gardé (tags qui lui manquent, note la plus haute, pochette) et quels fichiers partiront en quarantaine. Confirmez.

Rien n'est effacé : les fichiers écartés vont en [quarantaine](#quarantaine). **Ctrl+Z** annule tout le traitement d'un coup (tags et fichiers).

## Quarantaine

![Écran Quarantaine](images/quarantaine.png)

- Les fichiers écartés (doublons, ou **… › Mettre en quarantaine** sur une sélection) sont **déplacés** dans un dossier `_Quarantaine`, en haut de votre dossier de musique, sur le même disque. Leur arborescence est gardée. Le déplacement est instantané et ne prend pas de place en plus.
- L'écran **Quarantaine** les liste avec leur emplacement d'origine et leur date d'entrée.
- **Restaurer** remet un fichier à sa place, identique. Cochez plusieurs fichiers pour les restaurer ensemble.
- **Vider la quarantaine…** envoie les fichiers dans la **corbeille** de Windows ou du Mac, après une confirmation qui indique leur nombre et leur taille. Vous pouvez encore les récupérer depuis la corbeille.
- Si un fichier est dans Rekordbox, une alerte s'affiche avant de le déplacer.
- **Fichiers introuvables** : un fichier supprimé ou déplacé en dehors de l'application (constaté lors de l'indexation) n'est plus montré dans la bibliothèque ni dans les playlists. Il apparaît ici, sous **Fichiers introuvables**, avec son dernier emplacement connu.
  - **Retrouver dans un dossier…** : choisissez le dossier où il a été déplacé ; l'application le reconnaît (nom et taille, ou le son lui-même) et le rattache après confirmation. Il revient dans la bibliothèque avec sa note, ses verrous et ses playlists.
  - **Retirer de la bibliothèque** (sélection, ou tout) : après confirmation, la fiche est effacée (note, verrous, présence dans les playlists et les sets). Aucun fichier n'est touché, puisqu'il est déjà introuvable. Si le fichier réapparaît plus tard dans un dossier de la bibliothèque, il est ajouté comme un nouveau morceau.
  - Le compteur « fichiers manquants » de la Santé de la bibliothèque les compte toujours.

## Santé de la bibliothèque

![Santé de la bibliothèque](images/sante.png)

Une liste de compteurs : sans pochette, pochette trop petite, sans année, sans genre, sans note, à valider, non identifiés, doublons, qualité suspecte, débit faible, noms non conformes au modèle, chemins trop longs, caractères interdits, WAV désynchronisés, fichiers manquants, illisibles, abîmés ou tronqués.

- **Cliquez sur un compteur** : la bibliothèque s'ouvre sur la liste de ces morceaux (puce en haut du tableau ; cliquez dessus pour l'enlever).
- **Corriger** apparaît quand une correction existe, toujours avec aperçu : recherche en ligne, renommage (fenêtre habituelle), resynchronisation des WAV (liste puis confirmation), ou **Retrouver dans un dossier…** pour les fichiers manquants (déplacés en dehors de l'application : choisissez le dossier où ils sont, l'application les reconnaît par leur nom et leur taille, ou par le son lui-même, puis vous confirmez).
- **Lancer le contrôle qualité** : chaque fichier est lu en entier pour trouver :
  - les **faux sans perte** : un WAV ou un FLAC fabriqué à partir d'un MP3 garde la coupure nette des aigus du MP3 (vers 16 kHz pour un 128 kbit/s, 19 à 20 kHz pour un 320). Il est marqué « suspect » ;
  - les **fichiers gonflés** : un MP3 annoncé à 320 kbit/s mais issu d'un 128 ;
  - les fichiers **abîmés ou tronqués**.

  Rien n'est modifié. Dans le panneau de détail, la ligne **Contrôle qualité** donne le verdict, et **Spectrogramme** affiche l'image du son : une limite horizontale nette, au-dessus de laquelle tout est noir, trahit un fichier issu d'un MP3.
- Le seuil du **débit faible** (320 kbit/s par défaut) se règle dans **Réglages › Doublons et qualité**.

## Playlists et filtres intelligents

![Playlists et filtres](images/playlists.png)

- **Nouvelle playlist** : donnez un nom. Pour la remplir, sélectionnez des morceaux dans la bibliothèque puis **… › Ajouter à une playlist…** (vous pouvez aussi y créer une playlist).
- **Nouvelle playlist intelligente** : tapez des règles, par exemple « Genre contient Techno » et « BPM au moins 124 » (« toutes les règles » ou « au moins une règle »). Les titres qui les respectent s'affichent aussitôt, avec leur nombre et la durée totale. Puis choisissez :
  - **Une playlist sur mesure avec ces titres** (par défaut) : réglez l'**ordre** (artiste, BPM croissant ou décroissant, meilleure note, derniers ajoutés, hasard), le **nombre de titres au plus**, la **durée au plus** (en minutes, par exemple 60 pour une heure) et **un seul titre par artiste**. **Créer la playlist** l'enregistre et l'ouvre : c'est une playlist normale, à réordonner, compléter ou exporter ; elle ne change plus d'elle-même.
  - **Un filtre qui se met à jour tout seul** : seules les règles sont gardées, la liste se remplit toute seule, aussi avec les titres ajoutés plus tard.
  Une règle dont la valeur n'est pas encore tapée est ignorée. Rien n'est modifié dans vos fichiers.
- Cliquez sur une playlist pour voir ses morceaux dans la bibliothèque. Dans une playlist, **… › Retirer de « … »** enlève les morceaux sélectionnés.
- Les icônes de chaque ligne : renommer ou modifier le filtre, **exporter en M3U** (lisible par la plupart des logiciels de DJ et lecteurs), supprimer (les morceaux et les fichiers ne sont jamais touchés).
- **… › Exporter la sélection en M3U…** crée une playlist M3U à partir de n'importe quelle sélection.

## Rekordbox

L'application ne lit et n'écrit **jamais** la base interne de Rekordbox : elle utilise seulement le fichier XML officiel. Tout se passe dans **Réglages › Rekordbox**.

![Réglages, section Rekordbox](images/reglages.png)

### Savoir quels morceaux sont dans Rekordbox
1. Dans Rekordbox : menu **Fichier › Exporter la collection au format xml** (*Export Collection in xml format*), enregistrez le fichier.
2. Dans l'application : **Réglages › Rekordbox › Importer le XML de Rekordbox…**, choisissez ce fichier.
3. Les morceaux retrouvés portent le badge **RB** dans le tableau. Le nombre de morceaux retrouvés s'affiche.
4. Si l'import a plus de 7 jours, l'application propose de le refaire (à l'ouverture et dans les réglages).

### Mode protégé (activé par défaut)
- Un morceau badgé n'est **jamais renommé ni déplacé automatiquement** (par exemple par l'Inbox).
- Avant un renommage, un déplacement ou une mise en quarantaine à la main, une alerte claire s'affiche : « Ce morceau est dans Rekordbox : il y apparaîtra comme manquant. »
- Ses tags restent modifiables.
- Chaque renommage ou déplacement est noté dans le **journal des chemins**. **Exporter le journal (CSV)…** le donne sous forme de tableau (ancien chemin ; nouveau chemin), ouvrable dans Excel, pour relocaliser les fichiers dans Rekordbox.

### Après une modification de tags : « À recharger »
Rekordbox ne voit une modification de tags faite ailleurs qu'après sa commande **Reload Tag**. La liste **À recharger dans Rekordbox** recense les morceaux badgés dont les tags ont changé (badge **RB ↻**).
1. **Exporter en M3U8…** et enregistrez le fichier.
2. Dans Rekordbox, importez cette playlist (glissez le fichier M3U8 dans la zone des playlists, ou menu Fichier › Importer › Importer une playlist).
3. Ouvrez-la, sélectionnez tous ses morceaux (Ctrl+A), clic droit › **Reload Tag**.
4. De retour dans l'application : **Vider la liste**.

### Export XML vers Rekordbox (notes et playlists)
1. **Exporter vers Rekordbox (XML)…** (dans Réglages › Rekordbox ou dans Playlists et filtres).
2. Choisissez les morceaux (toute la bibliothèque, la sélection, ou seulement ceux des playlists) et les playlists à inclure. Les filtres intelligents sont exportés avec leurs morceaux du moment.
3. Enregistrez le fichier XML. Il contient pour chaque morceau : emplacement, titre, artistes, album, genre, année, tonalité, remixeur, label, version et note.
4. **Sauvegardez d'abord votre bibliothèque Rekordbox** (Fichier › Bibliothèque › Sauvegarder la bibliothèque).
5. Dans Rekordbox : **Préférences › Avancé › Base de données › rekordbox xml**, choisissez le fichier exporté. Affichez la rubrique « rekordbox xml » dans le panneau de gauche (Préférences › Affichage › Disposition, case « rekordbox xml » ; dans les anciennes versions, elle est dans le panneau Bridge).
6. Dépliez **rekordbox xml › Playlists › Noise** : vos playlists y sont. Glissez-les dans vos playlists Rekordbox, ou clic droit › « Importer dans la collection ».

> À vérifier sur votre ordinateur (l'application n'a pas pu être testée avec Rekordbox) : pour un morceau **déjà présent** dans votre collection, Rekordbox peut demander s'il faut mettre à jour ses informations (dont la note) ou garder les siennes. Faites l'essai sur un ou deux morceaux après une sauvegarde.

## Convertir des WAV en AIFF

Rekordbox ne lit dans un WAV que 5 champs (titre, artiste, album, genre, commentaire) et **aucune pochette**. Un AIFF, lui, porte tous les tags et la pochette, et le son est le même.

1. Sélectionnez des WAV, puis **… › Convertir les WAV en AIFF…**.
2. L'aperçu liste les fichiers et prévient si un WAV est déjà dans Rekordbox : l'AIFF y sera un **nouveau** morceau (les repères, notes et playlists de Rekordbox ne suivent pas).
3. **Convertir**. Pour chaque fichier : l'AIFF est créé à côté du WAV, avec tous les tags et la pochette ; l'application vérifie que le son décodé est **identique échantillon par échantillon** ; sinon rien n'est gardé.
4. Les WAV d'origine partent en **quarantaine** : vérifiez les AIFF (écoutez-les, regardez-les dans Rekordbox), puis videz la quarantaine si tout va bien. **Ctrl+Z** annule la conversion (les AIFF partent en quarantaine, les WAV reviennent).

Rien n'est jamais converti automatiquement.

## Exports vers les logiciels DJ

Dans **Réglages › Mes logiciels DJ**, cochez ceux que vous utilisez. Ils sont proposés dans **Sets** et dans **… › Exporter vers…** (sélection de la bibliothèque). Rien n'est modifié dans les bases de ces logiciels ni dans vos fichiers audio ; un fichier d'export existant n'est remplacé que s'il vient de l'application et n'a pas changé (sinon un nouveau nom est pris).
- **Rekordbox** : fichier XML à importer (Préférences › Avancé › Base de données › rekordbox.xml).
- **Serato DJ** : une « crate » est écrite directement dans le dossier `_Serato_` du disque où sont les morceaux (Musique pour le disque système) ; elle apparaît au prochain lancement de Serato. Si Serato n'a jamais ouvert ce disque (pas de dossier `_Serato_`), un message le dit.
- **Traktor** : playlist NML ; dans Traktor, clic droit sur **Playlists › Importer une playlist**.
- **VirtualDJ** : playlist M3U écrite dans son dossier **Playlists** (Documents › VirtualDJ) ; si VirtualDJ n'est pas trouvé, vous choisissez où l'écrire.
- **Engine DJ** : playlist M3U8 à glisser dans Engine DJ (qui sait aussi lire les bibliothèques Rekordbox et Serato).
- **M3U8** : toujours proposé, lisible par tous les logiciels.

## Roue de Camelot
Dans la barre de gauche, **Roue de Camelot** montre les 24 tonalités : l'anneau extérieur pour les majeures (B), l'anneau intérieur pour les mineures (A). Chaque case donne le code Camelot (8A), la notation anglaise (Am) et la notation française (La m) ; survolez-la pour voir le nombre de titres.
- **Cliquez une tonalité** : les tonalités qui s'enchaînent bien avec elle sont entourées en vert (même tonalité, un cran au-dessus ou en dessous, relative majeure/mineure), les autres pâlissent. Cochez **Montrer aussi les enchaînements audacieux** pour voir en orange les montées d'énergie (+2, demi-ton, diagonale).
- La liste à droite explique chaque enchaînement ; cliquez une tonalité de la liste pour vous y placer.
- En dessous : **Titres en 8A** (la tonalité choisie) ou **Titres compatibles**, triés par BPM. ▶ pour écouter, **Ouvrir dans la bibliothèque** pour les voir dans le tableau avec tous les filtres.
- **Tonalité du morceau sélectionné** place la roue sur la tonalité du morceau choisi dans la bibliothèque.

## Sets

L'écran **Sets** prépare l'ordre d'une soirée. Il a deux onglets : **Mes sets** (construire un set à la main, ci-dessous) et **Générer une set list** (le générateur automatique, voir plus bas).
1. Sélectionnez des morceaux dans la bibliothèque (facultatif), puis dans **Sets** tapez un nom et **Créer** : les morceaux sélectionnés y sont ajoutés. Vous pouvez aussi glisser des morceaux du tableau sur **Sets** dans la barre latérale.
2. Pour chaque enchaînement, la colonne **Enchaînement** indique la compatibilité de tonalité (roue Camelot) : **=** même tonalité, **±1** voisine, **A↔B** relative, **+2** montée d'énergie (vert ou orange) ; **✕** risque de sonner faux (rouge). L'écart de BPM est en %.
3. Cliquez sur un morceau : les **suggestions** en dessous montrent ce qui s'enchaîne bien après lui (tonalité compatible, BPM proche, même genre en priorité). **Ajouter** le met à la fin du set.
4. Changez l'ordre en glissant la poignée ⋮⋮, ou avec les flèches.
5. **Exporter** : un bouton par logiciel choisi dans **Réglages › Mes logiciels DJ** (Rekordbox, Serato DJ, Traktor, VirtualDJ, Engine DJ), plus **M3U8** (lisible partout) et **Clé USB…**. Voir « Exports vers les logiciels DJ » plus bas.
6. **Régler les enchaînements** (ou le bouton ⇄ d'une ligne) ouvre, sous le set, le panneau de l'enchaînement « morceau précédent → ce morceau » :
   - **Écouter** : les dernières mesures du premier, puis le second entre en fondu, calé sur les temps, puis la suite du second. Chaque réglage est entendu tout de suite (l'écoute reprend) et **gardé avec le set**.
   - **Calage** **Automatique** (début de l'outro du premier, premier temps du second) ou **Manuel** : **Début du mélange dans A** et **Entrée de B** en mesures (−4, −1, +1, +4 ou saisie), **Décalage fin de B** en millisecondes si les kicks ne tombent pas ensemble.
   - **Longueur du mélange** : 4 à 64 mesures ; **Mesures de A avant le mélange** : 1, 4 ou 8 (1 pour tester vite).
   - **BPM du mélange** : le tempo des deux morceaux pendant le mélange (« = A », « = B » ou saisie) ; **BPM après le mélange** : B rejoint ce tempo en douceur sur 8 mesures. Comme des platines, la hauteur suit ; ±16 % au plus.
   - Flèches ‹ › : enchaînement précédent / suivant, pour tester tout le set à la suite. **Tout en automatique** efface les réglages de cet enchaînement.
   Modifiez la liste en même temps (ajouter, retirer, glisser) : le panneau suit.
7. **Générer un set…** : choisissez une durée, une courbe d'énergie (montée, plateau, vagues, descente) et un tempo ; l'application propose un ordre de morceaux compatibles, pris parmi ceux **affichés dans la bibliothèque** (filtrez d'abord par genre, étiquette ou playlist). Le set est ensuite modifiable.

## Préparation avancée

**Analyse (qualité et structure).** Dans le panneau de détail, une seule ligne réunit le contrôle qualité (verdict, spectrogramme) et la structure (tempo, grille, silences, sections). **Analyser** lance ce qui manque. Pour plusieurs morceaux : clic droit dans la bibliothèque › **Analyser la qualité et la structure**. La ligne **Canaux** indique « Mono » ou « Stéréo ».

**Outil Structure** (barre de gauche). Choisissez un morceau (sélection de la bibliothèque ou recherche). Corrigez le tempo, le premier temps (« Premier temps à la position d'écoute »), les sections (type, mesure de début, nombre de mesures) et les repères (direct A à H ou mémoire, nom, moment ; « Ici » prend la position d'écoute). Cliquez sur la forme d'onde ou sur ▶ pour écouter. **Enregistrer** : la structure est marquée « Modifiée à la main » et aucune analyse ne la remplacera. **Revenir à l'analyse automatique** efface vos modifications.

**Suppression du silence** (barre de gauche). Choisissez un morceau : l'outil mesure le silence (ou le son très faible, réglable) au début et à la fin et grise sur la forme d'onde ce qui sera retiré. Cliquez sur la forme d'onde (ou glissez le curseur) puis **Écouter l'original** ou **Écouter le résultat** à ce moment-là. **Valider et remplacer** : le nouveau fichier prend la place de l'ancien (même nom, mêmes playlists, mêmes tags et pochette) et l'ancien part dans la **Quarantaine**, d'où vous pouvez le restaurer (il revient à côté sous « … (Avec silence) »). Cochez **Garder aussi l'ancien fichier** pour créer plutôt « … (Sans silence) » à côté de l'original. Le son gardé est identique au bit près (rien n'est réencodé). Formats : WAV, AIFF, FLAC et MP3. Un morceau présent dans Rekordbox aura ses repères décalés : réanalysez-le dans Rekordbox.

**DJ Edit** est aussi accessible depuis la barre de gauche : choisissez le morceau, puis **Ouvrir le DJ Edit**.

**Structure et repères.** Le panneau de détail montre, pour chaque morceau analysé, son tempo, la netteté de la grille (« grille incertaine » quand le rythme est peu régulier ou que le tag n'a pas de BPM), les silences au début et à la fin, et une bande colorée des sections : intro (gris), montée (orange), drop (violet), break (turquoise), outro. La même bande et les repères A à D s'affichent sur la forme d'onde du lecteur. Pour analyser : **… › Analyser…** (case « Structure »), ou **Réglages › Préparation avancée › Analyser toute la bibliothèque** (environ une demi-seconde par morceau, rien n'est écrit dans les fichiers).

**Repères dans Rekordbox.** Dans **Réglages › Préparation avancée**, « Repères dans l'export Rekordbox » ajoute la grille et les repères proposés à l'export XML. Désactivé par défaut : pour un morceau déjà dans Rekordbox, l'import peut remplacer vos propres repères. Essayez d'abord sur une copie et sauvegardez Rekordbox.

**BPM et tonalité.** Après l'analyse BPM / tonalité (**… › Analyser…**), le BPM et la tonalité trouvés sont écrits automatiquement dans les morceaux qui n'en ont pas (jamais à la place d'une valeur existante ; Ctrl+Z annule) ; l'analyse de structure écrit aussi le BPM quand sa grille est nette. À la fin, un message dit combien de valeurs ont été ajoutées et combien sont introuvables, avec « Voir ces morceaux ». La tonalité trouvée est juste environ 6 fois sur 10 : vérifiez-la à l'oreille si besoin. Si l'analyse n'est pas sûre, utilisez l'**outil BPM** : lancez le morceau, cliquez sur **BPM** dans le lecteur du bas, tapez en rythme sur le gros bouton (ou Espace) ; le BPM s'affiche et s'affine à chaque tap ; ÷ 2 / × 2 si vous tapez à la moitié ou au double ; **Enregistrer le BPM** l'écrit dans le morceau en lecture.

**Morceaux similaires.** Bouton **Similaires** du panneau de détail : les morceaux les plus proches (tempo, tonalité compatible, énergie, genre, couleur du son). ▶ écoute, ⇄ essaie l'enchaînement.

**Essai d'enchaînement.** Sélectionnez deux morceaux puis clic droit (ou **…**) › **Essayer l'enchaînement** : le premier affiché enchaîne sur le second ; dans un set, utilisez ⇄. Ce que vous entendez dans le lecteur du bas : les 8 dernières mesures avant le point de mélange du premier morceau (début de son outro), puis le second entre en fondu pendant 16 mesures (32 dans les sets si vous le choisissez), calé sur les temps et accéléré ou ralenti pour suivre le tempo du premier (la hauteur suit, comme une platine sans « master tempo »), puis encore 16 mesures du second. Rien n'est enregistré. Les tempos doivent être à moins de 16 % l'un de l'autre (le double ou la moitié compte : 87 et 174 BPM vont ensemble) ; sinon un message donne les deux tempos.

**DJ edit (arrangeur).** Bouton **DJ edit** du panneau de détail (ou clic droit › DJ edit). Comme dans un logiciel de musique : on choisit des extraits du morceau et on les pose où l'on veut sur des pistes ; tout est mixé ensemble. La fenêtre rappelle en haut les trois étapes ; chaque réglage est rangé dans un groupe nommé (Son, Sélection, Zoom, Tempo…).
1. **Choisir un extrait** (premier cadre) :
   - **Son** : Son complet, Batterie, **Instruments** (basse, synthés… sans batterie ni voix), **Instrumental + batterie** (tout sauf la voix) ou Voix. Pistes séparées (il faut le modèle de séparation) : **seul le passage utilisé est calculé**, en arrière-plan (environ 30 à 60 s pour 8 mesures la première fois, puis l'écoute est immédiate). Un **bandeau en haut de la fenêtre** montre l'avancement et le temps restant, puis « Pistes séparées prêtes ». Tout est effacé à la fermeture de la fenêtre.
   - **Sélection** : **Par mesure** (calée sur la grille) ou **Libre** (au millième). Glissez sur la forme d'onde pour sélectionner ; tirez un bord pour ajuster ; glissez l'intérieur pour déplacer. Les champs **Début**, **Longueur (mesures)** et **Fin** sont modifiables.
   - **Zoom** : loupes, **Ctrl + molette**, « Zoom sur le passage » ou « Tout le morceau » ; quand on zoome, une **barre de défilement** sous la forme d'onde permet de se déplacer dans le morceau (comme dans l'arrangeur).
   - **Forme d'onde en couleurs** : bleu = graves (kick, basse), orange = médiums (voix, synthés, caisse claire), clair ou foncé selon le thème = aigus (charleston, cymbales).
   - **Grille** : un trait marqué toutes les 4 mesures (une phrase, avec une bande teintée une phrase sur deux), un trait par mesure, et les temps quand on zoome. Si elle ne tombe pas sur les kicks, corrigez le **Tempo de la grille** : tapez la valeur, **−0,1 / +0,1**, **÷2 / ×2**, ou **Taper** (touche **T**) en rythme. Ce BPM ne sert qu'à cet edit : le morceau original garde le sien, le nouveau fichier reçoit celui choisi.
   - **Écouter l'extrait en boucle** (touche **L**, ou double-clic) : boucle sans fin, avec le même raccord que dans le résultat ; puis **Ajouter à l'arrangement**.
2. **Arranger** (deuxième cadre). L'arrangement est **vide au départ** ; les **Modèles rapides** le remplissent en un clic : **Morceau entier**, **Intro répétée** (8 premières mesures deux fois, puis le morceau) ou **Outro répétée** (le morceau, puis les 8 dernières mesures deux fois).
   - Un extrait ajouté se pose au **repère rouge** (cliquez sur la règle ou une piste pour le placer). Chaque extrait montre sa **forme d'onde en couleurs** (celle du morceau sur ce passage) pour caler les éléments à l'œil.
   - **Zoom** : loupes ou **Ctrl + molette**, centré sur le repère rouge ; molette seule : défiler.
   - **Écoute et repère** : **Espace** écoute depuis le repère ; « ⏮ » revient au début ; « « » et « » » (ou **← / →**) reculent / avancent d'une mesure, **Maj + ← / →** de 4 mesures, même pendant l'écoute ; **Début / Fin** du clavier.
   - **Aimantation des déplacements** : **Mesure**, **Temps** (1/4 de mesure) ou **Libre** (à la milliseconde) — pour déplacer les extraits et le repère, et raccourcir les extraits.
   - Glissez un extrait pour le déplacer (à gauche / à droite, et d'une piste à l'autre : les pistes se superposent, par exemple une batterie sous une boucle) ; tirez son **bord gauche ou droit** (trait blanc) pour le **raccourcir** ou le rallonger ; tirez les **ronds en haut à gauche et à droite** pour allonger ou raccourcir les **fondus** d'entrée et de sortie (la pente s'affiche sur l'extrait ; calés sur les temps, sauf en mode Libre) ; tirez le petit carré **↻** en bas à droite pour le **répéter** ; « **−** » à côté d'une piste vide la retire.
   - Cliquez sur un extrait pour régler sa position (en mesures), sa longueur, ses répétitions, son volume, ses fondus, le couper, le dupliquer ou le retirer (Suppr). « Remplacer l'extrait choisi » lui donne le passage sélectionné en haut ; double-clic sur un extrait : le revoir en haut.
   - **Annuler / rétablir** : boutons ↶ ↷, ou **Ctrl+Z / Ctrl+Y**, pour chaque changement de l'arrangement.
3. **Écouter et créer** : **Créer le DJ edit** fabrique un nouveau fichier « … (DJ Edit).wav » à côté de l'original, **sélectionné dans la bibliothèque** ; **Ctrl+Z** (dans la bibliothèque) l'envoie en quarantaine.

Tous les raccourcis sont rappelés en bas de la fenêtre (« Raccourcis clavier et astuces »).

Après une séparation (instrumental, acapella, 4 pistes), les nouveaux fichiers sont eux aussi sélectionnés dans la bibliothèque.

**Clic droit.** Dans la bibliothèque, un clic droit sur un morceau (ou une sélection) ouvre les actions du quotidien : lire, rechercher en ligne, ajouter à une playlist, étiquettes, copier vers une clé USB, afficher dans l'Explorateur, similaires, enchaînement, Remaster, DJ edit, séparer, quarantaine. Les autres actions restent dans le menu **…**.

**Séparer voix / instrumental.** Bouton **Séparer** : instrumental, acapella, les deux, ou les 4 pistes (batterie, basse, autres, voix). La première fois, l'application propose de télécharger le moteur et le modèle (environ 220 Mo, vérifiés) ; rien n'est envoyé sur internet, le calcul se fait sur l'ordinateur (1 à 3 minutes par morceau). Les résultats sont de nouveaux fichiers WAV à côté de l'original.

**Analyser (tout en une fois).** **… › Analyser…** sur une sélection ouvre une seule fenêtre : cochez les analyses à faire, puis **Lancer les analyses**. Elles tournent ensemble en tâches de fond, et le choix est gardé pour la prochaine fois :
- **BPM, tonalité et énergie** (écrits quand ils manquent) ;
- **Structure** (grille, sections, repères ; écrit aussi le BPM manquant) ;
- **Qualité audio** (vrai sans perte, coupure) ;
- **Volume perçu (LUFS)** ;
- **Paroles (recherche en ligne)** : cherchées sur internet dans la base libre **LRCLIB** (seuls l'artiste et le titre sont envoyés ; quelques secondes par morceau). Les paroles trouvées s'affichent dans le panneau de détail, ligne **Paroles** (langue reconnue, texte à déplier, bouton « Chercher à nouveau »), et sont ajoutées au champ **Commentaire** du fichier, sous la forme « Paroles (français) : … » (l'ancien commentaire est gardé devant ; **Ctrl+Z** annule). Un message de fin indique les morceaux sans paroles trouvées ou instrumentaux. Un morceau seul : bouton **Chercher les paroles** dans le détail ;
- **Voix ou instrumental** : étiquettes « Avec voix » / « Instrumental » par le modèle de séparation (environ 10 s par morceau ; il faut l'avoir installé).

**Contrôler une clé USB.** **… › Contrôler une clé USB…** : choisissez la clé et votre matériel ; le rapport liste les fichiers illisibles, les formats non lus (FLAC sur un ancien CDJ…), les WAV en virgule flottante, les fréquences trop élevées, les chemins trop longs et le système de fichiers (NTFS n'est jamais lu). Chaque problème est accompagné de la solution. Rien n'est modifié.

**Convertir.** **… › Convertir (AIFF / WAV sans perte)…** : FLAC, ALAC, AIFF ou WAV vers AIFF ou WAV, en gardant la profondeur ou en 16 / 24 bits. Le son est vérifié identique ; l'original part en quarantaine.

**Dossier de téléchargements.** Dans **Réglages › Préparation avancée**, choisissez votre dossier de téléchargements et cochez « Déplacer automatiquement vers l'Inbox » : chaque nouveau fichier audio y est copié (copie vérifiée), puis l'original part dans la corbeille. Il faut une Inbox.

**Couper les silences.** Dans **Remaster › Coupe et fondus**, **Couper les silences** règle le début et la fin d'après l'analyse de structure.

## Remaster

L'écran **Remaster** améliore le son d'un morceau et l'exporte dans un **nouveau fichier WAV** : l'original n'est jamais modifié.
1. Sélectionnez un morceau dans la bibliothèque, puis ouvrez **Remaster** (ou **… › Remaster…**).
2. Choisissez un **préréglage** (Automatique, Club fort, Chaud, Brillant, Punch, Doux) puis **Analyser et appliquer** : l'application mesure le morceau et propose des réglages doux.
3. **Écouter le résultat** : le morceau joue dans le lecteur du bas avec les réglages. **Avant / Après** compare au **même volume** (on juge la qualité, pas le volume). Les réglages s'entendent en direct.
4. Ajustez à la main si besoin :
   - **Égaliseur sur le spectre** : 6 points numérotés posés sur le spectre (l'original en gris, le résultat en trait, la courbe d'égalisation en couleur). Glissez un point : à gauche / à droite pour la fréquence, en haut / en bas pour le gain (±12 dB) ; molette sur un point : largeur de la cloche ; double-clic : retour à 0. Sous le graphique, les boutons rotatifs du point choisi (fréquence, gain, largeur) et la coupe des infra-graves ;
   - **Mono / stéréo** : largeur stéréo, **graves en mono** sous une fréquence (plus puissant en club), tout en mono ;
   - **Compresseur** : seuil, taux, attaque, relâchement, gain de compensation ;
   - **Volume et limiteur** : volume cible (−7 à −8 LUFS pour le club), plafond de crête (−1 dB) : le son ne sature jamais ;
   - **Coupe et fondus** : début et fin du morceau gardés, au dixième de seconde, et fondu d'entrée / de sortie en secondes (0 = aucun). Tout s'entend à l'écoute.

   Les réglages sont des **boutons rotatifs** : glissez vers le haut ou le bas (Maj : plus fin), molette, double-clic pour revenir à la valeur par défaut. Sous chaque bouton, une case chiffrée : tapez la valeur (virgule acceptée) puis **Entrée**.
5. **Comparaison détaillée** (en dépliant « Comparaison détaillée » ; mise à jour en direct à chaque réglage) :
   - **Spectre** : l'original en gris, le résultat en couleur. Passez la souris sur le graphique pour lire les valeurs exactes d'une fréquence ;
   - **Écart** : des barres montrent ce que vos réglages ajoutent (au-dessus de 0) ou retirent (en dessous) ;
   - **Stéréo** : la largeur stéréo par fréquence (avec « graves en mono », la courbe plonge dans les graves) ;
   - **Même volume** (conseillé) : compare l'équilibre, pas le volume ;
   - le tableau en dessous donne le volume, la crête, la dynamique, la largeur stéréo et l'écart par zone (infra-graves, graves, bas-médiums, médiums, aigus) ;
   - l'**épingle** garde le graphique visible en haut pendant que vous descendez dans les réglages. La mesure porte sur 45 secondes au milieu de la partie gardée du morceau.
6. Choisissez le **format** (WAV, AIFF ou FLAC, 24 bits, sans perte ; l'application s'en souvient), puis **Exporter** : « … (Remaster).wav », « .aiff » ou « .flac » est créé à côté de l'original, avec les tags et la pochette, et ajouté à la bibliothèque. AIFF et FLAC sont vérifiés (son identique au WAV au bit près). L'AIFF est le meilleur choix pour Rekordbox (pochette lue) ; le FLAC est le plus léger. **Ctrl+Z** l'envoie en quarantaine. MP3 : pas encore disponible.

Plusieurs morceaux sélectionnés : **Remaster automatique de N morceaux** applique le préréglage choisi à chacun, en tâche de fond.

**Vos préréglages** : réglez le son, puis **Enregistrer comme préréglage** et donnez un nom (un nom déjà pris est remplacé). Il apparaît dans la liste sous « Mes préréglages » : choisissez-le puis **Appliquer** (pas d'analyse : vos réglages tels quels), ou **Supprimer** (annulable). Un préréglage garde le son et les fondus, mais pas la coupe, propre à chaque morceau. Il marche aussi en lot.

Sur un morceau déjà très fort, le volume cible peut ne pas être atteint : Remaster refuse d'écraser le son pour gagner un demi-point de volume et affiche le volume réellement obtenu.

Ce que Remaster ne fait pas : recréer les aigus perdus d'un MP3 de basse qualité. Comparez toujours avant / après.

## Notice

Écran **Notice** (barre latérale, rubrique Outils) : ce guide complet dans l'application, avec un sommaire et une **recherche** (par exemple « pochette », « DJ edit », « Rekordbox ») qui surligne les mots trouvés.

## Statistiques

L'écran **Statistiques** montre la taille de la bibliothèque, la répartition par genre, décennie, format, qualité, tonalité et BPM, la place par disque, les morceaux ajoutés chaque mois et les plus joués (après import de l'historique).

## Étiquettes personnelles

Sélectionnez des morceaux puis **… › Étiquettes…** : cliquez sur une étiquette pour la poser ou la retirer, ou créez-en une (nom et couleur), par exemple « Mariage », « Cocktail », « Dancefloor », « Version clean ». Les étiquettes restent dans l'application (elles ne sont pas écrites dans les fichiers). Elles servent de **filtre** (menu **Étiquette** au-dessus du tableau), de **règle de filtre intelligent** (« Étiquette contient Mariage ») et s'affichent dans la colonne **Étiquettes** (clic droit sur les en-têtes pour l'afficher) et dans le panneau de détail.

## Outils du DJ (Réglages)

- **Historique de jeu** : dans Rekordbox, **Fichier › Exporter la collection au format xml**, puis **Importer un historique…** : les listes du dossier « HISTORY » sont lues. Colonnes **Passages** et **Dernier passage**, filtre **Joué › Jamais joué / Ces 30 derniers jours**, compteur « Jamais joués » dans Santé de la bibliothèque.
- **Sauvegarde** : choisissez un dossier sur un disque de secours, puis **Sauvegarder maintenant**. La première fois tout est copié ; ensuite, seulement ce qui a changé. Chaque copie est vérifiée et rien n'est jamais effacé dans la sauvegarde. Un **rappel** au démarrage peut être activé (7, 14 ou 30 jours).
- **Copie vers une clé USB** : sélectionnez des morceaux (ou ouvrez un set) puis **… › Copier vers une clé USB…** : choisissez la clé, le rangement (un dossier au nom de la playlist, tout à la racine, ou l'arborescence d'origine) et, si vous voulez, une playlist M3U8 sur la clé.
- **Volume perçu (LUFS)** : **Mesurer les morceaux pas encore mesurés** (ou **… › Analyser…**, case « Volume perçu », sur une sélection). Colonne **Volume (LUFS)** et compteurs « très fort » / « faible ». Le son n'est jamais modifié.
- **Analyse BPM, tonalité et énergie** : pour les morceaux sans BPM ou sans tonalité. **Analyser…** puis **Voir les résultats et les écrire…** : seules les valeurs manquantes sont écrites, Ctrl+Z annule. Le BPM est très fiable ; la tonalité est exacte environ 6 fois sur 10 (compatible pour le mixage 3 fois sur 4) : Rekordbox reste la référence. Colonne **Énergie** (1 à 10, estimation).
- **Tags abîmés** : **Chercher les tags abîmés…** répare les fichiers dont une date mal formée ou un numéro sans propriétaire (souvent Beatport) bloquait la modification des tags (même taille de fichier, son et autres tags intacts, Ctrl+Z possible). Quand vous modifiez un de ces fichiers, cette réparation se fait toute seule.

Autres ajouts : colonne **Vignette** (pochettes miniatures, clic droit sur les en-têtes), et glisser des morceaux du tableau sur **Playlists** ou **Sets** dans la barre latérale pour les y ajouter.

## Sorties

L'écran **Sorties** consulte des classements et des nouvelles sorties sur internet, et garde les titres repérés dans une **liste d'envies**. L'application ne télécharge jamais de musique : elle vous donne des liens vers les boutiques.

**Activer les sources** : **Réglages › Sorties**, cochez Apple Music (classements par pays), Deezer (classements par genre) et/ou MusicBrainz (nouvelles sorties d'un label ou d'un pays). Seuls le pays, le genre ou le label recherchés sont envoyés.

- **Classements** : choisissez la source, le pays (Apple Music) ou le genre (Deezer), morceaux ou albums. Le badge **Dans la bibliothèque** signale ce que vous avez déjà. **Liste d'envies** ajoute un titre ; **Ajouter tout ce qui manque** ajoute tous ceux que vous n'avez pas.
- **Nouveautés** : par **label** ou par **pays**, sur 7, 30 ou 90 jours, puis **Rechercher**. Le menu des labels propose les grands labels (électro, majors, rap français, afro, latino), vos **favoris** en tête, **★ Tous mes favoris** pour chercher tous vos favoris en une fois, et **Autre label…** pour en taper un. L'étoile à côté du menu met le label choisi en favori. La liste se gère dans **Réglages › Sorties › Labels** : étoile pour les favoris, ajout de vos propres labels. MusicBrainz est une base libre tenue par des bénévoles : très complète pour les grands labels, parfois en retard pour les petits.
- **Liste d'envies** : filtres **À trouver**, **Trouvé**, **Ignoré**. Quand un fichier du même artiste et du même titre arrive dans votre bibliothèque (Inbox ou indexation), le titre passe à **Trouvé** tout seul (une autre version compte aussi). Les liens **Beatport**, **Bandcamp**, **Juno**, **Traxsource** ouvrent la recherche dans votre navigateur. **Exporter (CSV)…** donne un tableau pour Excel. Cochez des titres pour les ignorer ou les retirer (**Annuler** juste après si besoin).

**Écouter un extrait** : cliquez sur la **pochette** (bouton ▶) : 30 secondes du titre se jouent dans le **lecteur en bas de l'application**, comme vos morceaux (pause, avance, volume, précédent / suivant dans la liste affichée ; à la fin, l'extrait suivant s'enchaîne). Le service choisi dans **Réglages › Sorties › Écoute des extraits** (Deezer ou Apple Music) est essayé d'abord, puis l'autre automatiquement si le titre n'y est pas. L'extrait est gardé en mémoire le temps de l'écoute, jamais enregistré sur l'ordinateur.

**Ouvrir un titre sur le site de votre choix** : le bouton ↗ ouvre le titre dans votre navigateur. Choisissez le site dans **Réglages › Sorties › Ouvrir les titres sur** : page de la source, Apple Music, Deezer, Spotify, YouTube, YouTube Music, SoundCloud ou Beatport.

### Lier un compte Spotify (optionnel)
Un compte lié permet d'ajouter les titres de la liste d'envies à une playlist Spotify. Spotify exige que vous créiez une petite « application » gratuite à votre nom (votre compte doit être Premium).
1. Allez sur **developer.spotify.com** (lien dans les réglages), connectez-vous et cliquez **Create app** ; nom et description au choix, cochez **Web API**.
2. Dans **Redirect URIs**, ajoutez exactement `http://127.0.0.1:43821/callback` (bouton de copie dans les réglages), puis enregistrez.
3. Copiez le **Client ID** de l'application et collez-le dans **Réglages › Sorties**.
4. **Lier le compte** : votre navigateur s'ouvre sur Spotify, acceptez, revenez dans l'application.
5. Dans **Sorties › Liste d'envies**, **Ajouter à Spotify…** (tous les titres affichés, ou seulement ceux cochés) : l'application cherche chaque titre sur Spotify et montre les correspondances ; décochez celles qui ne conviennent pas, choisissez une playlist ou créez-en une, puis **Ajouter**.

Aucun mot de passe n'est saisi dans l'application ; le jeton est rangé dans le trousseau de Windows ou du Mac. **Déconnecter** l'efface.

### Lier un compte Tidal (optionnel)
1. Allez sur **developer.tidal.com**, connectez-vous et créez une application (gratuit).
2. Ajoutez l'adresse de retour `http://127.0.0.1:43821/callback` (bouton de copie dans les réglages).
3. Copiez le **Client ID** dans **Réglages › Sorties › Compte Tidal**, puis **Lier le compte** : votre navigateur s'ouvre sur la page officielle de Tidal, acceptez, revenez dans l'application.
4. **Voir mes playlists** affiche vos playlists Tidal. L'import et l'ajout à une playlist Tidal viendront ensuite.

Aucun mot de passe n'est saisi dans l'application ; **Déconnecter** efface le jeton.

### Importer une playlist d'un compte lié
Menu **Plus d'actions › Importer une playlist**, partie **Depuis mes comptes de streaming** : choisissez le compte (Spotify, Tidal, SoundCloud ou YouTube), **Voir mes playlists**, puis **Importer**. Raccourci : dans **Réglages › Sorties**, **Voir mes playlists** puis **Importer** à côté d'une playlist.
Chaque morceau est cherché dans votre bibliothèque. Ensuite : **Créer une playlist avec les présents**, **Ajouter les manquants à la liste de téléchargement**, ou **Rapport CSV**. Réimporter la même playlist plus tard indique les morceaux ajoutés et retirés depuis. Rien n'est modifié sur le compte du service.

### Lier un compte SoundCloud ou YouTube (optionnel)
- **SoundCloud** demande un abonnement **Artist Pro** (payant). Créez une application sur la page de vos applications SoundCloud, adresse de retour `http://127.0.0.1:43821/callback`, puis copiez le Client ID et le Client Secret dans **Réglages › Sorties › Compte SoundCloud**.
- **YouTube (et YouTube Music)** est gratuit : dans la console Google Cloud, créez un projet, activez « YouTube Data API v3 », créez un « ID client OAuth » de type « Application de bureau », ajoutez votre adresse Google dans « Utilisateurs test », puis copiez l'ID client dans **Compte YouTube**.
- **Lier mon compte** ouvre la page officielle du service ; **Voir mes playlists** les affiche.
- Deezer, Amazon Music, Beatport et Qobuz n'acceptent pas de nouveaux développeurs ; Apple Music viendra plus tard.

## Signaler un bug
Dans la **Notice** (sous le logo) ou le menu **Plus d'actions › Signaler un bug…** : décrivez ce qui s'est passé et ce que vous faisiez juste avant, puis **Ouvrir ma messagerie**. Un message prêt pour contact@underlightevent.com s'ouvre : relisez-le, puis envoyez-le. Si vous écrivez depuis Gmail ou un autre site, cliquez **Copier le rapport complet** et collez-le dans un nouveau message.
Le diagnostic joint (version, système, fin du journal) peut contenir des noms de dossiers ou de fichiers ; décochez-le si vous préférez. Aucun fichier audio n'est envoyé.

## Mises à jour

**… › Rechercher une mise à jour…** (à tout moment) : la fenêtre montre la version installée, la dernière version publiée et ses nouveautés.
- **Télécharger et installer** : depuis la version 0.9.37, chaque mise à jour est **signée** ; l'application vérifie la signature, installe la mise à jour puis se relance toute seule (Windows et Mac). Pour une version publiée sans signature (Windows), l'application télécharge l'installateur, vérifie qu'il est complet et intact (son empreinte doit être exactement celle publiée sur GitHub, sinon rien n'est lancé), puis le lance et se ferme. Suivez l'installateur ; votre bibliothèque, vos réglages, votre historique et vos fichiers audio sont gardés. La progression du téléchargement s'affiche au milieu de l'écran (Annuler possible). Refusé pendant la lecture continue.
- **Page de téléchargement** : ouvre la page de la version dans votre navigateur (sur Mac, c'est le seul choix pour l'instant).

Au démarrage, l'application demande aussi à GitHub le numéro de la dernière version (rien d'autre n'est envoyé) : si une version plus récente existe, une notification et une pastille **Mise à jour** en haut de la fenêtre ouvrent cette même fenêtre. **Réglages › Mises à jour** : désactiver cette vérification, ou **Vérifier maintenant**.

## Nouveautés 0.9.37 : où les trouver

- **Modifier une cellule du tableau** : cliquez une fois sur un morceau, puis encore une fois (lentement) sur la cellule à changer ; ou **Maj+F2** pour le titre. Entrée valide, Échap annule, Tab passe à la cellule suivante. Annulable par Ctrl+Z.
- **Vignettes de pochette** : en densité « confortable », passez la souris sur une vignette pour l'agrandir.
- **Playlists dans la barre de gauche** : sous « Playlists », glissez des morceaux sur une playlist pour les y ajouter.
- **Playlists intelligentes** : règles « Ajouté il y a (jours) » et « Contrôle qualité ».
- **À valider** : **Extrait en ligne** joue l'extrait du résultat trouvé, pour comparer à l'oreille.
- **Inbox** : le contrôle qualité se fait tout seul ; une archive **.zip** (Bandcamp) déposée dans l'Inbox est ouverte automatiquement, l'archive est rangée dans « Archives ouvertes ».
- **Suppression du silence** : sélectionnez plusieurs morceaux, puis choisissez **Plusieurs morceaux** en haut de l'outil.
- **Sets** : **Écouter le set enchaîné** joue toutes les transitions à la suite.
- **Déplacer vers un autre disque** : glissez les morceaux sur un dossier d'un autre disque, comme pour un déplacement habituel ; la fenêtre indique « copie vérifiée » ; l'original part en Quarantaine.
- **Doublons** : **Recherche approfondie** compare le son, même sans tags.
- **Export MP3 320 kbit/s** : dans le choix du format de Remaster et de la conversion.
- **Outil Structure** : tableau **Changements de tempo** (ajouter au curseur, écouter, supprimer).

## Nouveautés 0.9.48 : où les trouver

- **Relancer un titre terminé** : il reste affiché dans le lecteur ; appuyez sur **Lecture** ou sur Espace.
- **Titres similaires** : bouton avec deux personnes, à gauche de **BPM** dans le lecteur. Même artiste, genre identique ou voisin, année proche. Cliquez à nouveau pour revenir à la liste affichée ; lancer vous-même un autre titre y revient aussi.
- **Complété en ligne** : petit globe vert dans la colonne **En ligne** de la bibliothèque (un tiret : pas encore validé), et badge dans le détail. Cliquez sur le titre de la colonne pour trier ; le filtre **En ligne → Non validés en ligne** ne montre que ceux qui restent à faire. Pour relancer la recherche sur un de ces titres, sélectionnez-le **seul** puis **Rechercher en ligne**.

## Nouveautés 0.9.47 : où les trouver

- **Ouvrir un titre en ligne sur un site** : tapez dans la recherche, puis sur un résultat **En ligne**, cliquez **Ouvrir dans…** et choisissez le site.
- **Titres dont les tags ne se modifiaient pas** (date mal écrite, numéro Beatport) : la réparation se fait toute seule quand vous les modifiez ; pour plusieurs titres d'un coup : menu **…** › **Réparer les tags abîmés…**.

## Nouveautés 0.9.46 : où les trouver

- **Copier des morceaux vers un dossier** : sélectionnez-les dans la bibliothèque et glissez-les sur une fenêtre de l'Explorateur, le Bureau ou une clé USB. Les originaux restent en place. Application en plein écran : glissez d'abord sur l'icône de l'Explorateur dans la barre des tâches, attendez que le dossier s'affiche, puis lâchez dedans.
- **Artistes ayant perdu un « s »** : **Santé de la bibliothèque**, encadré en haut (seulement s'il y en a) › **Voir**.
- **Titres rejetés** : **À valider** › onglet **Rejetés**.
- **Taille du texte et couleurs** : **Réglages › Apparence**. Les couleurs de fond, de panneaux et de texte se règlent séparément pour le thème clair et le thème sombre ; « Rétablir les couleurs par défaut » annule tout.
- **Trouver un réglage** : champ **Chercher un réglage**, en haut de l'écran Réglages.
- **Brouillon DJ Edit** : rouvrez DJ Edit sur le même morceau ; « Repartir de zéro » l'efface.
- **Identification par empreinte réparée** : sélectionnez des morceaux non identifiés et relancez « Rechercher en ligne ».

## Nouveautés 0.9.44 : où les trouver

- **À valider** : le titre affiché reste à l'écran même si d'autres arrivent ; les nouveaux sont ajoutés en bas de la liste.
- **Retrouver le morceau en lecture** : cliquez sur son titre ou sa pochette, en bas à gauche.

## Nouveautés 0.9.43 : où les trouver

- **Travail en cours** : l'étiquette en bas à droite dit maintenant ce que fait l'application (par exemple « Rangement des fichiers… ») et depuis combien de secondes.

## Nouveautés 0.9.42 : où les trouver

- **AIFF partout** : les nouveaux fichiers (pistes séparées, DJ Edit, Remaster, transitions du Studio) sont créés en AIFF 24 bits. Pour convertir vos WAV : sélectionnez-les, menu « … » › Convertir, format « AIFF (recommandé) ».
- **Doublons** : Réglages › Qualité › ordre de préférence, AIFF en premier par défaut.
- **Défilement rapide** : les titres apparaissent plus vite ; les pochettes suivent juste après et sont gardées sur l'ordinateur pour les fois suivantes.

## Nouveautés 0.9.41 : où les trouver

- **Annuler une tâche** : bouton « Annuler » de la bulle en bas à droite (ou croix dans la liste des tâches). Il affiche « Arrêt en cours… » le temps de finir le fichier en cours.
- **Éléments à télécharger** : Réglages › Éléments à télécharger (aussi proposé au premier lancement). « Télécharger » récupère le moteur de séparation des pistes ; la corbeille le supprime pour libérer de la place.
- **Mises à jour** : tout en bas des Réglages (version installée, vérification au démarrage, « Vérifier maintenant »).

## Nouveautés 0.9.40 : où les trouver

- **Morceau en cours de lecture** : repéré dans le tableau (gras et petites barres animées).
- **Réglages › Densité du tableau** : **Calculer les formes d'onde dès l'indexation** et **Dossiers cloud : libérer l'espace après l'écoute**.
- **Réglages › Écriture** : **Caractères interdits dans les noms de fichiers** (remplacement de chaque caractère, retour à la table par défaut).
- **Réglages › Qualité** : **Taille minimale d'une pochette**.
- **Pochette depuis un navigateur** : clic droit sur l'image dans le navigateur, « Copier l'image » ou « Copier l'adresse de l'image », puis **Coller la pochette** dans le panneau de détail.
- **Conversion vers FLAC** : clic droit › Convertir, format **FLAC**.
- **Ctrl+Z** annule la suppression du silence et le déplacement vers un autre disque.
- **Inbox** : case **Après validation, ranger automatiquement dans…** (choisissez le dossier ; décochez pour arrêter).
- **DJ Edit** : sélectionnez à partir du premier temps d'une mesure, puis **Le premier temps est ici**.
- **Sets › réglages d'un enchaînement** : case **Échange des basses**.
- **Réglages › Outils du DJ › Rekordbox** : **Sets : exporter les enchaînements comme repères mémoire**.
- **Importer une playlist** : case **Suivre cette playlist** avant « Créer une playlist » ; la liste **Playlists suivies** (avec « Ne plus suivre ») est en bas de la fenêtre d'import.
- **Réglages › Sorties › Discogs** : collez votre jeton personnel (bouton « Obtenir un jeton ») ; les nouveautés par label sont complétées par Discogs.
- **Dossiers cloud** : clic droit sur des morceaux › **Libérer de l'espace (dossier cloud)**.

## Raccourcis clavier

Chaque action de l'application a un ou deux raccourcis, modifiables dans **Réglages › Raccourcis clavier** :
- les actions sont rangées par outil (Général, Bibliothèque, Recherche, Lecteur, À valider, DJ edit, Outil BPM, Aide), avec leur **portée** : « Partout » ou « Dans cet outil » ;
- la recherche trouve une action par son nom ou par sa touche (tapez « Ctrl+R » pour voir qui l'utilise) ;
- **cliquez sur un raccourci**, puis appuyez sur la combinaison voulue : **Échap** annule, **Retour arrière** efface ; la case « + » ajoute un deuxième raccourci ;
- si la combinaison est déjà prise, un message nomme l'autre action et propose **Remplacer** ; les combinaisons du système (Alt+F4, Cmd+Q, Cmd+Tab, touche Windows…) sont refusées ;
- **Rétablir** (une action), **Rétablir cet outil**, **Tout rétablir** ; **Exporter… / Importer…** un profil de raccourcis (fichier JSON) pour le reprendre sur un autre ordinateur. Avec la bibliothèque partagée, vos raccourcis suivent automatiquement sur vos autres ordinateurs.
- Les touches seules (Espace, 0 à 5 pour la note…) ne font rien quand le curseur est dans un champ de texte.
- Les touches multimédia du clavier (lecture / pause, suivant, précédent) pilotent le lecteur.
- **Raccourcis système** (décoché par défaut) : lecture / pause, suivant et précédent marchent aussi quand l'application est derrière une autre fenêtre (combinaisons avec Ctrl, Alt ou Cmd, et touches multimédia).

**Aide-mémoire** : **Ctrl+/** (Cmd+/ sur Mac) affiche les raccourcis de l'écran ou de la fenêtre ouverte. Les raccourcis s'affichent aussi dans la palette de commandes et le menu « … ». Sur Mac, ils s'affichent avec les symboles ⌘ ⌥ ⇧.

## Studio : banc d'essai de transitions

**Studio** (barre latérale) : deux platines (A et B) et une table de mixage simple, pour tester, régler, rejouer et enregistrer une transition pendant la préparation. Il complète l'essai d'enchaînement des sets et le DJ edit (il ne les remplace pas). Ce n'est pas un outil de mix en direct.

**L'écran, d'un coup d'œil** : platine A (bleue) à gauche, platine B (orange) à droite, table de mixage au centre ; dessous, les deux formes d'onde zoomées ; puis les **4 étapes** d'une transition (l'étape en cours est encadrée, les étapes faites passent au vert) ; et tout en bas, **la bibliothèque**. Le panneau de détail se masque sur cet écran pour laisser toute la place.

**Charger** : cherchez un morceau dans la bibliothèque en bas, puis glissez-le sur une platine, ou double-cliquez (il va sur la platine vide, sinon sur celle qui ne joue pas), ou utilisez **Charger dans A / B**. « Tester cette transition » (set list) ouvre directement la paire.

**Se déplacer dans un morceau** : cliquez (ou glissez) sur sa forme d'onde : la lecture va à cet endroit. Sur la forme d'onde zoomée, le clic avance ou recule par rapport à la tête de lecture.

**Formes d'onde en couleurs** : comme dans les logiciels DJ, la couleur dit ce qu'on entend. **Rouge** : graves (kick, basse) ; **vert** : médiums (voix, synthés) ; **bleu** : aigus (charlestons, cymbales) ; un passage où tout joue tire vers le blanc. Les kicks se repèrent en rouge, ce qui aide à caler les temps à l'œil. Le liseré du haut rappelle la platine (bleu : A, orange : B).

**Platines** : titre, BPM d'origine → BPM actuel, tonalité et compatibilité avec l'autre platine, temps écoulé et restant ; forme d'onde générale (vert : point d'entrée, rouge : point de sortie, jaune : cue) et, en dessous, les deux formes d'onde **zoomées, alignées l'une sous l'autre**, avec les temps et les numéros de mesure. Commandes : lecture / pause, CUE, poser cue, **SYNC** (même tempo, temps alignés), tempo ±8, ±16 ou ±50 %, **verrouillage de tonalité** (cadenas, activé par défaut : le tempo change sans changer la tonalité ; quelques secondes de calcul après un changement), petits décalages de ±10 ms, sauts de 1, 4, 16 ou 32 temps, boucles de 1 à 32 temps calées sur la grille.

**Recaler à l'oreille** (ligne « Recaler ») : si un morceau est lancé un peu à côté de l'autre, maintenez **Ralentir** ou **Accélérer** pendant qu'il joue : il ralentit ou accélère de 2 % (6 % en tenant Maj) tant que vous appuyez, puis reprend son tempo dès que vous relâchez. Les boutons −10 ms / +10 ms décalent d'un coup.

**BPM à la main** (ligne « BPM ») : −0,1 / +0,1, ou tapez le BPM voulu puis Entrée ; **Origine** revient au BPM d'origine.

**Analyse automatique** : si un morceau chargé n'a ni BPM ni tonalité, l'application les analyse aussitôt (« analyse… » s'affiche quelques secondes), puis les montre. Le résultat est gardé pour la suite ; le fichier n'est jamais modifié.

**Grilles et repères** : ceux du XML Rekordbox importé (grilles de temps, repères mémoire, fondus). Sans grille Rekordbox, elle vient du BPM du tag et se cale à la main : **Premier temps ici**, décalage ±10 ms, **Tap tempo**. Cette grille reste dans l'application (jamais envoyée à Rekordbox). Sans BPM, la synchronisation est désactivée.

**Table de mixage** (boutons rotatifs comme dans Remaster : glisser vers le haut ou le bas, molette, Maj pour un réglage fin, double-clic pour revenir au neutre ; valeurs en dB) : par platine, gain, égaliseur 3 bandes avec coupure totale (KILL), filtre passe-bas / passe-haut sur un seul bouton, fader ; crossfader (courbe douce ou sèche), volume général avec limiteur, vumètres. Pré-écoute au casque (icône casque) si une sortie casque est choisie (Réglages › Lecture continue). Si la lecture continue est active, le Studio ne joue que sur la sortie casque, ou refuse de jouer et l'explique.

**Préparer, rejouer, enregistrer** :
1. **Préparer la transition** : synchronise B sur A, place A à son point de sortie moins la pré-écoute (8 mesures, réglable) et arme B pour partir sur la mesure, à son point d'entrée. Points suggérés : sortie de A au repère de fondu de sortie, sinon au dernier repère mémoire, sinon 32 mesures avant la fin audible ; entrée de B au repère de fondu d'entrée, sinon au premier repère mémoire, sinon au premier temps.
2. **Enregistrer** : rejoue depuis la pré-écoute et mémorise vos mouvements (crossfader, faders, égaliseur, filtre). **Rejouer** les refait à l'identique, autant de fois que voulu. Pour modifier, réenregistrez.
3. **Sauvegarder la transition** (note de 1 à 5, commentaire) : elle est retrouvable depuis chacun des deux morceaux (panneau de détail, « Transitions enregistrées ») et suit sur vos autres ordinateurs.
4. **WAV** : rendu de la transition (pré-écoute, transition, puis 8 mesures) en WAV 24 bits, pour la réécouter sur téléphone. Deux exports donnent exactement le même son. Les fichiers d'origine ne sont jamais touchés.

Raccourcis (modifiables) : Q / P lecture A / B, S synchroniser B, Ctrl+Entrée préparer, R rejouer, Maj+R enregistrer.

## Générateur de set list

**Sets › Générer une set list** construit automatiquement une set list de 15 minutes à 10 heures. Les morceaux sont choisis et ordonnés selon le **tempo (BPM)** et la **tonalité** (roue Camelot), pour des enchaînements cohérents, en suivant le **rythme de la soirée**. Vous ajustez ensuite le résultat. (Le bouton « Générer un set » de l'écran Sets reste disponible pour une proposition rapide.)

**Critères** (colonne de gauche ; ils sont retenus d'une fois sur l'autre) :
- **Durée** (par pas de 5 minutes) et **heure de début** facultative : chaque morceau affiche alors son heure de passage.
- **À inclure** : genres (de votre arbre, sous-genres compris) avec une **répartition** facultative en pourcentage (60 % House, 40 % Disco), années, langues, note minimale, playlists sources, artistes favoris, **titres favoris** marqués « doit être joué » ou « à privilégier ».
- **À bannir** : genres, artistes, titres ; et, cochés par défaut, les fichiers de qualité faible ou suspecte, les morceaux joués ces 14 derniers jours (historique d'écoute) et les morceaux surjoués.
- **Options** : rythme **Progressive** (montée régulière du BPM et de l'énergie), **Dynamique** (vagues, période de 20 à 60 minutes), **Stable**, **Personnalisée** (dessinez la courbe à la souris) ; remixes (éviter, neutre, favoriser) ; versions (Extended, Radio Edit, indifférent) ; plage de BPM (automatique d'après les morceaux retenus) ; écart de BPM maximal entre deux morceaux (6 % par défaut) ; harmonie **Stricte** (même clé, ±1, passage A/B), **Souple** ou **Ignorée** ; diversité (même artiste au plus une fois tous les 10 morceaux, même genre au plus 4 fois d'affilée) ; « durée en mix » (secondes retirées par transition). **Poids avancés** pour régler l'importance de chaque critère.
- **Générer** ; **Autre proposition** : mêmes critères, autre graine (mêmes critères et même graine donnent toujours la même set list).

**Résultat** :
- la durée obtenue (à 3 minutes près de la durée visée), le **graphique** BPM et énergie réels sur la courbe visée, la liste des **alertes** (transition faible, durée non atteinte, titre obligatoire non placé, morceau sans BPM ou sans tonalité) ;
- pour chaque morceau : heure de passage, BPM, tonalité, énergie, l'état de la **transition** (même clé, compatible, proche, non compatible ; écart de BPM) et **pourquoi** il a été choisi (favori, obligatoire, courbe, genre, bien noté) ;
- cadenas : **verrouiller** des morceaux puis **Régénérer autour des verrouillés** ; **Proposer 5 alternatives** compatibles avec les voisins ; ↑ ↓ pour réordonner, × pour retirer (les alertes sont recalculées aussitôt) ; « Ajouter la sélection de la bibliothèque » ;
- **Enregistrer** : la set list devient un set (écran Sets), et chaque enregistrement ajoute une **version** (v1, v2…) que vous pouvez rouvrir et comparer ; elle suit sur vos autres ordinateurs ;
- **Tester cette transition** (Studio), **Lancer en lecture continue**, **Exporter…** (Rekordbox, Serato, Traktor, VirtualDJ, M3U8…), **Imprimer / PDF** (choisissez « Enregistrer en PDF » dans la fenêtre d'impression).

## Importer une playlist

Un client vous envoie sa playlist ? **… › Importer une playlist…**, ou collez simplement le lien dans la case de recherche (la ligne « Importer cette playlist… » apparaît).
- **Deezer** : les playlists publiques se lisent directement.
- **YouTube / YouTube Music** : demande une **clé API Google gratuite** (la fenêtre explique comment la créer ; elle est gardée dans le trousseau de l'ordinateur). Les titres des vidéos sont nettoyés (« Artiste - Titre (Official Video) [HD] » → Artiste, Titre) ; une chaîne « Artiste - Topic » donne l'artiste.
- **Spotify** : il faut votre compte lié (Premium et application personnelle, comme pour la liste d'envies). Depuis février 2026, Spotify ne laisse lire que les playlists dont vous êtes **propriétaire ou collaborateur** : le client vous ajoute comme collaborateur, ou vous copiez sa playlist dans votre compte.
- **Apple Music** : réservé aux membres payants du programme développeur Apple, donc désactivé ; la fenêtre explique comment copier ou exporter la liste.
- Toujours possible : **coller une liste** (« Artiste - Titre », une ligne par morceau) ou choisir un **fichier CSV, TXT ou M3U**.

Résultat : un tableau avec, pour chaque morceau, son **statut** (Déjà dans ta bibliothèque, Autre version possédée, À confirmer, Manquant) et le fichier trouvé. La loupe permet de **corriger** (chercher et choisir un autre fichier, ou marquer manquant). Actions : **Ajouter les manquants à la liste de téléchargement**, **Créer une playlist avec les présents**, **Rapport CSV** (à envoyer au client). Réimporter le même lien plus tard indique les morceaux **ajoutés et retirés** depuis. Seul le lien de la playlist part sur internet.

## Lecture continue

Pour couvrir une panne ou un changement de matériel sans casser la soirée : l'application lit une file de morceaux **sans interruption**, avec une **transition** entre chaque. Ce n'est pas un mix calé au temps près, mais les tempos peuvent être rapprochés pendant la transition.

**Lancer.** Sélectionnez des morceaux (dans la bibliothèque, une playlist, un set ou une set list) puis **… › Lancer en lecture continue** (sans sélection : toute la liste affichée). L'écran **Lecture continue** (barre latérale) s'ouvre :
- le morceau en cours en grand, sa barre de temps et le temps restant ; le **suivant** ; l'**heure de fin prévue** (« Fin prévue à 23 h 42 ») ;
- la file **À venir** : ↑ ↓ pour réordonner, × pour retirer (le morceau en cours ne se retire pas ; le suivant, déjà prêt, est marqué « prêt ») ;
- **Sélection ensuite** / **Sélection à la fin** : ajoute les morceaux sélectionnés ;
- **la bibliothèque entière**, en bas : cherchez, survolez (la ligne sous la souris est surlignée), sélectionnez puis **Lire ensuite** ou **Ajouter à la fin** ; un double-clic ajoute à la fin ;
- **Idées pour la suite** : six morceaux qui vont bien après le dernier de la file (tonalité, écart de BPM), à ajouter en un clic ;
- **Transition** : **Fondu de volume** (l'un baisse, l'autre monte), **Filtre** (le sortant perd ses basses pendant que le suivant s'ouvre), **Écho sur le dernier temps** (le dernier temps part en écho, le suivant démarre net), **Coupure nette** ;
- **Caler les BPM** (activé par défaut) : pendant la transition, le suivant prend le tempo du morceau qui se termine (si l'écart est de 8 % au plus), puis revient doucement à son tempo d'origine ; « Tempo calé : +2,4 % » s'affiche pendant ce temps ;
- **Fondu** : durée de la transition, de 0 à 12 secondes (6 par défaut). Ces réglages sont aussi dans Réglages › Lecture continue.
- **Plein écran** (bouton ⤢ ou **Ctrl+Maj+F**) : grands caractères sur fond sombre, gros boutons **Passer** et **Arrêter**, recherche pour ajouter.

**Ce que fait l'application pour vous.**
- Les **silences** de début et de fin sont ignorés : le fondu part de la fin audible et le suivant démarre sur son premier son. Si le XML Rekordbox contient des repères de **fondu d'entrée / de sortie** pour un morceau, ils sont utilisés.
- Les **volumes sont harmonisés** d'après l'analyse de volume (gain de +6 dB au plus, volume visé réglable), avec un limiteur en sortie : jamais de saturation. Les fichiers ne sont jamais modifiés.
- Le morceau suivant est **préparé en mémoire** dès que le précédent commence. Un fichier illisible ou manquant est **sauté** (le suivant est préparé à sa place), signalé et noté dans le journal.
- L'ordinateur ne se met **pas en veille** pendant la lecture. Si la sortie son disparaît, la lecture passe sur la sortie par défaut et vous prévient (réglable).
- Les morceaux joués s'inscrivent dans l'**historique** (filtre « Joué »).

**Protections.** Tant que la lecture continue est active :
- un double-clic ou Entrée sur un morceau ailleurs ne le lance pas : un petit menu propose **Lire ensuite**, **Ajouter à la fin** ou **Annuler** ;
- le lecteur du bas, les extraits en ligne et le Studio **ne passent jamais dans la salle** : ils jouent sur la **sortie casque** si vous en avez choisi une (Réglages › Lecture continue), sinon ils sont bloqués avec un message ;
- **Passer** déclenche toujours un fondu, jamais une coupure ; **Arrêter** fait un fondu de 3 secondes ;
- le cadenas **Commandes verrouillées** (activé par défaut) demande une confirmation avant tout arrêt ; la **barre Espace** est désactivée (réglable) ;
- **quitter** l'application demande une confirmation.

**Réglages › Lecture continue** : fondu, volume visé, commandes verrouillées, barre Espace, bascule sur la sortie par défaut, **sortie principale** (la salle) et **sortie casque** (carte son à 4 sorties ou second périphérique). Ces réglages (sauf les sorties, propres à chaque ordinateur) suivent sur vos autres ordinateurs.

**Grilles et repères Rekordbox.** À l'import du XML Rekordbox (Réglages › Rekordbox › Réimporter le XML…), l'application garde maintenant les **grilles de temps** (éléments TEMPO) et les **repères** (POSITION_MARK : repères mémoire, hot cues, fondus, boucles). Ils servent à la lecture continue (repères de fondu) et au Studio. Ils ne sont jamais renvoyés à Rekordbox.

## Vue partagée

Le bouton **Vue partagée** (au-dessus du tableau) ou **Ctrl+Alt+S** (Cmd+Alt+S, modifiable) ouvre un second panneau à côté de la bibliothèque, par exemple la bibliothèque à gauche et la playlist de la soirée à droite.
- **Source** du second panneau (menu en haut) : Bibliothèque, Inbox, Liste de téléchargement, une playlist, un set ou un filtre intelligent, un dossier. Chaque panneau a **sa recherche, ses filtres rapides, son tri et ses colonnes**.
- Le **panneau actif** est entouré de la couleur d'accent : le panneau de détail, le menu « … » et les raccourcis suivent sa sélection. **Ctrl+Alt+→ / ←** passe d'un panneau à l'autre.
- Séparateur : glissez-le pour régler la largeur, **double-clic** pour revenir à moitié-moitié. Les panneaux s'affichent côte à côte ; dans une fenêtre de moins de 1 280 pixels de large, ils s'empilent l'un sous l'autre (l'action « Côte à côte ou l'un sous l'autre » des raccourcis le force).
- Boutons du second panneau : ⇄ **échanger** les deux panneaux, ⧉ **afficher dans l'autre panneau** (la même source à gauche), × **fermer**.
- La disposition (ouverte ou non, largeur, source, filtres) revient à l'identique au lancement suivant.

**Glisser-déposer entre les panneaux** (sélection multiple possible) :
| Depuis | Vers | Effet |
| --- | --- | --- |
| bibliothèque, Inbox, dossier, résultats | playlist ou set | ajoute les morceaux **à l'endroit du dépôt**, dans l'ordre |
| playlist | autre playlist | ajoute (le morceau reste aussi dans la première) |
| playlist | la même playlist | change l'ordre |
| n'importe où | dossier | **déplace** les fichiers, après l'aperçu et votre confirmation (mode protégé Rekordbox respecté, **Ctrl+Z** annule) |
| n'importe où | liste de téléchargement | refusé : elle n'accepte que les résultats en ligne de la recherche universelle |

Un morceau déjà présent dans la playlist visée : un message propose de le **déplacer** à l'endroit visé ou de le **laisser** où il est (une playlist ne contient jamais deux fois le même morceau). L'endroit du dépôt suit l'ordre de la playlist : déposez dans une playlist non triée pour viser une position précise.

## Recherche universelle

La case de recherche du haut cherche **à la fois** dans trois endroits. Dès que vous tapez, un panneau s'ouvre sous la case :
1. **Dans ta bibliothèque** : les morceaux trouvés (recherche qui pardonne les fautes). Clic ou Entrée : lecture. « Tout voir dans le tableau » ferme le panneau ; le tableau montre tous les résultats.
2. **Dans ta liste de téléchargement** : les titres déjà notés à acheter (écran Sorties).
3. **En ligne** (à partir de 3 lettres) : le catalogue Deezer, complété par iTunes ; un même titre trouvé sur les deux n'apparaît qu'une fois. Chaque résultat montre pochette, titre, version, artistes, album, année, durée et source, et un **badge** :
   - **Déjà dans ta bibliothèque** (même ISRC, ou même artiste, titre et version, durée à 3 secondes près ; le meilleur fichier est retenu) ;
   - **Autre version possédée** (par exemple vous avez l'Extended, le résultat est un Radio Edit) ;
   - **À confirmer** (ressemblance approchée) ;
   - **Manquant**.
   Boutons : ▶ écoute l'extrait de 30 secondes dans le lecteur ; **Liste** l'ajoute à la liste de téléchargement (titre, artistes, version, ISRC, lien, pochette) ; **Ouvrir dans…** Deezer / Apple Music, Beatport, Bandcamp, Juno, Traxsource.
- Clavier : ↑ ↓ pour passer d'un résultat à l'autre (toutes sections), **Entrée** lit le morceau ou l'extrait, **Ctrl+D** (Cmd+D, modifiable) ajoute le résultat en ligne à la liste de téléchargement, **Échap** ferme le panneau.
- Hors connexion : « Hors ligne — résultats locaux uniquement », sans erreur. Seul le texte de la recherche part sur internet.
- L'ISRC des fichiers est lu à l'indexation : il se remplit au fur et à mesure que les morceaux sont relus (nouveaux morceaux, fichiers modifiés).

## Recherche en langage courant

Tapez une phrase dans la case de recherche : « house francophone 2010-2015 », « techno sans hard 130-135 bpm », « années 80 en français 4 étoiles », « deep house calme jamais joué », ou en anglais « french house 2010-2015 ». En tête du panneau, une ligne propose **« Rechercher avec filtres : House · français · 2010–2015 »** : **Entrée** (ou un clic) pose ces filtres dans la ligne de filtres rapides, où vous pouvez les modifier. Rien n'est appliqué sans votre accord. Les mots non compris restent une recherche texte (affichés en gris dans la ligne). Une recherche simple (« daft punk ») ne propose aucun filtre.

Ce qui est compris (français et anglais) : genres et sous-genres de votre arbre (et quelques synonymes : « rap », « deep », « dnb »…) ; langues (« francophone », « en français », « english »…) ; années (« 2010-2015 », « entre 2010 et 2015 », « années 80 », « 90s », « après 2020 », « avant 2000 ») ; BPM (« 124 bpm », « 120-126 bpm », « lent », « rapide ») ; tonalité (« 8A », « compatible 8A ») ; note (« 4 étoiles », « mes favoris ») ; énergie (« calme », « énergique ») et moments (« warm-up », « peak », « closing » : votre étiquette du même nom si elle existe, sinon une plage d'énergie) ; artistes (« de Daft Punk ») ; exclusions (« sans », « pas de », « sauf ») ; durée et lecture (« moins de 4 minutes », « jamais joué », « pas joué depuis 6 mois », « ajouté ce mois-ci »). Tout se fait sur l'ordinateur, sans internet ni IA. Le vocabulaire est le fichier `nl_vocabulary.json` du dossier de l'application (modifiable).

## Filtres rapides

Sous la barre « Trier par », une ligne de **puces** affine la liste en quelques clics. Cliquez sur une puce pour ouvrir ses choix ; le petit × la retire.

| Puce | Ce qu'elle propose |
| --- | --- |
| Année | décennies (70s, 80s, 90s, 2000s…), plage de / à, années une par une |
| Genre | l'arbre des genres (Réglages › Genres), cases à cocher ; « Inclure les sous-genres » coché par défaut |
| Langue | langues présentes dans la bibliothèque et langues courantes |
| Note | au moins n étoiles |
| BPM, Énergie, Durée | plage de / à (énergie de 1 à 10, durée en minutes) |
| Tonalité | roue Camelot (1A à 12B) et « Compatibles avec » (même clé, ±1, relative A/B) |
| Format | WAV, AIFF, FLAC, MP3… ; qualité suspecte ou non |
| Ajout | ajoutés depuis 1, 7, 30, 90 ou 365 jours |
| Joué | jamais joué, joué récemment, pas joué depuis 30, 90, 180 ou 365 jours |
| Divers | dans Rekordbox ou non, avec ou sans pochette |

- Chaque valeur affiche son **nombre de morceaux**, recalculé selon les autres filtres actifs.
- Entre filtres différents : tous doivent être vrais (ET). Entre valeurs d'un même filtre : l'une ou l'autre (OU). Le bouton ⊘ d'une valeur l'**exclut** (« Genre sauf Hip-Hop »).
- **Tout effacer** retire tous les filtres ; **Enregistrer** crée un **filtre intelligent** (Playlists et filtres) avec ces filtres et la recherche : il se met à jour tout seul quand un morceau correspond.
- **Trier par** propose aussi Année, Genre, Langue, BPM et Aléatoire ; Maj + clic sur les en-têtes trie sur plusieurs niveaux.

**Langues d'un morceau.** Dans le panneau de détail, ligne **Langues** : « + » ajoute une langue, × la retire. Pour plusieurs morceaux : **… › Langues…** (ajouter, retirer ou remplacer). Les langues ne sont jamais devinées : quand des paroles ont été trouvées en ligne, leur langue est seulement **proposée** (« Paroles trouvées en anglais. Ajouter cette langue »). Elles restent dans l'application (rien n'est écrit dans les fichiers) et suivent sur vos autres ordinateurs avec la bibliothèque partagée.

## Rechercher dans la bibliothèque

La case de recherche (**Ctrl+F**) cherche dans le titre, la version, les artistes, l'album, le genre, le nom du fichier et le nom latin. Les résultats arrivent pendant la frappe, les plus pertinents en premier : mot exact, puis début de mot, puis mot approché ; le titre et l'artiste comptent plus que l'album ou le genre. Elle pardonne :
- **les accents et la ponctuation** : « kolsch » trouve Kölsch, « sebastien tellier » trouve Sébastien Tellier, « jay z » et « jayz » trouvent JAY-Z ;
- **les fautes de frappe** : aucune faute sur les mots de 3 lettres ou moins, une sur les mots de 4 à 7 lettres, deux au-delà (« firestome » trouve Firestone) ;
- **les sons proches** : c / s / k, ph / f, y / i, lettres doublées (« beyonse » trouve Beyoncé) ;
- **les mots équivalents** : « & », « and » et « et » ; « feat. », « ft. » et « featuring ».

Quand rien ne répond exactement, une ligne **« Vouliez-vous dire … ? »** propose la bonne écriture : cliquez dessus pour l'utiliser. La palette de commandes (Ctrl+K) cherche de la même façon.

### Noms latins
Les morceaux écrits en cyrillique, grec, arabe, hébreu, coréen, japonais ou chinois reçoivent un **nom latin** (Кино → « Kino », Ελένη → « Eleni »), calculé sur l'ordinateur, sans Internet. Il sert à la recherche (« kino » trouve Кино) et s'affiche **en gris sous les artistes** dans le panneau de détail, avec son origine : *automatique*, *MusicBrainz* ou *manuel*. Il n'est **jamais écrit dans le fichier**.
- **Plus d'actions › Générer les noms latins** : pour les morceaux choisis, cherche d'abord sur MusicBrainz l'écriture latine officielle de l'artiste (« 宇多田ヒカル » → « Hikaru Utada »), sinon calcule le nom sur l'ordinateur. Pour les idéogrammes chinois et japonais, le calcul est approximatif : MusicBrainz ou la saisie à la main donnent un meilleur résultat.
- **Modifier** (crayon à droite du nom) : votre saisie est verrouillée, plus jamais remplacée. Pour revenir au calcul automatique, rouvrez la saisie et choisissez **Revenir au calcul automatique**.
- Le nom latin est recalculé quand le titre, l'artiste ou l'album change, sauf s'il a été saisi à la main.
- Colonne **Nom latin** (cachée par défaut) : clic droit sur l'en-tête du tableau.
- Avec la bibliothèque partagée, les noms saisis à la main ou trouvés sur MusicBrainz suivent sur vos autres ordinateurs.

## Aide intégrée

- **Visites guidées** : à la première ouverture de chaque écran (et de la vue partagée), 3 à 6 étapes mettent un élément en surbrillance avec un texte court. **Suivant**, **Précédent**, **Passer** ; au clavier, flèches pour avancer, **Échap** pour fermer. Relancer : **… › Revoir la visite de cet écran**. Les animations suivent le réglage « réduire les animations » du système.
- **Bulles « ? »** à côté des réglages avancés (rythme, harmonie, remixes et diversité du générateur, protections de la lecture continue, synchronisation et verrouillage de tonalité du Studio, nom latin, propositions de genres, portée des raccourcis, statuts d'appariement, filtres rapides, phrases) : une ou deux phrases et **En savoir plus** qui ouvre la bonne rubrique de cette notice.
- **Astuce au démarrage** : une astuce par lancement (plus de 50), discrète, avec **Astuce suivante** et **Ne plus afficher**. Le raccourci cité est toujours celui que vous avez réglé.
- **Notice** (centre d'aide) : hors connexion, en français et en anglais ; la recherche tolère les fautes (« lecture continu » trouve « Lecture continue ») ; certaines rubriques ont un bouton **Essayer** qui ouvre la fonction ; la liste complète et à jour des raccourcis est en bas.
- **Nouveautés** : après une mise à jour, un panneau résume une seule fois ce qui a changé, avec un bouton pour lancer la visite de chaque nouvelle fonction.
- **Réglages › Aide** : ne plus afficher les visites, ne plus afficher l'astuce, revoir toutes les visites.

## Palette de commandes
**Ctrl+K** (Cmd+K sur Mac) : tapez une action (« renommer », « nettoyer », « aller à »…) ou le nom d'un morceau, puis Entrée. Le nom du morceau peut contenir des fautes : la recherche est la même que celle de la bibliothèque.

## Réglages

**Genres.** **Réglages › Genres** contient la liste des genres proposés à la saisie (remplie au départ avec ceux de votre bibliothèque, l'écriture la plus fréquente d'abord). Ajoutez, renommez (en cochant « corriger aussi les morceaux », les tags des morceaux concernés sont corrigés ; Ctrl+Z annule) ou retirez un genre. Le genre d'un morceau se **choisit dans cette liste** (liste déroulante du panneau de détail, et règles « Genre » des playlists intelligentes) : il n'y a plus de saisie libre, la liste se modifie uniquement ici. Un genre déjà présent dans un fichier mais absent de la liste s'affiche « hors liste » : choisissez un genre de la liste pour le remplacer, ou ajoutez-le ici. Plus de doublons ni de fautes de frappe.

**Arbre des genres.** Les genres se rangent en arbre, sur trois niveaux au plus (famille, genre, sous-genre) : par exemple House › Deep House, Tech House, Afro House. Filtrer sur « House » montre alors aussi ses sous-genres (case « Inclure les sous-genres » dans le filtre Genre). Les fichiers gardent leur genre précis : l'arbre n'existe que dans l'application.
- **Propositions de rattachement** (en haut de Réglages › Genres, avec un badge sur « Réglages ») : l'application propose « Afro House → House » d'après le nom du genre ou une taxonomie de départ. **Accepter**, **Refuser** (le refus est retenu, la proposition ne revient pas) ou **Tout accepter**. Rien n'est rattaché sans votre clic. Un nouveau genre (arrivé par l'Inbox ou une modification) donne une nouvelle proposition.
- **Ranger à la main** : glissez un genre sur un autre pour le mettre dessous ; glissez-le dans le vide (ou bouton ↰) pour le remettre au premier niveau. Chaque genre affiche son nombre de morceaux, sous-genres compris.
- **Fusionner** : renommez un genre avec le nom d'un genre existant (« Tech-House » → « Tech House »). Un message indique combien de morceaux seront corrigés ; les tags sont réécrits de façon sûre et **Ctrl+Z** remet les valeurs d'origine.
- **Exporter l'arbre… / Importer un arbre…** (fichier JSON). Avec la bibliothèque partagée, l'arbre et vos refus suivent sur vos autres ordinateurs.
- La taxonomie de départ est le fichier `genre_taxonomy.json` du dossier de l'application : vous pouvez la modifier (famille → genres → sous-genres).

- **Sommaire et recherche** : à gauche de l'écran Réglages, cliquez une rubrique ou tapez un mot (« pochette », « BPM »).
- **Apparence** (thème, taille du texte, couleurs), **Langue**, **Densité du tableau**, **Notation des tonalités**.
- **Recherche en ligne** : sources, clés AcoustID, contact, seuils, remplacement des valeurs existantes, renommage automatique, test de connexion, journal des appels.
- **Écriture des tags** : titre écrit dans les fichiers (voir ci-dessous), décimales du BPM, une seule pochette par fichier, séparateur des artistes, taille des pochettes.

### Titre écrit dans les fichiers (ce que la platine affiche)
Sur une platine, une playlist exportée depuis Rekordbox montre souvent **seulement le titre**. Dans **Réglages › Écriture des tags › Titre écrit dans les fichiers**, choisissez ce qu'il contient :
- titre seul (« Strobe ») ;
- titre et version (« Strobe (Extended Mix) », le choix par défaut) ;
- artiste principal et titre (« Deadmau5 - Strobe ») ;
- artiste principal, titre et version (« Deadmau5 - Strobe (Extended Mix) »).

Dans l'application, le titre, la version et l'artiste restent séparés : seul le champ titre du fichier change. Le choix s'applique à chaque nouvelle écriture de tags. Pour les fichiers déjà présents : **Appliquer aux fichiers existants…** montre le nombre de morceaux et des exemples, puis réécrit seulement le champ titre (le son n'est pas touché ; **Ctrl+Z** remet les titres d'avant). Ensuite, dans Rekordbox, rechargez les tags avec la liste **À recharger** (voir [Rekordbox](#rekordbox)), puis réexportez vers votre clé USB.

- **Doublons et qualité** : ordre des formats sans perte pour choisir le fichier à garder, seuil du débit faible.
- **Rekordbox** : import du XML, mode protégé, liste « À recharger », journal des chemins, export XML (voir [Rekordbox](#rekordbox)).
- **Mises à jour** : vérification au démarrage, « Vérifier maintenant ».
- **Outils du DJ** : historique de jeu, sauvegarde, volume perçu, analyse BPM et tonalité, tags abîmés (voir [Outils du DJ](#outils-du-dj-réglages)).
- **Sorties** : sources des classements et des nouveautés, extraits, site d'ouverture, labels favoris, compte Spotify (voir [Sorties](#sorties)).
- **Base de données** : une copie est faite chaque jour (7 gardées). « Exporter la base… » pour en garder une copie où vous voulez ; « Importer une base… » la remettra en place au prochain démarrage.
- **Signaler un problème** : copie un rapport à coller dans votre message.
