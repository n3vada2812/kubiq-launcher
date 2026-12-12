# Ideen für Kubiq

Sammlung von Ideen, die noch nicht gebaut sind. Erledigtes fliegt hier raus.

## Gerade dran
- CurseForge-Mods in Entdecken (wartet auf volle Freischaltung des API-Schlüssels)

## Später (2026-12-12 gemerkt)
- **Linux-Version**: baut GitHub Actions kostenlos mit.
- **Discord-Status**: „Spielt Kubiq Client 1.21.11“ mit Kubiq-Logo.
- Update-Hinweis auf den Kacheln, Mod-Profile pro Instanz, Welt-Backup vor dem Spielen,
  Konfliktliste online, Mixin-Konflikte erkennen, „Hilfe holen“-Bericht nach Abstürzen.

## Optik
- Erledigt: helles Design, Mod-Icons im Instanz-Banner, leere Zustände mit Block-Zeichnungen,
  Hinweise unten rechts, Spielen-Knopf als Fortschrittsring, Platzhalter-Karten beim Laden,
  Insel baut sich bei neuer Instanz auf, Mod-Check-Ergebnis blendet ein. Animationen sind
  standardmäßig an und lassen sich in den Einstellungen ausschalten.
13. **Skin-Kopf als Avatar** unten links (sobald der Microsoft-Login geht).

## Neue Ideen (2026-12-11, Richtung Lunar)
1. **Direkt beitreten**: Server aus `servers.dat` und Welten als Karten auf der Client-Seite, ein Klick
   startet das Spiel direkt im Server/in der Welt (Minecraft-Startoption Quick Play; bei Schnellstart
   schreibt der Launcher eine Datei, die der Client-Mod liest und dann beitritt).
2. **Screenshot-Galerie**: `minecraft/screenshots` als Raster, groß ansehen, kopieren, Ordner öffnen.
3. **Spielzeit**: pro Instanz und Client mitzählen („diese Woche 6 Std.“), auf der Client-Seite zeigen.
4. **Ressourcenpakete und Shader** über Modrinth suchen und installieren (gleiche API wie Mods).
5. **Discord-Status** („Spielt Kubiq Client · Hypixel“), kostenlos über Discord Rich Presence.
6. **Neuigkeiten-Karte**: „Neu im Kubiq Client 0.12“ nach einem Update, einmal sichtbar.
7. **Profile pro Server**: z. B. „PvP“ (HUD mit CPS/Rüstung) und „Bauen“ (Koordinaten, Uhr), im Launcher wählbar.
8. **Live-Anzeige**: während das Spiel läuft RAM und FPS auf der Client-Seite.
9. **3D-Skin-Vorschau** im Kontobereich (Skin ist öffentlich über die Mojang-API abrufbar).

Erledigt davon (2026-12-11): 1 Direkt beitreten, 4 Ressourcenpakete + Shader. Dazu: Manager (Favoriten, eigene Packs,
Fadenkreuze, Skins) und Teilen per Code.

## Noch mehr Ideen (2026-12-11, nach dem Manager)
1. **Pack-Abgleich mit Freunden**: Freund schickt Code, Kubiq zeigt „dir fehlen 3 Mods, 2 sind älter“ und gleicht mit einem Klick an.
2. **Kubiq-Link statt Code**: `kubiq://`-Link (Deep Link) öffnet den Launcher direkt beim Import-Fenster.
3. **Skin-Rotation**: Lieblings-Skins wechseln automatisch (täglich / bei jedem Start).
4. **Fadenkreuz pro Server**: z. B. Punkt auf PvP-Servern, Kreuz beim Bauen; der Client wählt nach Server-Adresse.
5. **Mod-Steckbrief**: Ein Satz „was macht die Mod“ auf Deutsch über jeder Mod in der Instanz (aus Modrinth, gekürzt).
6. **Sitzungs-Rückblick** nach dem Spielen: Spielzeit, Welten, Abstürze, FPS-Schnitt (aus Kubiq Client).
7. **Speicherplatz-Aufräumer**: zeigt, was Platz frisst (alte Backups, Logs, doppelte Mods in Instanzen) und räumt mit Klick auf.
8. **Instanz-Notizen**: kleine Notiz pro Instanz („Seed: …, Server-IP: …, mit Tim spielen“).
9. **Update-Ampel** auf der Bibliothek: Punkt an Instanzen mit Mod-Updates.
10. **Kopieren zwischen Instanzen**: Mods, Welten, Optionen (Tasten, Grafik) von Instanz A nach B.
11. **Tastenbelegung-Vorlagen**: eigene options.txt-Tastenbelegung einmal speichern, in jede neue Instanz übernehmen.
12. **Kubiq-Profilkarte**: kleines Bild mit Skin, Lieblings-Fadenkreuz und Pack, zum Teilen (ohne Konto-Daten).

## Später / braucht etwas vom Besitzer
- Microsoft-Login fertig machen: Mojang-Freigabe beantragen (aka.ms/mce-reviewappid), Client-ID steht in `auth.rs`.
- CurseForge-Mods und -Modpacks: braucht einen kostenlosen API-Key (console.curseforge.com), `allowModDistribution` beachten.
- Auto-Update für Kubiq: braucht ein GitHub-Repo + Signatur-Schlüssel.
- Eigenes „Kubiq-Paket“ (Ein-Klick-Instanz mit kuratierten Performance-Mods, abwählbar), Idee von OneClient.
- Eigene Fabric-Mod (HUD / Einstellungsmenü im Spiel): großes Extra-Projekt.

## Bewusst nicht
- Skins/Capes ändern (braucht Mojang-Freigabe, passt nicht zum Mod-Fokus).
- Cosmetics für andere sichtbar (Server-Kosten, Moderation).
- Alles, was auf Servern einen unfairen Vorteil gibt (Spielerradar, Auto-Clicker).
- KI-Crash-Analyse, P2P-Sync, Community-Datenbank, In-Game-Sandbox, Rezept-/Loot-Fixes,
  Tick-Profiler pro Mod, Asset-Dedup, Shader-Pre-Caching.
