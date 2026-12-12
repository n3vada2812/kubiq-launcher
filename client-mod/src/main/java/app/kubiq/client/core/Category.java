package app.kubiq.client.core;

/** The tabs of the Kubiq menu. Every module belongs to exactly one. */
public enum Category {
	HUD("HUD", "Anzeigen im Spiel: FPS, Tasten, Rüstung …"),
	GRAPHICS("Grafik", "Wie die Welt aussieht und gezeichnet wird"),
	PERFORMANCE("Leistung", "Mehr FPS, weniger Ruckler, weniger Speicher"),
	CONTROLS("Steuerung", "Zoom, Sprinten, Tasten"),
	NETWORK("Netzwerk", "Verbindung, Server, mit Freunden spielen");

	/** German name; the menu shows it through ui.Lang (English unless Minecraft is set to German). */
	public final String label;
	public final String description;

	Category(String label, String description) {
		this.label = label;
		this.description = description;
	}
}
