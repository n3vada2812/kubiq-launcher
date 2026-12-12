// What changed in each version, shown once in the "Neu in Kubiq" window after an update.
// Texts are German keys (translated with t() like everything else, English in i18n/en.ts).
// Write it like you'd tell a friend: what you can now do, not buzzwords. 3–5 points.
export const CHANGELOG: Record<string, string[]> = {
  "0.11.3": [
    "Freunde gibt's jetzt auch im Browser: unter Freunde auf „Im Browser nutzen“, schon bist du auf der Website angemeldet, auch am Handy.",
    "Wer nur auf der Website ist, steht bei Freunden als „Auf der Website“.",
  ],
  "0.11.2": [
    "Die Kubiq-Client-Seite ist neu: großes Bild über die ganze Breite, Logo in der Mitte, breiter Spielen-Knopf mit Version dran.",
    "Als Hintergrund kommt dein neuester Screenshot aus dem Client (F2 im Spiel), sonst eine Block-Landschaft.",
  ],
  "0.11.1": [
    "Filter und Kategorien stehen jetzt rechts, jeder Block lässt sich einklappen.",
    "Entdecken startet jetzt bei Modpacks, die stehen auch als Erstes oben.",
  ],
  "0.11.0": [
    "Neu: Freunde. Füg Leute über ihren Minecraft-Namen hinzu, schreibt euch direkt im Launcher und seht, wer gerade spielt.",
    "Kein extra Passwort: Kubiq meldet dich mit deinem Minecraft-Account an. Blockieren und Melden sind mit drin.",
    "Die Client-Seite zeigt jetzt echte Infos statt Spruch, und welche Freunde gerade im Kubiq Client sind.",
  ],
  "0.10.8": [
    "Discord-Status ist jetzt immer an und zeigt auch „Im Launcher“, wenn du gerade nichts spielst.",
  ],
  "0.10.7": [
    "Discord-Status: deine Freunde sehen auf Discord, was du gerade spielst. Ausschalten geht in den Einstellungen.",
  ],
  "0.10.6": [
    "Kubiq redet jetzt lockerer: Texte im ganzen Launcher klingen weniger nach Roboter.",
    "Im Seitenpanel steht „Mod-Check“ nur noch, wenn wirklich was nicht passt.",
    "Die Zahlenzeile unter „Bibliothek“ ist weg, alles viel ruhiger.",
    "Neu in der Seitenleiste: „Discord“ bringt dich direkt auf unseren Discord-Server.",
  ],
  "0.10.4": [
    "Neue Bibliothek: Symbole mit Namen darunter, ein Klick wählt aus, rechts stehen Spielen und alle Aktionen. Doppelklick oder Enter startet.",
  ],
  "0.10.3": [
    "Kacheln in der Bibliothek sind aufgeräumt: Loader und Version, Anzahl der Mods und wann du zuletzt gespielt hast, nichts wird mehr abgeschnitten.",
    "Keine Punkte und Plaketten mehr: wenn das Spiel läuft, sagt es der Knopf selbst.",
    "Neue Instanz ist wieder ganz einfach: Loader wählen, Version aus der Liste, fertig. Keine Bildkarten mehr.",
  ],
  "0.10.1": [
    "Aufgeräumt: die Seite Versionen und der große Kasten oben in der Bibliothek sind weg.",
    "Ein paar Texte, die auf Englisch noch deutsch waren, sind jetzt übersetzt.",
  ],
  "0.10.0": [
    "Neue Seite Versionen: jedes große Update als Bild, mit kurzer Beschreibung, und gleich eine Instanz damit erstellen.",
    "Bibliothek: oben groß die zuletzt gespielte Instanz zum Weiterspielen.",
    "Neue Tabs Texturen und Shader in jeder Instanz: ansehen, ein- und ausschalten, löschen.",
    "Deine Statistik über alle Instanzen, Tage in Folge und Meilensteine. Dazu eine Glocke für alle Mitteilungen.",
    "Kubiq Client: Extras wie Controller und Voice Chat per Schalter, festes Menü, und Mit Freunden spielen im Pause-Menü.",
    "Entdecken: Kategorien als Liste links, Kacheln oder Liste.",
  ],
  "0.9.2": [
    "Das Glas-Design ist weg: Kubiq sieht wieder ruhig und fest aus, dunkel oder hell.",
    "Neue Instanz: Versionskarten mit dem Namen jedes Updates, und jede Instanz bekommt das Bild ihres Updates.",
    "Statistik pro Instanz: Sitzungen, aktive Tage, wann du spielst, Spielzeit pro Tag und deine Server.",
    "Entdecken zeigt, welche Mods schon im Kubiq Client stecken.",
  ],
  "0.9.0": [
    "CurseForge in Entdecken: Mods, Ressourcenpakete und Shader suchen und mit einem Klick installieren (Filter → Quelle).",
    "Ordner in der Bibliothek: Instanzen über das Kachel-Menü oder die Auswahl in Ordner sortieren.",
    "Speicherplatz-Übersicht in den Einstellungen: was wie viel Platz braucht, alte Logs mit einem Klick weg.",
    "„Was ist neu“ bei Mod-Updates: die Notizen des Autors direkt im Mod-Fenster.",
    "Mod-Liste als Link teilen: Freunde sehen sie im Browser, Kubiq liest sie mit „Code einfügen“.",
  ],
  "0.8.3": [
    "Der Mod-Check zählt mitgelieferte Bibliotheken jetzt wie Minecraft: kein falsches Rot mehr bei Create und Co.",
    "Ist eine benötigte Mod zu alt, holt ein Klick die passende neue Version.",
    "„Alle installieren“ bei den FPS-Tipps läuft ruhig durch und zeigt, wie weit es ist.",
  ],
  "0.8.2": [
    "„Nach Updates suchen“ in den Einstellungen installiert ein gefundenes Update jetzt direkt, ohne Neustart von Kubiq.",
    "Mod-Symbole in Entdecken: Pixel-Logos wie Fabric API sind scharf, und das Banner scheint nicht mehr durch.",
  ],
  "0.8.1": [
    "Eigene Auswahllisten statt der Windows-Listen, mit Suche bei langen Listen wie den Minecraft-Versionen.",
    "Eingabefelder, Häkchen und Schieberegler passen jetzt zum Glas-Design.",
    "Alle Fenster haben dasselbe Glas, und Titelbilder kommen nur noch in Farben, die zu Lila passen.",
  ],
  "0.8.0": [
    "Entdecken hat jetzt Filter: Minecraft-Version, Loader und Kategorien wie Abenteuer oder Magie.",
    "Arbeitsspeicher aufs MB genau einstellen, und für jede Instanz einen eigenen Wert (Werkzeuge).",
    "Bevor eine Mod installiert wird, probiert Kubiq sie aus und fragt, wenn sie etwas kaputt machen würde.",
    "Der Server-Generator erkennt mehr reine Client-Mods und warnt bei verdächtigen.",
    "Pixel-Symbole wie das von Fabric API sind jetzt scharf statt verschwommen.",
  ],
  "0.7.0": [
    "Die Kacheln zeigen, wenn Mod-Updates bereitliegen.",
    "Mod-Profile: speichere, welche Mods an sind (z. B. PvP oder Bauen), und schalte mit einem Klick um.",
    "Nach einem Absturz kopiert „Hilfe holen“ einen Bericht ohne deinen Namen, fertig für Discord.",
    "Der Mod-Check erkennt jetzt, wenn zwei Mods dieselbe Stelle in Minecraft ersetzen, und lernt neue Konflikte online dazu.",
    "Auf Wunsch sichert Kubiq deine Welten vor dem Spielen (Einstellungen).",
  ],
  "0.6.0": [
    "Strg+K öffnet die Schnellsuche: Instanzen, Seiten und Mods, ohne zu klicken.",
    "Instanzen lassen sich im Kachel-Menü duplizieren, zum gefahrlosen Ausprobieren.",
    "Spielzeit pro Instanz, Screenshots pro Instanz und Ping für deine Server.",
    "Mod-Dateien (.jar) einfach auf eine Instanz ziehen: Kubiq installiert und prüft sie.",
    "Kubiq Client: Menü im Glas-Look und dieselbe Schrift wie im Launcher.",
  ],
  "0.5.0": [
    "Neues Glas-Design als Standard, dunkel oder hell (Einstellungen → Design).",
    "Ruhigere Animationen, Suchfelder mit ×, Fortschrittsbalken beim Update.",
  ],
};
