<div align="center">

<img src="docs/images/banner.png" alt="Rusty Island : une Dynamic Island pour Windows" width="100%">

<br>

<a href="https://github.com/GogoChad/rusty-island/releases/latest"><img src="https://img.shields.io/github/v/release/GogoChad/rusty-island?style=for-the-badge&label=version&color=7c5cff&labelColor=1b1530" alt="Dernière version"></a>
<a href="https://github.com/GogoChad/rusty-island/releases"><img src="https://img.shields.io/github/downloads/GogoChad/rusty-island/total?style=for-the-badge&label=t%C3%A9l%C3%A9chargements&color=7c5cff&labelColor=1b1530" alt="Téléchargements"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=for-the-badge&logo=windows11&logoColor=white&labelColor=1b1530" alt="Windows 10 et 11">
<img src="https://img.shields.io/badge/Rust-natif-CE422B?style=for-the-badge&logo=rust&logoColor=white&labelColor=1b1530" alt="Écrit en Rust">

<h3>L'encoche que ton PC n'a jamais eue : musique, paroles, réunions et confidentialité en haut de l'écran.</h3>

<a href="https://github.com/GogoChad/rusty-island/releases/latest/download/ilot-setup-x64.exe"><img src="https://img.shields.io/badge/T%C3%A9l%C3%A9charger%20pour%20Windows-ilot--setup--x64.exe-7c5cff?style=for-the-badge&logo=windows11&logoColor=white" alt="Télécharger pour Windows" height="42"></a>

<sub>Gratuit · installateur de 2,7 Mo · sans droits admin · français et anglais</sub>

<br><br>

