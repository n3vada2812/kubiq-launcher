package app.kubiq.client.ui;

import java.util.Map;

import net.minecraft.client.Minecraft;

/**
 * German / English for the Kubiq Client's own texts. Follows Minecraft's language setting:
 * "de_*" (de_de, de_at, de_ch) = German, everything else English.
 *
 * Same idea as the launcher: the German texts stay where they are written (module names,
 * setting names, ...), and this map gives the English one. They are translated when drawn,
 * not when created, so switching the language in Minecraft's options applies right away.
 * Texts built with numbers use {@link #tr(String, String)} with both versions inline.
 */
public final class Lang {
	private Lang() {}

	public static boolean german() {
		Minecraft mc = Minecraft.getInstance();
		// Early in startup options may not exist yet: German was the original, but the base is English.
		return mc != null && mc.options != null && mc.options.languageCode != null && mc.options.languageCode.startsWith("de");
	}

	/** The text in the current language. Unknown texts (names like "Lithium") stay as they are. */
	public static String tr(String de) {
		if (de == null || german()) return de;
		return EN.getOrDefault(de, de);
	}

	/** For texts with numbers in them: both versions written at the call site. */
	public static String tr(String de, String en) {
		return german() ? de : en;
	}

	private static final Map<String, String> EN = Map.ofEntries(
		Map.entry("Mit Freunden spielen", "Play with friends"),
		// Friends (screen/FriendsScreen.java, social/Social.java)
		Map.entry("Freunde", "Friends"),
		Map.entry("Minecraft-Name", "Minecraft name"),
		Map.entry("Nachricht", "Message"),
		Map.entry("Nachricht …", "Message …"),
		Map.entry("Anfragen", "Requests"),
		Map.entry("Gesendet", "Sent"),
		Map.entry("Ja", "Yes"),
		Map.entry("Nein", "No"),
		Map.entry("Adresse kopieren", "Copy address"),
		Map.entry("Adresse kommt …", "Getting address …"),
		Map.entry("Die Welt konnte nicht geöffnet werden.", "Could not open the world."),
		Map.entry("Adresse kopiert: ", "Address copied: "),
		Map.entry(" Schick sie deinen Freunden.", " Send it to your friends."),
		// Categories (core/Category.java)
		Map.entry("Anzeigen im Spiel: FPS, Tasten, Rüstung …", "On-screen displays: FPS, keys, armor …"),
		Map.entry("Grafik", "Graphics"),
		Map.entry("Wie die Welt aussieht und gezeichnet wird", "How the world looks and is drawn"),
		Map.entry("Leistung", "Performance"),
		Map.entry("Mehr FPS, weniger Ruckler, weniger Speicher", "More FPS, fewer stutters, less memory"),
		Map.entry("Steuerung", "Controls"),
		Map.entry("Zoom, Sprinten, Tasten", "Zoom, sprinting, keys"),
		Map.entry("Netzwerk", "Network"),
		Map.entry("Verbindung, Server, mit Freunden spielen", "Connection, servers, playing with friends"),
		// Shared settings (core/Module.java, hud/HudModule.java, hud/HudStyle.java)
		Map.entry("Aktiv", "Active"),
		Map.entry("Modul an oder aus", "Module on or off"),
		Map.entry("Größe", "Size"),
		Map.entry("Wie groß die Anzeige ist", "How big the display is"),
		Map.entry("HUD-Darstellung", "HUD style"),
		Map.entry("Aussehen aller Anzeigen", "Look of all displays"),
		Map.entry("Hintergrund", "Background"),
		Map.entry("Dunkler Kasten hinter den Texten", "Dark box behind the texts"),
		// HUD modules (hud/Modules.java)
		Map.entry("Bilder pro Sekunde", "Frames per second"),
		Map.entry("Klicks pro Sekunde, links | rechts", "Clicks per second, left | right"),
		Map.entry("Tastatur-Anzeige", "Keystrokes"),
		Map.entry("WASD, Leertaste und Maustasten", "WASD, space bar and mouse buttons"),
		Map.entry("Koordinaten", "Coordinates"),
		Map.entry("Position und Blickrichtung", "Position and facing"),
		Map.entry("Nord (-Z)", "North (-Z)"),
		Map.entry("Süd (+Z)", "South (+Z)"),
		Map.entry("West (-X)", "West (-X)"),
		Map.entry("Ost (+X)", "East (+X)"),
		Map.entry("Blick", "Facing"),
		Map.entry("Rüstung", "Armor"),
		Map.entry("Rüstung und Item in der Hand mit Haltbarkeit", "Armor and held item with durability"),
		Map.entry("Uhrzeit", "Clock"),
		Map.entry("Uhr", "Time"),
		Map.entry("Echte Uhrzeit, damit du nicht zu lange spielst", "Real time, so you don't play too long"),
		// Modules (modules/*.java)
		Map.entry("Fadenkreuz", "Crosshair"),
		Map.entry("Eigenes Fadenkreuz: Form, Größe, Farbe", "Own crosshair: shape, size, color"),
		Map.entry("Form", "Shape"),
		Map.entry("Wie das Fadenkreuz aussieht", "What the crosshair looks like"),
		Map.entry("Kreuz", "Cross"),
		Map.entry("Kreuz mit Punkt", "Cross with dot"),
		Map.entry("Punkt", "Dot"),
		Map.entry("Kreis", "Circle"),
		Map.entry("Kreis mit Punkt", "Circle with dot"),
		Map.entry("Länge", "Length"),
		Map.entry("Länge der Striche", "Length of the lines"),
		Map.entry("Abstand", "Gap"),
		Map.entry("Lücke in der Mitte", "Gap in the middle"),
		Map.entry("Dicke", "Thickness"),
		Map.entry("Strichdicke", "Line thickness"),
		Map.entry("Farbe", "Color"),
		Map.entry("Farbe des Fadenkreuzes", "Crosshair color"),
		Map.entry("Rand", "Outline"),
		Map.entry("Dunkler Rand, gut sichtbar auf hellem Grund", "Dark outline, easy to see on bright ground"),
		Map.entry("Blätter-Culling", "Leaf culling"),
		Map.entry("Innere Blätter-Seiten nicht zeichnen (nur bei durchsichtigen Blättern)", "Don't draw inner leaf faces (only with see-through leaves)"),
		Map.entry("Partikel-Sparmodus", "Particle saver"),
		Map.entry("Doppelte und ferne Partikel weglassen, Obergrenze für alle", "Skip duplicate and far particles, limit for all"),
		Map.entry("Doppelte zusammenfassen", "Merge duplicates"),
		Map.entry("Gleiche Partikel an derselben Stelle nur einmal zeichnen", "Draw the same particle at the same spot only once"),
		Map.entry("Ferne ausdünnen", "Thin out far ones"),
		Map.entry("Ab 16 Blöcken nur jedes zweite Partikel", "Beyond 16 blocks only every second particle"),
		Map.entry("Obergrenze", "Limit"),
		Map.entry("So viele Partikel höchstens gleichzeitig", "At most this many particles at once"),
		Map.entry("Sound-Sparmodus", "Sound saver"),
		Map.entry("Gleiche Geräusche an derselben Stelle nur einmal abspielen", "Play the same sound at the same spot only once"),
		Map.entry("Toggle-Sprint", "Toggle sprint"),
		Map.entry("Sprint-Taste einmal drücken statt halten", "Press the sprint key once instead of holding it"),
		Map.entry("Heranzoomen, solange die Zoom-Taste (C) gedrückt ist", "Zoom in while the zoom key (C) is held"),
		Map.entry("Stärke", "Strength"),
		Map.entry("Wie stark herangezoomt wird", "How far to zoom in"),
		Map.entry("Taste", "Key"),
		// Bundled mods (modules/BundledMod.java)
		Map.entry("Zeichnet die Welt mit Vulkan statt OpenGL", "Draws the world with Vulkan instead of OpenGL"),
		Map.entry("Schnellerer OpenGL-Renderer", "Faster OpenGL renderer"),
		Map.entry("Spiel-Logik (Mobs, Redstone, Chunks) läuft schneller", "Game logic (mobs, redstone, chunks) runs faster"),
		Map.entry("Braucht deutlich weniger Arbeitsspeicher", "Needs much less memory"),
		Map.entry("Viele kleine Abkürzungen für ruhigere Frames", "Many small shortcuts for smoother frames"),
		Map.entry("Chunks werden parallel erzeugt und geladen", "Chunks are generated and loaded in parallel"),
		Map.entry("Licht wird auf mehreren Kernen berechnet", "Light is calculated on several cores"),
		Map.entry("Welten laden schneller", "Worlds load faster"),
		Map.entry("Erfahrungskugeln werden zusammengefasst", "Experience orbs are merged"),
		Map.entry("Weniger FPS, wenn das Spiel im Hintergrund ist", "Fewer FPS while the game is in the background"),
		Map.entry("Welt verlassen ohne Warten", "Leave worlds without waiting"),
		Map.entry("Welt für Freunde öffnen: Esc → Mit Freunden spielen", "Open your world to friends: Esc → Play with friends"),
		Map.entry("Im Kubiq Client eingebaut und immer aktiv.", "Built into the Kubiq Client and always on."),
		Map.entry("Separat installiert, wechseln im Kubiq-Launcher.", "Installed separately, switch it in the Kubiq launcher."),
		Map.entry("Nicht geladen.", "Not loaded."),
		// Menu (screen/KubiqScreen.java) and HUD editor
		Map.entry("Suchen", "Search"),
		Map.entry("Suchen …", "Search …"),
		Map.entry("Nur faire Funktionen: erlaubt auf Servern wie Hypixel.", "Fair features only: allowed on servers like Hypixel."),
		Map.entry("Alle", "All"),
		Map.entry("Alle Module", "All modules"),
		Map.entry("HUD bearbeiten", "Edit HUD"),
		Map.entry("FPS-Benchmark", "FPS benchmark"),
		Map.entry("Hier kommen bald Module dazu.", "Modules will be added here soon."),
		Map.entry("Nichts gefunden.", "Nothing found."),
		Map.entry("< Zurück", "< Back"),
		Map.entry("Auf Standard zurücksetzen", "Reset to default"),
		Map.entry("Taste drücken …", "Press a key …"),
		Map.entry("Keine", "None"),
		Map.entry("Standard-Anordnung", "Default layout"),
		Map.entry("Ziehen = verschieben   Mausrad = Größe   Rechtsklick = aus/an", "Drag = move   Mouse wheel = size   Right click = off/on"),
		Map.entry("Esc = fertig", "Esc = done"),
		Map.entry("aus", "off"),
		Map.entry("Kubiq-Menü", "Kubiq menu")
	);
}
