# Rusty Island

Une Dynamic Island légère pour Windows 10/11, écrite en Rust.

## Installation

Télécharge `ilot-setup-x64.exe` depuis les [releases GitHub](https://github.com/GogoChad/rusty-island/releases), lance-le et suis l’assistant. L’installation se fait dans le profil utilisateur, sans demander les droits administrateur. Le menu Démarrer contient les raccourcis de lancement et de désinstallation.

Le menu de l’icône près de l’horloge permet de choisir l’écran, activer le mode discret, gérer le démarrage automatique et vérifier les mises à jour. Le menu de sélection mémorise l’écran choisi.

Pour publier une nouvelle version, augmente `version` dans `Cargo.toml`, pousse un tag Git correspondant (par exemple `v0.6.0`), puis pousse ce tag. GitHub Actions compile l’application, crée l’installateur Windows et le joint à la Release. Depuis Rusty Island, **Vérifier les mises à jour** télécharge et installe la dernière Release stable.

## Fonctionnalités

- Aperçu des commandes de lecture Windows, du morceau et de sa pochette.
- Minuteur, statistiques système et raccourci `Ctrl+Alt+I` pour afficher ou masquer l’îlot.
- Masquage en plein écran ou en mode présentation ; le mode discret coupe les aperçus et les sons de rappel.
- Panneau plus large, titres de morceaux défilants, animations d’ouverture et de retour au repos réglables sur trois vitesses, réglages bilingues français/anglais et trois thèmes.
- Conversion locale de fichiers et de liens YouTube vers le dossier de téléchargement choisi dans les réglages ; les erreurs affichent une cause utile quand elle est détectable.
- Indicateur violet animé au survol, icône Rusty Island personnalisée et menu contextuel dessiné sur mesure dans la zone de notification.
- Clic droit ou menu de l’icône près de l’horloge pour les réglages et les mises à jour.

La conversion de liens YouTube nécessite `yt-dlp` et FFmpeg dans le `PATH` ou à côté de `ilot.exe`. Installation possible avec :

```powershell
winget install yt-dlp.yt-dlp
```

## Compilation locale

```powershell
cargo build --release --locked
```

Pour créer l’installateur localement, installe Inno Setup 6 puis lance :

```powershell
winget install JRSoftware.InnoSetup
cargo build --release --locked
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DAppVersion=0.5.0 installer\ilot.iss
```

L’installateur `ilot-setup-x64.exe` est créé à la racine du projet.

## Paroles (v0.7)
Clique sur la ligne de paroles de l'accueil pour ouvrir la page plein format.

- **Remplissage mot à mot** quand les paroles contiennent des balises `<mm:ss.xx>` (LRC amélioré) ; sinon la ligne se remplit au rythme estimé du chant, avec un bord adouci, et finit avant la ligne suivante.
- **Défilement en cascade** : la ligne active monte tout de suite, les suivantes la rejoignent avec un léger retard (ressorts), comme dans Apple Music / Beautiful Lyrics.
- **Halo d'ambiance** aux couleurs de la pochette, qui change en fondu d'un morceau à l'autre.
- **Interludes et intro** : trois points qui se remplissent au fil de l'attente.
- **Molette** : parcourir les paroles librement ; retour automatique à la ligne en cours après 3 s (la molette règle le volume partout ailleurs).
- **Clic** sur une ligne pour sauter à ce moment, **clic droit** pour copier la ligne, survol mis en évidence.
- **Romanisation** (bouton `Aa`) sous chaque ligne : russe/ukrainien, coréen (romanisation révisée) et japonais. Les kanji sont lus par l’analyseur japonais intégré à Windows (hors ligne) : il faut que la langue japonaise soit ajoutée dans Paramètres › Heure et langue › Langue ; sinon seuls les kana sont romanisés et le bouton `Aa` propose d’ouvrir ce réglage. Le chinois n’est pas romanisé. Le choix est mémorisé.
- **Décalage ±0,5 s mémorisé par morceau**, remis à zéro quand le morceau change.
- **Recherche plus robuste** : si le titre exact ne donne rien, nouvelle tentative sans « feat. », « Remastered », « Live »… et avec le premier artiste seulement.
- Écritures gérées : latin, cyrillique, japonais, chinois, coréen, arabe et hébreu (de droite à gauche), thaï, devanagari. Paroles LRCLIB, mises en cache dans `%LOCALAPPDATA%\Rusty Island\lyrics`.

Tests de la logique : `rustc --edition 2021 --test src/lyrics.rs -o t && ./t`

## Confort (v0.8)

- **Saisie intégrée** : notes, rappels et ville météo se tapent directement dans l’îlot (Entrée pour valider, Échap pour annuler, Ctrl+V pour coller, saisie japonaise/chinoise/coréenne au curseur). Plus de fenêtre PowerShell.
- **Rappels en langage naturel**, avec aperçu en direct : « Appeler maman dans 20 min », « dentiste demain 9h30 », « 18h30 sport », « réunion lundi 8h », « gym at 5pm ».
- **Annuler** pendant 6 s après la suppression d’une note, l’annulation d’un rappel, l’effacement du presse-papiers ou l’ignorance d’une application.
- **Reporter un rappel** (+5 min, +1 h) depuis la notification.
- **Heures calmes** (22 h – 7 h ou 23 h – 8 h) et **silence pendant les appels** (caméra ou micro actifs) dans Réglages › Confort.
- **Aperçus plus discrets** : seulement pour un nouveau morceau (pas à la reprise), jamais deux fois en 2 minutes, ni en plein écran, en présentation ou en appel.
- **Applications ignorées** : bouton « Ignorer » sur la page Musique (ex. un onglet YouTube) ; liste rétablie dans Réglages › Confort.
- **Ouverture** sur l’accueil ou sur la dernière page (mémorisée entre deux lancements) ; un **clic droit** sur une page revient à l’accueil ; sur l’accueil, clic droit sur le titre pour copier « Titre – Artiste ».
- **Délai de fermeture** plus tolérant, et l’îlot reste ouvert pendant la saisie ou une conversion.
- **Minuteur visible** dans l’îlot fermé ; **détails** (RAM en Go, batterie en charge, vent, pluie) au survol des pastilles système et météo.
- **Animations réduites** (Réglages › Général) : ni ressorts, ni défilement, ni halo animé.
- **Sauvegarde** : exporter / importer tous les réglages, notes et rappels dans un fichier JSON.
- **Visite guidée** au premier lancement, message « nouveautés » après une mise à jour ; masquer l’îlot est mémorisé (mode « icône seule »).
- **Affichage CJK et cyrillique** : idéogrammes à la japonaise pour les morceaux japonais, polices de secours plus hautes non rognées, titres mal encodés (UTF-8 lu comme Windows-1252) réparés aussi pour le russe et le coréen.

## Animations (v0.9)

- **Dessin sur le GPU** : l’îlot est rendu par Direct2D dans une chaîne d’échange DXGI affichée par DirectComposition ; plus de copie de l’image par le processeur à chaque frame. Sans GPU utilisable (bureau à distance, pilote absent), retour automatique à l’ancien rendu.
- **Calé sur l’écran** : chaque frame est calculée pour l’instant exact où elle s’affichera (horloge de composition de Windows), à 60, 120 ou 144 Hz ; plus de saut au début des animations.
- **Ressorts « à la Apple »** résolus exactement (réponse + amortissement) : l’îlot s’élargit puis descend en s’ouvrant, se replie puis se resserre en se fermant, avec un léger rebond à l’ouverture seulement.
- **Ouverture** : le contenu grandit de 94 % à 100 %, passe du flou au net et apparaît de haut en bas.
- **Changement de page** : l’ancienne vue glisse et s’efface, la nouvelle arrive du côté de la navigation.
- **Éléments partagés** : la pochette de l’aperçu vole jusqu’à sa place, le minuteur de l’îlot fermé rejoint sa pastille.
- **Micro-interactions** : boutons qui s’enfoncent puis rebondissent, surbrillance qui glisse d’une icône du dock à l’autre, chiffres de l’horloge et du minuteur qui défilent, notification qui apparaît avec un petit rebond.
- **Barres de musique** pilotées par le niveau sonore réel de la sortie audio.
- « Animations réduites » (Réglages › Général) désactive tout cela.

## Confidentialité (v0.10)

Nouvelle page **Confidentialité** (icône bouclier dans le dock).

- **Qui utilise la caméra ou le micro** : nom de l’appli et depuis combien de temps (« Teams · 12 min »), plus l’activité récente. L’information vient directement de Windows : le moniteur d’activité caméra et les sessions audio des micros. Plus de PowerShell lancé toutes les 3 secondes, et les voyants s’allument presque aussitôt.
- **Alerte** : quand une appli allume la caméra ou le micro, l’îlot descend avec son nom (désactivable).
- **Couper la caméra** (Ctrl+Alt+K) : désactive « Autoriser les applis à accéder à la caméra ». Immédiat, sans droits admin ; une appli qui filme déjà peut continuer jusqu’à ce qu’elle relâche la caméra.
- **Désactiver l’appareil** : coupe la caméra dans le Gestionnaire de périphériques, même pour une appli qui filme. Windows demande l’accord administrateur à chaque fois. Les caméras infrarouges (Windows Hello) ne sont pas touchées.
- **Couper le micro partout** (Ctrl+Alt+M) : coupe tous les micros d’un coup ; un point rouge reste dans l’îlot fermé. Réactiver ne rallume que ceux que l’îlot a coupés (et le micro par défaut).
- **Miroir** : ta caméra en direct dans l’îlot, pour te vérifier avant un appel. Rien n’est enregistré ni envoyé ; la caméra s’éteint dès que tu quittes la page.
- **Masquer le privé en appel** : pendant un appel, le presse-papiers, les notes et les titres de rappels sont masqués ; un clic les affiche pour la durée de l’appel.
- **Invisible au partage d’écran** : l’îlot n’apparaît ni dans les partages d’écran, ni dans les enregistrements, ni dans les captures.
- Dans l’îlot fermé : point vert = utilisé, point rouge = micro coupé, caméra barrée = caméra coupée.

Note : Ctrl+Alt+M est aussi « Insérer un commentaire » dans Word ; tant que Rusty Island tourne, ce raccourci coupe le micro.

## Nouveautés 0.11

- **Étagère** (nouvelle icône du dock) : fais glisser des fichiers sur l’îlot, ils t’attendent ici. Fais-en glisser un vers un dossier, un mail ou un chat pour le déposer, ou « Tout copier » puis colle. Les fichiers restent à leur place : l’étagère ne garde que leur emplacement. Un seul fichier convertible propose toujours la conversion, comme avant.
- **Alertes système** : volume et luminosité dans l’îlot fermé, batterie faible (20 % et 10 %), chargeur branché ou débranché, capture d’écran enregistrée (un clic l’ouvre), connexion, coupure et VPN. Chacune se désactive dans Réglages › Plus.
- **Page Système** : réseau actuel (Wi-Fi, Ethernet, VPN) et batterie des écouteurs Bluetooth qui la donnent à Windows.
- **Compte à rebours de réunion** : un rappel dans moins de 10 minutes affiche son décompte dans l’îlot fermé.
- **2e horloge** : l’heure d’une autre ville à côté de la tienne, sur l’accueil (Réglages › Plus › En plus).
- **Note rapide** : Ctrl+Alt+N ouvre une nouvelle note, prête à taper.
- **Contrôle au clavier** : Ctrl+Alt+O. Tab ou les flèches pour se déplacer, Entrée pour appuyer, Échap pour revenir.
- **Raccourcis configurables** : Ctrl+Alt, Ctrl+Maj, Win+Alt ou aucun (Réglages › Plus). Les lettres restent I (masquer), M (micro), K (caméra), N (note), O (clavier).
- **Économie d’énergie** : avec l’économiseur de batterie de Windows (ou toujours), les animations deviennent sobres, le vu-mètre s’arrête et les micros sont vérifiés toutes les 3 s.
- **Suit la souris** : sur plusieurs écrans, l’îlot fermé va sur l’écran où se trouve la souris.
- **Historique gardé** : l’activité caméra et micro peut survivre à un redémarrage (7 jours, noms d’applis seulement).
- **Diagnostic et journal** (Réglages › Plus › Outils) : un rapport de ce qui marche ou non sur ce PC, et un journal des erreurs. Aucun des deux ne contient de titres, de textes, de noms de fichiers ou de réseau.
- **Mises à jour** : vérification une fois par semaine, ou à la demande. La version installée télécharge et installe la nouvelle version après ton accord, en vérifiant son empreinte SHA-256.

Liste de vérification à la main : [TESTS.md](TESTS.md).

### Signer l’application

Sans signature, SmartScreen bloque le premier lancement et la demande administrateur affiche « Éditeur inconnu ». Avec un certificat de signature de code :

```powershell
powershell -ExecutionPolicy Bypass -File installer\sign.ps1 -Thumbprint <empreinte du certificat>
```

Pour les versions publiées par GitHub, ajoute deux secrets au dépôt : `SIGN_CERT_PFX_BASE64` (le fichier .pfx en base64) et `SIGN_CERT_PASSWORD`. Le workflow signe alors l’application et l’installateur ; sans ces secrets, il fonctionne comme avant.

## Nouveautés 0.12

- **Nouveau menu du clic droit** sur l'icône près de l'horloge (ou dans la petite flèche ^). En haut, le logo et l'état de l'îlot. Ensuite, quatre tuiles : Plein écran, Épingler, Démarrage, Discret. Puis les curseurs **Volume** (un clic sur le haut-parleur coupe le son) et **Luminosité**, et une liste d'actions avec icônes. En bas, Masquer et Quitter. Le menu s'ouvre avec une petite animation, et sa hauteur s'adapte à chaque page. « Ouvrir une page » montre une grille des 12 pages.
- **Luminosité des écrans externes** par DDC/CI, le réglage interne de l'écran (celui de ses boutons), et des écrans de portable par WMI. Le curseur règle tous les écrans à la fois. Un écran qui ne répond pas affiche « Écrans non réglables depuis Windows ». Pour l'activer, il faut allumer l'option DDC/CI dans le menu de l'écran et le brancher directement sur la carte graphique, sans station d'accueil ni adaptateur.
- **Réunions de ton agenda.** Deux sources sont lues toutes les 5 minutes, en lecture seule. D'abord l'agenda Windows : les comptes ajoutés à Windows, à activer ou couper dans Réglages › Plus › Agenda Windows. Ensuite un lien iCal que tu colles via Calendrier › Agenda… (l'« adresse secrète au format iCal » d'Outlook, Google ou iCloud). L'îlot affiche un compte à rebours 10 minutes avant une réunion. Au début de la réunion, un toast propose **Rejoindre** quand elle a un lien Teams, Meet, Zoom, Webex, Whereby, Jitsi, Skype ou GoTo. Les jours avec réunion ont un point dans le calendrier. Les réunions récurrentes (quotidiennes, hebdomadaires, mensuelles) et leurs exceptions sont gérées, ainsi que les fuseaux horaires Windows et IANA.
- **Lecteur retravaillé.**
  - La pochette garde sa vraie forme : carrée pour un album, 16:9 pour une vidéo. Elle n'est plus jamais étirée.
  - Les bandes noires des miniatures YouTube sont retirées, et un Short (vidéo verticale) est recadré au centre au lieu d'être écrasé.
  - Au changement de morceau, la pochette passe de l'une à l'autre en fondu et son cadre change de largeur en douceur.
  - Les hashtags en fin de titre (#shorts #gaming…) sont masqués, et un titre trop long s'efface en fondu sur les bords au lieu d'être coupé au milieu d'une lettre.
  - Sans paroles, la deuxième ligne montre la chaîne ou l'artiste en gris plutôt que « Paroles introuvables ».
  - La barre de lecture avance sans à-coups (elle lisse les corrections de position des navigateurs) et s'épaissit en douceur au survol. Une poignée apparaît, et une zone claire montre où un clic t'amènerait. On peut maintenant la **faire glisser** : les temps suivent pendant le glissement, et la lecture va à cet endroit au relâchement. À droite, le temps restant s'affiche (-0:33).- **Logo dans l'application.** `ilot.exe` contient maintenant son icône et sa fiche de version (Propriétés › Détails). L'Explorateur, la barre des tâches, le Gestionnaire des tâches et l'icône près de l'horloge affichent le logo, net à 100, 125, 150 et 200 %.
- **Microsoft Store.** `installer\msix\build-msix.ps1` fabrique `ilot-x64.msix`. Installée depuis le Store, l'appli utilise la tâche de démarrage de Windows et laisse le Store gérer les mises à jour.

### Publier sur le Microsoft Store

1. Crée un compte développeur sur Partner Center (https://partner.microsoft.com/dashboard), puis réserve le nom « Rusty Island ».
2. Dans *Gestion du produit › Identité du produit*, relève **Package/Identity/Name**, **Package/Identity/Publisher** et **PublisherDisplayName**.
3. Compile, puis fabrique le paquet avec ces valeurs :

```powershell
cargo build --release
```

```powershell
powershell -ExecutionPolicy Bypass -File installer\msix\build-msix.ps1 -IdentityName "<Name>" -Publisher "<Publisher>" -PublisherName "<PublisherDisplayName>"
```

4. Envoie `ilot-x64.msix` dans la soumission. Le Store le signe lui-même, aucun certificat n'est nécessaire. Deux autorisations demandent une justification lors de la soumission : `runFullTrust` (c'est une appli de bureau) et `allowElevation` (la demande administrateur de « Désactiver la caméra »).

### Mises à jour par GitHub

Les mises à jour cherchent les versions publiées sur `GogoChad/rusty-island`. Pour publier la 0.12, envoie tout le dossier sur le dépôt, y compris `assets/` et `build.rs`, puis crée le tag `v0.12.0` : le workflow fabrique l'installateur et l'attache à la release.