**[Fonctionnalités](#-fonctionnalités)** · **[Installation](#-installation)** · **[Raccourcis](#%EF%B8%8F-gestes-et-raccourcis)** · **[Confidentialité](#-confidentialité)** · **[Compiler](#%EF%B8%8F-compiler)** · **[Nouveautés](CHANGELOG.md)** · **[English](README.md)**

</div>

<br>

## ✨ Pourquoi Rusty Island

Rusty Island est une petite capsule noire en haut de ton écran. Survole-la : elle s'ouvre sur ce que tu écoutes, les paroles, ta prochaine réunion, un minuteur et les applis qui utilisent ta caméra. Éloigne la souris : elle se replie.

<table>
<tr>
<td width="33%" valign="top">

**🪶 Légère**<br>
<sub>Un seul exécutable natif de 1,3 Mo. Ni Electron, ni page web, ni service en arrière-plan.</sub>

</td>
<td width="33%" valign="top">

**🎞️ Fluide**<br>
<sub>Dessinée sur le GPU avec Direct2D. Chaque image est calée sur la fréquence de ton écran (60, 120 ou 144 Hz) et animée par de vrais ressorts.</sub>

</td>
<td width="33%" valign="top">

**🔒 Discrète**<br>
<sub>Tout reste sur ton PC. Elle peut rester invisible aux partages d'écran et masque le texte privé pendant les appels.</sub>

</td>
</tr>
</table>

<br>

## 🎵 Fonctionnalités

### La musique, bien faite

<img src="docs/images/home.png" alt="L'îlot ouvert pendant la lecture d'un morceau" width="100%">

- Marche avec **toutes les applis des contrôles multimédias de Windows** : Spotify, navigateurs (YouTube, SoundCloud…) et la plupart des lecteurs.
- **La pochette garde sa vraie forme** : carrée pour un album, 16:9 pour une vidéo. Les bandes noires des miniatures YouTube sont retirées et les Shorts sont recadrés, jamais écrasés.
- **Une barre de lecture qu'on fait glisser.** Elle suit la lecture sans à-coups, montre une poignée sous la souris et le temps restant à droite.
- Les barres de musique **suivent le vrai niveau sonore**, et les `#hashtags` ajoutés par les sites vidéo sont masqués.
- Minuteurs rapides, CPU / RAM / GPU, météo, et un dock qui ouvre chaque page.

### Des paroles qui défilent en direct

<img src="docs/images/lyrics.png" alt="Page des paroles synchronisées" width="100%">

- **Paroles synchronisées** de [LRCLIB](https://lrclib.net), remplies **mot à mot** quand elles ont le minutage des mots.
- Une **cascade à ressorts** qui suit le chant, et un halo aux couleurs de la pochette.
- **Romanisation** du japonais (kanji compris, lus hors ligne par Windows), du coréen et du russe / ukrainien.
- Clic sur une ligne pour y aller, clic droit pour la copier, décalage de ±0,5 s mémorisé par morceau.

### Petite quand il le faut

<img src="docs/images/compact.png" alt="L'îlot fermé avec un minuteur, et l'aperçu d'un nouveau morceau" width="100%">

Fermé, l'îlot montre l'heure et le minuteur en cours. Il descend un instant pour un nouveau morceau, le volume et la luminosité, la batterie faible, le chargeur, les captures d'écran, le réseau et les réunions qui approchent. Il se fait oublier en plein écran, en présentation et pendant les appels.

### Ta journée d'un coup d'œil

<img src="docs/images/calendar.png" alt="Page calendrier avec réunions" width="100%">

- Les réunions de l'**agenda Windows** (tes comptes Outlook, Google ou iCloud) ou d'un **lien iCal privé**, avec les répétitions, les exceptions et les fuseaux horaires.
- Un compte à rebours 10 minutes avant, puis un bouton **Rejoindre** pour Teams, Meet, Zoom, Webex et d'autres.
- **Des rappels en langage courant** : *« appeler maman dans 20 min »*, *« dentiste demain 9h30 »*, *« 18h30 sport »*. Reportables depuis la notification.

### Caméra et micro sous contrôle

<img src="docs/images/privacy.png" alt="Page confidentialité" width="100%">

- Vois **quelle appli utilise ta caméra ou ton micro**, et depuis combien de temps.
- **Coupe la caméra** (`Ctrl+Alt+K`) ou **tous les micros** (`Ctrl+Alt+M`) d'une touche.
- Un **miroir** pour te vérifier avant un appel. Rien n'est enregistré.

<table>
<tr>
<td width="50%" valign="top">

### Un vrai menu

<img src="docs/images/menu.png" alt="Menu de l'icône" width="100%">

Clic droit sur l'icône près de l'horloge : interrupteurs, curseurs de **volume et de luminosité** (écrans externes par DDC/CI), accès aux pages et choix de l'écran.

</td>
<td width="50%" valign="top">

### Clair, sombre, à ton goût

<img src="docs/images/light.png" alt="Thème clair" width="100%">

Trois thèmes, trois vitesses d'animation et un mode *Animations réduites*. L'économiseur de batterie la rend encore plus légère. L'interface existe en français et en anglais.

<br>

**Et aussi :** météo (Open-Meteo), notes, historique du presse-papiers, une **étagère** pour garder les fichiers glissés, un convertisseur de fichiers et de liens (FFmpeg / yt-dlp), stats système, batterie des écouteurs Bluetooth, deuxième horloge, et Chat en un clic avec Claude, Gemini ou DeepSeek.

</td>
</tr>
</table>

<details>
<summary><b>Plus de captures</b></summary>
<br>
<img src="docs/images/music.png" alt="Page musique" width="100%">
<img src="docs/images/weather.png" alt="Page météo" width="100%">
</details>

<br>

## 📦 Installation

1. Télécharge **[`ilot-setup-x64.exe`](https://github.com/GogoChad/rusty-island/releases/latest/download/ilot-setup-x64.exe)** depuis la dernière version.
2. Lance-le. Il s'installe pour ton compte seulement, sans droits administrateur.
3. L'îlot apparaît en haut de ton écran principal. Survole-le.

> [!NOTE]
> L'installateur n'est pas encore signé. Si SmartScreen affiche *« Windows a protégé votre ordinateur »*, clique sur **Informations complémentaires → Exécuter quand même**.

**Mises à jour :** Rusty Island vérifie GitHub une fois par semaine (ou à la demande depuis le menu). Il n'installe une nouvelle version qu'après ton accord, et vérifie d'abord son empreinte SHA-256.

**Configuration :** Windows 10 ou 11, 64 bits. Pour le convertisseur, installe si tu veux `yt-dlp` et FFmpeg (`winget install yt-dlp.yt-dlp`).

<br>

## ⌨️ Gestes et raccourcis

| Geste | Effet |
|---|---|
| Survoler l'îlot | L'ouvrir |
| Molette dessus | Régler le volume |
| Faire glisser l'îlot fermé | Le déplacer · un coup vers le haut le masque |
| Déposer des fichiers dessus | Les garder sur l'étagère, ou les convertir |
| Clic droit sur une page | Revenir à l'accueil |
| Clic droit sur l'icône | Ouvrir le menu |

| Raccourci | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>I</kbd> | Afficher / masquer l'îlot |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>M</kbd> | Couper / remettre tous les micros |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>K</kbd> | Couper / rallumer la caméra |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>N</kbd> | Nouvelle note |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>O</kbd> | Contrôle au clavier (Tab, flèches, Entrée, Échap) |

<sub>La combinaison peut devenir Ctrl+Maj ou Win+Alt, ou être désactivée, dans Réglages › Plus.</sub>

<br>

## 🔒 Confidentialité

Tes notes, rappels, presse-papiers et réglages restent **uniquement sur ton PC**. L'îlot ne contacte internet que pour ceci :

| Service | Pourquoi | Ce qui est envoyé |
|---|---|---|
| [LRCLIB](https://lrclib.net) | Paroles | Titre, artiste et durée du morceau en cours |
| [Open-Meteo](https://open-meteo.com) | Météo | La ville que tu as choisie |
| GitHub | Vérification hebdomadaire des mises à jour | Rien de personnel |
| Ton lien iCal | Réunions (facultatif) | Rien : il est seulement téléchargé |

Le diagnostic et le journal intégrés ne contiennent jamais de titres, de textes, ni de noms de fichiers ou de réseaux.

<br>

## 🛠️ Compiler

```powershell
git clone https://github.com/GogoChad/rusty-island
cd rusty-island
cargo build --release --locked
```

L'appli est `target\release\ilot.exe`. Lance-la avec `--diagnose` pour un bilan de ce PC en lecture seule, enregistré dans `%APPDATA%\rusty-island-diagnostic.txt`.

<details>
<summary><b>Installateur, signature, Microsoft Store</b></summary>
<br>

**Installateur** (Inno Setup 6) :

```powershell
winget install JRSoftware.InnoSetup
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DAppVersion=0.12.0 installer\ilot.iss
```

**Publier une version :** augmente `version` dans `Cargo.toml` et pousse le tag correspondant (`v0.12.0`). GitHub Actions compile l'appli et l'installateur, puis les joint à la release. Ajoute les secrets `SIGN_CERT_PFX_BASE64` et `SIGN_CERT_PASSWORD` pour les signer.

**Microsoft Store :** `installer\msix\build-msix.ps1` fabrique `ilot-x64.msix` avec ton identité Partner Center (`-IdentityName`, `-Publisher`, `-PublisherName`). Le Store le signe lui-même. Installée par le Store, l'appli démarre via une tâche de démarrage Windows et se met à jour par le Store.

</details>

<br>

<div align="center">

**[Nouveautés](CHANGELOG.md)** · **[Liste de tests](TESTS.md)** · **[Signaler un bug](https://github.com/GogoChad/rusty-island/issues)**

<sub>Fait avec 🦀 Rust et Direct2D. Paroles par LRCLIB, météo par Open-Meteo.</sub>

</div>
