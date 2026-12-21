# Vérifier Rusty Island en 10 minutes

Ce que les tests automatiques ne peuvent pas faire à ta place : chaque point demande un vrai appel, une vraie caméra ou un vrai réglage Windows. Coche au fur et à mesure. Si un point échoue, lance d’abord **Réglages › Plus › Diagnostic**, puis ouvre **Journal** : les deux fichiers peuvent être joints à un rapport de bug (ils ne contiennent ni titres, ni textes, ni noms de réseau).

## Confidentialité (page bouclier)

- [ ] **Miroir** : clique sur Miroir. Ton image apparaît, retournée comme dans un miroir. Quitte la page : le voyant de la caméra s’éteint.
- [ ] **Alerte** : ouvre l’appli Caméra de Windows. L’îlot descend avec « Caméra · caméra allumée ». Ferme-la : le point vert disparaît en une seconde environ.
- [ ] **Couper la caméra** (bouton « Couper » ou Ctrl+Alt+K) : ouvre l’appli Caméra. Elle doit dire que l’accès est bloqué. Rallume ensuite avec Ctrl+Alt+K.
- [ ] **Désactiver l’appareil** : clique sur « Désactiver » et accepte la demande administrateur. L’appli Caméra ne trouve plus de caméra. Clique sur « Réactiver » et accepte : elle revient. (Windows Hello continue de marcher.)
- [ ] **Micro coupé partout** (Ctrl+Alt+M) : lance l’Enregistreur vocal. Le niveau reste plat et un point rouge apparaît dans l’îlot fermé. Ctrl+Alt+M encore : le son revient.
- [ ] **Invisible au partage d’écran** : active l’option, fais une capture avec Win+Maj+S. L’îlot n’y apparaît pas.
- [ ] **Masquer le privé en appel** : pendant un appel (Teams, Discord…), le presse-papiers et les notes affichent des barres grises.
- [ ] **Historique gardé** (Réglages › Plus) : active-le, ouvre puis ferme l’appli Caméra, redémarre l’îlot. « Activité récente » la montre encore.

## Nouveautés 0.11

- [ ] **Étagère** : fais glisser deux fichiers de l’Explorateur sur l’îlot. Ils apparaissent sur la page Étagère. Fais glisser l’un d’eux vers le Bureau : il y est copié. « Tout copier » puis Ctrl+V dans un dossier : les fichiers y sont collés.
- [ ] **Volume** : change le volume avec les touches du clavier. L’îlot fermé affiche une barre et le pourcentage.
- [ ] **Luminosité** (portable seulement) : change la luminosité. L’îlot affiche le niveau.
- [ ] **Batterie** (portable) : débranche le chargeur, « Sur batterie · xx % » s’affiche. Rebranche, « En charge » s’affiche.
- [ ] **Captures d’écran** : Win+Impr. écran. « Capture d’écran enregistrée » s’affiche ; un clic ouvre l’image.
- [ ] **Réseau** : active ou coupe ton VPN, ou débranche le Wi-Fi. L’îlot le signale. La page Système montre le réseau.
- [ ] **Écouteurs** : connecte un casque Bluetooth qui donne son niveau de batterie à Windows. La page Système affiche son nom et son niveau (peut prendre une minute).
- [ ] **Contrôle au clavier** (Ctrl+Alt+O) : un anneau violet entoure un bouton. Tab et les flèches le déplacent, Entrée appuie, Échap revient en arrière.
- [ ] **Note rapide** (Ctrl+Alt+N) : l’îlot s’ouvre sur une nouvelle note, prête à taper.
- [ ] **Réunion** : ajoute un rappel dans 5 minutes (page Calendrier). L’îlot fermé affiche le compte à rebours.
- [ ] **2e horloge** (Réglages › Plus › En plus) : choisis Tokyo. L’heure de Tokyo apparaît à gauche de l’heure, sur l’accueil.
- [ ] **Suit la souris** (deux écrans) : choisis « Suit la souris », passe la souris sur l’autre écran. L’îlot fermé le rejoint.
- [ ] **Économie d’énergie** : active l’économiseur de batterie de Windows. « actif » s’affiche dans Réglages › Plus et les animations deviennent sobres.
- [ ] **Raccourcis** : choisis Ctrl+Maj. Ctrl+Maj+M coupe le micro, Ctrl+Alt+M ne fait plus rien (pratique avec Word).
- [ ] **Mises à jour** : Réglages › Plus › Mises à jour. Version installée : une fenêtre dit si une version plus récente existe et propose de l’installer. Copie portable : la ligne Outils affiche le résultat.

## Nouveautés 0.12

- [ ] **Menu** : clic droit sur l'icône Rusty Island (près de l'horloge, ou dans la petite flèche ^). Le menu s'ouvre en fondu près de l'icône. Chaque tuile change d'état au clic. « Ouvrir une page » montre la grille, puis ‹ revient en arrière. Échap ferme le menu.
- [ ] **Volume** : fais glisser le curseur, le son change. Un clic sur le haut-parleur coupe le son, un second le remet.
- [ ] **Luminosité** : fais glisser le curseur. L'écran change en environ 0,2 s. S'il affiche « Écrans non réglables depuis Windows », allume DDC/CI dans le menu de l'écran, puis relance l'îlot.
- [ ] **Agenda Windows** : crée une réunion dans 12 minutes dans un agenda relié à Windows. Moins de 5 minutes plus tard, l'îlot affiche le compte à rebours, puis « ça commence » et Rejoindre.
- [ ] **Lien iCal** : Calendrier › Agenda…, colle l'adresse secrète iCal, puis Entrée. « Lié · n réunion(s) » s'affiche, et les jours de réunion ont un point.
- [ ] **Lecteur** : lance une vidéo YouTube. La miniature apparaît en 16:9, sans bandes noires, et le titre sans hashtags. Fais glisser la barre de lecture : la poignée suit la souris et la vidéo saute à l'endroit relâché. Passe ensuite à une musique : le cadre redevient carré en fondu.
- [ ] **Logo** : l'icône de `ilot.exe` dans l'Explorateur, dans le Gestionnaire des tâches et près de l'horloge. Clic droit sur `ilot.exe`, Propriétés › Détails : version 0.12.0.
## Si quelque chose ne va pas

`ilot.exe --diagnose` vérifie, sans rien modifier, tout ce dont l’îlot a besoin : dessin, carte graphique, lecture en cours, caméra, micros, volume, réseau, raccourcis. Le rapport est dans `%APPDATA%\rusty-island-diagnostic.txt` et le journal dans `%APPDATA%\rusty-island-log.txt`.
